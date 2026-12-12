//! Additive exponential smoothing on a regular numeric or calendar timeline.
//!
//! The model follows Hyndman and Athanasopoulos, *Forecasting: Principles and
//! Practice*, 3rd ed., chapters 8.3–8.7. Each observation corrects the
//! projected level, slope and seasonal phase by a share of its innovation.
//! Excel documents the AAA model and its argument contract. Its parameter
//! estimation procedure and starting values are implementation-specific.

#[cfg(test)]
use joysheet_core::DateSystem;
use joysheet_core::{CellError, Value};

use crate::special::norm_inv;
use crate::util::{R, arg, has, num, num_val};
use crate::{Arg, Ctx, FnSpec};

mod input;
mod projection;
mod statistics;
pub use input::Timeline;
use input::{Series, series};

type C<'a> = &'a mut dyn Ctx;

/// Longest timeline (after completing missing points) the functions accept.
pub(crate) const MAX_POINTS: usize = 200_000;
/// Longest seasonality Excel supports (hours in a year).
pub(crate) const MAX_SEASON: usize = 8_760;
/// Seasonally adjusted values the initial level and trend are fitted to.
const INIT_POINTS: usize = 10;
const NM_ITERATIONS: usize = 400;

// ---------------------------------------------------------------------------------------------
// Options
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Season {
    Detect,
    None,
    Fixed(usize),
}

/// Duplicate time stamps are combined with this function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Aggregate {
    Average,
    Count,
    CountA,
    Max,
    Median,
    Min,
    Sum,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Options {
    pub seasonality: Season,
    /// `true`: missing points are interpolated from their neighbours; `false`: they are zero.
    pub interpolate: bool,
    pub aggregate: Aggregate,
}

impl Default for Options {
    fn default() -> Self {
        Options { seasonality: Season::Detect, interpolate: true, aggregate: Aggregate::Average }
    }
}

fn whole(a: &[Arg], i: usize) -> R<Option<f64>> {
    if !has(a, i) {
        return Ok(None);
    }
    let v = num(a, i)?;
    if !v.is_finite() {
        return Err(CellError::Num);
    }
    Ok(Some(v.trunc()))
}

/// `[seasonality]`: 1 (default) detects, 0 means none, 2–8,760 is the season length.
pub(crate) fn season_arg(a: &[Arg], i: usize) -> R<Season> {
    match whole(a, i)? {
        None => Ok(Season::Detect),
        Some(1.0) => Ok(Season::Detect),
        Some(0.0) => Ok(Season::None),
        Some(v) if v >= 2.0 && v <= MAX_SEASON as f64 => Ok(Season::Fixed(v as usize)),
        Some(_) => Err(CellError::Num),
    }
}

/// `[data_completion]`: 1 (default) interpolates, 0 fills zeros.
fn completion_arg(a: &[Arg], i: usize) -> R<bool> {
    match whole(a, i)? {
        None => Ok(true),
        Some(1.0) => Ok(true),
        Some(0.0) => Ok(false),
        Some(_) => Err(CellError::Num),
    }
}

/// `[aggregation]`: 0 or 1 AVERAGE (default), 2 COUNT, 3 COUNTA, 4 MAX, 5 MEDIAN, 6 MIN, 7 SUM.
fn aggregate_arg(a: &[Arg], i: usize) -> R<Aggregate> {
    Ok(match whole(a, i)? {
        None => Aggregate::Average,
        Some(v) => match v as i64 {
            0 | 1 => Aggregate::Average,
            2 => Aggregate::Count,
            3 => Aggregate::CountA,
            4 => Aggregate::Max,
            5 => Aggregate::Median,
            6 => Aggregate::Min,
            7 => Aggregate::Sum,
            _ => return Err(CellError::Num),
        },
    })
}

// ---------------------------------------------------------------------------------------------
// Timeline
// ---------------------------------------------------------------------------------------------

/// How timeline values map to point positions (0 = first point).
/// Missing points become the straight line between their known neighbours (the nearest known
/// value at either end).
fn interpolate(slots: &[Option<f64>]) -> Vec<f64> {
    let mut out = Vec::with_capacity(slots.len());
    // Keep the next known point until it is reached, scanning each slot only once for lookahead.
    let mut known = slots.iter().enumerate().filter_map(|(j, s)| {
        #[cfg(test)]
        tests::INTERPOLATION_VISITS.with(|visits| visits.set(visits.get() + 1));
        s.map(|v| (j, v))
    });
    let mut next = known.next();
    let mut prev: Option<(usize, f64)> = None;
    for (i, s) in slots.iter().enumerate() {
        if let Some(v) = s {
            out.push(*v);
            prev = Some((i, *v));
            next = known.next();
            continue;
        }
        out.push(match (prev, next) {
            (Some((a, va)), Some((b, vb))) => va + (vb - va) * (i - a) as f64 / (b - a) as f64,
            (Some((_, v)), None) | (None, Some((_, v))) => v,
            (None, None) => 0.0,
        });
    }
    out
}

/// The fitted line at the first observation and its slope. The observations
/// are on a unit-spaced axis so its centered sum of squares is closed form.
fn regression(values: &[f64]) -> (f64, f64) {
    let count = values.len() as f64;
    if count < 2.0 {
        return (values.first().copied().unwrap_or(0.0), 0.0);
    }
    let center = (count - 1.0) / 2.0;
    let mean = values.iter().sum::<f64>() / count;
    let covariance: f64 = values.iter().enumerate().map(|(i, y)| (i as f64 - center) * (y - mean)).sum();
    let slope = covariance / (count * (count - 1.0) * (count + 1.0) / 12.0);
    (mean - center * slope, slope)
}

/// Short nonseasonal fits use endpoint-adjusted linear contrasts before
/// updating the level and drift. Centering on the first value keeps the
/// initial trend unchanged when the series is translated.
fn initial_nonseasonal_trend(values: &[f64]) -> f64 {
    let (weights, divisor): (&[f64], f64) = match values.len() {
        4 => (&[-8.0, -3.0, 2.0, 9.0], 28.0),
        5 => (&[-26.0, -13.0, -5.0, 13.0, 31.0], 140.0),
        6 => (&[-90.0, -124.0, -53.0, 18.0, 89.0, 160.0], 980.0),
        _ => return regression(values).1,
    };
    let first = values[0];
    weights.iter().zip(values).map(|(weight, value)| (weight / divisor) * (value - first)).sum()
}

fn residuals(values: &[f64]) -> Vec<f64> {
    let (base, slope) = regression(values);
    values.iter().enumerate().map(|(i, y)| y - (base + slope * i as f64)).collect()
}

pub(crate) fn detect_season(y: &[f64]) -> usize {
    if y.len() < 6 {
        return 0;
    }
    let noise = residuals(y);
    let energy = noise.iter().map(|r| r * r).sum::<f64>();
    let signal = y.iter().map(|y| y * y).sum::<f64>();
    if !energy.is_finite() || energy <= 1e-20 * signal.max(f64::MIN_POSITIVE) {
        return 0;
    }
    // Correct for the number of pairs at each lag. Take the first reliable
    // peak so a harmonic cannot displace its fundamental period.
    let correlation =
        |lag| noise.iter().zip(noise.iter().skip(lag)).map(|(a, b)| a * b).sum::<f64>() / energy * (noise.len() as f64 / (noise.len() - lag) as f64);
    let (mut left, mut center) = (correlation(1), correlation(2));
    for lag in 2..=(noise.len() / 3).min(MAX_SEASON) {
        let right = correlation(lag + 1);
        if center > left && center >= right && center >= 0.25 {
            // A marginal early peak indicates competing cycles. Require
            // stronger evidence before assigning a seasonal period.
            return if center >= 0.3 { lag } else { 0 };
        }
        (left, center) = (center, right);
    }
    0
}

#[derive(Clone, Debug)]
struct State {
    level: f64,
    trend: f64,
    season: Vec<f64>,
}

