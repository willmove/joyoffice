//! Offline raster output shared by Mermaid and outlined LaTeX. A single budget
//! covers the whole document, including pictures inside quotes and table cells.
use super::model::Img;

/// Layout libraries recurse on syntax. Use the same stack size for desktop,
/// CLI and test workers, and contain a failed render to the affected block.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn guarded(task: impl FnOnce() -> Option<String> + Send) -> Option<String> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn_scoped(scope, task)
            .ok()?
            .join()
            .ok()?
    })
}

#[derive(Default)]
pub(super) struct Budget {
    pub trace: super::source::Trace,
    pub diagrams: usize,
    #[cfg(not(target_arch = "wasm32"))]
    pub formulas: usize,
    #[cfg(not(target_arch = "wasm32"))]
    pixels: u64,
}

#[cfg(not(target_arch = "wasm32"))]
impl Budget {
    pub fn raster(&mut self, svg: &str, formula: bool) -> Option<Img> {
        use resvg::{tiny_skia, usvg};
        use std::sync::Arc;
        if svg.len() > 8 << 20 {
            return None;
        }
        // Never resolve a path or an embedded bitmap on behalf of generated SVG.
        let mut options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..Default::default()
        };
        if svg.contains("<text") {
            options.fontdb = document_fonts().clone();
        }
        let tree = usvg::Tree::from_str(svg, &options).ok()?;
        let (w, h) = (tree.size().width(), tree.size().height());
        if !(1.0..=32768.0).contains(&w)
            || !(1.0..=32768.0).contains(&h)
            || tree.root().children().is_empty()
        {
            return None;
        }
        let scale = (4096.0 / w.max(h)).min(if formula { 3. } else { 2. });
        let (width, height) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
        let next = self
            .pixels
            .checked_add(u64::from(width) * u64::from(height))?;
        if next > 48 * 1024 * 1024 {
            return None;
        }
        self.pixels = next;
        let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
        if !formula {
            pixmap.fill(tiny_skia::Color::WHITE);
        }
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let mut rgba = pixmap.take();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            if alpha > 0 && alpha < 255 {
                for channel in pixel.iter_mut().take(3) {
                    *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        let image = image::RgbaImage::from_raw(width, height, rgba)?;
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .ok()?;
        // RaTeX SVG dimensions are pt (usvg converts to CSS pixels).
        let pt = (if formula { 0.75_f32 } else { 0.80_f32 })
            .min(456. / w)
            .min(600. / h);
        Some(super::model::sized_img(
            Arc::new(bytes),
            "png",
            Some((w * pt, h * pt)),
            None,
            None,
            "",
        ))
    }
}

// Let usvg turn RaTeX's absolutely positioned glyphs into outlines with the
// same fallback database as diagram labels. This avoids a second system font
// loader that can fail when a GUI process inherits closed stderr.
#[cfg(not(target_arch = "wasm32"))]
fn document_fonts() -> &'static std::sync::Arc<resvg::usvg::fontdb::Database> {
    use resvg::usvg::fontdb::Database;
    use std::sync::{Arc, OnceLock};
    static FONTS: OnceLock<Arc<Database>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut fonts = Database::new();
        for face in [
            "AMS-Regular",
            "Caligraphic-Regular",
            "Caligraphic-Bold",
            "Fraktur-Regular",
            "Fraktur-Bold",
            "Main-Regular",
            "Main-Bold",
            "Main-Italic",
            "Main-BoldItalic",
            "Math-Italic",
            "Math-BoldItalic",
            "SansSerif-Regular",
            "SansSerif-Italic",
            "SansSerif-Bold",
            "Script-Regular",
            "Size1-Regular",
            "Size2-Regular",
            "Size3-Regular",
            "Size4-Regular",
            "Typewriter-Regular",
        ] {
            if let Some(ttf) = ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{face}.ttf")) {
                fonts.load_font_data(ttf.into_owned());
            }
        }
        fonts.load_system_fonts();
        let families = [
            "Microsoft YaHei",
            "PingFang SC",
            "Noto Sans CJK SC",
            "DejaVu Sans",
            "Liberation Sans",
            "KaTeX_Main",
        ];
        if let Some(family) = families.into_iter().find(|name| {
            fonts
                .faces()
                .any(|f| f.families.iter().any(|(n, _)| n == name))
        }) {
            fonts.set_sans_serif_family(family);
        }
        Arc::new(fonts)
    })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn math_faces_are_available_to_svg_layout() {
    let fonts = document_fonts();
    for family in ["KaTeX_Main", "KaTeX_Math", "KaTeX_AMS", "KaTeX_Size4"] {
        assert!(
            fonts
                .faces()
                .any(|f| f.families.iter().any(|(n, _)| n == family)),
            "{family}"
        );
    }
}
