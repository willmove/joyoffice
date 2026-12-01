// Owned macOS AVFoundation media playback adapter.
// No URL/network input, no camera/microphone access; JSON lines on private stdio.
import AVFoundation
import CoreGraphics
import CoreImage
import CoreMedia
import CoreVideo
import Darwin
import Foundation
import ImageIO
import QuartzCore

private let maxMediaBytes: Int64 = 64 << 20
private let maxControlLineBytes = 8192
private let maxDurationSeconds = 3600.0
private let maxVideoSide = 8192
private let maxVideoPixels: Int64 = 16_000_000
private let maxFrameWidth = 640
private let maxFrameHeight = 360
private let audioOnlyExtensions: Set<String> = ["mp3", "wav", "wma", "m4a"]

private struct AdapterError: LocalizedError {
    let reason: String
    var errorDescription: String? { reason }
    init(_ reason: String) { self.reason = reason }
}

private func finite(_ value: Double, fallback: Double = 0.0) -> Double {
    value.isFinite ? value : fallback
}

private func jsonDouble(_ value: Any?) -> Double? {
    guard let number = value as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID() else {
        return nil
    }
    let result = number.doubleValue
    return result.isFinite ? result : nil
}

private func sendJSON(_ payload: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: payload, options: [.sortedKeys]) else {
        let fallback = Data("{\"error\":\"failed to serialize media response\"}\n".utf8)
        FileHandle.standardOutput.write(fallback)
        return
    }
    var line = data
    line.append(0x0A)
    FileHandle.standardOutput.write(line)
}

private func failAndExit(_ message: String, code: Int32 = 1) -> Never {
    sendJSON(["error": message])
    exit(code)
}

private func validateInputPath(_ rawPath: String) throws -> URL {
    guard rawPath.hasPrefix("/"), !rawPath.contains("://") else {
        throw AdapterError("Expected an absolute local media file")
    }
    let url = URL(fileURLWithPath: rawPath).standardizedFileURL
    let values = try url.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey])
    guard values.isRegularFile == true,
          values.isSymbolicLink == false,
          let size = values.fileSize,
          size > 0,
          Int64(size) <= maxMediaBytes else {
        throw AdapterError("Media file is missing, symlinked, empty, or exceeds 64 MiB")
    }
    return url
}

private func fitFrameSize(srcWidth: Int, srcHeight: Int) -> (Int, Int) {
    let scale = min(
        1.0,
        min(
            Double(maxFrameWidth) / Double(max(1, srcWidth)),
            Double(maxFrameHeight) / Double(max(1, srcHeight))
        )
    )
    let width = max(1, min(maxFrameWidth, Int((Double(srcWidth) * scale).rounded())))
    let height = max(1, min(maxFrameHeight, Int((Double(srcHeight) * scale).rounded())))
    return (width, height)
}

private func cgOrientation(for transform: CGAffineTransform) -> CGImagePropertyOrientation {
    let a = Int(transform.a.rounded())
    let b = Int(transform.b.rounded())
    let c = Int(transform.c.rounded())
    let d = Int(transform.d.rounded())
    switch (a, b, c, d) {
    case (1, 0, 0, 1): return .up
    case (0, 1, -1, 0): return .right
    case (-1, 0, 0, -1): return .down
    case (0, -1, 1, 0): return .left
    case (-1, 0, 0, 1): return .upMirrored
    case (1, 0, 0, -1): return .downMirrored
    case (0, 1, 1, 0): return .leftMirrored
    case (0, -1, -1, 0): return .rightMirrored
    default: return .up
    }
}

private final class MediaSession {
    private let asset: AVURLAsset
    private let item: AVPlayerItem
    private let player: AVPlayer
    private let videoOutput: AVPlayerItemVideoOutput?
    private let imageGenerator: AVAssetImageGenerator?
    private let ciContext = CIContext(options: [.cacheIntermediates: false])
    private let colorSpace: CGColorSpace

    private let srcWidth: Int
    private let srcHeight: Int
    private let outWidth: Int
    private let outHeight: Int
    private let videoOrientation: CGImagePropertyOrientation
    private let duration: Double
    private let durationKnown: Bool
    private let hasVideo: Bool
    private let hasAudio: Bool

    private var statusObservation: NSKeyValueObservation?
    private var endObserver: NSObjectProtocol?
    private var readyTimer: Timer?
    private var opened = false
    private var paused = true
    private var ended = false

    private var cachedFrameBase64: String?
    private var cachedFrameSeconds: Double = 0.0
    private var needsFreshFrame = true

