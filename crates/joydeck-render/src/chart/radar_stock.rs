//! Radar grids and series, plus high-low and open-close stock marks.
//! The chart model supplies the axes and series data. This module places the
//! marks and labels in slide coordinates for the shared renderer.

use joydeck_color::Rgba;
use joydeck_model::chart::{Chart, ChartType, Series};
use joydeck_model::resolve::Ctx;
use joydeck_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Circle, Join, Point, Rect, Shape as _, Stroke};
use vello_cpu::RenderContext;

use super::{
    LabelStyle, circular_series::RadialAxes, label, positive_span, series_fill, series_line,
};
use crate::color;

const GRID: Rgba = Rgba::rgb(0xd9, 0xd9, 0xd9);
const PRICE_INK: Rgba = Rgba::rgb(0x40, 0x40, 0x40);

struct ValueAxis {
    min: f64,
    span: f64,
    major: f64,
}

impl ValueAxis {
    fn new(min: f64, max: f64, major: f64) -> Self {
        Self {
            min,
            span: positive_span(max - min),
            major,
        }
    }

    fn fraction(&self, value: f64) -> f64 {
        ((value - self.min) / self.span).clamp(0.0, 1.2)
    }

    /// A custom major unit need not divide the axis range. Place each
    /// gridline at the radius corresponding to its value label.
    fn ticks(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        // Limit the number of rings by increasing the stride for dense axes.
        let intervals = self.span / self.major;
        let stride = (intervals / 20.0).ceil().max(1.0);
        let increment = self.major * stride;
        (0..=20).map_while(move |index| {
            if index == 0 {
                return Some((self.min, 0.0));
            }
            let offset = f64::from(index) * increment;
            let fraction = offset / self.span;
            (fraction.is_finite() && fraction <= 1.0 + 1e-12)
                .then(|| (self.min + offset, fraction.min(1.0)))
        })
    }
}

fn polygon(points: impl IntoIterator<Item = Point>) -> BezPath {
    let mut points = points.into_iter();
    let mut path = BezPath::new();
    if let Some(first) = points.next() {
        path.move_to(first);
        for point in points {
            path.line_to(point);
        }
        path.close_path();
    }
    path
}

pub(super) fn radar(
    ctx: &mut RenderContext,
    palette: &Ctx,
    chart: &Chart,
    transform: Affine,
    area: Rect,
    text_size: f64,
    text_ink: Rgba,
) {
    let count = chart
        .series
        .iter()
        .fold(chart.categories.len(), |n, s| n.max(s.values.len()));
    if count < 3 {
        return;
    }

    let center = area.center();
    let radius = (area.width().min(area.height()) * 0.5 - text_size * 1.9).max(text_size);
    let spokes = RadialAxes::new(center, count);
    let (min, max, major) = chart.axis_scale(false, 5).unwrap_or((0.0, 1.0, 0.2));
    let axis = ValueAxis::new(min, max, major);

    ctx.set_transform(transform);
    ctx.set_stroke(Stroke::new(0.75));
    ctx.set_paint(color(GRID, 1.0));
    if chart.gridlines {
        for (_, fraction) in axis.ticks().skip(1) {
            ctx.stroke_path(&polygon(
                (0..count).map(|index| spokes.point(radius, index, fraction)),
            ));
        }
    }

    for index in 0..count {
        stroke_between(
            ctx,
            transform,
            center,
            spokes.point(radius, index, 1.0),
            GRID,
            0.75,
        );
        let Some(caption) = chart.categories.get(index) else {
            continue;
        };
        let point = spokes.point(radius + text_size * 1.3, index, 1.0);
        let width = caption.chars().count() as f64 * text_size * 0.55 + text_size;
        let (left, align) = if (point.x - center.x).abs() < text_size {
            (point.x - width * 0.5, Align::Center)
        } else if point.x > center.x {
            (point.x - text_size * 0.3, Align::Left)
        } else {
            (point.x - width + text_size * 0.3, Align::Right)
        };
        label(
            ctx,
            palette,
            transform,
            caption,
            Rect::new(
                left,
                point.y - text_size * 0.7,
                left + width,
                point.y + text_size * 0.7,
            ),
            LabelStyle {
                size: text_size,
                anchor: Anchor::Middle,
                align,
                col: text_ink,
                bold: false,
            },
        );
    }

    if !chart.y_hidden {
        for (value, fraction) in axis.ticks() {
            let position = spokes.point(radius, 0, fraction);
            let caption = chart.axis_label(false, value);
            let width = caption.chars().count() as f64 * text_size * 0.55 + text_size * 0.4;
            let right = position.x - text_size * 0.3;
            label(
                ctx,
                palette,
                transform,
                &caption,
                Rect::new(
                    right - width,
                    position.y - text_size * 0.6,
                    right,
                    position.y + text_size * 0.6,
                ),
                LabelStyle {
                    size: text_size * 0.9,
                    anchor: Anchor::Middle,
                    align: Align::Right,
                    col: text_ink,
                    bold: false,
                },
            );
        }
    }

    for (series_index, series) in chart.series.iter().enumerate() {
        let points: Vec<_> = (0..count)
            .map(|index| {
                let value = sample(series, index);
                let point = spokes.point(radius, index, axis.fraction(value.unwrap_or(min)));
                (point, value)
            })
            .collect();
        let path = polygon(points.iter().map(|&(point, _)| point));
        ctx.set_transform(transform);
        if chart.kind == ChartType::FilledRadar {
            ctx.set_paint(color(
                series_fill(palette, chart, series_index, Some(series)),
                0.75,
            ));
            ctx.fill_path(&path);
        } else {
            let width = series
                .line
                .as_ref()
                .and_then(|line| line.width)
                .filter(|width| width.is_finite() && *width > 0.0)
                .unwrap_or(2.25)
                .clamp(0.25, 20.0);
            ctx.set_paint(color(
                series_line(palette, chart, series_index, series),
                1.0,
            ));
            ctx.set_stroke(Stroke::new(width).with_join(Join::Round));
            ctx.stroke_path(&path);
            if series.marker.is_some() {
                for &(point, _) in &points {
                    ctx.fill_path(&Circle::new(point, 3.5).to_path(0.1));
                }
            }
        }
        if chart.series_data_labels(series) {
            for (point, value) in points {
                let Some(value) = value else { continue };
                label(
                    ctx,
                    palette,
                    transform,
                    &chart.data_label(series, value),
                    Rect::new(
                        point.x - 40.0,
                        point.y - text_size * 1.4,
                        point.x + 40.0,
                        point.y - text_size * 0.2,
                    ),
                    LabelStyle {
                        size: text_size * 0.9,
                        anchor: Anchor::Bottom,
                        align: Align::Center,
                        col: text_ink,
                        bold: false,
                    },
                );
            }
        }
    }
}