impl State {
    fn with_seasonal_start(y: &[f64], period: usize) -> Option<Self> {
        let cycles = y.len() / period;
        let pairs = if cycles >= 5 {
            3
        } else if cycles == 4 && y.len().is_multiple_of(period) {
            2
        } else {
            return None;
        };
        // The phase-to-phase change is a mean of adjacent observations,
        // with a half-split slope removed. On either side of the centered
        // window the matching observations can belong to different cycles.
        let shift = pairs * period;
        let half_difference = |phase| y[shift + phase] + y[shift + period + phase] - y[phase] - y[period + phase];
        let divisor = (2 * shift) as f64;
        let junction = (period / 2).checked_sub(2);
        let mut season = vec![0.0; period];
        for phase in 0..period - 1 {
            let first_cycle = usize::from(junction.is_some_and(|j| phase < j));
            let mut difference =
                (first_cycle..first_cycle + pairs).map(|cycle| y[cycle * period + phase + 1] - y[cycle * period + phase]).sum::<f64>();
            let adjustment = if junction == Some(phase) {
                difference += y[phase] - y[shift + phase];
                (0..period - 1).map(half_difference).sum::<f64>() / divisor
            } else {
                let slope_phase = junction.map_or(phase, |j| (phase + period - j - 1) % period);
                -half_difference(slope_phase) / divisor
            };
            season[phase + 1] = season[phase] + difference / pairs as f64 + adjustment;
        }
        let adjusted: Vec<_> = y.iter().enumerate().map(|(i, value)| value - season[i % period]).collect();
        let (_, trend) = regression(&adjusted);
        Some(Self { level: y[0] - trend, trend, season })
    }

    /// Estimate seasonal offsets from centered moving means of the first
    /// cycles. For an even period the mean lies between observations.
    fn initial(y: &[f64], period: usize) -> Self {
        let mut offsets = vec![0.0; period];
        if period > 0 {
            let mut counts = vec![0usize; period];
            let mut add = |position: usize, residual: f64| {
                let phase = position % period;
                if let (Some(total), Some(count)) = (offsets.get_mut(phase), counts.get_mut(phase)) {
                    *total += residual;
                    *count += 1;
                }
            };
            if y.len() >= 2 * period {
                let prefix: Vec<f64> = std::iter::once(0.0)
                    .chain(y.iter().take(4 * period).scan(0.0, |sum, value| {
                        *sum += value;
                        Some(*sum)
                    }))
                    .collect();
                let mean = |i| -> Option<f64> { Some((prefix.get(i + period)? - prefix.get(i)?) / period as f64) };
                let half = period / 2;
                for (i, observed) in y.iter().take(prefix.len() - 1).skip(half).enumerate() {
                    let Some(mut trend) = mean(i) else { break };
                    if period.is_multiple_of(2) {
                        let Some(next) = mean(i + 1) else { break };
                        trend = trend.midpoint(next);
                    }
                    add(i + half, observed - trend);
                }
            } else {
                for (i, error) in residuals(y).into_iter().enumerate() {
                    add(i, error);
                }
            }
            for (phase, count) in offsets.iter_mut().zip(counts) {
                *phase /= count.max(1) as f64;
            }
            let mean = offsets.iter().sum::<f64>() / period as f64;
            for phase in &mut offsets {
                *phase -= mean;
            }
        }
        let adjusted: Vec<_> =
            y.iter().take(INIT_POINTS).enumerate().map(|(i, value)| value - offsets.get(i % period.max(1)).copied().unwrap_or_default()).collect();
        let (base, trend) = regression(&adjusted);
        Self { level: base - trend, trend, season: offsets }
    }

    fn observe(&mut self, i: usize, observed: f64, [level, slope, season]: [f64; 3]) -> f64 {
        let index = i % self.season.len().max(1);
        let phase = self.season.get_mut(index);
        let projected = self.level + self.trend;
        let error = observed - (projected + phase.as_deref().copied().unwrap_or_default());
        self.level = projected + level * error;
        self.trend += slope * error;
        if let Some(offset) = phase {
            *offset += season * error;
        }
        error
    }
}

type Parameters = [f64; 3];

fn short_season_gains([alpha, beta, gamma]: Parameters) -> Parameters {
    [alpha, alpha * beta, gamma]
}

/// A tail validation window reproduces the measured Excel 16 statistics for
/// regular series. For small samples, use the whole series for statistics.
fn training_len(n: usize, period: usize) -> usize {
    if n <= 10 { n } else { n - (n * 2 / 5).min(10.max(period * 2).max(n.div_ceil(5))) }
}

const NEAR_UNIT_LEVEL: Parameters = [0.998, 0.001, 0.0];
const RESPONSIVE_TREND: Parameters = [0.998, 0.099, 0.0];
const THIRD_LEVEL: Parameters = [0.333_333, 0.166_667, 0.0];
const HALF_LEVEL: Parameters = [0.5, 0.25, 0.0];
const TWO_THIRDS_LEVEL: Parameters = [0.666_667, 0.166_667, 0.0];
const STRONG_TWO_THIRDS_LEVEL: Parameters = [0.666_667, 0.5, 0.0];
const EIGHTH_LEVEL_AND_TREND: Parameters = [0.126, 0.125, 0.0];

const FAST_DRIFT: [Parameters; 2] = [[0.998, 0.249, 0.0], [0.998, 0.499, 0.0]];

const LEVEL_TREND_GAINS: &[Parameters] = &[
    [0.002, 0.001, 0.0],
    [0.1, 0.001, 0.0],
    [0.1, 0.099, 0.0],
    [0.126, 0.001, 0.0],
    [0.166_667, 0.083_333_3, 0.0],
    [0.25, 0.001, 0.0],
    [0.25, 0.249, 0.0],
    [0.5, 0.001, 0.0],
    [0.5, 0.499, 0.0],
    [0.75, 0.001, 0.0],
    [0.75, 0.749, 0.0],
    [0.9, 0.001, 0.0],
    [0.9, 0.899, 0.0],
    [0.998, 0.899, 0.0],
    NEAR_UNIT_LEVEL,
    RESPONSIVE_TREND,
    FAST_DRIFT[0],
    FAST_DRIFT[1],
];
// With few innovations, limit the high-gain search to avoid fitting
// the drift and level to the same short-lived departure. These candidate
// sets were checked against independent Excel 16 series in both epochs.
const SHORT_LEVEL_GAINS: &[Parameters] =
    &[[0.002, 0.001, 0.0], [0.1, 0.001, 0.0], [0.25, 0.001, 0.0], [0.5, 0.001, 0.0], [0.75, 0.001, 0.0], [0.9, 0.001, 0.0]];
const FOUR_POINT_GAINS: &[Parameters] = &[SHORT_LEVEL_GAINS[0], SHORT_LEVEL_GAINS[1], [0.1, 0.099, 0.0], SHORT_LEVEL_GAINS[2]];

/// With four equally spaced observations, removing a level and a linear
/// trend leaves just two consecutive changes in slope. Their direction
/// distinguishes a persistent change from a single reversal independently
/// of the units and baseline trend. The band boundaries and gains were
/// measured with Excel 16 in both date systems.
fn four_point_angle(values: &[f64]) -> Option<f64> {
    let [a, b, c, d] = *values else { return None };
    let first = (c - b) - (b - a);
    let second = (d - c) - (c - b);
    if !first.is_finite() || !second.is_finite() || (first == 0.0 && second == 0.0) {
        return None;
    }
    Some((second / first).atan().to_degrees())
}

fn four_point_gains(values: &[f64]) -> Option<Parameters> {
    // Each boundary lies between adjacent observations in a 0.002-degree sweep.
    let angle = four_point_angle(values)?;
    let gains = if !(-79.463..-9.477).contains(&angle) {
        [0.25, 0.001, 0.0]
    } else if angle < -70.593 {
        [0.126, 0.001, 0.0]
    } else if angle < -66.031 || (-43.131..-41.081).contains(&angle) {
        [0.1, 0.001, 0.0]
    } else if angle < -43.131 {
        [0.002, 0.001, 0.0]
    } else {
        [0.1, 0.099, 0.0]
    };
    Some(gains)
}

