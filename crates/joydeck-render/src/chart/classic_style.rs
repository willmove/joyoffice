//! Theme-aware approximations of the six rows of classic DrawingML chart
//! styles, shared by the slide renderer and the style picker.
use joydeck_color::{ColorScheme, ColorTransform, Rgba, SchemeSlot, apply};
use kurbo::{Affine, BezPath, Rect, Stroke};
use vello_cpu::{RenderContext, peniko};

use crate::color;

const ACCENTS: [SchemeSlot; 6] = [
    SchemeSlot::Accent1,
    SchemeSlot::Accent2,
    SchemeSlot::Accent3,
    SchemeSlot::Accent4,
    SchemeSlot::Accent5,
    SchemeSlot::Accent6,
];

#[derive(Clone, Copy)]
pub struct ClassicChartStyle(u32);

impl ClassicChartStyle {
    pub fn new(style: u32) -> Self {
        Self(match style {
            1..=48 => style,
            // Older native documents may have stored the c14:style choice verbatim.
            101..=148 => style - 100,
            _ => 2,
        })
    }

    /// First column is neutral, second cycles through the theme accents and
    /// each remaining column varies one accent by luminance.
    pub fn series(self, scheme: &ColorScheme, index: usize) -> Rgba {
        let column = (self.0 - 1) % 8;
        if column == 0 {
            let shades = [97, 179, 129, 205, 71, 153];
            let value = if self.0 == 41 && index.is_multiple_of(6) {
                255
            } else {
                shades[index % 6]
            };
            return Rgba::rgb(value, value, value);
        }
        if column == 1 {
            let base = scheme.get(ACCENTS[index % 6]);
            return match index / 6 {
                0 => base,
                1 => apply(base, &[ColorTransform::Shade(60_000)]),
                2 => apply(base, &[ColorTransform::Tint(60_000)]),
                n => apply(
                    base,
                    &[ColorTransform::LumMod(100_000 - (n as i32 % 5) * 12_000)],
                ),
            };
        }
        let base = scheme.get(ACCENTS[(column - 2) as usize]);
        match index % 6 {
            0 => apply(base, &[ColorTransform::Shade(65_000)]),
            1 => base,
            2 => apply(base, &[ColorTransform::Tint(65_000)]),
            3 => apply(base, &[ColorTransform::Shade(40_000)]),
            4 => apply(base, &[ColorTransform::Tint(80_000)]),
            _ => apply(base, &[ColorTransform::Tint(40_000)]),
        }
    }

    pub fn background(self) -> Option<Rgba> {
        match self.0 {
            33..=40 => Some(Rgba::WHITE),
            41..=48 => Some(Rgba::BLACK),
            _ => None,
        }
    }

    pub fn plot(self) -> Option<Rgba> {
        match self.0 {
            33..=40 => Some(Rgba::rgb(230, 230, 230)),
            41..=48 => Some(Rgba::rgb(64, 64, 64)),
            _ => None,
        }
    }

    pub fn edge(self, base: Rgba) -> Option<Rgba> {
        match self.0 {
            9..=16 => Some(Rgba::WHITE),
            33..=40 => Some(base.lerp(Rgba::BLACK, 0.35)),
            _ => None,
        }
    }

    pub fn shadow(self) -> bool {
        matches!(self.0, 25..=32 | 41..=48)
    }

    pub fn gradient(self, base: Rgba) -> Option<[Rgba; 2]> {
        matches!(self.0, 17..=32 | 41..=48)
            .then(|| [base.lerp(Rgba::WHITE, 0.2), base.lerp(Rgba::BLACK, 0.12)])
    }

    /// Draw an automatically formatted mark. Explicit series and point fills
    /// are handled by the caller and take precedence over the style.
    pub(super) fn mark(
        self,
        ctx: &mut RenderContext,
        path: &BezPath,
        bounds: Rect,
        base: Rgba,
        m: Affine,
    ) {
        if self.shadow() {
            ctx.set_transform(m * Affine::translate((1., 1.)));
            ctx.set_paint(color(Rgba::BLACK, 0.2));
            ctx.fill_path(path);
        }
        ctx.set_transform(m);
        if let Some([top, bottom]) = self.gradient(base).filter(|_| bounds.height() > 0.0) {
            ctx.set_paint(
                peniko::Gradient::new_linear((bounds.x0, bounds.y0), (bounds.x0, bounds.y1))
                    .with_stops(
                        [
                            (0., color(top, 1.)),
                            (0.5, color(base, 1.)),
                            (1., color(bottom, 1.)),
                        ]
                        .as_slice(),
                    ),
            );
        } else {
            ctx.set_paint(color(base, 1.));
        }
        ctx.fill_path(path);
    }

