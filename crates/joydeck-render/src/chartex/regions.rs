//! Draw the region values available to an offline ChartEx preview.

use joydeck_color::Rgba;
use joydeck_model::chart::{Chart, RegionColorPosition, Series};
use joydeck_model::resolve::Ctx;
use joydeck_model::text::{Align, Anchor};
use kurbo::{Affine, Point, Rect};
use vello_cpu::{RenderContext, peniko};

use crate::chart::{LabelStyle, label, series_color};
use crate::color;

const MISSING: Rgba = Rgba::rgb(217, 217, 217);

#[derive(Clone, Copy)]
struct Ramp {
    min: f64,
    max: f64,
    low: Rgba,
    mid: Option<(f64, Rgba)>,
    high: Rgba,
}

impl Ramp {
    fn themed(rctx: &Ctx, min: f64, max: f64, accent: Rgba, series: &Series) -> Self {
        let resolved = |i: usize| {
            series
                .region_colors
                .as_ref()
                .and_then(|colors| colors[i].as_ref())
                .map(|color| rctx.color(color, None))
        };
        let position = |i: usize| {
            let entry = series
                .region_color_positions
                .as_ref()?
                .get(i)
                .copied()
                .flatten()?;
            let number = match entry {
                RegionColorPosition::Number(value) => value,
                RegionColorPosition::Percent(pct) => {
                    let t = (pct / 100.0).clamp(0.0, 1.0);
                    min * (1.0 - t) + max * t
                }
                RegionColorPosition::Extreme => return None,
            };
            number.is_finite().then_some(number)
        };
        let mut ramp = Self {
            min,
            max,
            low: resolved(0).unwrap_or_else(|| interpolate(accent, Rgba::WHITE, 0.85)),
            mid: None,
            high: resolved(2).unwrap_or(accent),
        };
        let lo = position(0).unwrap_or(min);
        let hi = position(2).unwrap_or(max);
        if lo <= hi {
            ramp.min = lo;
            ramp.max = hi;
        }
        if series.region_color_count != Some(2)
            && let Some(fill) = resolved(1)
        {
            let offset = position(1).map_or(0.5, |value| ramp.fraction(value));
            if offset > 0.0 && offset < 1.0 {
                ramp.mid = Some((offset, fill));
            }
        }
        ramp
    }

    fn fraction(self, value: f64) -> f64 {
        if self.min == self.max {
            return 0.5;
        }
        let span = self.max - self.min;
        if span.is_finite() {
            return ((value - self.min) / span).clamp(0.0, 1.0);
        }
        let unit = self.min.abs().max(self.max.abs());
        let lo = self.min / unit;
        ((value / unit - lo) / (self.max / unit - lo)).clamp(0.0, 1.0)
    }

    fn paint(self, value: Option<f64>) -> Rgba {
        value.map_or(MISSING, |v| {
            let t = self.fraction(v);
            match self.mid {
                Some((offset, color)) if t < offset => interpolate(self.low, color, t / offset),
                Some((offset, color)) => {
                    interpolate(color, self.high, (t - offset) / (1.0 - offset))
                }
                None => interpolate(self.low, self.high, t),
            }
        })
    }
}

fn interpolate(a: Rgba, b: Rgba, t: f64) -> Rgba {
    let channel = |a: u8, b: u8| (f64::from(a) * (1.0 - t) + f64::from(b) * t).round() as u8;
    Rgba::rgba(
        channel(a.r, b.r),
        channel(a.g, b.g),
        channel(a.b, b.b),
        channel(a.a, b.a),
    )
}

