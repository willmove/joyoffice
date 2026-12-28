//! Excel for Mac approximation profile. Keep finite decimal coefficients and
//! distinct J/Y amplitudes: replacing them by higher precision equivalents
//! changes the cached results, including products such as I_n K_(n+1).
//! See the native probes in docs/joysheet/validation/20261228-excel-mac.md.
//! Recurrences: DLMF 10.6, 10.29; I/K polynomials: A&S 9.8.1–9.8.8.

use super::{RESCALE_INV, RESCALE_LIMIT};

fn polynomial(x: f64, coefficients: &[f64]) -> f64 {
    coefficients.iter().rev().fold(0.0, |sum, &c| sum * x + c)
}

// Rational functions at small x, followed by the oscillatory expansion
// in powers of 8/x. The phase and scale constants are rounded on purpose.
fn cylindrical(x: f64, first: bool, y: bool) -> f64 {
    #[expect(clippy::approx_constant, reason = "Excel truncates 2/π at nine decimal places")]
    const SCALE: f64 = 0.636619772;
    if x < 8.0 {
        let q = x * x;
        let (j, regular) = if first {
            (
                x * polynomial(q, &[72362614232.0, -7895059235.0, 242396853.1, -2972611.439, 15704.48260, -30.16036606])
                    / polynomial(q, &[144725228442.0, 2300535178.0, 18583304.74, 99447.43394, 376.9991397, 1.0]),
                x * polynomial(q, &[-0.4900604943e13, 0.1275274390e13, -0.5153438139e11, 0.7349264551e9, -0.4237922726e7, 0.8511937935e4])
                    / polynomial(q, &[0.2499580570e14, 0.4244419664e12, 0.3733650367e10, 0.2245904002e8, 0.1020426050e6, 0.3549632885e3, 1.0]),
            )
        } else {
            (
                polynomial(q, &[57568490574.0, -13362590354.0, 651619640.7, -11214424.18, 77392.33017, -184.9052456])
                    / polynomial(q, &[57568490411.0, 1029532985.0, 9494680.718, 59272.64853, 267.8532712, 1.0]),
                polynomial(q, &[-2957821389.0, 7062834065.0, -512359803.6, 10879881.29, -86327.92757, 228.4622733])
                    / polynomial(q, &[40076544269.0, 745249964.8, 7189466.438, 47447.26470, 226.1030244, 1.0]),
            )
        };
        if !y {
            return j;
        }
        return regular + SCALE * (j * x.ln() - if first { x.recip() } else { 0.0 });
    }
    let z = 8.0 / x;
    let q = z * z;
    let (angle, even, odd) = if first {
        let p = if y {
            polynomial(q, &[1.0, 0.00183105, -3.516396496e-5, 2.457520174e-6, -2.40337019e-7])
        } else {
            // Excel's J1 amplitude repeats the quadratic coefficient.
            polynomial(q, &[1.0, 0.00183105, -3.516396496e-5, -3.516396496e-5, 2.457520174e-6, -2.40337019e-7])
        };
        (x - 2.356194491, p, polynomial(q, &[0.04687499995, -0.0002002690873, 8.449199096e-6, -8.8228987e-7, 1.05787412e-7]))
    } else {
        let p1 = if y { -0.001098628627 } else { -0.001098628267 };
        let q4 = if y { -9.34945152e-8 } else { -9.34935152e-8 };
        (
            x - 0.785398164,
            polynomial(q, &[1.0, p1, 2.734510407e-5, -2.073370639e-6, 2.093887211e-7]),
            polynomial(q, &[-0.01562499995, 0.0001430488765, -6.911147651e-6, 7.621095161e-7, q4]),
        )
    };
    let (sin, cos) = angle.sin_cos();
    let amplitude = if y { even * sin + z * odd * cos } else { even * cos - z * odd * sin };
    (SCALE / x).sqrt() * amplitude
}

