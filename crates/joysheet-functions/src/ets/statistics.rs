//! Error statistics for the fitted observations or the held-out sample.

use joysheet_core::CellError;

use crate::util::R;

fn mean(values: impl Iterator<Item = f64>, count: usize) -> f64 {
    // Divide each contribution before accumulating so a finite mean need not
    // have a representable sum, and compensate for contributions of unequal size.
    let count = count.max(1) as f64;
    let (mut total, mut correction) = (0.0, 0.0);
    for value in values {
        let part = value / count - correction;
        let next = total + part;
        correction = (next - total) - part;
        total = next;
    }
    total
}

pub(super) fn accuracy(kind: u8, observed: &[f64], errors: &[f64], training: usize) -> R<f64> {
    let start = if training == observed.len() { 0 } else { training };
    let actual = &observed[start..];
    let residuals = &errors[start..];
    match kind {
        4 => {
            let naive = mean(observed[..training].windows(2).map(|pair| (pair[1] - pair[0]).abs()), training.saturating_sub(1));
            if naive == 0.0 {
                return Err(CellError::Div0);
            }
            Ok(mean(residuals.iter().map(|value| value.abs()), residuals.len()) / naive)
        }
        5 => Ok(mean(
            actual.iter().zip(residuals).map(|(&value, &error)| {
                let fitted = value - error;
                let magnitude = value.abs().max(fitted.abs());
                if magnitude == 0.0 {
                    return 0.0;
                }
                2.0 * (error.abs() / magnitude) / (value.abs() / magnitude + fitted.abs() / magnitude)
            }),
            residuals.len(),
        )),
        6 => Ok(mean(residuals.iter().map(|value| value.abs()), residuals.len())),
        7 => {
            let scale = residuals.iter().map(|value| value.abs()).fold(0.0, f64::max);
            if scale == 0.0 {
                return Ok(scale);
            }
            let square_mean = mean(residuals.iter().map(|value| (value / scale).powi(2)), residuals.len());
            Ok(scale * square_mean.sqrt())
        }
        _ => Err(CellError::Num),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_statistics_keep_the_sample_and_avoid_overflow() {
        let observed = [1.0, 2.0, 3.0, 1e250, 1e250];
        let errors = [0.0, 0.0, 0.0, 1e250, 1e250];
        assert_eq!(accuracy(4, &observed, &errors, 3), Ok(1e250));
        assert_eq!(accuracy(5, &observed, &errors, 3), Ok(2.0));
        assert_eq!(accuracy(6, &observed, &errors, 3), Ok(1e250));
        assert_eq!(accuracy(7, &observed, &errors, 3), Ok(1e250));
        assert_eq!(accuracy(7, &[0.0], &[0.0], 1), Ok(0.0));
        assert_eq!(accuracy(4, &[0.0], &[0.0], 1), Err(CellError::Div0));
    }
}