fn tiles(area: Rect, count: usize) -> impl Iterator<Item = Rect> {
    let aspect = area.width() / area.height().max(1.0);
    let columns = ((count as f64 * aspect / 2.0).sqrt().round() as usize).clamp(1, count.max(1));
    let rows = count.div_ceil(columns).max(1);
    let width = area.width() / columns as f64;
    let height = area.height() / rows as f64;
    let gap = (width.min(height) * 0.1).min(1.5);
    (0..count).map(move |index| {
        let rank = index / columns;
        let start = rank * columns;
        let length = (count - start).min(columns);
        let x =
            area.x0 + (area.width() - length as f64 * width) / 2.0 + (index - start) as f64 * width;
        let y = area.y0 + rank as f64 * height;
        Rect::new(x + gap, y + gap, x + width - gap, y + height - gap)
    })
}

struct MapDrawing<'a> {
    rctx: &'a Ctx<'a>,
    chart: &'a Chart,
    series: &'a Series,
    transform: Affine,
    font: f64,
    text: Rgba,
}

impl MapDrawing<'_> {
    fn label(&self, ctx: &mut RenderContext, text: &str, rect: Rect, align: Align, fill: Rgba) {
        if rect.width() > self.font && rect.height() > self.font * 0.8 {
            label(
                ctx,
                self.rctx,
                self.transform,
                text,
                rect,
                LabelStyle {
                    size: self.font * 0.9,
                    align,
                    anchor: Anchor::Middle,
                    col: fill,
                    bold: false,
                },
            );
        }
    }

    fn legend(&self, ctx: &mut RenderContext, ramp: Ramp, area: Rect) {
        let size = self.font;
        let y = area.y0 + size * 0.6;
        let half = (area.width() * 0.22).min(size * 12.0);
        let center = area.center().x;
        let bar = Rect::new(center - half, y, center + half, y + size * 0.8);
        ctx.set_transform(self.transform);
        if ramp.min == ramp.max {
            ctx.set_paint(color(ramp.paint(Some(ramp.min)), 1.0));
        } else {
            let stop = |offset: f64, rgba| peniko::ColorStop {
                offset: offset as f32,
                color: color(rgba, 1.0).into(),
            };
            let mut colors = vec![stop(0.0, ramp.low)];
            if let Some((offset, mid)) = ramp.mid {
                colors.push(stop(offset, mid));
            }
            colors.push(stop(1.0, ramp.high));
            ctx.set_paint(
                peniko::Gradient::new_linear(Point::new(bar.x0, y), Point::new(bar.x1, y))
                    .with_stops(colors.as_slice()),
            );
        }
        ctx.fill_rect(&bar);
        let fmt = |value| self.chart.data_label(self.series, value);
        let label_bounds = |x0, x1| Rect::new(x0, y - size * 0.25, x1, y + size);
        self.label(
            ctx,
            &fmt(ramp.min),
            label_bounds(area.x0, bar.x0 - size * 0.35),
            Align::Right,
            self.text,
        );
        if ramp.min != ramp.max {
            self.label(
                ctx,
                &fmt(ramp.max),
                label_bounds(bar.x1 + size * 0.35, area.x1),
                Align::Left,
                self.text,
            );
        }
    }
}