    pub(super) fn line(
        self,
        ctx: &mut RenderContext,
        path: &BezPath,
        base: Rgba,
        width: f64,
        m: Affine,
    ) {
        let stroke = |w| {
            Stroke::new(w)
                .with_join(kurbo::Join::Round)
                .with_caps(kurbo::Cap::Round)
        };
        if self.shadow() {
            ctx.set_transform(m * Affine::translate((1., 1.5)));
            ctx.set_stroke(stroke(width + 0.5));
            ctx.set_paint(color(Rgba::BLACK, 0.2));
            ctx.stroke_path(path);
        }
        ctx.set_transform(m);
        if let Some(edge) = self.edge(base) {
            ctx.set_stroke(stroke(width + 1.5));
            ctx.set_paint(color(edge, 1.));
            ctx.stroke_path(path);
        }
        ctx.set_stroke(stroke(width));
        ctx.set_paint(color(base, 1.));
        ctx.stroke_path(path);
        if let Some([top, _]) = self.gradient(base) {
            ctx.set_transform(m * Affine::translate((0., -width * 0.22)));
            ctx.set_stroke(stroke(width * 0.4));
            ctx.set_paint(color(top, 1.));
            ctx.stroke_path(path);
            ctx.set_transform(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use joydeck_model::{
        Shape, ShapeId, ShapeKind, Xfrm,
        chart::{Chart, ChartType},
        defaults,
    };
    use std::{collections::HashSet, sync::Arc};

    #[test]
    fn modern_palettes_change_chart_pixels_and_follow_the_theme() -> Result<(), String> {
        use joydeck_model::chart::{ChartDesign, ModernChartStyle};
        let mut doc = defaults::blank_presentation(defaults::WIDE, Default::default(), true);
        let id = ShapeId(doc.alloc_id().ok_or("frame id")?);
        for kind in [ChartType::Column, ChartType::Line, ChartType::Pie] {
            let mut pixels = HashSet::new();
            for color in ModernChartStyle::PALETTES {
                let mut chart = Chart::sample(kind);
                let design = ModernChartStyle {
                    style: ModernChartStyle::styles(kind)[0],
                    color,
                    compact: false,
                };
                chart.design = ChartDesign::Modern(design);
                chart.title = None;
                chart.legend = None;
                let ctx =
                    joydeck_model::resolve::Ctx::for_slide(&doc, &doc.slides[0]).ok_or("slide")?;
                let slot = match color {
                    11 => SchemeSlot::Accent3,
                    13 => SchemeSlot::Accent5,
                    _ => SchemeSlot::Accent2,
                };
                assert_eq!(
                    crate::chart::series_color(&ctx, &chart, 1),
                    ctx.scheme.get(slot)
                );
                Arc::make_mut(&mut doc.slides[0]).shapes = vec![Shape {
                    id,
                    kind: ShapeKind::Chart(Box::new(chart)),
                    xfrm: Some(Xfrm::new(0., 0., 200., 120.)),
                    ..Default::default()
                }];
                let image = crate::render_shape(&doc, &doc.slides[0], id, 1.).ok_or("image")?;
                assert!(pixels.insert(image.pixels), "{kind:?} color {color}");
            }
        }
        Ok(())
    }

    #[test]
    fn classic_styles_render_distinct_columns_lines_and_pie_slices() -> Result<(), String> {
        let mut doc = defaults::blank_presentation(defaults::WIDE, Default::default(), true);
        let id = ShapeId(doc.alloc_id().ok_or("frame id")?);
        for kind in [ChartType::Column, ChartType::Line, ChartType::Pie] {
            let mut pixels = HashSet::new();
            let mut chart = Chart::sample(kind);
            chart.legend = None;
            chart.title = None;
            chart.y_hidden = true;
            for style in 1..=48 {
                chart.style = style;
                Arc::make_mut(&mut doc.slides[0]).shapes = vec![Shape {
                    id,
                    kind: ShapeKind::Chart(Box::new(chart.clone())),
                    xfrm: Some(Xfrm::new(0., 0., 180., 108.)),
                    ..Default::default()
                }];
                let image = crate::render_shape(&doc, &doc.slides[0], id, 1.).ok_or("frame")?;
                if style == 42 {
                    assert_eq!(image.straight_at(10, 10), Some([0, 0, 0, 255]));
                }
                assert!(
                    pixels.insert(image.pixels),
                    "duplicate {kind:?} style {style}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn classic_palette_follows_the_slide_theme_and_explicit_fills_win() -> Result<(), String> {
        let doc = defaults::blank_presentation(defaults::WIDE, Default::default(), true);
        let mut ctx =
            joydeck_model::resolve::Ctx::for_slide(&doc, &doc.slides[0]).ok_or("slide")?;
        let mut chart = Chart::sample(ChartType::Column);
        chart.style = 42;
        ctx.scheme.set(SchemeSlot::Accent2, Rgba::rgb(10, 100, 200));
        assert_eq!(
            crate::chart::series_color(&ctx, &chart, 1),
            Rgba::rgb(10, 100, 200)
        );
        chart.series[1].fill = Some(joydeck_model::Fill::solid(joydeck_model::ColorRef::rgb(
            Rgba::BLACK,
        )));
        assert_eq!(
            crate::chart::series_fill(&ctx, &chart, 1, chart.series.get(1)),
            Rgba::BLACK
        );
        Ok(())
    }
}