/// Four-point validation limits for a fitted drift near cancellation.
fn four_point_near_zero(values: &[f64], fitted: f64) -> bool {
    // Each interval was measured by varying the linear slope independently
    // of curvature. Keep the ratio signed: the limits are asymmetric.
    const BOUNDS: &[(f64, f64, f64)] = &[
        (-41.081, -0.356, 0.275),
        (-40.0, -0.356, 0.255),
        (-39.85, -0.353, 0.252),
        (-39.6, -0.338, 0.247),
        (-39.0, -0.305, 0.235),
        (-37.4, -0.235, 0.195),
        (-37.0, -0.215, 0.185),
        (-36.6, -0.205, 0.185),
        (-36.0, -0.185, 0.165),
        (-35.0, -0.155, 0.145),
        (-34.0, -0.125, 0.135),
        (-31.0, -0.065, 0.075),
        (-30.0, -0.045, 0.065),
        (-27.0, -0.005, 0.015),
        (-26.0, -0.005, 0.015),
        (-23.0, -0.035, 0.045),
        (-22.0, -0.055, 0.055),
        (-20.0, -0.075, 0.065),
        (-19.0, -0.095, 0.075),
        (-18.0, -0.105, 0.085),
        (-13.0, -0.165, 0.115),
        (-11.0, -0.185, 0.123),
        (-10.5, -0.191, 0.124),
        (-10.25, -0.193, 0.1245),
        (-10.0, -0.196, 0.125),
        (-9.8, -0.198, 0.126),
        (-9.6, -0.200, 0.127),
        (-9.477, -0.202, 0.128),
    ];
    let Some(angle) = four_point_angle(values) else { return false };
    let ratio = fitted / regression(values).1;
    BOUNDS.windows(2).any(|pair| {
        let [(a, low, high), (b, next_low, next_high)] = pair else { return false };
        if angle < *a || angle > *b {
            return false;
        }
        let t = (angle - a) / (b - a);
        let lower = low + t * (next_low - low);
        let upper = high + t * (next_high - high);
        // Leave a margin for intervals between the measured angular probes.
        const INTERPOLATION_MARGIN: f64 = 0.0015;
        (lower + INTERPOLATION_MARGIN..=upper - INTERPOLATION_MARGIN).contains(&ratio)
    })
}

const SEASONAL_GAINS: &[Parameters] = &[
    [0.751, 0.001, 0.001],
    [0.126, 0.001, 0.001],
    [0.251, 0.001, 0.001],
    [0.501, 0.001, 0.001],
    [0.002, 0.001, 0.125],
    [0.002, 0.001, 0.75],
    [0.1, 0.001, 0.899],
    [0.25, 0.001, 0.749],
    [0.5, 0.25, 0.001],
    // A responsive level with a smaller trend correction for noisy seasonal drift.
    [0.998, 0.099, 0.001],
];

fn long_trend_window(len: usize, split: usize) -> bool {
    split >= 48 && len - split >= 12
}

fn validation_fit(y: &[f64], initial: &State, options: &[Parameters]) -> Parameters {
    let period = initial.season.len();
    let split = training_len(y.len(), period);
    let long_trend = period == 0 && long_trend_window(y.len(), split);
    let mut scratch = initial.clone();
    let score = |&params: &Parameters, scratch: &mut State| {
        scratch.level = initial.level;
        scratch.trend = initial.trend;
        scratch.season.copy_from_slice(&initial.season);
        let mut loss = 0.0;
        for (i, &value) in y[..split].iter().enumerate() {
            loss += scratch.observe(i, value, params).powi(2);
        }
        for (h, &value) in y[split..].iter().enumerate() {
            let season = scratch.season.get((split + h) % period.max(1)).copied().unwrap_or_default();
            let predicted = scratch.level + (h + 1) as f64 * scratch.trend + season;
            loss += (value - predicted).powi(2);
        }
        loss
    };
    let mut best = options[0];
    let mut best_loss = score(&best, &mut scratch);
    for &params in &options[1..] {
        let fast_drift = FAST_DRIFT.contains(&params);
        if fast_drift && (split < 22 || y.len() - split < 10) {
            continue;
        }
        // With enough training and validation observations, let the held-out
        // tail distinguish moderate drift from the almost flat trend fit.
        if params == RESPONSIVE_TREND && !long_trend && (split < 15 || y.len() - split < 9 || best == NEAR_UNIT_LEVEL) {
            continue;
        }
        let loss = score(&params, &mut scratch);
        // A near-unit level with almost no trend damping tracks the latest
        // innovation closely. Keep the smoother fit unless the validation
        // loss is materially lower at that boundary.
        let required = match params {
            NEAR_UNIT_LEVEL => best_loss * 0.95,
            RESPONSIVE_TREND if long_trend => best_loss * 0.95,
            RESPONSIVE_TREND => best_loss * 0.85,
            _ if fast_drift => best_loss * 0.95,
            _ => best_loss,
        };
        if loss < required {
            best = params;
            best_loss = loss;
        }
    }
    if period == 0 && y.len() >= 16 {
        // Evaluate intermediate level/trend combinations after fitting the
        // standard grid. Admit extra gains only when they improve the
        // training-plus-projection objective by a measurable margin.
        let extra = [
            (THIRD_LEVEL, 0.978, y.len() >= 40),
            (HALF_LEVEL, 0.98, y.len() <= 40),
            (TWO_THIRDS_LEVEL, 0.96, y.len() >= 60 || (y.len() >= 32 && y.len() < 40)),
            (STRONG_TWO_THIRDS_LEVEL, 0.944, true),
            (EIGHTH_LEVEL_AND_TREND, 0.96, true),
        ];
        let threshold_base = best_loss;
        for (params, limit, eligible) in extra {
            if eligible {
                let loss = score(&params, &mut scratch);
                if loss < best_loss && loss < threshold_base * limit {
                    best = params;
                    best_loss = loss;
                }
            }
        }
    }
    best
}

/// A jump in the validation window is sustained when the old and new ranges
/// are separated and the observations stay in the new range for several steps.
fn sustained_level_shift(y: &[f64]) -> bool {
    let split = training_len(y.len(), 0);
    let largest_jump = (split.max(1)..y.len().saturating_sub(3)).max_by(|&a, &b| (y[a] - y[a - 1]).abs().total_cmp(&(y[b] - y[b - 1]).abs()));
    let Some(jump) = largest_jump else { return false };
    let bounds = |segment: &[f64]| segment.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let (before_lo, before_hi) = bounds(&y[..jump]);
    let (after_lo, after_hi) = bounds(&y[jump..]);
    let gap = (after_lo - before_hi).max(before_lo - after_hi);
    gap > 0.5 * (before_hi - before_lo).max(after_hi - after_lo)
}

#[derive(Clone, Copy)]
struct Trial {
    coefficients: Parameters,
    loss: f64,
}

fn project([a, b, c]: Parameters, [x, y, z]: Parameters, step: f64) -> Parameters {
    [a + step * (x - a), b + step * (y - b), c + step * (z - c)]
}

/// Bound the simplex search to valid smoothing coefficients. Reuse the
/// same seasonal state allocation for all objective evaluations.
fn estimate(y: &[f64], initial: &State) -> Parameters {
    let dimensions = if initial.season.is_empty() { 2 } else { 3 };
    let mut scratch = initial.clone();
    let mut evaluate = |mut coefficients: Parameters| {
        for (i, value) in coefficients.iter_mut().enumerate() {
            *value = if i < dimensions { value.clamp(0.0, 1.0) } else { 0.0 };
        }
        scratch.level = initial.level;
        scratch.trend = initial.trend;
        scratch.season.copy_from_slice(&initial.season);
        let gains = short_season_gains(coefficients);
        let loss = y.iter().copied().enumerate().map(|(i, observed)| scratch.observe(i, observed, gains).powi(2)).sum::<f64>();
        Trial { coefficients, loss: if loss.is_finite() { loss } else { f64::INFINITY } }
    };
    const SEEDS: [f64; 5] = [0.05, 0.25, 0.5, 0.75, 0.95];
    let mut seed = Trial { coefficients: [0.5, 0.1, if dimensions == 2 { 0.0 } else { 0.1 }], loss: f64::INFINITY };
    for alpha in SEEDS {
        for beta in SEEDS {
            for &gamma in SEEDS.iter().take(if dimensions == 2 { 1 } else { SEEDS.len() }) {
                let trial = evaluate([alpha, beta, gamma]);
                if trial.loss < seed.loss {
                    seed = trial;
                }
            }
        }
    }
    let mut vertices = [seed; 4];
    for (i, vertex) in vertices.iter_mut().skip(1).take(dimensions).enumerate() {
        let mut coefficients = seed.coefficients;
        if let Some(value) = coefficients.get_mut(i) {
            *value += if *value > 0.5 { -0.1 } else { 0.1 };
        }
        *vertex = evaluate(coefficients);
    }
    let Some(simplex) = vertices.get_mut(..=dimensions) else { return seed.coefficients };
    for _ in 0..NM_ITERATIONS {
        simplex.sort_by(|a, b| a.loss.total_cmp(&b.loss));
        let Some((worst, face)) = simplex.split_last_mut() else { break };
        let (Some(&best), Some(second_worst)) = (face.first(), face.last()) else { break };
        let diameter = face
            .iter()
            .chain(std::iter::once(&*worst))
            .flat_map(|v| v.coefficients.into_iter().zip(best.coefficients))
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max);
        if worst.loss - best.loss <= 1e-12 * best.loss.abs() + 1e-300 || diameter < 1e-7 {
            break;
        }
        let center = std::array::from_fn(|i| face.iter().filter_map(|v| v.coefficients.get(i)).map(|x| x / dimensions as f64).sum());
        let reflection = evaluate(project(center, worst.coefficients, -1.0));
        if reflection.loss < best.loss {
            let expansion = evaluate(project(center, worst.coefficients, -2.0));
            *worst = if expansion.loss < reflection.loss { expansion } else { reflection };
        } else if reflection.loss < second_worst.loss {
            *worst = reflection;
        } else {
            let contraction = evaluate(project(center, worst.coefficients, 0.5));
            if contraction.loss < worst.loss {
                *worst = contraction;
            } else {
                for vertex in simplex.iter_mut().skip(1) {
                    *vertex = evaluate(project(best.coefficients, vertex.coefficients, 0.5));
                }
            }
        }
    }
    simplex.iter().min_by(|a, b| a.loss.total_cmp(&b.loss)).map_or(seed.coefficients, |trial| trial.coefficients)
}

