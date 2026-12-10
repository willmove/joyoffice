//! Shared coordinates for points, category labels and trendlines on date axes.

use joydeck_model::chart::{Chart, DateUnit};

pub(super) struct DatePositions {
    serials: Vec<Option<f64>>,
    first_tick: f64,
    last_tick: f64,
    minimum: f64,
    maximum: f64,
    unit_width: f64,
    reversed: bool,
}

impl DatePositions {
    pub(super) fn new(chart: &Chart, reversed: bool, back: f64, forward: f64) -> Option<Self> {
        let serials = chart.category_serials()?;
        let mut values = serials.iter().copied().flatten();
        let first = values.next()?;
        let (lo, hi) = values.fold((first, first), |(lo, hi), value| {
            (lo.min(value), hi.max(value))
        });
        let axis = &chart.date_axis;
        let limit = |v: Option<f64>| v.filter(|x| x.is_finite());
        let first_tick = limit(axis.min).unwrap_or(lo);
        let last_tick = limit(axis.max).unwrap_or(hi);
        if first_tick > last_tick {
            return None;
        }
        let unit_width = (axis.base.advance(first_tick, 1, chart.date_1904)? - first_tick).max(1.0);
        let margin = if chart.dates_between_categories() || first_tick == last_tick {
            unit_width * 0.5
        } else {
            0.0
        };
        let minimum = limit(axis.min).unwrap_or(lo - margin - back * unit_width);
        let maximum = limit(axis.max).unwrap_or(hi + margin + forward * unit_width);
        let span = (maximum - minimum) / unit_width;
        (span.is_finite() && span > 0.0).then_some(Self {
            serials,
            first_tick,
            last_tick,
            minimum,
            maximum,
            unit_width,
            reversed,
        })
    }

    pub(super) fn band(&self, extent: f64) -> f64 {
        extent / ((self.maximum - self.minimum) / self.unit_width)
    }

    pub(super) fn slot(&self, serial: f64) -> f64 {
        let distance = if self.reversed {
            self.maximum - serial
        } else {
            serial - self.minimum
        };
        distance / self.unit_width - 0.5
    }

    pub(super) fn serial(&self, index: usize) -> Option<f64> {
        self.serials.get(index).copied().flatten()
    }

    pub(super) fn ticks(&self, chart: &Chart, capacity: usize) -> Vec<f64> {
        let axis = &chart.date_axis;
        let unit = axis.major_time_unit.unwrap_or(axis.base);
        let estimate = match unit {
            DateUnit::Days => 1.0,
            DateUnit::Months => 30.4375,
            DateUnit::Years => 365.25,
        };
        let unit_count = (self.last_tick - self.first_tick) / estimate;
        let step = axis
            .major
            .filter(|step| step.is_finite() && *step > 0.0)
            .unwrap_or_else(|| (unit_count / capacity.max(1) as f64).ceil().max(1.0));
        // Bound scene generation for custom axes with minute tick intervals
        // across years of data. Keep the first tick on the specified grid.
        let stride = (unit_count / step / 500.0).ceil().max(1.0);
        (0..=504)
            .map_while(|i| {
                let offset = f64::from(i) * stride * step;
                let serial = if unit == DateUnit::Days {
                    self.first_tick + offset
                } else {
                    unit.advance(self.first_tick, offset.round() as u32, chart.date_1904)?
                };
                (serial <= self.last_tick + 1e-9).then_some(serial)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn irregular_dates_keep_proportional_gaps_after_reversing_axis() -> Result<(), &'static str> {
        for epoch in [false, true] {
            let dates = if epoch {
                [43_830, 43_832, 43_839]
            } else {
                [45_292, 45_294, 45_301]
            };
            let mut categories = dates.map(|v| v.to_string()).to_vec();
            categories.insert(1, String::new());
            let chart = Chart {
                date_categories: true,
                date_1904: epoch,
                categories,
                ..Chart::default()
            };
            for reversed in [false, true] {
                let pos = DatePositions::new(&chart, reversed, 0.0, 0.0)
                    .ok_or("missing date positions")?;
                let render_x = |i| {
                    pos.serial(i)
                        .map(|serial| pos.band(900.0) * (pos.slot(serial) + 0.5))
                        .ok_or("missing date coordinate")
                };
                let sign = if reversed { -1.0 } else { 1.0 };
                assert!((render_x(2)? - render_x(0)? - sign * 2.0 * pos.band(900.0)).abs() < 1e-9);
                assert!((render_x(3)? - render_x(2)? - sign * 7.0 * pos.band(900.0)).abs() < 1e-9);
                assert_eq!(pos.serial(1), None);
            }
        }
        Ok(())
    }

    #[test]
    fn month_ticks_follow_leap_days_and_fixed_limits() -> Result<(), &'static str> {
        let chart = Chart {
            date_categories: true,
            date_axis: joydeck_model::chart::DateAxis {
                min: Some(45_322.0),
                max: Some(45_400.0),
                base: DateUnit::Months,
                ..Default::default()
            },
            categories: vec!["45322".into(), "45390".into()],
            ..Chart::default()
        };
        let pos = DatePositions::new(&chart, false, 0.0, 0.0).ok_or("missing month ticks")?;
        assert_eq!(pos.ticks(&chart, 5), [45_322.0, 45_351.0, 45_382.0]);
        assert_eq!(pos.band(78.0), 29.0);
        Ok(())
    }
}