    init(
        asset: AVURLAsset,
        srcWidth: Int,
        srcHeight: Int,
        videoOrientation: CGImagePropertyOrientation,
        duration: Double,
        durationKnown: Bool,
        hasVideo: Bool,
        hasAudio: Bool
    ) throws {
        guard let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else {
            throw AdapterError("Cannot initialize sRGB color space")
        }
        self.asset = asset
        self.srcWidth = srcWidth
        self.srcHeight = srcHeight
        let fitted = hasVideo ? fitFrameSize(srcWidth: srcWidth, srcHeight: srcHeight) : (0, 0)
        self.outWidth = fitted.0
        self.outHeight = fitted.1
        self.videoOrientation = videoOrientation
        self.duration = duration
        self.durationKnown = durationKnown
        self.hasVideo = hasVideo
        self.hasAudio = hasAudio
        self.colorSpace = sRGB

        let item = AVPlayerItem(asset: asset)
        self.item = item
        if hasVideo {
            let output = AVPlayerItemVideoOutput(pixelBufferAttributes: [
                kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            ])
            item.add(output)
            self.videoOutput = output

            let generator = AVAssetImageGenerator(asset: asset)
            generator.appliesPreferredTrackTransform = true
            generator.maximumSize = CGSize(width: fitted.0, height: fitted.1)
            generator.requestedTimeToleranceBefore = CMTime(seconds: 0.05, preferredTimescale: 600)
            generator.requestedTimeToleranceAfter = CMTime(seconds: 0.05, preferredTimescale: 600)
            self.imageGenerator = generator
        } else {
            self.videoOutput = nil
            self.imageGenerator = nil
        }

        let player = AVPlayer(playerItem: item)
        player.automaticallyWaitsToMinimizeStalling = false
        player.actionAtItemEnd = .pause
        player.volume = 0.0
        player.isMuted = true
        self.player = player
    }

    func start() {
        endObserver = NotificationCenter.default.addObserver(
            forName: .AVPlayerItemDidPlayToEndTime,
            object: item,
            queue: .main
        ) { [weak self] _ in
            guard let self else { return }
            self.paused = true
            self.ended = true
            self.player.pause()
        }

        readyTimer = Timer.scheduledTimer(withTimeInterval: 8.0, repeats: false) { [weak self] _ in
            guard let self, !self.opened else { return }
            failAndExit("media item open timed out")
        }

        statusObservation = item.observe(\.status, options: [.initial, .new]) { [weak self] item, _ in
            DispatchQueue.main.async {
                guard let self, !self.opened else { return }
                switch item.status {
                case .readyToPlay:
                    self.opened = true
                    self.readyTimer?.invalidate()
                    self.readyTimer = nil
                    self.statusObservation?.invalidate()
                    self.statusObservation = nil
                    self.player.pause()
                    sendJSON([
                        "ready": true,
                        "width": self.srcWidth,
                        "height": self.srcHeight,
                        "duration": finite(self.duration),
                        "durationKnown": self.durationKnown,
                        "audio": self.hasAudio,
                        "video": self.hasVideo,
                        "backend": "macOS AVFoundation",
                    ])
                    self.startInputReader()
                case .failed:
                    let msg = item.error?.localizedDescription ?? "failed to open media item"
                    failAndExit(msg)
                case .unknown:
                    break
                @unknown default:
                    break
                }
            }
        }
    }

    private func startInputReader() {
        let reader = Thread { [weak self] in
            var pending = Data()
            var chunk = [UInt8](repeating: 0, count: 4096)
            while true {
                let count = Darwin.read(STDIN_FILENO, &chunk, chunk.count)
                if count < 0 {
                    if errno == EINTR { continue }
                    break
                }
                if count == 0 {
                    break
                }
                for index in 0..<count {
                    let byte = chunk[index]
                    if byte == 0x0A {
                        if pending.last == 0x0D {
                            pending.removeLast()
                        }
                        let lineData = pending
                        pending.removeAll(keepingCapacity: true)
                        if lineData.isEmpty { continue }
                        let done = DispatchSemaphore(value: 0)
                        DispatchQueue.main.async {
                            autoreleasepool {
                                self?.handleLine(lineData) {
                                    done.signal()
                                }
                            }
                        }
                        done.wait()
                    } else {
                        pending.append(byte)
                        if pending.count > maxControlLineBytes {
                            DispatchQueue.main.async {
                                failAndExit("Media control line exceeds 8 KiB")
                            }
                            return
                        }
                    }
                }
            }
            DispatchQueue.main.async {
                self?.player.pause()
                exit(0)
            }
        }
        reader.start()
    }

    private func currentSeconds() -> Double {
        let raw = player.currentTime().seconds
        let safe = raw.isFinite ? max(0.0, raw) : 0.0
        let limit = (durationKnown && duration > 0.0) ? duration : maxDurationSeconds
        return min(safe, limit)
    }

    private func statusPayload() -> [String: Any] {
        [
            "ready": true,
            "seconds": finite(currentSeconds()),
            "paused": paused,
            "duration": finite(duration),
        ]
    }