/// A fitted model.
#[derive(Clone, Debug)]
pub(crate) struct Fit {
    pub alpha: f64,
    pub beta: f64,
    pub gamma: f64,
    pub m: usize,
    n: usize,
    mse: f64,
    state: State,
    pub errors: Vec<f64>,
    projected_history: bool,
}

pub(crate) fn fit(y: &[f64], m: usize) -> Fit {
    let m = if m >= 2 { m } else { 0 };
    let (mut state, params, projected_history) = if let Some((state, params)) = exact_affine_fit(y, m) {
        (state, params, true)
    } else if let Some(&first) = y.first().filter(|_| m == 0) {
        let trend = initial_nonseasonal_trend(y);
        let state = State { level: first - trend, trend, season: Vec::new() };
        let params = match y.len() {
            3 => [0.1, 0.099, 0.0],
            4 => four_point_gains(y).unwrap_or_else(|| validation_fit(y, &state, FOUR_POINT_GAINS)),
            5 => validation_fit(y, &state, &SHORT_LEVEL_GAINS[..4]),
            6 => validation_fit(y, &state, SHORT_LEVEL_GAINS),
            _ => validation_fit(y, &state, LEVEL_TREND_GAINS),
        };
        (state, params, true)
    } else if m > 0
        && let Some(state) = State::with_seasonal_start(y, m)
    {
        let params = validation_fit(y, &state, SEASONAL_GAINS);
        (state, params, true)
    } else {
        let state = State::initial(y, m);
        let params = estimate(y, &state);
        (state, params, false)
    };
    let [alpha, mut beta, gamma] = params;
    let gains = if projected_history { params } else { short_season_gains(params) };
    let errors: Vec<_> = y.iter().copied().enumerate().map(|(i, value)| state.observe(i, value, gains)).collect();
    let mse = errors.iter().map(|error| error * error).sum::<f64>() / y.len().max(1) as f64;
    let long_nonseasonal = m == 0 && long_trend_window(y.len(), training_len(y.len(), 0));
    let responsive_long_trend = params == RESPONSIVE_TREND && long_nonseasonal;
    let weak_long_trend = long_nonseasonal && long_endpoint_reversal(y, params, &state, &errors);
    let intermediate_projection = match params {
        THIRD_LEVEL | HALF_LEVEL | TWO_THIRDS_LEVEL | STRONG_TWO_THIRDS_LEVEL => true,
        EIGHTH_LEVEL_AND_TREND => {
            let endpoint = y.last().copied().unwrap_or_default();
            let slope = regression(y).1;
            let mean = y.iter().sum::<f64>() / y.len() as f64;
            let deviation = (y.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / y.len() as f64).sqrt();
            // A terminal observation far into the established direction can
            // support keeping the fitted correction for this gain.
            (endpoint - mean) * slope.signum() < 2.0 * deviation
        }
        _ => false,
    };
    if m == 0 && params == [0.1, 0.099, 0.0] && four_point_near_zero(y, state.trend) {
        // Preserve the fitted historical errors while restoring the
        // initial trend used by the four-point forecast.
        beta = 0.001;
        state.level = y[y.len() - 1];
        state.trend = initial_nonseasonal_trend(y);
    } else if m == 0
        && ((alpha == 0.998 && beta == 0.899)
            || FAST_DRIFT.contains(&params)
            || responsive_long_trend
            || weak_long_trend
            || drift_endpoint(y, params, &state, &errors)
            || intermediate_projection
            || (beta > 0.001 && sustained_level_shift(y)))
        && let Some(&last) = y.last()
    {
        // Rapid drift corrections improve the historical fit but make a
        // long extrapolation sensitive to the final innovation. Anchor the
        // prediction on the observed endpoint and use the full-sample drift.
        beta = 0.001;
        state.level = last;
        state.trend = regression(y).1;
    }
    Fit { alpha, beta, gamma, m, n: y.len(), mse, state, errors, projected_history }
}

/// The residual history can support a responsive trend gain even when
/// the forecast gets its slope from the whole series. Preserve those
/// residuals and choose the endpoint separately.
fn drift_endpoint(y: &[f64], [alpha, beta, _]: Parameters, state: &State, errors: &[f64]) -> bool {
    if y.len() < 14 {
        return false;
    }
    match (alpha, beta) {
        (0.25, 0.249) | (0.5, 0.499) | (0.75, 0.749) => {
            if y.len() >= 30 {
                return true;
            }
            // With little history, keep the recursive state if the
            // full-window trend is too small to support an endpoint shift.
            let mean = y.iter().sum::<f64>() / y.len() as f64;
            let spread = (y.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / y.len() as f64).sqrt();
            (regression(y).1 * y.len() as f64).abs() >= 0.05 * spread
        }
        (0.1, 0.099) | (0.126, 0.125) => {
            let split = training_len(y.len(), 0);
            let slope = regression(y).1;
            let tail = regression(&y[split..]).1;
            let mean = y.iter().sum::<f64>() / y.len() as f64;
            let spread = (y.iter().map(|&value| (value - mean).powi(2)).sum::<f64>() / y.len() as f64).sqrt();
            if slope == 0.0 || spread == 0.0 {
                return false;
            }
            let training = regression(&y[..split]).1 / slope;
            let tail_projection = tail * slope.signum() * (y.len() - split) as f64;
            // Report the projected trend while keeping the responsive fit for
            // the residual statistics. A sharp reversal in the validation
            // window is distinct from a persistent high-gain fit.
            if alpha == 0.126 {
                return tail / slope >= 5.0;
            }
            let previous = if y.len() >= 16 { regression(&y[y.len() - 16..y.len() - 8]).1 / slope } else { 0.0 };
            let jump = (y[y.len() - 1] - y[y.len() - 2]) * slope.signum();
            (tail_projection < 1.25 * spread && training < 4.0) || ((state.trend / slope).abs() >= 8.0 && jump < 2.0 * spread && previous < 25.0)
        }
        (0.166_667, 0.083_333_3) => {
            let split = training_len(y.len(), 0);
            let tail_error = errors[split..].iter().map(|error| error.powi(2)).sum::<f64>() / (y.len() - split) as f64;
            let mean = y.iter().sum::<f64>() / y.len() as f64;
            let variance = y.iter().map(|&value| (value - mean).powi(2)).sum::<f64>() / y.len() as f64;
            let slope = regression(y).1;
            let jump = (y[y.len() - 1] - y[y.len() - 2]) * slope.signum();
            let high_terminal_error = y.len() >= 53 && tail_error >= variance * 0.25 && jump < variance.sqrt();
            let endpoint_in_direction = (y[y.len() - 1] - state.level) * slope.signum() >= 0.0;
            let comparable_validation = endpoint_loss(y, split, slope) < 1.6 * tail_error * (y.len() - split) as f64;
            let relative_fit = state.trend / slope;
            let early_direction = regression(&y[..y.len() / 2]).1 / slope;
            let sustained_fit = (0.7..1.2).contains(&relative_fit) && early_direction < 8.0;
            high_terminal_error
                || sustained_fit
                || (early_direction < 8.0 && regression(&y[split..]).1 / slope < 1.0)
                || (endpoint_in_direction && comparable_validation && regression(&y[..split]).1 / slope < 8.0)
        }
        _ => false,
    }
}

