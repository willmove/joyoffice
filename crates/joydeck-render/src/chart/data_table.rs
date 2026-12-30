//! A category chart's data table shares column positions with the plot.
use super::*;

pub(super) fn height(chart: &Chart, area: Rect, base: f64) -> f64 {
    if !chart.data_table
        || !matches!(
            chart.kind,
            ChartType::Column | ChartType::Line | ChartType::LineMarkers
        )
        || !(1..=8).contains(&chart.series.len())
        || !(1..=16).contains(&chart.categories.len())
        || chart.date_categories
    {
        return 0.;
    }
    (base * 1.55 * chart.series.len() as f64).min(area.height().max(0.) * 0.4)
}

pub(super) fn key_width(chart: &Chart, area: Rect, base: f64) -> f64 {
    let longest = chart
        .series
        .iter()
        .map(|s| {
            s.name
                .chars()
                .take(24)
                .map(|c| if c.is_ascii() { 0.55 } else { 1. })
                .sum::<f64>()
        })
        .fold(0., f64::max);
    ((longest + 2.5) * base * 0.85).min(area.width() * 0.22)
}

pub(super) fn draw(ctx: &mut RenderContext, draw: &CategoryLabelDrawing<'_, '_>, height: f64) {
    let chart = draw.chart;
    let row_height = height / chart.series.len() as f64;
    let y = draw.area.y1;
    let gutter = draw.plot.x0 - draw.area.x0;
    let size = (draw.base * 0.88).min(row_height * 0.65);
    let cell = |ctx: &mut RenderContext, mut rect: Rect, text: &str, key: Option<Rgba>| {
        ctx.set_transform(draw.transform);
        ctx.set_paint(color(draw.text_color, 0.32));
        ctx.set_stroke(kurbo::Stroke::new(0.45));
        ctx.stroke_path(&rect.to_path(0.1));
        if let Some(key) = key {
            let width = (size * 0.85).min(gutter / 4.);
            ctx.set_paint(color(key, 1.));
            ctx.fill_rect(&Rect::from_center_size(
                (rect.x0 + width, rect.center().y),
                (width, width),
            ));
            rect.x0 += width * 2.;
        }
        if text.is_empty() || rect.width() <= 0. || rect.height() <= 0. {
            return;
        }
        ctx.push_clip_layer(&rect.to_path(0.1));
        label(
            ctx,
            draw.rctx,
            draw.transform,
            text,
            rect,
            LabelStyle {
                size,
                align: if key.is_some() {
                    Align::Left
                } else {
                    Align::Center
                },
                anchor: Anchor::Middle,
                col: draw.text_color,
                bold: false,
            },
        );
        ctx.pop_layer();
    };
    for (i, series) in chart.series.iter().enumerate() {
        let top = y + row_height * i as f64;
        let key = series_fill(draw.rctx, chart, i, Some(series));
        cell(
            ctx,
            Rect::new(draw.area.x0, top, draw.plot.x0, top + row_height),
            &series.name,
            Some(key),
        );
    }
    for (j, category) in chart.categories.iter().enumerate() {
        let Some(slot) = (draw.slot)(j) else { continue };
        let x = draw.plot.x0 + draw.band * slot;
        let rect = |top, bottom| Rect::new(x, top, x + draw.band, bottom);
        cell(ctx, rect(draw.plot.y1, y), category, None);
        for (i, series) in chart.series.iter().enumerate() {
            let top = y + row_height * i as f64;
            let text = series
                .values
                .get(j)
                .copied()
                .flatten()
                .map(|v| chart.data_label(series, v))
                .unwrap_or_default();
            cell(ctx, rect(top, top + row_height), &text, None);
        }
    }
}