fn i_seed(x: f64, first: bool) -> f64 {
    if x < 3.75 {
        let q = (x / 3.75).powi(2);
        if first {
            x * polynomial(q, &[0.5, 0.87890594, 0.51498869, 0.15084934, 0.02658733, 0.00301532, 0.00032411])
        } else {
            polynomial(q, &[1.0, 3.5156229, 3.0899424, 1.2067492, 0.2659732, 0.0360768, 0.0045813])
        }
    } else {
        let q = 3.75 / x;
        let p = if first {
            polynomial(q, &[0.39894228, -0.03988024, -0.00362018, 0.00163801, -0.01031555, 0.02282967, -0.02895312, 0.01787654, -0.00420059])
        } else {
            polynomial(q, &[0.39894228, 0.01328592, 0.00225319, -0.00157565, 0.00916281, -0.02057706, 0.02635537, -0.01647633, 0.00392377])
        };
        x.exp() / x.sqrt() * p
    }
}

#[expect(clippy::approx_constant, reason = "A&S 9.8.5 uses an eight-place approximation to Euler's constant")]
fn k_seed(x: f64, first: bool) -> f64 {
    if x <= 2.0 {
        let q = x * x / 4.0;
        let log_term = i_seed(x, first) * (x / 2.0).ln();
        if first {
            polynomial(q, &[1.0, 0.15443144, -0.67278579, -0.18156897, -0.01919402, -0.00110404, -0.00004686]) / x + log_term
        } else {
            polynomial(q, &[-0.57721566, 0.42278420, 0.23069756, 0.03488590, 0.00262698, 0.00010750, 0.00000740]) - log_term
        }
    } else {
        let q = 2.0 / x;
        let p = if first {
            polynomial(q, &[1.25331414, 0.23498619, -0.03655620, 0.01504268, -0.00780353, 0.00325614, -0.00068245])
        } else {
            polynomial(q, &[1.25331414, -0.07832358, 0.02189568, -0.01062446, 0.00587872, -0.00251540, 0.00053208])
        };
        (-x).exp() / x.sqrt() * p
    }
}

fn upward(n: u32, x: f64, seed: impl Fn(bool) -> f64, modified: bool) -> f64 {
    if n < 2 {
        return seed(n == 1);
    }
    let (mut previous, mut value) = (seed(false), seed(true));
    for order in 1..n {
        let multiplier = 2.0 * f64::from(order) / x;
        (previous, value) = (value, multiplier * value + if modified { previous } else { -previous });
        if !value.is_finite() {
            break;
        }
    }
    value
}

// Downward Miller recurrence. Normalize by I0 for I, or J0 + 2 Σ J_(2k)
// for J. Scale the saved term and the running sum along with both seeds.
fn downward(n: u32, x: f64, modified: bool) -> f64 {
    let depth = n + (40.0 * f64::from(n)).sqrt() as u32;
    let start = if modified { 2 * depth } else { depth & !1 };
    let (mut next, mut value) = (0.0, 1.0);
    let (mut saved, mut even_sum) = (0.0, 0.0);
    for order in (1..=start).rev() {
        if order == n {
            saved = value;
        }
        let multiplier = 2.0 * f64::from(order) / x;
        (next, value) = (value, multiplier * value + if modified { next } else { -next });
        if value.abs() > RESCALE_LIMIT {
            next *= RESCALE_INV;
            value *= RESCALE_INV;
            saved *= RESCALE_INV;
            even_sum *= RESCALE_INV;
        }
        if order % 2 == 1 {
            even_sum += value;
        }
    }
    if modified { i_seed(x, false) * (saved / value) } else { saved / (2.0 * even_sum - value) }
}

pub(super) fn j_or_i(n: u32, x: f64, modified: bool) -> f64 {
    let magnitude = x.abs();
    let result = if n < 2 {
        if modified { i_seed(magnitude, n == 1) } else { cylindrical(magnitude, n == 1, false) }
    } else if modified || magnitude <= f64::from(n) {
        downward(n, magnitude, modified)
    } else {
        upward(n, magnitude, |first| cylindrical(magnitude, first, false), false)
    };
    if x < 0.0 && n % 2 == 1 { -result } else { result }
}

pub(super) fn y(n: u32, x: f64) -> f64 {
    upward(n, x, |first| cylindrical(x, first, true), false)
}

pub(super) fn k(n: u32, x: f64) -> f64 {
    upward(n, x, |first| k_seed(x, first), true)
}
