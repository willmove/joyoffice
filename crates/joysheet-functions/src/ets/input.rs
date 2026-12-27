//! A regular forecasting grid assembled from worksheet observations.

use joysheet_core::date::{datetime_from_serial, days_in_month_in, serial_from_ymd};
use joysheet_core::{CellError, DateSystem, Value};

use super::{Aggregate, MAX_POINTS, Options, interpolate};
use crate::util::R;

const MAX_MISSING_RATIO: f64 = 0.3;
const STEP_TOLERANCE: f64 = 1e-6;

#[derive(Clone, Copy, Debug)]
enum Axis {
    Linear { t0: f64, step: f64 },
    Months { sys: DateSystem, month0: i64, step: i64, day: Option<u32> },
}

struct CalendarPoint {
    month: i64,
    day: u32,
    last_day: u32,
}

impl CalendarPoint {
    fn read(sys: DateSystem, time: f64) -> Option<Self> {
        let date = datetime_from_serial(sys, time)?;
        let last_day = days_in_month_in(sys, date.year, date.month);
        (date.day > 0 && last_day > 0).then_some(Self { month: i64::from(date.year) * 12 + i64::from(date.month) - 1, day: date.day, last_day })
    }
}

impl Axis {
    fn infer(times: impl Iterator<Item = f64> + Clone, sys: DateSystem) -> Option<Self> {
        let first = times.clone().next()?;
        let gaps = times.clone().zip(times.clone().skip(1));
        let unit = gaps.clone().map(|(early, late)| late - early).reduce(f64::min)?;
        if unit.is_finite() && unit > 0.0 {
            // At modern date serials the ULP of an endpoint can be significant
            // relative to a subsecond gap. Bound that tolerance by 0.01% of a
            // step, and use the full span to avoid drifting off the grid.
            let mut ticks = 0.0;
            let mut last = first;
            for (early, late) in gaps {
                let gap = late - early;
                let count = (gap / unit).round();
                let error = 2.0 * f64::EPSILON * early.abs().max(late.abs()) * (count + 1.0);
                let tolerance = (unit * STEP_TOLERANCE).max(error.min(unit * 1e-4));
                if !count.is_finite() || (gap - count * unit).abs() > tolerance {
                    return Self::calendar(times, sys);
                }
                ticks += count;
                last = late;
            }
            let step = (last - first) / ticks;
            if step.is_finite() && step > 0.0 {
                return Some(Self::Linear { t0: first, step });
            }
        }
        Self::calendar(times, sys)
    }

    fn calendar(mut times: impl Iterator<Item = f64>, sys: DateSystem) -> Option<Self> {
        let first = times.next()?;
        if first.fract() != 0.0 {
            return None;
        }
        let start = CalendarPoint::read(sys, first)?;
        let mut previous = start.month;
        let mut stride = 0;
        let mut common_day = Some(start.day);
        let mut month_end = start.day == start.last_day;
        for time in times {
            if time.fract() != 0.0 {
                return None;
            }
            let date = CalendarPoint::read(sys, time)?;
            let gap = date.month - previous;
            if gap <= 0 {
                return None;
            }
            stride = common_divisor(gap, stride);
            common_day = common_day.filter(|day| *day == date.day);
            month_end &= date.day == date.last_day;
            previous = date.month;
        }
        (stride > 0 && (common_day.is_some() || month_end)).then_some(Self::Months { sys, month0: start.month, step: stride, day: common_day })
    }

    fn position(self, time: f64) -> Option<f64> {
        match self {
            Self::Linear { t0, step } => Some((time - t0) / step),
            Self::Months { sys, month0, step, day } => {
                let whole = time.floor();
                let date = CalendarPoint::read(sys, whole)?;
                let day = day.unwrap_or(date.last_day).min(date.last_day);
                let fractional = (f64::from(date.day) - f64::from(day) + (time - whole)) / f64::from(date.last_day);
                Some(((date.month - month0) as f64 + fractional) / step as f64)
            }
        }
    }

    fn last_index(self, time: f64) -> Option<usize> {
        let index = self.position(time)?.round();
        (0.0..MAX_POINTS as f64).contains(&index).then_some(index as usize)
    }
}

fn common_divisor(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn acceptable_coverage(total: usize, known: usize) -> bool {
    known > 0 && (total.saturating_sub(known) as f64) <= MAX_MISSING_RATIO * total as f64
}

#[derive(Clone, Debug)]
pub(super) struct Series {
    pub(super) y: Vec<f64>,
    axis: Axis,
    pub(super) step: f64,
}

impl Series {
    pub(super) fn position(&self, time: f64) -> R<f64> {
        self.axis.position(time).filter(|value| value.is_finite()).ok_or(CellError::Num)
    }

    pub(super) fn horizon(&self, time: f64) -> R<f64> {
        Ok(self.position(time)? - (self.y.len() as f64 - 1.0))
    }
}

struct Reading {
    time: f64,
    value: Option<f64>,
}

fn cells(input: &Value) -> &[Value] {
    match input {
        Value::Array(array) => &array.data,
        _ => std::slice::from_ref(input),
    }
}

fn readings(values: &Value, timeline: &Value) -> R<Vec<Reading>> {
    let dates = cells(timeline);
    let observations = cells(values);
    if dates.len() != observations.len() {
        return Err(CellError::NA);
    }
    if dates.len() > MAX_POINTS {
        return Err(CellError::Num);
    }
    let mut readings = Vec::with_capacity(dates.len());
    for (date, cell) in dates.iter().zip(observations) {
        if let Value::Error(error) = date {
            return Err(*error);
        }
        let value = match cell {
            Value::Error(error) => return Err(*error),
            Value::Number(number) => Some(*number),
            Value::Empty => None,
            _ => return Err(CellError::Value),
        };
        match date {
            Value::Empty if value.is_none() => {}
            Value::Number(time) if time.is_finite() => readings.push(Reading { time: *time, value }),
            _ => return Err(CellError::Value),
        }
    }
    readings.sort_by(|left, right| left.time.total_cmp(&right.time));
    Ok(readings)
}

fn distinct_times(readings: &[Reading]) -> impl Iterator<Item = f64> + Clone + '_ {
    let mut previous = None;
    readings.iter().filter_map(move |reading| (previous.replace(reading.time) != Some(reading.time)).then_some(reading.time))
}