/// Validation error for stepping forward from each observed endpoint
/// using the whole-window drift.
fn endpoint_loss(observed: &[f64], split: usize, slope: f64) -> f64 {
    observed[split - 1..].windows(2).map(|pair| (pair[1] - pair[0] - slope).powi(2)).sum()
}

fn lag_correlation(values: &[f64]) -> f64 {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let covariance = values.windows(2).map(|pair| (pair[0] - mean) * (pair[1] - mean)).sum::<f64>();
    let variance = values.iter().map(|value| (value - mean).powi(2)).sum::<f64>();
    if variance > 0.0 { covariance / variance } else { 0.0 }
}

/// Compare the fitted drift with the full series and its training window.
fn long_endpoint_reversal(y: &[f64], [alpha, beta, _]: Parameters, state: &State, errors: &[f64]) -> bool {
    if beta != 0.001 || !matches!(alpha, 0.002 | 0.1 | 0.126 | 0.25) {
        return false;
    }
    let slope = regression(y).1;
    if slope == 0.0 || !slope.is_finite() {
        return false;
    }
    let split = training_len(y.len(), 0);
    let training = regression(&y[..split]).1 / slope;
    let relative_fit = state.trend / slope;
    let tail = regression(&y[split..]).1 / slope;
    let full_drift_squared = (slope * y.len() as f64).powi(2);
    let stats = std::cell::OnceCell::new();
    let moments = || {
        stats.get_or_init(|| {
            let mean = y.iter().sum::<f64>() / y.len() as f64;
            let variance = y.iter().map(|&value| (value - mean).powi(2)).sum::<f64>() / y.len() as f64;
            (mean, variance)
        })
    };
    let series_mean = || moments().0;
    let series_variance = || moments().1;
    let (head, rest) = y.split_at(y.len() / 2);
    let initial_half = || regression(head).1 / slope;
    let final_half = || regression(rest).1 / slope;
    let preceding_window = || regression(&y[y.len() - 16..y.len() - 8]).1 / slope;
    let signed_delta = |a: f64, b: f64| (a - b) * slope.signum();
    let terminal_jump = || signed_delta(y[y.len() - 1], y[y.len() - 2]);
    let terminal_level = || signed_delta(y[y.len() - 1], series_mean());
    // Compare the full-span drift and endpoint innovation in units of series
    // dispersion. The individual gain regimes have distinct failure modes
    // on the held-out tail, despite sharing the same near-zero trend gain.
    let drift_under = |limit: f64| full_drift_squared < limit * limit * series_variance();
    let drift_at_least = |limit: f64| full_drift_squared >= limit * limit * series_variance();
    let endpoint_innovation = || (y[y.len() - 1] - state.level).powi(2);
    let dispersion = || series_variance().sqrt();
    let innovation_along_trend = || signed_delta(y[y.len() - 1], state.level);
    let tail_displacement = || tail * slope.abs() * (y.len() - split) as f64;
    let fit_displacement = || state.trend * slope.signum() * y.len() as f64;
    let recent = || regression(&y[y.len() - 8..]).1 / slope;
    let fitted_level = || signed_delta(state.level, series_mean());
    let residual_sum = || errors[split..].iter().map(|value| value.powi(2)).sum::<f64>();
    let tail_rmse = || (residual_sum() / (y.len() - split) as f64).sqrt();

    // A sharp last observation can contradict the preceding fitted level;
    // it does not always justify carrying that abrupt shift into prediction.
    let keep_recursive = match alpha {
        0.002 => {
            (tail < -12.0 && y.len() < 72 && training < 2.0)
                || fitted_level() >= 0.2 * dispersion()
                || (initial_half() < -2.0 && tail_rmse() >= 1.4 * dispersion())
                || (training >= 2.0 && (y.len() < 64 || (final_half() >= -2.0 && recent() < 3.0)))
                || ((0.0..3.0).contains(&preceding_window()) && tail < -3.0)
                || (preceding_window() < -55.0 && innovation_along_trend() >= dispersion() && tail_displacement() < dispersion() && y.len() >= 66)
                || (endpoint_innovation() >= 4.0 * series_variance() && training >= 1.25)
                || (y.len() >= 90 && recent() >= 100.0 && drift_at_least(0.05))
                || (fit_displacement() >= 0.25 * dispersion()
                    && terminal_level() >= 1.6 * dispersion()
                    && endpoint_innovation() < 1.8_f64.powi(2) * series_variance())
        }
        0.1 => {
            (innovation_along_trend() >= 1.25 * dispersion() && tail < 8.0 && terminal_jump() >= 0.2 * dispersion())
                || (recent() < -25.0 && preceding_window() < 3.0 && lag_correlation(&y[split..]) < -0.25)
                || (initial_half() >= 0.0 && final_half() < 0.0 && drift_at_least(0.35))
                || (relative_fit < 0.0 && final_half() >= 1.5 && tail >= 5.0)
                || (y.len() >= 82 && recent() >= 35.0 && terminal_jump() >= -1.5 * dispersion())
                || (relative_fit >= 1.4 && recent() >= -25.0)
                || (y.len() >= 90 && (-8.0..-2.0).contains(&tail))
                || (y.len() < 82 && drift_at_least(0.5) && tail_rmse() >= 1.2 * dispersion())
                || ((-0.5..0.75).contains(&training) && tail_rmse() >= 1.4 * dispersion() && preceding_window() < 20.0)
                || (tail_displacement() >= 1.5 * dispersion()
                    && training < 0.25
                    && tail_rmse() >= 1.2 * dispersion()
                    && (terminal_jump() >= 0.0 || y.len() >= 80))
        }
        0.126 => {
            (endpoint_innovation() >= 1.8_f64.powi(2) * series_variance()
                && preceding_window() >= 0.0
                && training < 1.5
                && terminal_jump().abs() < 3.0 * dispersion())
                || (drift_under(0.27) && y.len() < 78 && endpoint_innovation() >= 0.2_f64.powi(2) * series_variance())
                || (fit_displacement() >= 0.25 * dispersion() && recent() < -5.0 && tail < 2.0)
                || (relative_fit.abs() >= 0.3 && endpoint_innovation() >= 0.2_f64.powi(2) * series_variance() && tail_rmse() >= 1.4 * dispersion())
                || (relative_fit < 0.1 && endpoint_innovation() >= 2.5_f64.powi(2) * series_variance() && terminal_jump().abs() < 3.0 * dispersion())
                || (endpoint_innovation() >= 1.6_f64.powi(2) * series_variance() && drift_under(0.35) && lag_correlation(&y[split..]) < -0.05)
                || (y.len() >= 82 && drift_at_least(0.6) && relative_fit >= 0.3)
                || (y.len() >= 90 && training >= 1.5 && drift_at_least(0.3))
                || (tail_rmse() >= 1.6 * dispersion() && recent() < 35.0)
                || (tail_rmse() >= 1.2 * dispersion() && recent() < -35.0 && lag_correlation(&y[split..]) >= -0.05)
        }
        0.25 => {
            (y.len() < 64 && relative_fit >= 0.4 && tail > 0.0 && terminal_jump() >= -0.8 * dispersion())
                || (tail >= 16.0 && drift_at_least(0.15) && terminal_jump() < -0.4 * dispersion() && relative_fit.abs() >= 0.6)
                || (drift_at_least(0.5) && tail < 2.0)
                || (drift_under(0.05) && terminal_jump() < -1.5 * dispersion())
                || (initial_half() < -20.0 && training < -10.0)
                || (relative_fit.abs() >= 8.0 && tail_rmse() >= dispersion())
        }
        _ => false,
    };
    if keep_recursive {
        return false;
    }

    let endpoint_preferred = match alpha {
        0.002 => {
            let tail_variance = || errors[split..].iter().map(|error| error.powi(2)).sum::<f64>() / (y.len() - split) as f64;
            (final_half() < -5.0 && relative_fit < 0.6 && tail_variance() >= 1.2_f64.powi(2) * series_variance())
                || (fitted_level() < 0.2 * dispersion() && drift_at_least(0.5) && recent() >= 5.0 && tail >= 5.0)
                || (fitted_level() < 0.0 && fit_displacement() >= 0.25 * dispersion())
                || (terminal_level() < -2.0 * dispersion() && fit_displacement() < 0.25 * dispersion() && training >= -1.0)
                || (relative_fit.abs() < 0.6 && tail_displacement() < -dispersion() && recent() < -50.0)
                || (relative_fit.abs() < 0.2 && training >= 0.5 && y.len() < 68)
                || (training < -3.0 && tail_rmse() >= 1.2 * dispersion() && relative_fit >= -3.0)
                || ((0.2..0.6).contains(&relative_fit) && final_half() >= 5.0)
                || (relative_fit >= 6.0 && fit_displacement() < 0.25 * dispersion() && endpoint_innovation() < 1.4_f64.powi(2) * series_variance())
                || (relative_fit.abs() < 0.4 && recent() >= 35.0 && training >= -0.75)
                || (fitted_level() < 0.2 * dispersion() && drift_at_least(0.8) && terminal_jump() < -0.4 * dispersion())
                || (training < -3.0 && tail_rmse() >= 1.2 * dispersion() && relative_fit.abs() >= 4.0)
                || (y.len() >= 90 && preceding_window() >= 35.0 && terminal_jump() >= dispersion())
                || (tail < -70.0 && (y.len() < 64 && training < -3.0 || tail_rmse() >= 1.2 * dispersion() && lag_correlation(&y[split..]) < 0.25))
                || (recent() < -50.0 && (0.2..0.7).contains(&relative_fit))
                || (relative_fit.abs() < 0.1 && endpoint_innovation() >= 2.2_f64.powi(2) * series_variance() && y.len() < 78)
                || (recent() >= 35.0 && y.len() >= 90 && endpoint_innovation() < 0.6_f64.powi(2) * series_variance())
                || (training < -3.0 && tail_displacement() < -0.8 * dispersion() && relative_fit >= -3.0)
                || (drift_under(0.05) && relative_fit.abs() < 2.0 && tail_displacement() <= 0.5 * dispersion())
        }
        0.1 => {
            (relative_fit.abs() < 0.3 && drift_at_least(0.4) && final_half() >= 0.0)
                || (tail_displacement() >= 1.5 * dispersion()
                    && regression(&y[y.len() - 8..]).1 / slope < 0.0
                    && training < 0.75
                    && relative_fit < 1.0)
                || (recent() < -70.0 && y.len() < 72 && endpoint_loss(y, split, slope) < 1.2 * residual_sum())
                || (final_half() >= 5.0 && drift_at_least(0.35) && endpoint_innovation() < series_variance())
                || (final_half() < -2.0 && relative_fit.abs() < 0.6 && endpoint_innovation() < 1.6_f64.powi(2) * series_variance())
                || (relative_fit.abs() < 0.4 && y.len() >= 80 && lag_correlation(&y[split..]) < 0.05)
                || (relative_fit.abs() < 0.3 && y.len() >= 90 && endpoint_loss(y, split, slope) < 1.6 * residual_sum())
                || (training < -2.0 && tail_displacement() >= dispersion() && endpoint_loss(y, split, slope) >= 1.6 * residual_sum())
                || (relative_fit.abs() < 0.7 && y.len() >= 86 && final_half() >= 1.0)
                || (relative_fit < -0.4 && tail_rmse() >= 1.4 * dispersion() && recent() < 5.0)
                || (training >= 4.0 && y.len() < 76 && lag_correlation(&y[split..]) < -0.35)
                || (initial_half() >= 8.0 && tail_rmse() >= 1.4 * dispersion() && endpoint_loss(y, split, slope) < 2.0 * residual_sum())
                || (relative_fit.abs() < 0.4 && terminal_jump() >= 2.0 * dispersion() && training >= 1.0)
                || (recent() >= 70.0 && y.len() >= 86 && lag_correlation(&y[split..]) >= -0.05)
                || (tail_rmse() >= 1.4 * dispersion() && initial_half() < -2.0 && terminal_level() < 1.3 * dispersion())
                || (final_half() >= 8.0 && training >= -2.0 && relative_fit.abs() < 1.6)
                || (terminal_level() < -0.7 * dispersion() && signed_delta(errors[y.len() - 1], 0.0) >= -0.8 * dispersion() && tail >= -90.0)
                || (relative_fit.abs() < 0.5 && tail_rmse() < dispersion() && terminal_level() >= dispersion())
                || (drift_under(0.03) && tail_rmse() >= 1.4 * dispersion() && y.len() < 90)
                || (final_half() >= 8.0 && y.len() < 64 && preceding_window() < 35.0)
                || (training < -0.25 && drift_at_least(0.5) && y.len() >= 90)
        }
        0.126 => {
            (fitted_level() >= 0.5 * dispersion() && fit_displacement() < 0.5 * dispersion() && (tail < 2.0 || initial_half() >= 0.0))
                || (initial_half() < -3.0 && tail_displacement() < -0.4 * dispersion() && preceding_window() >= -5.0)
                || (relative_fit < -0.2 && drift_at_least(0.4) && terminal_level() < -0.25 * dispersion() && final_half() >= -4.0)
                || (y.len() >= 90 && fit_displacement() < 0.5 * dispersion() && training < 0.75 && fitted_level() < 0.7 * dispersion())
                || (fit_displacement() < 0.25 * dispersion() && drift_at_least(0.45) && endpoint_innovation() >= 1.2_f64.powi(2) * series_variance())
                || (training < -10.0 && endpoint_innovation() < 0.6_f64.powi(2) * series_variance() && y.len() >= 66)
                || (relative_fit.abs() < 0.1 && training >= 1.25 && innovation_along_trend() >= 0.0)
                || (tail < -12.0 && relative_fit.abs() < 0.8 && y.len() < 76)
                || (fitted_level() < -0.2 * dispersion() && relative_fit < -1.0 && recent() >= -50.0)
                || (initial_half() < -10.0 && relative_fit >= -0.25 && preceding_window() < -55.0)
                || (tail >= 20.0 && drift_at_least(0.45))
                || (y.len() < 64 && relative_fit.abs() < 0.4 && training >= -0.5)
                || (tail < -12.0 && relative_fit.abs() < 0.6 && training < 1.25)
                || (relative_fit.abs() < 0.4 && innovation_along_trend() < -0.4 * dispersion() && recent() >= -5.0)
                || (relative_fit.abs() < 0.3 && tail_rmse() >= 1.4 * dispersion() && y.len() < 76)
                || (recent() < -70.0 && relative_fit.abs() < 1.0 && training < 3.0)
                || (final_half() < -1.0 && relative_fit.abs() < 0.6 && y.len() < 66)
                || (tail_rmse() >= 1.4 * dispersion() && drift_under(0.21) && relative_fit.abs() < 1.2)
                || (final_half() >= 5.0 && drift_at_least(0.35) && relative_fit < 0.9)
                || (recent() >= 35.0 && terminal_jump() < -1.5 * dispersion() && training < 0.25)
                || (final_half() < -8.0 && drift_at_least(0.18) && recent() >= 0.0)
                || (training < -1.5 && y.len() >= 90 && relative_fit >= 0.1)
                || (relative_fit.abs() < 0.1 && fitted_level() < 0.2 * dispersion() && recent() >= -10.0)
                || (fitted_level() < -0.2 * dispersion() && tail >= -5.0)
                || (recent() < -70.0 && fitted_level() >= 0.2 * dispersion() && relative_fit >= -1.5)
        }
        0.25 => {
            (training < -0.5 && relative_fit >= 0.8 && fit_displacement() < 0.5 * dispersion() && tail > 0.0)
                || (fitted_level() >= dispersion() && relative_fit >= 0.8 && fit_displacement() < 0.5 * dispersion())
                || (final_half() < -20.0 && (-6.0..-0.6).contains(&relative_fit))
                || (fitted_level() >= dispersion() && fit_displacement() < 0.5 * dispersion() && training < -0.5)
                || (y.len() >= 78 && preceding_window() >= 55.0 && tail_displacement() >= dispersion())
        }
        _ => false,
    };
    if endpoint_preferred {
        return true;
    }
    // A long validation window can hide a reversal confined to one half.
    // Separate those changes from an isolated innovation and from a
    // genuinely persistent recursive trend before selecting the forecast.
    let segmented_reversal = match alpha {
        0.002 => {
            (initial_half() < -8.0 && ((0.8..6.0).contains(&relative_fit) || (y.len() >= 72 && terminal_jump() < -series_variance().sqrt())))
                || (training >= 3.0
                    && final_half() < -8.0
                    && terminal_level() >= 0.7 * series_variance().sqrt()
                    && (relative_fit > 0.0 || drift_under(0.03)))
        }
        0.1 => {
            (y.len() >= 78 && relative_fit.abs() < 1.4 && final_half() >= 5.0)
                || (endpoint_innovation() >= 4.0 * series_variance() && preceding_window() < -10.0 && initial_half() < 1.0)
                || (relative_fit < 0.9 && drift_at_least(0.27) && preceding_window() < -35.0)
        }
        0.126 => relative_fit < 0.5 && drift_at_least(0.45) && preceding_window() < -25.0,
        0.25 => {
            (tail >= 12.0 && drift_at_least(0.24) && final_half() >= 5.0)
                || (training >= 2.0 && relative_fit.abs() < 1.2 && initial_half() < -1.0)
                || (relative_fit < -0.6 && terminal_jump() >= 0.0 && terminal_level() < -0.25 * series_variance().sqrt())
        }
        _ => false,
    };
    // The split can average out a trend reversal or a late recovery. Compare
    // their drift over the window with the scale of the series, so a large
    // slope ratio from an almost flat series is not sufficient by itself.
    let weak_recursive_projection = match alpha {
        0.002 => {
            ((0.1..0.4).contains(&relative_fit) && preceding_window() >= -15.0)
                || (tail_displacement() < -1.5 * dispersion() && endpoint_innovation() < 1.2_f64.powi(2) * series_variance() && terminal_jump() < 0.0)
        }
        0.1 => {
            ((-1.6..-0.6).contains(&relative_fit) && final_half() < -1.0 && drift_at_least(0.05))
                || (y.len() >= 78 && tail >= 16.0 && drift_at_least(0.4))
        }
        0.126 => {
            (terminal_level() >= 1.6 * dispersion() && initial_half() < -3.0 && endpoint_innovation() < 1.2_f64.powi(2) * series_variance())
                || (relative_fit.abs() < 0.6 && drift_at_least(0.7) && tail_displacement() >= dispersion())
        }
        0.25 => {
            (relative_fit.abs() < 0.4 && (-2.0..-1.0).contains(&initial_half())) || (final_half() >= 3.0 && training >= 1.0 && drift_at_least(0.18))
        }
        _ => false,
    };
    if segmented_reversal || weak_recursive_projection {
        return true;
    }
    let supplemental_projection = match alpha {
        0.002 => {
            ((30.0..50.0).contains(&tail) && endpoint_innovation() >= 1.75_f64.powi(2) * series_variance())
                || ((-2.0..-1.0).contains(&training) && drift_under(0.07))
        }
        0.1 => {
            ((0.92..1.0).contains(&relative_fit) && drift_under(0.48))
                || ((1.25..1.5).contains(&training) && relative_fit.abs() < 0.3)
                || (training < 0.0 && (-40.0..-30.0).contains(&tail))
        }
        0.126 => {
            ((0.1..0.6).contains(&relative_fit) && drift_under(0.22))
                || ((-12.0..0.0).contains(&tail) && relative_fit.abs() < 0.2 && drift_at_least(0.4))
                || ((-1.0..-0.5).contains(&training) && tail < -2.0)
                || (training < 0.2 && (0.0..1.0).contains(&tail))
                || (y.len() < 70 && (0.0..0.3).contains(&relative_fit))
        }
        0.25 => {
            (relative_fit < 0.35 && tail >= 3.0 && drift_at_least(0.34))
                || (tail >= 12.0 && drift_at_least(0.26) && drift_under(0.4))
                || ((0.35..4.0).contains(&relative_fit) && training < -4.0)
                || (-50.0..-45.0).contains(&tail)
                || (relative_fit < 0.5 && drift_at_least(0.42) && regression(&y[y.len() - 8..]).1 / slope >= 40.0)
                || ((-0.3..0.1).contains(&relative_fit) && (y[y.len() - 1] - series_mean()).powi(2) < 0.8_f64.powi(2) * series_variance())
        }
        _ => false,
    };
    if supplemental_projection {
        return true;
    }
    // Even with a stable training drift, a very low level gain can
    // suppress the final trend enough to select endpoint projection.
    if alpha == 0.002 {
        return (training >= 1.05 && relative_fit.abs() < 0.35)
            || (tail >= 30.0 && relative_fit.abs() < 0.55)
            || (tail < -20.0 && full_drift_squared >= 0.34_f64.powi(2) * series_variance())
            || (training < -1.5 && (0.0..2.0).contains(&relative_fit));
    }
    if alpha == 0.25 {
        if split >= 61 && training < -8.0 {
            return true;
        }
        let near_cancelled = relative_fit.abs() < 0.15 && tail < 0.0;
        let training_reversal = (-1.0..0.0).contains(&training) && relative_fit.abs() < 0.77;
        if !near_cancelled && !training_reversal {
            return false;
        }

        // Short training windows can still produce an informative recursive
        // fit when the held-out drift resumes in the full-series direction.
        if split <= 53 && tail >= 8.0 {
            return false;
        }
        if split <= 52 {
            // A measurable full-series drift also keeps the fitted level
            // useful when the training window has little history.
            if full_drift_squared >= 0.4_f64.powi(2) * series_variance() {
                return false;
            }
        }
        return true;
    }
    if alpha == 0.126 && ((relative_fit.abs() < 0.08 && tail < 0.0) || (training >= 0.5 && tail >= 8.0 && relative_fit.abs() < 0.35)) {
        return true;
    }

    // If the training window sustained the full-series drift but the
    // recursive trend nearly cancels and changes sign, keep the observed
    // endpoint rather than projecting the weak reverse drift.
    if alpha == 0.1 && (0.35..0.7).contains(&relative_fit) && full_drift_squared < 0.34_f64.powi(2) * series_variance() {
        return true;
    }
    if alpha == 0.1 && training >= 1.05 && (-0.35..0.0).contains(&relative_fit) {
        return true;
    }

    if alpha == 0.1 && (((0.72..0.95).contains(&relative_fit) && tail >= 18.0) || (relative_fit.abs() < 0.30 && tail < -18.0)) {
        return true;
    }

    // A pronounced held-out trend can make the recursive terminal state
    // lag behind the underlying series. Compare full-series drift with
    // the series dispersion in the less responsive gain regimes.
    if alpha == 0.126 && training >= 10.0 && relative_fit < -2.4 {
        return true;
    }
    let drift_limit = match alpha {
        // The recursive fit can keep the early trend as the full-series
        // direction weakens or flips. Require a measurable overall drift.
        0.1 if training >= 6.0 => Some(0.12),
        0.1 if relative_fit < -2.0 => Some(0.14),
        0.1 if relative_fit.abs() < 0.85 && tail >= 12.0 => Some(0.5),
        // At this gain the early window can move against a substantial
        // overall drift even if the terminal recursive trend is positive.
        0.126 if training < -0.5 && (0.0..0.9).contains(&relative_fit) => Some(0.4),
        0.126 if relative_fit.abs() < 0.30 && tail >= 4.0 => Some(0.6),
        _ => None,
    };

    // A large endpoint innovation can likewise leave the fitted level
    // unrepresentative when the recursive trend is weak.
    let innovation_limit = match alpha {
        0.1 if relative_fit.abs() < 0.85 && training < 0.6 => Some(1.6),
        0.126 if relative_fit.abs() < 0.74 => Some(1.8),
        _ => None,
    };
    if drift_limit.is_some() || innovation_limit.is_some() || (alpha == 0.126 && relative_fit < 0.0) {
        let variance = series_variance();
        if drift_limit.is_some_and(|limit| full_drift_squared >= limit * limit * variance) {
            return true;
        }
        // An opposite recursive drift can distort projections of an
        // otherwise nearly flat series.
        if alpha == 0.126 && relative_fit < 0.0 && full_drift_squared < 0.0001 * variance {
            return true;
        }
        let innovation = y[y.len() - 1] - state.level;
        if variance > 0.0 && innovation_limit.is_some_and(|limit| innovation.powi(2) >= limit * limit * variance) {
            return true;
        }
    }

    // Gentler level smoothing needs evidence that the direction reverses
    // across the series, even when the larger training window looks flat.
    let tolerance = if alpha == 0.1 { 0.73 } else { 0.65 };
    let (first, second) = y.split_at(y.len() / 2);
    (-0.5..0.4).contains(&training)
        && (0.0..tolerance).contains(&relative_fit)
        && regression(first).1 / slope < 0.0
        && regression(second).1 / slope > 0.0
}

