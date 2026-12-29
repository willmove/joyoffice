//! Explicit local file import. Validate the container before handing the exact
//! bytes to the private playback adapter. No source path survives in the deck.
use crate::{platform::read_bounded, playback::Player};
use joydeck_engine::{Command, ImportedClip, MAX_CLIP_BYTES, MediaFormat, pcm_wav_duration};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Audio,
    Video,
}

pub fn command(path: &Path, kind: Kind) -> Result<Command, String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let format = match (kind, ext.as_str()) {
        (Kind::Audio, "wav") => MediaFormat::Wav,
        (Kind::Audio, "mp3") => MediaFormat::Mp3,
        (Kind::Audio, "m4a") => MediaFormat::M4a,
        (Kind::Video, "mp4") => MediaFormat::Mp4,
        (Kind::Audio, _) => return Err("select a local PCM WAV, MP3 or M4A audio file".into()),
        (Kind::Video, _) => return Err("select a local MP4 video file".into()),
    };
    let metadata = path.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_CLIP_BYTES as u64 {
        return Err("select a nonempty local media file up to 32 MiB".into());
    }
    let data = read_bounded(path, MAX_CLIP_BYTES)?;
    let (duration_ms, video_size, poster) = if format == MediaFormat::Wav {
        (
            pcm_wav_duration(&data)?,
            None,
            joydeck_render::audio_poster(),
        )
    } else {
        if format == MediaFormat::Mp3 {
            check_mp3(&data)?;
        } else {
            check_mp4(&data, kind)?;
        }
        let mut player = Player::new(&data, format.extension())?;
        let seconds = player.info["duration"].as_f64().unwrap_or(0.);
        if !(0.0..=3600.).contains(&seconds)
            || player.info["video"] != (kind == Kind::Video)
            || (kind == Kind::Audio && player.info["audio"] != true)
        {
            return Err("unsupported media stream or duration".into());
        }
        let duration = (seconds * 1000.).round() as u32;
        if kind == Kind::Video {
            let dimension = |key: &str| {
                player.info[key]
                    .as_u64()
                    .filter(|n| (1..=8192).contains(n))
                    .map(|n| n as u32)
                    .ok_or("invalid video dimensions")
            };
            let size = (dimension("width")?, dimension("height")?);
            // A paused seek lets WPF settle its asynchronous first frame. The
            // FFmpeg backend decodes one frame without opening an audio device.
            player.control(serde_json::json!({"command":"seek", "seconds":0.0}))?;
            let frame = player.frame()?.ok_or("cannot decode video poster frame")?;
            let mut pixels = frame.bgra;
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            (
                duration,
                Some(size),
                joydeck_render::Image {
                    width: frame.width,
                    height: frame.height,
                    pixels,
                },
            )
        } else {
            (duration, None, joydeck_render::audio_poster())
        }
    };
    Ok(Command::InsertMedia {
        clip: Box::new(ImportedClip {
            format,
            data,
            video_size,
            duration_ms,
            poster_png: poster.to_png(),
        }),
    })
}

// Require a Layer III sync word after the optional ID3v2 tag. The decoder then
// establishes whether the stream is actually playable.
fn check_mp3(data: &[u8]) -> Result<(), String> {
    let invalid = "invalid MPEG Layer III header";
    let offset = if data.starts_with(b"ID3") {
        let size = data
            .get(6..10)
            .ok_or(invalid)?
            .iter()
            .try_fold(0usize, |n, &b| {
                (b < 128).then_some((n << 7) | usize::from(b))
            })
            .ok_or(invalid)?;
        size + if data[3] == 4 && data[5] & 0x10 != 0 {
            20
        } else {
            10
        }
    } else {
        0
    };
    let header = data.get(offset..offset + 4).ok_or(invalid)?;
    if header[0] != 0xff
        || header[1] & 0xe6 != 0xe2
        || header[1] & 0x18 == 8
        || matches!(header[2] >> 4, 0 | 15)
        || header[2] & 0x0c == 0x0c
    {
        return Err(invalid.into());
    }
    Ok(())
}

// ISO BMFF box lengths include the header. Only descend through the known
// movie/track/media hierarchy, without allocating or decoding sample tables.
fn boxes(mut data: &[u8]) -> impl Iterator<Item = Result<(&[u8], &[u8]), &'static str>> {
    std::iter::from_fn(move || {
        if data.is_empty() {
            return None;
        }
        let rest = std::mem::take(&mut data);
        let parsed = (|| {
            let tag = rest.get(4..8)?;
            let (len, header) = match u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) {
                0 => (rest.len(), 8),
                1 => (
                    usize::try_from(u64::from_be_bytes(rest.get(8..16)?.try_into().ok()?)).ok()?,
                    16,
                ),
                len => (len as usize, 8),
            };
            let body = rest.get(header..len)?;
            data = &rest[len..];
            Some((tag, body))
        })();
        Some(parsed.ok_or("invalid or truncated MP4 box"))
    })
}

fn check_mp4(data: &[u8], kind: Kind) -> Result<(), String> {
    let mut movie = None;
    let mut payload = false;
    let mut atoms = boxes(data);
    let Some((b"ftyp", brands)) = atoms.next().transpose()? else {
        return Err("missing MP4 file type".into());
    };
    if brands.len() < 8
        || brands.len() > 4096
        || !brands.len().is_multiple_of(4)
        || !brands.chunks_exact(4).enumerate().any(|(index, brand)| {
            index != 1
                && matches!(
                    brand,
                    b"isom"
                        | b"mp41"
                        | b"mp42"
                        | b"avc1"
                        | b"M4A "
                        | b"M4V "
                        | b"iso2"
                        | b"iso5"
                        | b"iso6"
                )
        })
    {
        return Err("unrecognized MP4 brand".into());
    }
    for (index, atom) in atoms.enumerate() {
        if index >= 4096 {
            return Err("too many MP4 boxes".into());
        }
        match atom? {
            (b"mdat", bytes) if !bytes.is_empty() => payload = true,
            (b"moov", _) if movie.is_some() => return Err("duplicate MP4 movie".into()),
            (b"moov", bytes) => movie = Some(bytes),
            _ => (),
        }
    }
    let mut streams = Streams::default();
    streams.scan(movie.ok_or("missing MP4 movie")?, 0)?;
    if !payload
        || !streams.local
        || streams.video != (kind == Kind::Video)
        || (kind == Kind::Audio && !streams.audio)
    {
        return Err("MP4 tracks do not match the selected media type".into());
    }
    Ok(())
}

#[derive(Default)]
struct Streams {
    count: usize,
    local: bool,
    video: bool,
    audio: bool,
}

impl Streams {
    fn scan(&mut self, bytes: &[u8], depth: usize) -> Result<(), String> {
        for atom in boxes(bytes) {
            self.count += 1;
            if self.count > 8192 {
                return Err("too many MP4 metadata boxes".into());
            }
            match (depth, atom?) {
                (0, (b"trak", body))
                | (1, (b"mdia", body))
                | (2, (b"minf", body))
                | (3, (b"dinf", body)) => self.scan(body, depth + 1)?,
                (2, (b"hdlr", body)) => match body.get(8..12) {
                    Some(b"vide") => self.video = true,
                    Some(b"soun") => self.audio = true,
                    _ => (),
                },
                // The normal self-contained URL entry has flag 1 and no path.
                (4, (b"dref", body)) => {
                    if body != b"\0\0\0\0\0\0\0\x01\0\0\0\x0curl \0\0\0\x01" {
                        return Err("external MP4 data references are not supported".into());
                    }
                    self.local = true;
                }
                _ => (),
            }
        }
        Ok(())
    }
}