    private func handleLine(_ data: Data, completion: @escaping () -> Void) {
        if item.status == .failed {
            sendJSON(["error": item.error?.localizedDescription ?? "media playback failed"])
            completion()
            return
        }
        guard let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let command = object["command"] as? String else {
            sendJSON(["error": "invalid media control command"])
            completion()
            return
        }

        switch command {
        case "stop":
            player.pause()
            exit(0)

        case "status":
            sendJSON(statusPayload())
            completion()

        case "play":
            let atEnd = ended || (durationKnown && duration > 0.0 && currentSeconds() + 0.02 >= duration)
            ended = false
            paused = false
            if atEnd {
                cachedFrameBase64 = nil
                needsFreshFrame = true
                player.seek(to: .zero, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
                    DispatchQueue.main.async {
                        guard let self else { completion(); return }
                        if !self.paused {
                            self.player.play()
                        }
                        sendJSON(self.statusPayload())
                        completion()
                    }
                }
            } else {
                player.play()
                sendJSON(statusPayload())
                completion()
            }

        case "pause":
            paused = true
            player.pause()
            sendJSON(statusPayload())
            completion()

        case "seek":
            guard let rawSeconds = jsonDouble(object["seconds"]),
                  rawSeconds >= 0.0,
                  rawSeconds <= maxDurationSeconds else {
                sendJSON(["error": "media seek exceeds range"])
                completion()
                return
            }
            let limit = (durationKnown && duration > 0.0) ? duration : maxDurationSeconds
            let target = min(rawSeconds, limit)
            ended = false
            cachedFrameBase64 = nil
            needsFreshFrame = true
            let cmTarget = CMTime(seconds: target, preferredTimescale: 600)
            player.seek(to: cmTarget, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
                DispatchQueue.main.async {
                    guard let self else { completion(); return }
                    if self.paused {
                        self.player.pause()
                    } else {
                        self.player.play()
                    }
                    var payload = self.statusPayload()
                    let current = self.currentSeconds()
                    if !current.isFinite {
                        payload["seconds"] = finite(target)
                    }
                    sendJSON(payload)
                    completion()
                }
            }

        case "volume":
            guard let rawVolume = jsonDouble(object["value"]) else {
                sendJSON(["error": "invalid volume value"])
                completion()
                return
            }
            let clamped = max(0.0, min(1.0, rawVolume))
            player.volume = Float(clamped)
            player.isMuted = clamped <= 0.0001
            sendJSON(statusPayload())
            completion()

        case "frame":
            handleFrame()
            completion()

        default:
            sendJSON(["error": "unsupported media command: \(command)"])
            completion()
        }
    }

    private func handleFrame() {
        guard hasVideo, outWidth > 0, outHeight > 0 else {
            sendJSON(statusPayload())
            return
        }

        let currentTime = player.currentTime()
        let seconds = currentSeconds()

        if let output = videoOutput {
            let hostTime = !paused ? output.itemTime(forHostTime: CACurrentMediaTime()) : .invalid
            let queryTime = (hostTime.isValid && !hostTime.isIndefinite) ? hostTime : currentTime
            if output.hasNewPixelBuffer(forItemTime: queryTime) || needsFreshFrame {
                var displayTime = CMTime.invalid
                if let buffer = output.copyPixelBuffer(forItemTime: queryTime, itemTimeForDisplay: &displayTime),
                   let bgra = renderPixelBuffer(buffer, width: outWidth, height: outHeight) {
                    cachedFrameBase64 = bgra.base64EncodedString()
                    if displayTime.isValid && !displayTime.isIndefinite && displayTime.seconds.isFinite {
                        cachedFrameSeconds = max(0.0, displayTime.seconds)
                    } else {
                        cachedFrameSeconds = seconds
                    }
                    needsFreshFrame = false
                }
            }
        }

        if cachedFrameBase64 == nil, let generator = imageGenerator {
            var actualTime = CMTime.invalid
            var cgImage = try? generator.copyCGImage(at: currentTime, actualTime: &actualTime)
            if cgImage == nil && seconds > 0.05 {
                let fallbackTime = CMTime(seconds: max(0.0, seconds - 0.05), preferredTimescale: 600)
                cgImage = try? generator.copyCGImage(at: fallbackTime, actualTime: &actualTime)
            }
            if let cgImage,
               let bgra = renderCGImage(cgImage, width: outWidth, height: outHeight) {
                cachedFrameBase64 = bgra.base64EncodedString()
                if actualTime.isValid && !actualTime.isIndefinite && actualTime.seconds.isFinite {
                    cachedFrameSeconds = max(0.0, actualTime.seconds)
                } else {
                    cachedFrameSeconds = seconds
                }
                needsFreshFrame = false
            }
        }

        if let b64 = cachedFrameBase64 {
            sendJSON([
                "ready": true,
                "seconds": finite(cachedFrameSeconds),
                "paused": paused,
                "width": outWidth,
                "height": outHeight,
                "bgra": b64,
            ])
        } else {
            sendJSON(statusPayload())
        }
    }

