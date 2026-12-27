//! Coupon calendars determine accrual before settlement. Security pricing sums
//! the remaining cash flows on that calendar, then deducts accrued interest.
use super::day_count::{basis_arg, coup_daybs, coup_days, coup_daysnc, coupons, date, day_count, freq_arg, shift_months, year_basis, year_frac, ymd};
use super::tvm::annuity;
use super::*;

// ---------------------------------------------------------------------------------------------
// Securities
// ---------------------------------------------------------------------------------------------

/// For US 30/360 ACCRINT applies the end-of-month adjustment to the 31st
/// before promoting the last day of February to the 30th.
fn accrint_days(sys: DateSystem, from: f64, to: f64, basis: u32) -> R<f64> {
    let days = day_count(sys, from, to, basis)?;
    if basis == 0 && ymd(sys, to)?.2 == 31 {
        let (year, month, day) = ymd(sys, from)?;
        if month == 2 && day == days_in_month(year, month) {
            return Ok(days + 1.0);
        }
    }
    Ok(days)
}

/// Coupon dates advance from the last computed date. A non-month-end schedule
/// may therefore keep February's shorter day even in May or August. At most
/// two years cover every coupon month and a non-leap February.
fn accrint_coupon(sys: DateSystem, mut anchor: (i32, u32, u32), step: i64, eom: bool, periods: i64) -> R<f64> {
    let mut months = periods * step;
    let delta = periods.signum() * step;
    if !eom {
        for _ in 0..periods.abs().min(24 / step) {
            if anchor.2 <= 28 {
                break;
            }
            anchor = ymd(sys, shift_months(sys, anchor, delta, false)?)?;
            months -= delta;
        }
    }
    shift_months(sys, anchor, months, eom)
}

fn accrint_issue_length(sys: DateSystem, left: f64, right: f64, freq: f64, basis: u32) -> R<f64> {
    match basis {
        // US 30/360 and actual/360 use the same normalising period. Both
        // endpoints are adjusted, including a last day in February.
        0 | 2 => {
            let serial360 = |date| -> R<i32> {
                let (y, m, d) = ymd(sys, date)?;
                let day = if m == 2 && d == days_in_month(y, m) { 30 } else { d.min(30) };
                Ok(y * 360 + m as i32 * 30 + day as i32)
            };
            Ok(f64::from(serial360(right)? - serial360(left)?))
        }
        4 => day_count(sys, left, right, basis),
        _ => Ok(normal_length(left, right, freq, basis)),
    }
}

pub(super) fn accrint(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let sys = c.date_system();
    let (issue, first, settle, rate) = (date(a, 0)?, date(a, 1)?, date(a, 2)?, num(a, 3)?);
    let par = if has(a, 4) { num(a, 4)? } else { 1000.0 };
    let freq = freq_arg(a, 5)?;
    let basis = basis_arg(a, 6)?;
    let calc_method = opt_bool(a, 7, true)?;
    if issue < 1.0 || first < 1.0 || issue >= settle || rate <= 0.0 || par <= 0.0 {
        return Err(CellError::Num);
    }
    let anchor = ymd(sys, first)?;
    let eom = anchor.2 == days_in_month(anchor.0, anchor.1);
    let step = (12.0 / freq) as i64;
    let cd = |j| accrint_coupon(sys, anchor, step, eom, j);
    let period_index = |from: (i32, u32, u32), to: (i32, u32, u32)| (i64::from(to.0 - from.0) * 12 + i64::from(to.1) - i64::from(from.1)) / step;
    // FALSE keeps the period ending at first as reference even when settlement
    // is later. TRUE advances only past coupons strictly before settlement.
    let start = if calc_method && settle > first {
        let index = period_index(anchor, ymd(sys, settle)?);
        let candidate = cd(index)?;
        if candidate >= settle { cd(index - 1)? } else { candidate }
    } else {
        cd(-1)?
    };
    let denominator = match basis {
        1 => first - cd(-1)?,
        3 => 365.0 / freq,
        _ => 360.0 / freq,
    };
    let mut sum = accrint_days(sys, start.max(issue), settle, basis)? / denominator;
    if issue < start {
        // The partial issue period always counts. Only TRUE includes whole
        // coupons before the reference period. Count them in constant time.
        let reference = ymd(sys, start)?;
        let previous = |n: i64| accrint_coupon(sys, reference, step, eom, -n);
        let mut whole = period_index(ymd(sys, issue)?, reference);
        let mut right = previous(whole)?;
        if right < issue {
            whole -= 1;
            right = previous(whole)?;
        }
        if right > issue {
            let left = previous(whole + 1)?;
            sum += accrint_days(sys, issue, right, basis)? / accrint_issue_length(sys, left, right, freq, basis)?;
        }
        if calc_method {
            sum += whole as f64;
        }
    }
    num_val(par * rate / freq * sum)
}