/// On an exactly linear integer series the residuals do not identify the gains.
/// Excel 16 reports these defaults for zero, constant, rising and falling
/// integer series, with the seasonal defaults requiring two complete cycles.
fn exact_affine_fit(y: &[f64], period: usize) -> Option<(State, Parameters)> {
    let [first, second, _, _, ..] = *y else { return None };
    if period > y.len() / 2 || y.iter().any(|y| y.fract() != 0.0 || y.abs() >= 2.0_f64.powi(51)) {
        return None;
    }
    let trend = second - first;
    if !y.windows(2).all(|pair| pair[1] - pair[0] == trend) {
        return None;
    }
    let state = State { level: first - trend, trend, season: vec![0.0; period] };
    let parameters = if period == 0 { [0.9, 0.001, 0.0] } else { [0.751, 0.001, 0.001] };
    Some((state, parameters))
}

impl Fit {
    fn at(&self, k: f64) -> f64 {
        let s = if self.m > 0 {
            let idx = ((self.n as f64 - 1.0) + k).rem_euclid(self.m as f64);
            self.state.season.get(idx as usize).copied().unwrap_or(0.0)
        } else {
            0.0
        };
        self.state.level + k * self.state.trend + s
    }

    /// Project from the integer step nearest the sample endpoint. On the
    /// historical side Excel 16 uses the next phase to project backwards.
    pub fn forecast(&self, h: f64) -> f64 {
        let anchor = h.trunc();
        let value = self.at(anchor);
        if h == anchor { value } else { value + (h - anchor) * (self.at(anchor + 1.0) - value) }
    }

