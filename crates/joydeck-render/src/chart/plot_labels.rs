//! Classic and extended chart legend entries and value captions.

use std::borrow::Cow;

use joydeck_color::Rgba;
use joydeck_model::chart::{Chart, ChartType, Series};
use joydeck_model::resolve::Ctx;
use joydeck_model::text::{Align, Anchor};
use kurbo::{Affine, Point, Rect, Shape as _};
use vello_cpu::RenderContext;

use super::{
    LabelStyle, Paint, bar_outline, fill_with, label, paint_of, series_color, series_fill,
    series_line,
};
use crate::color;

pub(super) struct Entry<'a> {
    name: Cow<'a, str>,
    pub(super) paint: Paint,
    edge: Option<(Rgba, f64)>,
}

impl<'a> Entry<'a> {
    fn flat(name: impl Into<Cow<'a, str>>, color: Rgba) -> Self {
        Self {
            name: name.into(),
            paint: Paint::Color(color),
            edge: None,
        }
    }
}

pub(super) fn legend_entries<'a>(context: &Ctx, chart: &'a Chart) -> Vec<Entry<'a>> {
    let accent = |index| series_color(context, chart, index);
    match chart.kind {
        ChartType::Waterfall => ["Increase", "Decrease", "Total"]
            .into_iter()
            .enumerate()
            .map(|(index, name)| Entry::flat(name, accent(index)))
            .collect(),
        ChartType::Treemap | ChartType::Sunburst => chart
            .category_tree()
            .into_iter()
            .enumerate()
            .map(|(index, group)| Entry::flat(group.name, accent(index)))
            .collect(),
        ChartType::Funnel | ChartType::RegionMap => Vec::new(),
        ChartType::Pie | ChartType::Doughnut => {
            let series = chart.series.first();
            chart
                .categories
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    let override_fill = series
                        .and_then(|series| {
                            series.point_fills.iter().find(|(point, _)| *point == index)
                        })
                        .map(|(_, fill)| fill);
                    Entry {
                        name: Cow::Borrowed(name.as_str()),
                        paint: paint_of(context, override_fill, accent(index)),
                        edge: None,
                    }
                })
                .collect()
        }
        _ => chart
            .series
            .iter()
            .enumerate()
            .map(|(index, series)| {
                let kind = chart.series_kind(series);
                let name = series.name.as_str();
                if kind.is_bar_like() {
                    Entry {
                        name: Cow::Borrowed(name),
                        paint: paint_of(context, series.fill.as_ref(), accent(index)),
                        edge: bar_outline(context, series),
                    }
                } else if matches!(
                    kind,
                    ChartType::Area | ChartType::StackedArea | ChartType::FilledRadar
                ) {
                    Entry::flat(name, series_fill(context, chart, index, Some(series)))
                } else {
                    Entry::flat(name, series_line(context, chart, index, series))
                }
            })
            .collect(),
    }
}

pub(super) fn measure_label(text: &str, size: f64) -> f64 {
    text.chars()
        .map(|letter| {
            let width = match letter as u32 {
                0x1100..=0x115F
                | 0x2E80..=0x303E
                | 0x3040..=0x33FF
                | 0x3400..=0x4DBF
                | 0x4E00..=0xA4CF
                | 0xAC00..=0xD7AF
                | 0xF900..=0xFAFF
                | 0xFE10..=0xFE6F
                | 0xFF01..=0xFF60
                | 0xFFE0..=0xFFE6
                | 0x20000..=0x2FFFD
                | 0x30000..=0x3FFFD => 1.05,
                _ if letter.is_whitespace() => 0.35,
                _ => 0.60,
            };
            size * width
        })
        .sum()
}

#[derive(Clone, Copy)]
pub(super) enum Side {
    Left,
    Top,
    Bottom,
    Right,
    TopRight,
}

impl Side {
    pub(super) fn read(code: &str) -> Self {
        match code {
            "l" => Self::Left,
            "t" => Self::Top,
            "b" => Self::Bottom,
            "tr" => Self::TopRight,
            _ => Self::Right,
        }
    }

