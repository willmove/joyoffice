//! Category bar widths and value-axis stack ranges.

use joydeck_model::chart::{Chart, ChartType, Series, SeriesStats};

pub(super) struct BarSeries<'a> {
    pub index: usize,
    pub series: &'a Series,
    pub secondary: bool,
    pub stats: Option<SeriesStats>,
}

pub(super) struct BarLayout<'a> {
    kind: ChartType,
    pub series: Vec<BarSeries<'a>>,
    pub width: f64,
    offset: f64,
    step: f64,
    band: f64,
}

impl<'a> BarLayout<'a> {
    pub(super) fn new(chart: &'a Chart, kind: ChartType, band: f64) -> Self {
        let series: Vec<_> = chart
            .series
            .iter()
            .enumerate()
            .filter(|(_, series)| chart.series_kind(series).is_bar_like())
            .map(|(index, series)| BarSeries {
                index,
                series,
                secondary: chart.on_secondary(series),
                stats: series
                    .error_bars
                    .as_ref()
                    .map(|_| SeriesStats::of(&series.values)),
            })
            .collect();
        let count = series.len().max(1) as f64;
        let overlap = if kind.stacked() {
            1.0
        } else {
            chart.overlap.clamp(-1.0, 1.0)
        };
        let width = band / (count - (count - 1.0) * overlap + chart.gap_width.clamp(0.0, 5.0));
        let step = width * (1.0 - overlap);
        let offset = (band - (width + step * (count - 1.0))) / 2.0;
        Self {
            kind,
            series,
            width,
            offset,
            step,
            band,
        }
    }

    pub(super) fn start(&self, slot: f64, series: usize) -> f64 {
        self.band * slot + self.offset + self.step * series as f64
    }

    pub(super) fn category(&self, point: usize) -> CategoryStack {
        let mut totals = [1.0; 2];
        if self.kind.percent() {
            totals = [0.0; 2];
            for series in &self.series {
                totals[usize::from(series.secondary)] += value_at(series.series, point).abs();
            }
            totals = totals.map(|total| total.max(1e-9));
        }
        CategoryStack {
            totals,
            ..Default::default()
        }
    }

    pub(super) fn range(
        &self,
        stack: &mut CategoryStack,
        series: &BarSeries<'_>,
        point: usize,
    ) -> (f64, f64, f64) {
        let axis = usize::from(series.secondary);
        let value = value_at(series.series, point) / stack.totals[axis];
        let previous = if self.kind.stacked() {
            let subtotal = if value >= 0.0 {
                &mut stack.positive[axis]
            } else {
                &mut stack.negative[axis]
            };
            let before = *subtotal;
            *subtotal += value;
            before
        } else {
            0.0
        };
        if value >= 0.0 {
            (value, previous, previous + value)
        } else {
            (value, previous + value, previous)
        }
    }
}

fn value_at(series: &Series, point: usize) -> f64 {
    series
        .values
        .get(point)
        .copied()
        .flatten()
        .filter(|v| v.is_finite())
        .unwrap_or_default()
}

#[derive(Default)]
pub(super) struct CategoryStack {
    totals: [f64; 2],
    positive: [f64; 2],
    negative: [f64; 2],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_stacks_do_not_mix_primary_and_secondary_totals() {
        let chart = Chart {
            kind: ChartType::Combo,
            series: [2.0, -2.0, 15.0]
                .into_iter()
                .enumerate()
                .map(|(i, v)| Series {
                    values: vec![Some(v)],
                    secondary_axis: i == 2,
                    kind: Some(ChartType::PercentColumn),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let layout = BarLayout::new(&chart, ChartType::PercentColumn, 100.0);
        let mut stack = layout.category(0);
        assert_eq!(
            layout.range(&mut stack, &layout.series[0], 0),
            (0.5, 0.0, 0.5)
        );
        assert_eq!(
            layout.range(&mut stack, &layout.series[1], 0),
            (-0.5, -0.5, 0.0)
        );
        assert_eq!(
            layout.range(&mut stack, &layout.series[2], 0),
            (1.0, 0.0, 1.0)
        );
    }
}