pub(super) fn accrintm(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (issue, settle, rate) = (date(a, 0)?, date(a, 1)?, num(a, 2)?);
    let par = if has(a, 3) { num(a, 3)? } else { 1000.0 };
    let basis = basis_arg(a, 4)?;
    if issue >= settle || rate <= 0.0 || par <= 0.0 {
        return Err(CellError::Num);
    }
    num_val(par * rate * year_frac(c.date_system(), issue, settle, basis)?)
}

/// settlement, maturity, value, value, [basis] for discount securities.
fn disc_args(a: &[Arg]) -> R<(f64, f64, f64, f64, u32)> {
    let (s, m, x, y, b) = (date(a, 0)?, date(a, 1)?, num(a, 2)?, num(a, 3)?, basis_arg(a, 4)?);
    if s >= m || x <= 0.0 || y <= 0.0 {
        return Err(CellError::Num);
    }
    Ok((s, m, x, y, b))
}

fn disc_frac(sys: DateSystem, s: f64, m: f64, b: u32) -> R<f64> {
    Ok(day_count(sys, s, m, b)? / year_basis(sys, b, s)?)
}

pub(super) fn disc(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (s, m, pr, red, b) = disc_args(a)?;
    num_val((red - pr) / red / disc_frac(c.date_system(), s, m, b)?)
}

pub(super) fn pricedisc(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (s, m, d, red, b) = disc_args(a)?;
    num_val(red - d * red * disc_frac(c.date_system(), s, m, b)?)
}

pub(super) fn yielddisc(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (s, m, pr, red, b) = disc_args(a)?;
    num_val((red - pr) / pr / disc_frac(c.date_system(), s, m, b)?)
}

pub(super) fn intrate(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (s, m, inv, red, b) = disc_args(a)?;
    num_val((red - inv) / inv / disc_frac(c.date_system(), s, m, b)?)
}

pub(super) fn received(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (s, m, inv, d, b) = disc_args(a)?;
    let denom = 1.0 - d * disc_frac(c.date_system(), s, m, b)?;
    if denom <= 0.0 {
        return Err(CellError::Num);
    }
    num_val(inv / denom)
}

fn tbill_args(a: &[Arg], sys: DateSystem) -> R<(f64, f64)> {
    let (s, m, x) = (date(a, 0)?, date(a, 1)?, num(a, 2)?);
    if s >= m || x <= 0.0 {
        return Err(CellError::Num);
    }
    // At most one year after settlement.
    let (y, mo, d) = ymd(sys, s)?;
    let limit = shift_months(sys, (y, mo, d), 12, false)?;
    if m > limit {
        return Err(CellError::Num);
    }
    Ok((m - s, x))
}

pub(super) fn tbillprice(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (dsm, d) = tbill_args(a, c.date_system())?;
    let p = 100.0 * (1.0 - d * dsm / 360.0);
    if p <= 0.0 {
        return Err(CellError::Num);
    }
    num_val(p)
}

pub(super) fn tbillyield(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (dsm, pr) = tbill_args(a, c.date_system())?;
    num_val((100.0 - pr) / pr * 360.0 / dsm)
}

pub(super) fn tbilleq(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (dsm, d) = tbill_args(a, c.date_system())?;
    if dsm <= 182.0 {
        return num_val(365.0 * d / (360.0 - d * dsm));
    }
    let discount = d * dsm / 360.0;
    if discount >= 1.0 {
        return Err(CellError::Num);
    }
    // Rationalize the positive quadratic root. Computing 100/price - 1
    // and then subtracting t from the square root loses near-par yields.
    let premium = discount / (1.0 - discount);
    let t = dsm / 365.0;
    let disc = t * t + (2.0 * t - 1.0) * premium;
    num_val(2.0 * premium / (disc.sqrt() + t))
}