    pub(super) fn place(
        self,
        area: Rect,
        width: f64,
        height: f64,
        gap: f64,
        overlay: bool,
    ) -> (Point, Rect) {
        let middle_x = (area.x0 + area.x1) / 2.0 - width / 2.0;
        let middle_y = ((area.y0 + area.y1) / 2.0 - height / 2.0).max(area.y0);
        let right = area.x1 - width;
        let bottom = area.y1 - height;
        let mut plot = area;
        let point = match self {
            Self::Top => {
                plot.y0 = area.y0 + height + gap;
                Point::new(middle_x, area.y0)
            }
            Self::Bottom => {
                plot.y1 = bottom - gap;
                Point::new(middle_x, bottom)
            }
            Self::Left => {
                plot.x0 = area.x0 + width + gap;
                Point::new(area.x0, middle_y)
            }
            Self::Right | Self::TopRight => {
                plot.x1 = right - gap;
                Point::new(
                    right,
                    if matches!(self, Self::TopRight) {
                        area.y0
                    } else {
                        middle_y
                    },
                )
            }
        };
        (point, if overlay { area } else { plot })
    }
}

pub(super) struct Legend<'a, 'ctx> {
    pub(super) rctx: &'a Ctx<'ctx>,
    pub(super) chart: &'a Chart,
    pub(super) transform: Affine,
    pub(super) font_size: f64,
    pub(super) text_color: Rgba,
    pub(super) chart_width: f64,
}

impl Legend<'_, '_> {
    pub(super) fn draw(&self, ctx: &mut RenderContext, area: Rect) -> Rect {
        let Some(code) = self.chart.legend.as_deref() else {
            return area;
        };
        let entries = legend_entries(self.rctx, self.chart);
        if entries.is_empty() {
            return area;
        }
        let font = self.font_size;
        let widths: Vec<_> = entries
            .iter()
            .map(|entry| measure_label(&entry.name, font))
            .collect();
        let blocks = widths.iter().map(|width| width + font * 2.0);
        let vertical = matches!(code, "l" | "r" | "tr");
        let (width, height) = if vertical {
            (
                blocks.fold(0.0, f64::max).min(self.chart_width * 0.4),
                entries.len() as f64 * font * 1.5,
            )
        } else {
            (blocks.sum::<f64>().min(self.chart_width * 0.9), font * 1.4)
        };
        let (mut cursor, plot) =
            Side::read(code).place(area, width, height, font * 0.5, self.chart.legend_overlay);
        for (entry, text_width) in entries.iter().zip(widths) {
            let caption_width = text_width + font * 0.4;
            self.draw_entry(ctx, entry, cursor, caption_width);
            if vertical {
                cursor.y += font * 1.5;
            } else {
                cursor.x += caption_width + font * 1.6;
            }
        }
        plot
    }

    fn draw_entry(&self, ctx: &mut RenderContext, entry: &Entry<'_>, at: Point, width: f64) {
        let font = self.font_size;
        let key = Rect::new(at.x, at.y + font * 0.3, at.x + font * 0.7, at.y + font);
        fill_with(ctx, &entry.paint, key, self.transform);
        if let Some((ink, stroke_width)) = entry.edge.filter(|(_, width)| *width > 0.0) {
            ctx.set_transform(self.transform);
            ctx.set_paint(color(ink, 1.0));
            ctx.set_stroke(kurbo::Stroke::new(stroke_width.min(font * 0.2)));
            ctx.stroke_path(&key.to_path(0.1));
        }
        label(
            ctx,
            self.rctx,
            self.transform,
            &entry.name,
            Rect::new(at.x + font, at.y, at.x + font + width, at.y + font * 1.3),
            LabelStyle {
                size: font,
                align: Align::Left,
                anchor: Anchor::Middle,
                col: self.text_color,
                bold: false,
            },
        );
    }
}

pub(super) fn bar_data_label(chart: &Chart, series: &Series, point: usize) -> Option<String> {
    let value = (*series.values.get(point)?)?;
    chart
        .series_data_labels(series)
        .then(|| chart.data_label(series, value))
}

pub(super) fn pie_data_label(
    chart: &Chart,
    series: &Series,
    value: f64,
    total: f64,
) -> Option<String> {
    let numeric = chart
        .series_data_labels(series)
        .then(|| chart.data_label(series, value));
    if total <= 0.0 || total.is_nan() || !chart.series_data_label_percent(series) {
        return numeric;
    }
    let percent = (value / total * 100.0).round();
    Some(match numeric {
        Some(number) => format!("{number} ({percent:.0}%)"),
        None => format!("{percent:.0}%"),
    })
}