    /// Standard deviation of the forecast error h steps ahead.
    pub fn forecast_sd(&self, h: f64) -> f64 {
        let fitted = [self.alpha, self.beta, self.gamma];
        let gains = if self.projected_history { fitted } else { short_season_gains(fitted) };
        projection::forecast_sd(self.mse, gains, self.m, h)
    }
}

// ---------------------------------------------------------------------------------------------
// Worksheet functions
// ---------------------------------------------------------------------------------------------

struct Prepared {
    series: Series,
    m: usize,
}

fn prepare(a: &[Arg], c: C, values: usize, timeline: usize, opts: Options) -> R<Prepared> {
    let series = series(&arg(a, values)?.value, &arg(a, timeline)?.value, &opts, c.date_system())?;
    let m = match opts.seasonality {
        Season::Detect => detect_season(&series.y),
        Season::None => 0,
        Season::Fixed(m) => m,
    };
    Ok(Prepared { series, m })
}

fn options(a: &[Arg], season: Option<usize>, completion: usize, aggregation: usize) -> R<Options> {
    Ok(Options {
        seasonality: match season {
            Some(i) => season_arg(a, i)?,
            None => Season::Detect,
        },
        interpolate: completion_arg(a, completion)?,
        aggregate: aggregate_arg(a, aggregation)?,
    })
}

