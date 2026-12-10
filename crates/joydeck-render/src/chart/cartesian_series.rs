//! Projection for line, area, scatter and bubble series.

use joydeck_model::chart::{Chart, ChartType, Series};
use kurbo::{Point, Rect};

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub index: usize,
    pub value: f64,
    pub position: Point,
    pub baseline: Point,
    pub radius: f64,
}

pub(super) struct SeriesProjection<'a> {
    pub plot: Rect,
    pub band: f64,
    pub slot: &'a dyn Fn(usize) -> Option<f64>,
    pub value_x: &'a dyn Fn(f64) -> Option<f64>,
    pub value_axis: &'a dyn Fn(bool, f64) -> f64,
    pub zero: f64,
    pub horizontal: bool,
    pub date_axis: bool,
    pub stack: Vec<Stack>,
    pub max_bubble: f64,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Stack {
    positive: [f64; 2],
    negative: [f64; 2],
}

impl SeriesProjection<'_> {
    pub(super) fn project(
        &mut self,
        series: &Series,
        kind: ChartType,
        secondary: bool,
    ) -> Vec<Vec<Vertex>> {
        let xy = matches!(kind, ChartType::Scatter | ChartType::Bubble);
        let has_x = xy && series.x_values.iter().flatten().any(|x| x.is_finite());
        let sized = kind == ChartType::Bubble && !series.sizes.is_empty();
        let axis = usize::from(secondary);
        let mut paths = vec![];
        let mut vertices = vec![];
        for (index, value) in series.values.iter().copied().enumerate() {
            let category = || {
                let start = if self.horizontal {
                    self.plot.y0
                } else {
                    self.plot.x0
                };
                (self.slot)(index).map(|slot| start + (slot + 0.5) * self.band)
            };
            let position = if has_x {
                series
                    .x_values
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|x| x.is_finite())
                    .and_then(self.value_x)
            } else if xy {
                (self.value_x)(index as f64 + 1.0).or_else(category)
            } else {
                category()
            };
            let point = value
                .zip(position)
                .filter(|(value, position)| value.is_finite() && position.is_finite());
            let Some((change, category)) = point else {
                if self.date_axis && !vertices.is_empty() {
                    paths.push(std::mem::take(&mut vertices));
                }
                continue;
            };

            let mut base = 0.0;
            let mut value = change;
            if kind.stacked()
                && let Some(stack) = self.stack.get_mut(index)
            {
                let total = if value >= 0.0 {
                    &mut stack.positive[axis]
                } else {
                    &mut stack.negative[axis]
                };
                base = *total;
                *total += change;
                value = *total;
            }
            let radius = if sized {
                let Some(size) = series
                    .sizes
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|size| size.is_finite() && *size > 0.0)
                else {
                    continue;
                };
                let extent = self.plot.width().min(self.plot.height()) * 0.10;
                (extent * (size / self.max_bubble).sqrt()).clamp(0.25, extent.max(0.25))
            } else {
                3.5
            };
            let coord = (self.value_axis)(secondary, value);
            let floor = if kind.stacked() {
                (self.value_axis)(secondary, base)
            } else {
                self.zero
            };
            let point = |on_axis| {
                if self.horizontal && !xy {
                    Point::new(on_axis, category)
                } else {
                    Point::new(category, on_axis)
                }
            };
            vertices.push(Vertex {
                index,
                value,
                position: point(coord),
                baseline: point(floor),
                radius,
            });
        }
        if !vertices.is_empty() {
            paths.push(vertices);
        }
        paths
    }
}

pub(super) fn largest_bubble(chart: &Chart) -> f64 {
    chart
        .series
        .iter()
        .filter(|series| chart.series_kind(series) == ChartType::Bubble)
        .flat_map(|series| series.sizes.iter().copied().flatten())
        .filter(|size| size.is_finite() && *size > 0.0)
        .max_by(f64::total_cmp)
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_retains_data_indices_and_uses_area_proportional_bubbles() {
        let mut projection = SeriesProjection {
            plot: Rect::new(0.0, 0.0, 100.0, 100.0),
            band: 10.0,
            slot: &|i| Some(i as f64),
            value_x: &Some,
            value_axis: &|_, v| v,
            zero: 0.0,
            horizontal: false,
            date_axis: false,
            stack: vec![Stack::default(); 4],
            max_bubble: 9.0,
        };
        let series = Series {
            values: vec![Some(1.0), Some(3.0), Some(5.0), Some(6.0)],
            x_values: vec![Some(1.0), None, Some(3.0), Some(4.0)],
            sizes: vec![Some(1.0), Some(4.0), Some(9.0), Some(-2.0)],
            ..Default::default()
        };
        let parts = projection.project(&series, ChartType::Bubble, false);
        assert_eq!(parts.len(), 1);
        let marks = &parts[0];
        assert_eq!(marks.iter().map(|v| v.index).collect::<Vec<_>>(), [0, 2]);
        assert!((marks[1].radius / marks[0].radius - 3.0).abs() < 1e-10);
    }

    #[test]
    fn stacked_area_keeps_sign_and_axis_baselines_separate() {
        let mut projection = SeriesProjection {
            plot: Rect::new(0.0, 0.0, 100.0, 100.0),
            band: 10.0,
            slot: &|i| Some(i as f64),
            value_x: &Some,
            value_axis: &|_, v| v,
            zero: 0.0,
            horizontal: false,
            date_axis: false,
            stack: vec![Stack::default(); 2],
            max_bubble: 1.0,
        };
        let series = Series {
            values: vec![Some(8.0), Some(-5.0)],
            ..Default::default()
        };
        projection.project(&series, ChartType::StackedArea, false);
        let a = projection.project(&series, ChartType::StackedArea, false);
        let b = projection.project(&series, ChartType::StackedArea, true);
        assert_eq!([a[0][0].baseline.y, a[0][1].baseline.y], [8.0, -5.0]);
        assert_eq!([b[0][0].baseline.y, b[0][1].baseline.y], [0.0, 0.0]);
    }
}