fn sample(series: &Series, category: usize) -> Option<f64> {
    series
        .values
        .get(category)
        .copied()
        .flatten()
        .filter(|value| value.is_finite())
}

fn stroke_between(
    ctx: &mut RenderContext,
    transform: Affine,
    p0: Point,
    p1: Point,
    ink: Rgba,
    width: f64,
) {
    let mut path = BezPath::new();
    path.move_to(p0);
    path.line_to(p1);
    ctx.set_transform(transform);
    ctx.set_stroke(Stroke::new(width));
    ctx.set_paint(color(ink, 1.0));
    ctx.stroke_path(&path);
}

struct Prices<'a> {
    low: f64,
    high: f64,
    open: Option<f64>,
    close: Option<(usize, &'a Series, f64)>,
}

impl<'a> Prices<'a> {
    fn collect(chart: &'a Chart, category: usize) -> Option<Self> {
        let mut values = chart
            .series
            .iter()
            .filter_map(|series| sample(series, category));
        let (first, second) = (values.next()?, values.next()?);
        let (low, high) = values.fold(
            (first.min(second), first.max(second)),
            |(low, high), price| (low.min(price), high.max(price)),
        );
        let (last, series) = chart.series.iter().enumerate().next_back()?;
        Some(Self {
            low,
            high,
            open: chart
                .series
                .first()
                .and_then(|series| sample(series, category)),
            close: sample(series, category).map(|price| (last, series, price)),
        })
    }
}

pub(super) fn stock(
    ctx: &mut RenderContext,
    palette: &Ctx,
    chart: &Chart,
    transform: Affine,
    slot: (f64, f64),
    category: usize,
    to_y: impl Fn(f64) -> f64,
) {
    let Some(prices) = Prices::collect(chart, category) else {
        return;
    };
    let (center, band) = slot;
    stroke_between(
        ctx,
        transform,
        (center, to_y(prices.high)).into(),
        (center, to_y(prices.low)).into(),
        PRICE_INK,
        1.0,
    );
    let Some((index, series, close)) = prices.close else {
        return;
    };
    if chart.up_down_bars && chart.series.len() >= 4 {
        let Some(open) = prices.open else { return };
        let top = to_y(open.max(close));
        let bottom = to_y(open.min(close)).max(top + 1.0);
        let body = Rect::new(center - band * 0.2, top, center + band * 0.2, bottom);
        ctx.set_paint(color(
            if close >= open {
                Rgba::WHITE
            } else {
                PRICE_INK
            },
            1.0,
        ));
        ctx.fill_rect(&body);
        ctx.set_paint(color(PRICE_INK, 1.0));
        ctx.stroke_path(&body.to_path(0.1));
    } else {
        let y = to_y(close);
        stroke_between(
            ctx,
            transform,
            (center - band * 0.12, y).into(),
            (center + band * 0.12, y).into(),
            series_line(palette, chart, index, series),
            2.5,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radar_labels_and_rings_share_the_explicit_value_scale() {
        let axis = ValueAxis::new(-10.0, 10.0, 6.0);
        assert_eq!(
            axis.ticks().collect::<Vec<_>>(),
            [(-10.0, 0.0), (-4.0, 0.3), (2.0, 0.6), (8.0, 0.9)]
        );
        assert!(ValueAxis::new(0.0, 1_000_000.0, 1.0).ticks().count() <= 21);
    }

    #[test]
    fn stock_extent_can_survive_a_missing_close_but_never_draws_an_invalid_close_mark() {
        let mut chart = Chart::sample(ChartType::Stock);
        chart
            .series
            .iter_mut()
            .for_each(|series| series.values[0] = Some(15.0));
        chart.series[0].values[0] = Some(8.0);
        if let Some(close) = chart.series.last_mut() {
            close.values[0] = Some(f64::NAN);
        }
        let mut prices = Prices::collect(&chart, 0);
        assert_eq!(prices.as_ref().map(|p| (p.low, p.high)), Some((8.0, 15.0)));
        assert!(prices.take().and_then(|p| p.close).is_none());
    }
}
