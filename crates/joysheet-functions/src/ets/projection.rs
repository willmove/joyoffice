//! Forecast uncertainty from the innovations of the additive ETS model.

use super::Parameters;

/// The response to a single innovation is linear in its age, with a seasonal
/// increment on complete periods. Sum the squared responses without walking
/// the forecast horizon, which can be much longer than the training series.
pub(super) fn forecast_sd(mse: f64, [level, slope, seasonal]: Parameters, period: usize, horizon: f64) -> f64 {
    if horizon <= 1.0 {
        return mse.sqrt() * horizon.max(0.0).sqrt();
    }
    if mse == 0.0 {
        return 0.0;
    }

    let complete = horizon.floor() - 1.0;
    let middle = (complete + 1.0) * 0.5;
    let mean_weight = level + slope * middle;
    let mut variance = 1.0 + complete * mean_weight * mean_weight;
    if complete > 1.0 && slope != 0.0 {
        // The squared distances from the midpoint of 1..=complete.
        variance += complete * ((complete - 1.0) * (complete + 1.0) / 12.0) * slope * slope;
    }
    if period > 0 && seasonal != 0.0 {
        let period = period as f64;
        let cycles = (complete / period).floor();
        let seasonal_middle = period * ((cycles + 1.0) * 0.5);
        variance += cycles * seasonal * (2.0 * (level + slope * seasonal_middle) + seasonal);
    }
    let fraction = horizon.fract();
    if fraction > 0.0 {
        let age = complete + 1.0;
        let phase = if period > 0 && age % period as f64 == 0.0 { seasonal } else { 0.0 };
        let weight = level + slope * age + phase;
        variance += fraction * weight * weight;
    }
    mse.sqrt() * variance.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variance_matches_each_innovation_on_fractional_horizons() {
        let [level, slope, seasonal] = [0.4, 0.08, 0.16];
        for period in [0, 3, 12] {
            for complete in 1..36 {
                let expected = (1..complete)
                    .map(|age| {
                        let gain = if period > 0 && age % period == 0 { seasonal } else { 0.0 };
                        (level + slope * age as f64 + gain).powi(2)
                    })
                    .sum::<f64>();
                let phase = if period > 0 && complete % period == 0 { seasonal } else { 0.0 };
                let next = (level + slope * complete as f64 + phase).powi(2);
                let reference = (4.0 * (1.0 + expected + 0.25 * next)).sqrt();
                let actual = forecast_sd(4.0, [level, slope, seasonal], period, complete as f64 + 0.25);
                assert!((actual - reference).abs() < 1e-12);
            }
        }
        assert_eq!(forecast_sd(0.0, [0.4, 0.08, 0.16], 12, 1e250), 0.0);
    }
}