pub(super) fn draw_tiles(
    ctx: &mut RenderContext,
    rctx: &Ctx,
    chart: &Chart,
    transform: Affine,
    area: Rect,
    font: f64,
    text: Rgba,
) {
    let Some(series) = chart
        .series
        .first()
        .filter(|_| area.width() > 0.0 && area.height() > 0.0)
    else {
        return;
    };
    let regions: Vec<_> = chart
        .categories
        .iter()
        .enumerate()
        .filter_map(|(i, name)| {
            let value = series
                .values
                .get(i)
                .copied()
                .flatten()
                .filter(|v| v.is_finite());
            (!name.is_empty()).then_some((name.as_str(), value))
        })
        .collect();
    let mut values = regions.iter().filter_map(|(_, value)| *value);
    let ramp = values.next().map(|first| {
        let (min, max) = values.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v)));
        Ramp::themed(rctx, min, max, series_color(rctx, chart, 0), series)
    });
    let footer = (1.4 * font).min(area.height() * 0.25);
    let scale = ramp.map_or(0.0, |_| (2.6 * font).min(area.height() * 0.25));
    let caption_top = area.y1 - footer;
    let plot = Rect::new(area.x0, area.y0, area.x1, caption_top - scale);
    let drawing = MapDrawing {
        rctx,
        chart,
        series,
        transform,
        font,
        text,
    };
    let positions = tiles(plot, regions.len());
    for ((name, value), tile) in regions.into_iter().zip(positions) {
        let fill = ramp.map_or(MISSING, |r| r.paint(value));
        ctx.set_transform(transform);
        ctx.set_paint(color(fill, 1.0));
        ctx.fill_rect(&tile);
        let luma = (u32::from(fill.r) * 2126 + u32::from(fill.g) * 7152 + u32::from(fill.b) * 722)
            / 10_000;
        let ink = if luma < 128 {
            Rgba::WHITE
        } else {
            Rgba::rgb(40, 40, 40)
        };
        let padding = (font * 0.25).min(tile.width().min(tile.height()) * 0.2);
        let bounds = Rect::new(
            tile.x0 + padding,
            tile.y0 + padding,
            tile.x1 - padding,
            tile.y1 - padding,
        );
        if chart.series_data_labels(series)
            && let Some(v) = value
        {
            drawing.label(
                ctx,
                &format!("{name}\n{}", chart.data_label(series, v)),
                bounds,
                Align::Center,
                ink,
            );
        } else {
            drawing.label(ctx, name, bounds, Align::Center, ink);
        }
    }
    if let Some(ramp) = ramp.filter(|_| scale >= font * 1.4) {
        drawing.legend(ctx, ramp, Rect::new(area.x0, plot.y1, area.x1, caption_top));
    }
    drawing.label(
        ctx,
        "Map preview unavailable: regions shown as tiles",
        Rect::new(area.x0, caption_top, area.x1, area.y1),
        Align::Center,
        text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_colour_scale_normalizes_extreme_values() {
        let ramp = Ramp {
            min: -f64::MAX,
            max: f64::MAX,
            low: Rgba::WHITE,
            mid: None,
            high: Rgba::rgb(0, 0, 0),
        };
        assert_eq!(ramp.fraction(-f64::MAX), 0.0);
        assert_eq!(ramp.fraction(0.0), 0.5);
        assert_eq!(ramp.fraction(f64::MAX), 1.0);
        assert_eq!(ramp.paint(None), MISSING);
    }

    #[test]
    fn palette_interpolates_through_its_middle_color() {
        let center = Rgba::rgba(32, 64, 96, 160);
        let ramp = Ramp {
            min: 0.0,
            max: 100.0,
            low: Rgba::WHITE,
            mid: Some((0.25, center)),
            high: Rgba::BLACK,
        };
        assert_eq!(ramp.paint(Some(25.0)), center);
        assert_eq!(ramp.paint(Some(0.0)), Rgba::WHITE);
        assert_eq!(ramp.paint(Some(100.0)), Rgba::BLACK);
        assert_eq!(ramp.paint(Some(62.5)), Rgba::rgba(16, 32, 48, 208));
    }

    #[test]
    fn incomplete_last_row_stays_centered_and_small_tiles_stay_positive() {
        let area = Rect::new(0.0, 0.0, 160.0, 65.0);
        let placed: Vec<_> = tiles(area, 5).collect();
        assert_eq!(placed.len(), 5);
        assert!(placed.iter().all(|r| r.width() > 0.0 && r.height() > 0.0));
        let last_row = placed.iter().filter(|r| r.y0 == placed[4].y0);
        let row = last_row.copied().reduce(|a, b| a.union(b));
        assert_eq!(row.map(|r| r.center().x), Some(80.0));
        assert!(tiles(Rect::new(0.0, 0.0, 2.0, 2.0), 100).all(|r| r.area() > 0.0));
    }
}