/// settlement, maturity, issue, rate, value, [basis].
fn mat_terms(a: &[Arg], sys: DateSystem) -> R<(f64, f64, f64, f64, f64)> {
    let (s, m, issue, rate, x, b) = (date(a, 0)?, date(a, 1)?, date(a, 2)?, num(a, 3)?, num(a, 4)?, basis_arg(a, 5)?);
    if s >= m || issue >= s || rate < 0.0 || x < 0.0 {
        return Err(CellError::Num);
    }
    let denominator = year_basis(sys, b, issue)?;
    let dim = day_count(sys, issue, m, b)? / denominator;
    let dsm = day_count(sys, s, m, b)? / denominator;
    let ai = day_count(sys, issue, s, b)? / denominator;
    Ok((dim, dsm, ai, rate, x))
}

pub(super) fn pricemat(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (dim, dsm, ai, rate, yld) = mat_terms(a, c.date_system())?;
    num_val((100.0 + dim * rate * 100.0) / (1.0 + dsm * yld) - ai * rate * 100.0)
}

pub(super) fn yieldmat(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (dim, dsm, ai, rate, pr) = mat_terms(a, c.date_system())?;
    if pr <= 0.0 || dsm == 0.0 {
        return Err(CellError::Num);
    }
    let base = pr / 100.0 + ai * rate;
    num_val(((1.0 + dim * rate) - base) / base / dsm)
}

struct Bond {
    coupons: f64,
    accrued: f64,
    next: f64,
    freq: f64,
}

fn bond(sys: DateSystem, settle: f64, mat: f64, freq: f64, basis: u32) -> R<Bond> {
    let c = coupons(sys, settle, mat, freq)?;
    let e = coup_days(&c, freq, basis);
    let a = coup_daybs(sys, &c, settle, freq, basis)?;
    if e <= 0.0 {
        return Err(CellError::Num);
    }
    // PRICE and DURATION use the complement of elapsed days for the fixed
    // actual/360 and actual/365 coupon conventions.
    let remaining = if matches!(basis, 2 | 3) { e - a } else { coup_daysnc(sys, &c, settle, freq, basis)? };
    Ok(Bond { coupons: c.num, accrued: a / e, next: remaining / e, freq })
}

/// Present value of face value and a regular stream of installments. For the
/// first payment, time is measured in fractional coupon periods.
fn coupon_value(coupon: f64, face: f64, first: f64, periods: f64, rate: f64) -> f64 {
    let log = rate.ln_1p();
    let face_value = face * (-(first + periods - 1.0) * log).exp();
    if coupon == 0.0 {
        return face_value;
    }
    let discount = -(rate / (1.0 + rate));
    face_value + coupon * (-first * log).exp() * annuity(discount, periods)
}

fn bond_price(b: &Bond, rate: f64, yld: f64, red: f64) -> f64 {
    let coupon = 100.0 * rate / b.freq;
    let period_rate = yld / b.freq;
    let gross =
        if b.coupons == 1.0 { (red + coupon) / (1.0 + b.next * period_rate) } else { coupon_value(coupon, red, b.next, b.coupons, period_rate) };
    gross - coupon * b.accrued
}