/// A tally for one position. Only MEDIAN needs to retain its individual observations.
struct Tally {
    kind: Aggregate,
    count: usize,
    result: Option<f64>,
    median: Vec<f64>,
}

impl Tally {
    fn new(kind: Aggregate) -> Self {
        Self { kind, count: 0, result: None, median: Vec::new() }
    }

    fn add(&mut self, value: f64) {
        self.count += 1;
        self.result = match self.kind {
            Aggregate::Count | Aggregate::CountA => None,
            Aggregate::Median => {
                self.median.push(value);
                None
            }
            Aggregate::Average | Aggregate::Sum => Some(self.result.unwrap_or(-0.0) + value),
            Aggregate::Min => Some(self.result.map_or(value, |current| current.min(value))),
            Aggregate::Max => Some(self.result.map_or(value, |current| current.max(value))),
        };
    }

    fn take(&mut self) -> Option<f64> {
        let count = std::mem::take(&mut self.count);
        let result = self.result.take();
        match self.kind {
            Aggregate::Count | Aggregate::CountA => Some(count as f64),
            Aggregate::Average => result.map(|sum| sum / count as f64),
            Aggregate::Median if count != 0 => {
                let (lower, upper_middle, _) = self.median.select_nth_unstable_by(count / 2, f64::total_cmp);
                let median = if count.is_multiple_of(2) {
                    let lower_middle = lower.iter().copied().max_by(f64::total_cmp)?;
                    lower_middle.midpoint(*upper_middle)
                } else {
                    *upper_middle
                };
                self.median.clear();
                Some(median)
            }
            _ => result,
        }
    }
}

pub(super) fn series(values: &Value, timeline: &Value, options: &Options, sys: DateSystem) -> R<Series> {
    let readings = readings(values, timeline)?;
    let axis = Axis::infer(distinct_times(&readings), sys).ok_or(CellError::Num)?;
    let first = readings.first().ok_or(CellError::Num)?.time;
    let last = readings.last().ok_or(CellError::Num)?.time;
    let span = axis.last_index(last).filter(|span| *span > 0).ok_or(CellError::Num)?;
    let mut slots = vec![None; span + 1];
    let mut bucket = Tally::new(options.aggregate);
    let mut current = 0;
    for reading in readings {
        let index = axis.last_index(reading.time).filter(|index| *index <= span).ok_or(CellError::Num)?;
        if index != current {
            slots[current] = bucket.take();
            current = index;
        }
        if let Some(value) = reading.value {
            bucket.add(value);
        }
    }
    slots[current] = bucket.take();
    if !acceptable_coverage(slots.len(), slots.iter().flatten().count()) {
        return Err(CellError::Num);
    }
    let y = if options.interpolate { interpolate(&slots) } else { slots.into_iter().map(|value| value.unwrap_or(0.0)).collect() };
    let step = match axis {
        Axis::Linear { step, .. } => step,
        Axis::Months { .. } => (last - first) / span as f64,
    };
    Ok(Series { y, axis, step })
}

/// A timeline's cadence for drawing the future rows of a forecast sheet.
#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    axis: Axis,
    last: i64,
}

impl Timeline {
    pub fn detect(times: &[f64], sys: DateSystem) -> Option<Self> {
        if !times.iter().all(|time| time.is_finite()) {
            return None;
        }
        let mut ordered = times.to_vec();
        ordered.sort_by(f64::total_cmp);
        ordered.dedup();
        let axis = Axis::infer(ordered.iter().copied(), sys)?;
        let last = axis.last_index(*ordered.last()?)?;
        acceptable_coverage(last + 1, ordered.len()).then_some(Self { axis, last: last as i64 })
    }

    /// Steps from the last observation, including fractions of a step.
    pub fn steps_after_last(&self, time: f64) -> Option<f64> {
        let steps = self.axis.position(time)? - self.last as f64;
        steps.is_finite().then_some(steps)
    }

    /// The time stamp `k` steps after the last one.
    pub fn after_last(&self, k: u32) -> Option<f64> {
        let pos = self.last.checked_add(i64::from(k))?;
        match self.axis {
            Axis::Linear { t0, step } => {
                let t = t0 + pos as f64 * step;
                t.is_finite().then_some(t)
            }
            Axis::Months { sys, month0, step, day } => {
                let month = month0.checked_add(pos.checked_mul(step)?)?;
                let (y, m) = (month.div_euclid(12), month.rem_euclid(12) + 1);
                let dim = i64::from(days_in_month_in(sys, i32::try_from(y).ok()?, u32::try_from(m).ok()?));
                let d = day.map_or(dim, |d| i64::from(d).min(dim));
                if y < 1900 {
                    return None;
                }
                serial_from_ymd(sys, y, m, d)
            }
        }
    }
}