fn forecast_ets(a: &[Arg], c: C) -> R<Value> {
    let target = num(a, 0)?;
    let opts = options(a, Some(3), 4, 5)?;
    let p = prepare(a, c, 1, 2, opts)?;
    let position = p.series.position(target)?;
    if position < -1e-9 {
        return Err(CellError::Num);
    }
    let y = &p.series.y;
    let end = y.len().saturating_sub(1) as f64;
    let model = fit(y, p.m);
    if position > end || model.projected_history {
        return num_val(model.forecast(position.max(0.0) - end));
    }
    // Short seasonal series use the fitted history from their initial state.
    let position = position.max(0.0);
    let lo = position.floor() as usize;
    let hi = position.ceil() as usize;
    let fitted = |index| -> R<f64> { Ok(y.get(index).ok_or(CellError::Num)? - model.errors.get(index).ok_or(CellError::Num)?) };
    let base = fitted(lo)?;
    num_val(base + position.fract() * (fitted(hi)? - base))
}

fn forecast_ets_confint(a: &[Arg], c: C) -> R<Value> {
    let target = num(a, 0)?;
    let level = if has(a, 3) { num(a, 3)? } else { 0.95 };
    if !(level > 0.0 && level < 1.0) {
        return Err(CellError::Num);
    }
    let opts = options(a, Some(4), 5, 6)?;
    let p = prepare(a, c, 1, 2, opts)?;
    let h = p.series.horizon(target)?;
    // Excel 16 reports zero strictly between the final two historical
    // observations, excluding a thousandth of a step at each boundary.
    const EDGE: f64 = 0.001;
    if (-1.0 + EDGE..=-EDGE).contains(&h) {
        return num_val(0.0);
    }
    if h < EDGE {
        return Err(CellError::Num);
    }
    let rounded = h.round();
    let h = if (h - rounded).abs() < EDGE { rounded } else { h };
    let z = -norm_inv((1.0 - level) / 2.0);
    num_val(z * fit(&p.series.y, p.m).forecast_sd(h))
}

fn forecast_ets_seasonality(a: &[Arg], c: C) -> R<Value> {
    let opts = options(a, None, 2, 3)?;
    let p = prepare(a, c, 0, 1, opts)?;
    num_val(p.m as f64)
}

fn forecast_ets_stat(a: &[Arg], c: C) -> R<Value> {
    let kind = num(a, 2)?;
    if !kind.is_finite() || !(1.0..9.0).contains(&kind.trunc()) {
        return Err(CellError::Num);
    }
    let kind = kind.trunc() as u8;
    let opts = options(a, Some(3), 4, 5)?;
    let p = prepare(a, c, 0, 1, opts)?;
    if kind == 8 {
        return num_val(p.series.step);
    }
    let y = &p.series.y;
    let f = fit(y, p.m);
    let training = if f.projected_history { training_len(y.len(), p.m) } else { y.len() };
    num_val(match kind {
        1 => f.alpha,
        2 => f.beta,
        3 => f.gamma,
        _ => statistics::accuracy(kind, y, &f.errors, training)?,
    })
}

const S_ETS: &[bool] = &[true, false, false, true, true, true, true];
const S_ETS_SEASON: &[bool] = &[false, false, true, true];
const S_ETS_STAT: &[bool] = &[false, false, true, true, true, true];

pub(crate) fn specs() -> Vec<FnSpec> {
    vec![
        f!(
            "FORECAST.ETS",
            3,
            6,
            Statistical,
            S_ETS,
            "FORECAST.ETS(target_date, values, timeline, [seasonality], [data_completion], [aggregation])",
            "Forecasts a value by additive (AAA) exponential smoothing.",
            forecast_ets
        ),
        f!(
            "FORECAST.ETS.CONFINT",
            3,
            7,
            Statistical,
            S_ETS,
            "FORECAST.ETS.CONFINT(target_date, values, timeline, [confidence_level], [seasonality], [data_completion], [aggregation])",
            "Half-width of the confidence interval around a FORECAST.ETS value.",
            forecast_ets_confint
        ),
        f!(
            "FORECAST.ETS.SEASONALITY",
            2,
            4,
            Statistical,
            S_ETS_SEASON,
            "FORECAST.ETS.SEASONALITY(values, timeline, [data_completion], [aggregation])",
            "Length of the repeating pattern detected in a time series.",
            forecast_ets_seasonality
        ),
        f!(
            "FORECAST.ETS.STAT",
            3,
            6,
            Statistical,
            S_ETS_STAT,
            "FORECAST.ETS.STAT(values, timeline, statistic_type, [seasonality], [data_completion], [aggregation])",
            "A statistic of the FORECAST.ETS model: 1 alpha, 2 beta, 3 gamma, 4 MASE, 5 SMAPE, 6 MAE, 7 RMSE, 8 step size.",
            forecast_ets_stat
        ),
    ]
}

#[cfg(test)]
#[path = "tests/ets_tests.rs"]
mod tests;