fn implied_yield(price: f64, frequency: f64, value: impl Fn(f64) -> f64) -> R<Value> {
    // Work in log growth so the bracket cannot cross a zero discount divisor.
    let evaluate = |x: f64| value(frequency * x.exp_m1()) - price;
    let mut low = (-0.999_999_f64).ln_1p();
    let mut high = (1.0 / frequency).ln_1p();
    for _ in 0..60 {
        if evaluate(high) <= 0.0 {
            break;
        }
        high = (2.0 * high.exp_m1()).ln_1p();
    }
    if !(evaluate(low) >= 0.0 && evaluate(high) <= 0.0) {
        return Err(CellError::Num);
    }
    for _ in 0..100 {
        let middle = low.midpoint(high);
        if middle == low || middle == high {
            break;
        }
        if evaluate(middle) > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    num_val(frequency * low.midpoint(high).exp_m1())
}

pub(super) fn price(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (s, m, rate, yld, red) = (date(a, 0)?, date(a, 1)?, num(a, 2)?, num(a, 3)?, num(a, 4)?);
    let (f, basis) = (freq_arg(a, 5)?, basis_arg(a, 6)?);
    if rate < 0.0 || yld < 0.0 || red <= 0.0 {
        return Err(CellError::Num);
    }
    let b = bond(c.date_system(), s, m, f, basis)?;
    num_val(bond_price(&b, rate, yld, red))
}

pub(super) fn yield_(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (s, m, rate, pr, red) = (date(a, 0)?, date(a, 1)?, num(a, 2)?, num(a, 3)?, num(a, 4)?);
    let (f, basis) = (freq_arg(a, 5)?, basis_arg(a, 6)?);
    if rate < 0.0 || pr <= 0.0 || red <= 0.0 {
        return Err(CellError::Num);
    }
    let sys = c.date_system();
    let b = bond(sys, s, m, f, basis)?;
    if b.coupons == 1.0 {
        let terms = if matches!(basis, 2 | 3) { bond(sys, s, m, f, 1)? } else { b };
        let coupon = rate * 100.0 / f;
        let gross = pr + terms.accrued * coupon;
        return num_val((red + coupon - gross) / gross * f / terms.next);
    }
    implied_yield(pr, f, |y| bond_price(&b, rate, y, red))
}

fn duration_calc(a: &[Arg], sys: DateSystem) -> R<(f64, f64, f64)> {
    let (s, m, coupon, yld) = (date(a, 0)?, date(a, 1)?, num(a, 2)?, num(a, 3)?);
    let (f, basis) = (freq_arg(a, 4)?, basis_arg(a, 5)?);
    if coupon < 0.0 || yld < 0.0 {
        return Err(CellError::Num);
    }
    let b = bond(sys, s, m, f, basis)?;
    let installment = coupon * 100.0 / f;
    let period_rate = yld / f;
    let discount = 1.0 / (1.0 + period_rate);
    let count = b.coupons as usize;
    if installment == 0.0 {
        return Ok(((b.next + b.coupons - 1.0) / f, yld, f));
    }
    // The first coupon's discount factor is common to numerator and denominator.
    let mut factor = 1.0;
    let mut total = 0.0;
    let mut duration = 0.0;
    for period in 0..count {
        let amount = (installment + if period + 1 == count { 100.0 } else { 0.0 }) * factor;
        total += amount;
        duration += period as f64 * amount;
        factor *= discount;
    }
    Ok(((b.next + duration / total) / f, yld, f))
}

pub(super) fn duration(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    num_val(duration_calc(a, c.date_system())?.0)
}

pub(super) fn mduration(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (d, y, f) = duration_calc(a, c.date_system())?;
    num_val(d / (1.0 + y / f))
}

// ---------------------------------------------------------------------------------------------
// Odd first and last coupon periods
// ---------------------------------------------------------------------------------------------
//
// An odd period is split into quasi-coupon periods: the regular coupon periods the security
// would have had, counted back from the first coupon (ODDF*) or forward from the last interest
// date (ODDL*). For quasi-period i, NL is its normal length, DC the days of it inside the odd
// period, A the accrued days of it before settlement and DSC the days of it from settlement on.

/// Most quasi-coupon periods an odd period may span (the date range allows ~32,400 quarters).
const MAX_QUASI: i64 = 40_000;

/// Normal length of the coupon period `[start, end]` under a basis (COUPDAYS semantics).
fn normal_length(start: f64, end: f64, freq: f64, basis: u32) -> f64 {
    match basis {
        1 => end - start,
        3 => 365.0 / freq,
        _ => 360.0 / freq,
    }
}

/// Days of `[from, to]` under a basis, or 0 when the span is empty.
fn span(sys: DateSystem, from: f64, to: f64, basis: u32) -> R<f64> {
    if to > from { day_count(sys, from, to, basis) } else { Ok(0.0) }
}

/// The regular-period check for ODDF* uses the US 30/360 February
/// adjustment only when both dates are the last day of February.
fn first_period_length(sys: DateSystem, issue: f64, first: f64, basis: u32) -> R<f64> {
    if basis != 0 {
        return day_count(sys, issue, first, basis);
    }
    let (iy, im, id) = ymd(sys, issue)?;
    let (fy, fm, fd) = ymd(sys, first)?;
    let months = f64::from((fy - iy) * 12 + fm as i32 - im as i32) * 30.0;
    if im == 2 && fm == 2 && id == days_in_month(iy, im) && fd == days_in_month(fy, fm) {
        return Ok(months);
    }
    let start = id.min(30);
    let end = if start == 30 { fd.min(30) } else { fd };
    Ok(months + f64::from(end) - f64::from(start))
}

/// The odd-first-period terms that ODDFPRICE and ODDFYIELD share.
struct OddFirst {
    /// Coupons after the first coupon up to maturity.
    n: f64,
    /// Whole quasi-coupon periods between settlement and the first coupon.
    nq: f64,
    /// DSC / NL of the quasi-period holding settlement.
    frac: f64,
    /// Σ DCi / NLi over the odd period.
    dc: f64,
    /// Σ Ai / NLi over the odd period.
    acc: f64,
    freq: f64,
}

fn odd_first(sys: DateSystem, settle: f64, mat: f64, issue: f64, first: f64, freq: f64, basis: u32) -> R<OddFirst> {
    if !(mat > first && first > settle && settle > issue) {
        return Err(CellError::Num);
    }
    let anchor = ymd(sys, first)?;
    let eom = anchor.2 == days_in_month(anchor.0, anchor.1);
    let step = (12.0 / freq) as i64;
    let quasi = |k: i64| shift_months(sys, anchor, -k * step, eom);
    let regular_start = quasi(1)?;
    let regular_length = normal_length(regular_start, first, freq, basis);
    if first_period_length(sys, issue, first, basis)? == regular_length {
        return Err(CellError::Num);
    }
    let (mut dc, mut acc) = (0.0, 0.0);
    let (mut nq, mut frac) = (None, 0.0);
    // Walk back from the first coupon: period k runs from quasi(k + 1) to quasi(k).
    let mut k = 0;
    loop {
        if k >= MAX_QUASI {
            return Err(CellError::Num);
        }
        let (end, start) = (quasi(k)?, quasi(k + 1)?);
        let nl = normal_length(start, end, freq, basis);
        if nl <= 0.0 {
            return Err(CellError::Num);
        }
        let from = start.max(issue);
        // Under the fixed actual bases, each complete quasi-coupon after
        // the first contributes one installment. The issue stub and the
        // accrued interest still use actual elapsed days over the fixed base.
        dc += if matches!(basis, 2 | 3) && issue < start { 1.0 } else { span(sys, from, end, basis)? / nl };
        let mut accrued_days = span(sys, from, settle.min(end), basis)?;
        if start <= settle && settle < end {
            nq = Some(k as f64);
            let mut remaining_days = span(sys, settle, end, basis)?;
            if !eom && matches!(basis, 0 | 4) {
                let (year, month, day) = ymd(sys, settle)?;
                if month == 2 && day == days_in_month(year, 2) {
                    let days_to_thirty = f64::from(30 - day);
                    // On a day-of-month coupon calendar, Excel's 1904 clock
                    // treats the February settlement as day 30 on both sides
                    // of the split. The 1900 US discount uses the actual day.
                    match sys {
                        DateSystem::D1900 if basis == 0 => remaining_days += days_to_thirty,
                        DateSystem::D1904 => {
                            accrued_days += days_to_thirty;
                            if basis == 4 {
                                remaining_days -= days_to_thirty;
                            }
                        }
                        _ => {}
                    }
                }
            }
            frac = remaining_days / nl;
        }
        acc += accrued_days / nl;
        if start <= issue {
            break;
        }
        k += 1;
    }
    let nq = nq.ok_or(CellError::Num)?;
    let n = coupons(sys, first, mat, freq)?.num;
    Ok(OddFirst { n, nq, frac, dc, acc, freq })
}

fn odd_first_price(t: &OddFirst, rate: f64, yld: f64, red: f64) -> f64 {
    let coupon = 100.0 * rate / t.freq;
    let discount_rate = yld / t.freq;
    let lead = t.nq + t.frac;
    let stub = coupon * t.dc * (-lead * discount_rate.ln_1p()).exp();
    coupon_value(coupon, red, lead + 1.0, t.n, discount_rate) + stub - coupon * t.acc
}

/// settlement, maturity, issue, first_coupon, rate, yld/pr, redemption, frequency, [basis].
fn odd_first_args(a: &[Arg], sys: DateSystem) -> R<(OddFirst, f64, f64, f64)> {
    let (s, m, issue, first) = (date(a, 0)?, date(a, 1)?, date(a, 2)?, date(a, 3)?);
    let (rate, x, red) = (num(a, 4)?, num(a, 5)?, num(a, 6)?);
    let (f, basis) = (freq_arg(a, 7)?, basis_arg(a, 8)?);
    if rate < 0.0 || red <= 0.0 {
        return Err(CellError::Num);
    }
    Ok((odd_first(sys, s, m, issue, first, f, basis)?, rate, x, red))
}

pub(super) fn oddfprice(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (t, rate, yld, red) = odd_first_args(a, c.date_system())?;
    if yld < 0.0 {
        return Err(CellError::Num);
    }
    num_val(odd_first_price(&t, rate, yld, red))
}

pub(super) fn oddfyield(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let (t, rate, pr, red) = odd_first_args(a, c.date_system())?;
    if pr <= 0.0 {
        return Err(CellError::Num);
    }
    implied_yield(pr, t.freq, |y| odd_first_price(&t, rate, y, red))
}

/// Σ DCi/NLi, Σ Ai/NLi and Σ DSCi/NLi over an odd last period.
fn odd_last(sys: DateSystem, settle: f64, mat: f64, last: f64, freq: f64, basis: u32) -> R<(f64, f64, f64)> {
    if !(mat > settle && settle > last) {
        return Err(CellError::Num);
    }
    let anchor = ymd(sys, last)?;
    let eom = anchor.2 == days_in_month(anchor.0, anchor.1);
    let step = (12.0 / freq) as i64;
    let (mut dc, mut acc, mut dsc) = (0.0, 0.0, 0.0);
    // Walk forward from the last interest date: period k runs from quasi(k - 1) to quasi(k).
    let mut start = last;
    let mut k = 1;
    loop {
        if k > MAX_QUASI {
            return Err(CellError::Num);
        }
        let end = shift_months(sys, anchor, k * step, eom)?;
        let nl = normal_length(start, end, freq, if matches!(basis, 2 | 3) { 1 } else { basis });
        if nl <= 0.0 {
            return Err(CellError::Num);
        }
        let stop = end.min(mat);
        dc += span(sys, start, stop, basis)? / nl;
        acc += span(sys, start, settle.min(stop), basis)? / nl;
        dsc += span(sys, settle.max(start), stop, basis)? / nl;
        if end >= mat {
            break;
        }
        start = end;
        k += 1;
    }
    Ok((dc, acc, dsc))
}

/// settlement, maturity, last_interest, rate, yld/pr, redemption, frequency, [basis].
fn odd_last_args(a: &[Arg], sys: DateSystem) -> R<((f64, f64, f64), f64, f64, f64, f64)> {
    let (s, m, last) = (date(a, 0)?, date(a, 1)?, date(a, 2)?);
    let (rate, x, red) = (num(a, 3)?, num(a, 4)?, num(a, 5)?);
    let (f, basis) = (freq_arg(a, 6)?, basis_arg(a, 7)?);
    if rate < 0.0 || red <= 0.0 {
        return Err(CellError::Num);
    }
    Ok((odd_last(sys, s, m, last, f, basis)?, rate, x, red, f))
}

pub(super) fn oddlprice(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let ((dc, acc, dsc), rate, yld, red, f) = odd_last_args(a, c.date_system())?;
    if yld < 0.0 {
        return Err(CellError::Num);
    }
    let coupon = 100.0 * rate / f;
    num_val((red + dc * coupon) / (1.0 + dsc * yld / f) - acc * coupon)
}

pub(super) fn oddlyield(a: &[Arg], c: &mut dyn Ctx) -> R<Value> {
    let ((dc, acc, dsc), rate, pr, red, f) = odd_last_args(a, c.date_system())?;
    if pr <= 0.0 {
        return Err(CellError::Num);
    }
    let coupon = 100.0 * rate / f;
    let paid = pr + acc * coupon;
    if paid <= 0.0 || dsc <= 0.0 {
        return Err(CellError::Num);
    }
    num_val((red + dc * coupon - paid) / paid * f / dsc)
}
