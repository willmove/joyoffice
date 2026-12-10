//! Projection of ChartEx funnel stages and box-and-whisker summaries.

use joydeck_color::Rgba;
use joydeck_model::chart::{BoxStats, Chart, ChartType};
use joydeck_model::resolve::Ctx;
use joydeck_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Circle, Point, Rect, Shape, Stroke};
use vello_cpu::RenderContext;

use crate::chart::{LabelStyle, label, series_color};
use crate::color;

struct FunnelStage {
    bar: Rect,
    category: Rect,
    value: Rect,
}

fn funnel_stages(
    area: Rect,
    gutter: f64,
    font: f64,
    values: &[f64],
) -> impl Iterator<Item = FunnelStage> + '_ {
    let left = area.x0 + gutter.min(area.width() * 0.4);
    let width = area.x1 - left;
    let center = left + width / 2.0;
    let peak = values.iter().copied().fold(0.0, f64::max);
    let band = area.height() / values.len().max(1) as f64;
    values.iter().enumerate().map(move |(index, value)| {
        let y = area.y0 + band * index as f64;
        let half = if peak > 0.0 {
            (*value / peak) * (width / 2.0)
        } else {
            0.0
        };
        FunnelStage {
            bar: Rect::new(
                center - half,
                y + band * 0.05,
                center + half,
                y + band * 0.95,
            ),
            category: Rect::new(area.x0, y, left - font * 0.4, y + band),
            value: Rect::new(center - 60.0, y, center + 60.0, y + band),
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_funnel(
    ctx: &mut RenderContext,
    rctx: &Ctx,
    chart: &Chart,
    transform: Affine,
    area: Rect,
    font: f64,
    text: Rgba,
    values: &[f64],
    value_label: &dyn Fn(f64) -> String,
) {
    let longest = chart
        .categories
        .iter()
        .map(|s| s.chars().count())
        .max()
        .unwrap_or(0);
    let gutter = font * (1.0 + 0.55 * longest as f64);
    let fill = color(series_color(rctx, chart, 0), 1.0);
    for (index, (value, stage)) in values
        .iter()
        .zip(funnel_stages(area, gutter, font, values))
        .enumerate()
    {
        ctx.set_transform(transform);
        ctx.set_paint(fill);
        ctx.fill_rect(&stage.bar);
        if let Some(category) = chart.categories.get(index) {
            label(
                ctx,
                rctx,
                transform,
                category,
                stage.category,
                LabelStyle {
                    size: font,
                    align: Align::Right,
                    anchor: Anchor::Middle,
                    col: text,
                    bold: false,
                },
            );
        }
        label(
            ctx,
            rctx,
            transform,
            &value_label(*value),
            stage.value,
            LabelStyle {
                size: font,
                align: Align::Center,
                anchor: Anchor::Middle,
                col: Rgba::WHITE,
                bold: false,
            },
        );
    }
}

pub struct Boxes(Vec<Vec<Option<BoxStats>>>);

/// Reuse the Cartesian axes and legend, with extents from all whiskers and outliers.
pub fn box_view(chart: &Chart) -> (Chart, Boxes) {
    let (categories, stats) = chart.box_groups();
    let mut axes = Chart {
        kind: ChartType::Column,
        categories,
        raw: None,
        ..chart.clone()
    };
    let mut minimum: f64 = 0.0;
    for (series, summaries) in axes.series.iter_mut().zip(&stats) {
        series.values = summaries
            .iter()
            .map(|summary| {
                let s = summary.as_ref()?;
                let (low, high) = s
                    .outliers
                    .iter()
                    .fold((s.low, s.high), |(low, high), &x| (low.min(x), high.max(x)));
                minimum = minimum.min(low);
                Some(high)
            })
            .collect();
    }
    if minimum < 0.0 && axes.y_min.is_none() {
        let decade = 10.0f64.powf(minimum.abs().log10().floor());
        let rounded = (minimum / decade).floor() * decade;
        axes.y_min = Some(if rounded.is_finite() {
            rounded
        } else {
            minimum
        });
    }
    (axes, Boxes(stats))
}

struct BoxGlyph {
    extent: Rect,
    lines: BezPath,
    mean: BezPath,
    marker_radius: f64,
}

fn project_box(
    summary: &BoxStats,
    left: f64,
    width: f64,
    project: &dyn Fn(f64, f64) -> Point,
) -> BoxGlyph {
    let a = left + width * 0.1;
    let b = left + width * 0.9;
    let center = a.midpoint(b);
    let cap = width * 0.2;
    let extent = Rect::from_points(project(a, summary.q1), project(b, summary.q3));
    let mut lines = BezPath::new();
    for (quartile, fence) in [(summary.q1, summary.low), (summary.q3, summary.high)] {
        append_line(
            &mut lines,
            project(center, quartile),
            project(center, fence),
        );
        append_line(
            &mut lines,
            project(center - cap, fence),
            project(center + cap, fence),
        );
    }
    append_line(
        &mut lines,
        project(a, summary.median),
        project(b, summary.median),
    );
    let point = project(center, summary.mean);
    let radius = (width * 0.08).clamp(1.5, 5.0);
    let mut mean = BezPath::new();
    for dy in [radius, -radius] {
        append_line(
            &mut mean,
            Point::new(point.x - radius, point.y - dy),
            Point::new(point.x + radius, point.y + dy),
        );
    }
    BoxGlyph {
        extent,
        lines,
        mean,
        marker_radius: radius,
    }
}

fn append_line(path: &mut BezPath, a: Point, b: Point) {
    path.move_to(a);
    path.line_to(b);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_boxes(
    ctx: &mut RenderContext,
    rctx: &Ctx,
    chart: &Chart,
    boxes: &Boxes,
    transform: Affine,
    plot: Rect,
    band: f64,
    horizontal: bool,
    value_at: &dyn Fn(f64) -> f64,
) {
    let cluster = band / (1.0 + chart.gap_width.clamp(0.0, 5.0));
    let width = cluster / boxes.0.len().max(1) as f64;
    let origin = if horizontal { plot.y0 } else { plot.x0 };
    let project = |category, value| {
        let v = value_at(value);
        if horizontal {
            Point::new(v, category)
        } else {
            Point::new(category, v)
        }
    };
    let border = color(Rgba::rgb(0x40, 0x40, 0x40), 1.0);
    ctx.set_transform(transform);
    ctx.set_stroke(Stroke::new(1.25));
    for (i, series) in boxes.0.iter().enumerate() {
        let fill = color(series_color(rctx, chart, i), 1.0);
        for (group, summary) in series.iter().enumerate() {
            let Some(summary) = summary else { continue };
            let left = origin + band * group as f64 + (band - cluster) / 2.0 + width * i as f64;
            let glyph = project_box(summary, left, width, &project);
            ctx.set_paint(fill);
            ctx.fill_rect(&glyph.extent);
            ctx.set_paint(border);
            ctx.stroke_path(&glyph.lines);
            ctx.stroke_path(&glyph.extent.to_path(0.1));
            ctx.stroke_path(&glyph.mean);
            for &value in &summary.outliers {
                let center = project(left + width / 2.0, value);
                let marker = Circle::new(center, glyph.marker_radius).to_path(0.1);
                ctx.set_paint(fill);
                ctx.fill_path(&marker);
                ctx.set_paint(border);
                ctx.stroke_path(&marker);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn funnel_preserves_stage_order_and_tiny_ratios() {
        let area = Rect::new(10.0, 10.0, 130.0, 70.0);
        let bars: Vec<_> = funnel_stages(area, 20.0, 5.0, &[1e-270, 0.0, 2e-270])
            .map(|stage| stage.bar)
            .collect();
        assert_eq!(
            bars,
            [
                Rect::new(55.0, 11.0, 105.0, 29.0),
                Rect::new(80.0, 31.0, 80.0, 49.0),
                Rect::new(30.0, 51.0, 130.0, 69.0),
            ]
        );
    }

    #[test]
    fn box_geometry_handles_reversed_axes_and_degenerate_boxes() {
        let summary = BoxStats {
            low: -4.0,
            q1: -2.0,
            median: 0.0,
            q3: 2.0,
            high: 4.0,
            mean: 1.0,
            outliers: vec![10.0],
        };
        let glyph = project_box(&summary, 10.0, 50.0, &|c, v| Point::new(50.0 - v, c));
        assert_eq!(glyph.extent, Rect::new(48.0, 15.0, 52.0, 55.0));
        assert_eq!(
            glyph.lines.bounding_box(),
            Rect::new(46.0, 15.0, 54.0, 55.0)
        );
        assert_eq!(glyph.mean.bounding_box(), Rect::new(45.0, 31.0, 53.0, 39.0));
        let summary = BoxStats {
            q3: summary.q1,
            ..summary
        };
        let glyph = project_box(&summary, 10.0, 50.0, &Point::new);
        assert_eq!(glyph.extent.height(), 0.0);
    }
}
