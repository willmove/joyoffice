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
        format.validate_container(&data)?;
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
            for pixel in pixels.as_chunks_mut::<4>().0 {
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
