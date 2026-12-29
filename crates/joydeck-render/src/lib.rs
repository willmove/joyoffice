//! The DeckCraft renderer: draws slides, layouts and masters with `vello_cpu`.
//!
//! One code path serves the editor canvas, thumbnails, image/PDF-raster export and the slide show:
//! [`render_slide`] draws the background, the master and layout graphics, then the slide's shapes
//! (fills with theme shading, gradients, pictures, outlines with dashes and arrowheads, shadows,
//! glow and soft edges, text, tables, charts, groups), optionally with per-shape animation state.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod bevel;
mod camera;
mod chart;
mod chartex;
mod colr;
mod extrude;
mod light;

mod canvas_bounds;
mod compound;
mod contour;
mod images;
mod metafile;
mod metafile_glyphs;
mod metafile_scene;
mod metafile_text_paint;
mod outline_morph;
mod paint;
mod preset_hatch;
mod text_transition;

mod gradient_stops;
mod pathgrad;
mod placed;
mod table;
mod transition;
#[cfg(feature = "transition-gpu")]
pub mod transition_gpu;
mod warp;

use std::collections::HashMap;
use std::sync::Arc;

use joydeck_color::Rgba;
use joydeck_fonts::FontDb;
use joydeck_geom::preset::{self, FillMode, Geometry, SubPath};
use joydeck_model::resolve::{self, Ctx};
use joydeck_model::style::{Effects, Fill, Line};
use joydeck_model::text::TextBody;
use joydeck_model::{Geom, PhType, Presentation, Shape, ShapeId, ShapeKind, Slide};
use joydeck_text::datetime::{self, DateTime};
use joydeck_text::{Fields, Opts};
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape as _, Vec2};
use vello_common::filter_effects::{EdgeMode, Filter, FilterPrimitive};
use vello_cpu::{RenderContext, Resources, peniko};

pub use canvas_bounds::{Region, TILE, layout_extent, pasteboard_region, slide_extent};
pub use chart::ClassicChartStyle;
pub use images::{decode as decode_image, gif_frame};
pub use joydeck_anim::{transition_frame, transition_layers, uses_slide_parts};
pub use outline_morph::PathMorph;
pub use placed::{
    Placed, PlacedLink, PlacedShape, PlacedText, editable_text, place_master_texts, place_slide,
    place_slide_with_fields, text_outline,
};
pub use preset_hatch::{is_fg as pattern_is_fg, presets as pattern_presets, tile as pattern_tile};
pub use table::cell_body as table_cell_body;
pub use table::cell_rects as table_cell_rects;
pub use table::row_heights as table_row_heights;
pub use text_transition::TextMorph;
pub use transition::render_transition_between;
pub use transition::{SlideParts, composite_transition, render_transition};

#[path = "shape_render_geometry.rs"]
mod geometry;
mod line_end;
mod line_style;
mod opts;
mod pixel_output;
mod renderer;
pub mod scene;
mod slide;
mod stroke_dashes;
mod stroke_path;
mod text_draw;

use geometry::shade;
pub use geometry::{camera_turn, crop_dest, parse_path, shape_geometry};
pub(crate) use geometry::{color, scale_of};
#[cfg(test)]
use line_end::head_size;
pub(crate) use line_style::stroke;
#[cfg(test)]
use line_style::{MAX_DASHES, dash_with_caps, limit_dash_count};
use opts::SlideFields;
pub use opts::{ParaState, RenderOpts, ShapeState};
pub use pixel_output::{Image, MAX_SIDE, dpi_for_scale, image_dpi};
#[cfg(test)]
use renderer::RENDERER;
pub use renderer::Renderer;

/// A real picture part for PresentationML audio objects, using the same speaker
/// glyph as the canvas fallback. Its transparent background works on any slide.
pub fn audio_poster() -> Image {
    let mut context = RenderContext::new_with(192, 192, Default::default());
    paint::media_glyph(&mut context, false, Rect::new(0., 0., 192., 192.));
    Renderer::default().finish(context, 192, 192)
}
pub use slide::{
    SlidePart, needs_filters, panics_caught, render_blend, render_layout, render_shape,
    render_shapes, render_slide, render_slide_drawn, render_slide_part,
};
#[cfg(test)]
use stroke_path::trim_ends;
use text_draw::preview_empty_bullets;
pub(crate) use text_draw::{draw_glyph, fill_deco, glyph, glyph_place};
pub use text_draw::{draw_layout, draw_layout_with, draw_text, text_transform, text_warp};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test assertions"
)]
mod tests;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test assertions"
)]
mod tests_wild;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test assertions"
)]
mod mt_tests {
    use super::*;

    /// Regression: multithreaded rendering of a slide with shadows panicked inside vello_cpu.
    #[test]
    fn effects_render_with_threads_requested() {
        let mut s = joydeck_model::Presentation::default();
        let sl = std::sync::Arc::make_mut(&mut s.slides[0]);
        let mut sh = joydeck_model::Shape {
            id: ShapeId(900),
            xfrm: Some(joydeck_geom::Xfrm::new(10.0, 10.0, 100.0, 100.0)),
            style: Some(joydeck_model::ShapeStyle::accent(
                joydeck_color::SchemeSlot::Accent1,
            )),
            ..Default::default()
        };
        sh.effects = Some(joydeck_model::Effects {
            soft_edge: Some(5.0),
            ..Default::default()
        });
        sl.shapes.push(sh);
        assert!(needs_filters(&s, &s.slides[0]));
        let img = RENDERER.with(|r| {
            r.borrow_mut().slide(
                &s,
                &s.slides[0],
                0,
                &RenderOpts {
                    scale: 0.5,
                    threads: 4,
                    ..Default::default()
                },
            )
        });
        assert_eq!(img.width, 480);
        // The shape itself is drawn (not a blank fallback).
        assert_ne!(img.pixel(30, 30), [255, 255, 255, 255]);
    }
}
