//! Numeric bin boundaries and the synthetic series used by ChartEx histograms.

use super::{Chart, ChartType, Series};

/// The first interval includes its left edge. Other intervals are open on
/// the left and closed on the right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bin {
    pub lo: f64,
    pub hi: f64,
    pub count: usize,
}

pub const MAX_BINS: usize = 1_000;

pub(super) fn frequencies(chart: &Chart) -> Vec<Bin> {
    let Some(series) = chart.series.first() else {
        return Vec::new();
    };
    let observations: Vec<_> = series
        .values
        .iter()
        .flatten()
        .copied()
        .filter(|x| x.is_finite())
        .collect();
    let Some(&first) = observations.first() else {
        return Vec::new();
    };
    let (low, high) = observations
        .iter()
        .fold((first, first), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    if low == high {
        return vec![Bin {
            lo: low,
            hi: (high + 1.0).min(f64::MAX),
            count: observations.len(),
        }];
    }

    // Keep ordinary bin edges in native value units. On a range that spans
    // most of f64, use a common scale to keep the width representable.
    let unit = if (high - low).is_finite() {
        1.0
    } else {
        low.abs().max(high.abs())
    };
    let origin = low / unit;
    let range = high / unit - origin;
    let requested_size = chart.bin_size.filter(|w| w.is_finite() && *w > 0.0);
    let (count, width) = if let Some(width) = requested_size {
        from_width(range, width / unit)
    } else if let Some(n) = chart.bin_count.filter(|&n| n > 0) {
        let count = (n as usize).min(MAX_BINS);
        (count, range / count as f64)
    } else {
        let width = scott_width(&observations, origin, range, unit);
        from_width(range, width)
    };
    let mut bins = Vec::with_capacity(count);
    let mut left = low;
    for i in 1..=count {
        let edge = ((origin + width * i as f64) * unit).min(f64::MAX);
        let right = if i == count { edge.max(high) } else { edge };
        // Adjacent boundaries can coincide at the precision of the data.
        if right > left {
            bins.push(Bin {
                lo: left,
                hi: right,
                count: 0,
            });
            left = right;
        }
    }
    for value in observations {
        let pos = bins.partition_point(|bin| bin.hi < value);
        if let Some(bin) = bins.get_mut(pos) {
            bin.count += 1;
        }
    }
    bins
}

fn from_width(range: f64, width: f64) -> (usize, f64) {
    let width = width.max(range / MAX_BINS as f64);
    let count = (range / width).ceil() as usize;
    (count.clamp(1, MAX_BINS), width)
}

/// Scott's normal reference rule. Compute variance in the unit interval so
/// that squaring large or small observations does not change the bin count.
fn scott_width(values: &[f64], origin: f64, range: f64, unit: f64) -> f64 {
    let mut mean = 0.0;
    let mut sum_squares = 0.0;
    for (i, &value) in values.iter().enumerate() {
        let x = (value / unit - origin) / range;
        let residual = x - mean;
        mean += residual / (i + 1) as f64;
        sum_squares += residual * (x - mean);
    }
    let n = values.len() as f64;
    let deviation = (sum_squares / (n - 1.0)).sqrt();
    range * (3.49 * deviation / n.cbrt())
}

fn edge_text(x: f64) -> String {
    if x != 0.0 && (x.abs() < 0.01 || x.abs() >= 1e15) {
        return format!("{x:e}");
    }
    let rounded = (x * 100.0).round() / 100.0;
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    rounded.to_string()
}

pub(super) fn projected_chart(chart: &Chart) -> Chart {
    let counts = frequencies(chart);
    let pareto = chart.kind == ChartType::Pareto;
    let mut order: Vec<_> = (0..counts.len()).collect();
    if pareto {
        order.sort_by_key(|&i| std::cmp::Reverse(counts[i].count));
    }
    let labels = order.iter().map(|&i| {
        let bin = counts[i];
        let delimiter = if i == 0 { '[' } else { '(' };
        format!("{delimiter}{}, {}]", edge_text(bin.lo), edge_text(bin.hi))
    });
    let bar = Series {
        values: order
            .iter()
            .map(|&i| Some(counts[i].count as f64))
            .collect(),
        kind: pareto.then_some(ChartType::Column),
        number_format: None,
        ..chart.series.first().cloned().unwrap_or_default()
    };
    let mut view = Chart {
        kind: if pareto {
            ChartType::Combo
        } else {
            ChartType::Column
        },
        categories: labels.collect(),
        category_levels: Vec::new(),
        series: vec![bar],
        gap_width: 0.0,
        raw: None,
        subtotals: Vec::new(),
        vary_colors: false,
        ..chart.clone()
    };
    if pareto {
        let total = counts.iter().map(|bin| bin.count).sum::<usize>().max(1) as f64;
        let cumulative = order.into_iter().scan(0, |sum, i| {
            *sum += counts[i].count;
            Some(Some(*sum as f64 / total))
        });
        view.series.push(Series {
            name: "Cumulative %".into(),
            values: cumulative.collect(),
            kind: Some(ChartType::Line),
            secondary_axis: true,
            ..Default::default()
        });
        view.y2_min = Some(0.0);
        view.y2_max = Some(1.0);
        view.y2_major = Some(0.2);
        view.y2_format = Some("0%".into());
    }
    view
}
