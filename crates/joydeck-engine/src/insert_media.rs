//! One undo unit for an embedded clip, its poster, and click-to-play timing.
use super::{EditorSnapshot, checked, next_id};
use joydeck_model::{
    MediaClip, Shape, ShapeId, ShapeKind, Xfrm,
    anim::{AnimClass, Animation},
    style::{Fill, Line},
    text::{Action, Hyperlink},
};
use std::sync::Arc;

/// Preserve-mode PPTX limits every generated binary part to 32 MiB.
pub const MAX_CLIP_BYTES: usize = 32 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaFormat {
    Wav,
    Mp3,
    M4a,
    Mp4,
}

impl MediaFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Mp4 => "mp4",
        }
    }

    fn mime(self) -> &'static str {
        match self {
            Self::Wav => "audio/wav",
            Self::Mp3 => "audio/mpeg",
            Self::M4a => "audio/mp4",
            Self::Mp4 => "video/mp4",
        }
    }
}

/// Shell-owned import supplies only checked local bytes, never a source path.
/// Pixel dimensions and duration guide placement and timing. They are not
/// persisted as probe-cache fields, which are absent from PresentationML.
#[derive(Clone, Debug)]
pub struct ImportedClip {
    pub format: MediaFormat,
    pub data: Vec<u8>,
    pub poster_png: Vec<u8>,
    pub duration_ms: u32,
    pub video_size: Option<(u32, u32)>,
}

pub(super) fn check_media_budget(p: &joydeck_model::Presentation) -> Result<(), String> {
    if p.media
        .iter()
        .fold(0usize, |sum, m| sum.saturating_add(m.data.len()))
        > 64 << 20
    {
        return Err("document media exceeds 64 MiB".into());
    }
    Ok(())
}

pub(super) fn insert(st: &mut EditorSnapshot, clip: ImportedClip) -> Result<(), String> {
    let video = clip.format == MediaFormat::Mp4;
    if clip.data.is_empty()
        || clip.data.len() > MAX_CLIP_BYTES
        || clip.poster_png.len() > 2 << 20
        || !clip.poster_png.starts_with(b"\x89PNG\r\n\x1a\n")
        || clip.duration_ms > 3_600_000
        || clip.video_size.is_some() != video
    {
        return Err("invalid or oversized local media".into());
    }
    if clip.format == MediaFormat::Wav {
        super::validate_pcm_wav(&clip.data)?;
    }
    let page = st.selection.page;
    let p = Arc::make_mut(&mut st.model);
    let w = checked(p.slide_size.width)?;
    let h = checked(p.slide_size.height)?;
    if w.min(h) < 8. {
        return Err("slide too small to insert media".into());
    }
    let slide = p.slides.get(page).ok_or("missing slide")?;
    let count = slide
        .shapes
        .iter()
        .filter(|s| matches!(&s.kind, ShapeKind::Media(m) if m.video == video))
        .count();
    // Keep speaker icons clear of the video and stagger repeated insertions.
    let frame = if let Some((width, height)) = clip.video_size {
        if width == 0
            || height == 0
            || width.max(height) > 8192
            || u64::from(width) * u64::from(height) > 16_000_000
        {
            return Err("invalid video dimensions".into());
        }
        let ratio = f64::from(width) / f64::from(height);
        let vw = (w * 0.68).min(h * 0.68 * ratio);
        let vh = vw / ratio;
        if vw.min(vh) < 1. {
            return Err("video aspect ratio exceeds slide limits".into());
        }
        let shift = w.min(h) * 0.02 * (count % 5) as f64;
        Xfrm::new((w - vw) * 0.5 + shift, (h - vh) * 0.5 + shift, vw, vh)
    } else {
        let side = (w.min(h) * 0.12).min(64.);
        Xfrm::new(
            w * 0.02 + (count % 6) as f64 * side * 1.1,
            h * 0.98 - side,
            side,
            side,
        )
    };

    let id = ShapeId(next_id(p)?);
    let name = format!("media{}.{}", id.0, clip.format.extension());
    let media = p
        .add_media(&name, clip.format.mime(), clip.data)
        .ok_or("media ID space exhausted")?;
    let poster = p
        .add_media(&format!("poster{}.png", id.0), "image/png", clip.poster_png)
        .ok_or("poster ID space exhausted")?;
    check_media_budget(p)?;

    let slide = Arc::make_mut(&mut p.slides[page]);
    slide.shapes.push(Shape {
        id,
        name: format!("{} {}", if video { "Video" } else { "Audio" }, id.0),
        xfrm: Some(frame),
        kind: ShapeKind::Media(MediaClip {
            media,
            video,
            poster: Some(poster),
            volume: 1.,
            ..Default::default()
        }),
        click: Some(Hyperlink {
            action: Action::PlayMedia,
            tooltip: String::new(),
            highlight_click: false,
            sound: None,
            stop_sound: false,
            zoom_return: None,
        }),
        fill: Some(Fill::None),
        line: Some(Line::none()),
        ..Default::default()
    });
    // Use a separate interactive sequence, never an extra advance step. Office's
    // video command is togglePause, while an audio click starts from the beginning.
    slide.animations.push(Animation {
        shape: id,
        trigger: Some(id),
        class: AnimClass::Media,
        effect: if video { "pause" } else { "play" }.into(),
        duration_ms: if video || clip.duration_ms <= 1 {
            0
        } else {
            clip.duration_ms
        },
        preset_id: Some(if video { 2 } else { 1 }),
        preset_subtype: Some(0),
        ..Default::default()
    });
    st.selection.shapes = vec![id];
    Ok(())
}