    private func renderPixelBuffer(_ pixelBuffer: CVPixelBuffer, width: Int, height: Int) -> Data? {
        var image = CIImage(cvPixelBuffer: pixelBuffer)
        if videoOrientation != .up {
            image = image.oriented(videoOrientation)
        }
        let extent = image.extent
        guard extent.width > 0, extent.height > 0 else { return nil }
        let shift = CGAffineTransform(translationX: -extent.origin.x, y: -extent.origin.y)
        let scale = CGAffineTransform(
            scaleX: CGFloat(width) / extent.width,
            y: CGFloat(height) / extent.height
        )
        let fitted = image.transformed(by: shift.concatenating(scale))
        guard let cgImage = ciContext.createCGImage(
            fitted,
            from: CGRect(x: 0, y: 0, width: width, height: height)
        ) else {
            return nil
        }
        return renderCGImage(cgImage, width: width, height: height)
    }

    private func renderCGImage(_ cgImage: CGImage, width: Int, height: Int) -> Data? {
        let byteCount = width * height * 4
        var data = Data(count: byteCount)
        let ok = data.withUnsafeMutableBytes { raw -> Bool in
            guard let base = raw.baseAddress,
                  let context = CGContext(
                      data: base,
                      width: width,
                      height: height,
                      bitsPerComponent: 8,
                      bytesPerRow: width * 4,
                      space: colorSpace,
                      bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue | CGImageAlphaInfo.premultipliedFirst.rawValue
                  ) else {
                return false
            }
            context.interpolationQuality = .medium
            context.draw(cgImage, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        return ok ? data : nil
    }
}

private var activeSession: MediaSession?

private func launch() {
    guard CommandLine.arguments.count == 2 else {
        failAndExit("Expected an absolute local media file")
    }
    let url: URL
    do {
        url = try validateInputPath(CommandLine.arguments[1])
    } catch {
        failAndExit(error.localizedDescription)
    }

    let ext = url.pathExtension.lowercased()
    let asset = AVURLAsset(url: url, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])

    Task {
        do {
            let tracks = try await asset.load(.tracks)
            let rawDuration = try await asset.load(.duration)

            var hasVideo = false
            var hasAudio = false
            var srcWidth = 0
            var srcHeight = 0
            var videoOrientation: CGImagePropertyOrientation = .up

            for track in tracks {
                let playable = (try? await track.load(.isPlayable)) ?? false
                if !playable { continue }
                if track.mediaType == .video && !hasVideo {
                    let nominalRate = (try? await track.load(.nominalFrameRate)) ?? 0
                    if audioOnlyExtensions.contains(ext) && nominalRate <= 0 {
                        continue
                    }
                    let naturalSize = try await track.load(.naturalSize)
                    let transform = try await track.load(.preferredTransform)
                    let transformed = CGRect(origin: .zero, size: naturalSize).applying(transform)
                    let width = Int(abs(transformed.width).rounded())
                    let height = Int(abs(transformed.height).rounded())
                    if width > 0 && height > 0 {
                        if width > maxVideoSide
                            || height > maxVideoSide
                            || Int64(width) * Int64(height) > maxVideoPixels {
                            throw AdapterError("media video dimensions exceed budget")
                        }
                        srcWidth = width
                        srcHeight = height
                        videoOrientation = cgOrientation(for: transform)
                        hasVideo = true
                    }
                } else if track.mediaType == .audio {
                    hasAudio = true
                }
            }

            if !hasVideo && !hasAudio {
                throw AdapterError("media file has no playable audio or video stream")
            }

            let durationKnown = rawDuration.isValid
                && !rawDuration.isIndefinite
                && rawDuration.seconds.isFinite
                && rawDuration.seconds >= 0.0
            let duration = durationKnown ? rawDuration.seconds : 0.0
            if durationKnown && duration > maxDurationSeconds {
                throw AdapterError("media duration exceeds 3600 seconds budget")
            }

            DispatchQueue.main.async {
                do {
                    let session = try MediaSession(
                        asset: asset,
                        srcWidth: srcWidth,
                        srcHeight: srcHeight,
                        videoOrientation: videoOrientation,
                        duration: duration,
                        durationKnown: durationKnown,
                        hasVideo: hasVideo,
                        hasAudio: hasAudio
                    )
                    activeSession = session
                    session.start()
                } catch {
                    failAndExit(error.localizedDescription)
                }
            }
        } catch {
            DispatchQueue.main.async {
                failAndExit(error.localizedDescription)
            }
        }
    }

    RunLoop.main.run()
}

launch()
