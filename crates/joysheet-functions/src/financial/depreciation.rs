//! First-party asset depreciation functions (`SLN`, `SYD`, `DB`, `DDB`, `VDB`,
//! `AMORLINC`, `AMORDEGRC`).
//!
//! `VDB` runs as an `O(1)`-memory single-pass streaming accumulator across
//! `[start_period, end_period]` instead of materializing an intermediate
//! `Vec<f64>` schedule (avoiding up to 80 MiB of temporary heap allocation on
//! large-life inputs).

use super::day_count::{basis_arg, date, day_count, year_basis, year_frac, ymd};
use super::*;

const MAX_DB_PERIOD: f64 = 1e7;
const MAX_VDB_PERIODS: f64 = 1e7;
const MAX_AMOR_PERIOD: f64 = 1e6;

pub(super) fn sln(args: &[Arg], _ctx: &mut dyn Ctx) -> R<Value> {
    let cost = num(args, 0)?;
    let salvage = num(args, 1)?;
    let life = num(args, 2)?;
    if life == 0.0 {
        return Err(CellError::Div0);
    }
    num_val((cost - salvage) / life)
}

pub(super) fn syd(args: &[Arg], _ctx: &mut dyn Ctx) -> R<Value> {
    let cost = num(args, 0)?;
    let salvage = num(args, 1)?;
    let life = num(args, 2)?;
    let per = num(args, 3)?;
    if life <= 0.0 || per <= 0.0 || per > life || salvage < 0.0 {
        return Err(CellError::Num);
    }
    num_val((cost - salvage) * (life - per + 1.0) * 2.0 / (life * (life + 1.0)))
}

pub(super) fn db(args: &[Arg], _ctx: &mut dyn Ctx) -> R<Value> {
    let cost = num(args, 0)?;
    let salvage = num(args, 1)?;
    let life = num(args, 2)?;
    let period = num(args, 3)?.trunc();
    let month = opt_num(args, 4, 12.0)?.trunc();
    if cost < 0.0 || salvage < 0.0 || life <= 0.0 || period <= 0.0 || !(1.0..=12.0).contains(&month) {
        return Err(CellError::Num);
    }
    let life_int = life.trunc();
    let max_period = if month == 12.0 { life_int } else { life_int + 1.0 };
    if period > max_period.max(1.0) || period > MAX_DB_PERIOD {
        return Err(CellError::Num);
    }
    if cost == 0.0 {
        return num_val(0.0);
    }
    let rate = crate::util::round_half_away(1.0 - (salvage / cost).powf(1.0 / life), 3);
    let mut accumulated = 0.0;
    let mut current = 0.0;
    let mut p = 1.0;
    while p <= period {
        current = if p == 1.0 {
            cost * rate * (month / 12.0)
        } else if p == life_int + 1.0 {
            (cost - accumulated) * rate * ((12.0 - month) / 12.0)
        } else {
            (cost - accumulated) * rate
        };
        accumulated += current;
        p += 1.0;
    }
    num_val(current)
}

pub(super) fn ddb(args: &[Arg], _ctx: &mut dyn Ctx) -> R<Value> {
    let cost = num(args, 0)?;
    let salvage = num(args, 1)?;
    let life = num(args, 2)?;
    let period = num(args, 3)?;
    let factor = opt_num(args, 4, 2.0)?;
    if cost < 0.0 || salvage < 0.0 || life <= 0.0 || period <= 0.0 || factor <= 0.0 || period > life {
        return Err(CellError::Num);
    }
    let rate = (factor / life).min(1.0);
    let prior_book = if rate >= 1.0 { if period == 1.0 { cost } else { 0.0 } } else { cost * (1.0 - rate).powf(period - 1.0) };
    let next_book = cost * (1.0 - rate).powf(period);
    let dep = if next_book < salvage { prior_book - salvage } else { prior_book - next_book };
    num_val(dep.max(0.0))
}

/// Streams the depreciation schedule in constant space. When switching is
/// allowed, a fractional start sets the period boundaries after the initial
/// short period (for example, 0, 0.5, 1.5, ...). With no switch the schedule
/// uses fixed integer boundaries and prorates the overlap with the window.
fn vdb_accumulate(cost: f64, salvage: f64, life: f64, start: f64, end: f64, factor: f64, no_switch: bool) -> f64 {
    let rate = (factor / life).min(1.0);
    let first = if no_switch { 0.0 } else { start.fract() };
    let mut period_start: f64 = 0.0;
    let mut period_end = if first > 0.0 { first } else { 1.0 };
    let mut book = cost;
    let mut straight_line = None;
    let mut total = 0.0;
    while period_start < end && book > salvage {
        let room = book - salvage;
        let depreciation = if let Some(amount) = straight_line {
            amount
        } else {
            let declining = (book * rate).min(room);
            let straight = room / (life - period_start).max(1.0);
            if !no_switch && straight > declining {
                straight_line = Some(straight);
                straight
            } else {
                declining
            }
        };
        let cutoff = period_end.min(end);
        total += depreciation * (cutoff - period_start.max(start)).max(0.0);
        // A fixed straight-line amount is prorated before updating the book.
        // Capping the full period at the residual first would understate a
        // short final period after an earlier switch.
        book -= depreciation * (cutoff - period_start);
        period_start = period_end;
        period_end += 1.0;
    }
    total
}

pub(super) fn vdb(args: &[Arg], _ctx: &mut dyn Ctx) -> R<Value> {
    let cost = num(args, 0)?;
    let salvage = num(args, 1)?;
    let life = num(args, 2)?;
    let start = num(args, 3)?;
    let end = num(args, 4)?;
    let factor = opt_num(args, 5, 2.0)?;
    let no_switch = opt_bool(args, 6, false)?;
    if cost < 0.0 || salvage < 0.0 || life <= 0.0 || start < 0.0 || end < start || end > life || factor <= 0.0 {
        return Err(CellError::Num);
    }
    if end.ceil() > MAX_VDB_PERIODS {
        return Err(CellError::Num);
    }
    num_val(vdb_accumulate(cost, salvage, life, start, end, factor, no_switch))
}

pub(super) fn amorlinc(args: &[Arg], ctx: &mut dyn Ctx) -> R<Value> {
    let cost = num(args, 0)?;
    let purchased = date(args, 1)?;
    let first_period = date(args, 2)?;
    let salvage = num(args, 3)?;
    let period = num(args, 4)?.trunc();
    let rate = num(args, 5)?;
    let basis = basis_arg(args, 6)?;
    if cost < 0.0 || salvage < 0.0 || salvage > cost || period < 0.0 || rate <= 0.0 || first_period < purchased {
        return Err(CellError::Num);
    }
    let full = cost * rate;
    let depreciable = cost - salvage;
    let first_dep = (full * year_frac(ctx.date_system(), purchased, first_period, basis)?).min(depreciable);
    if period == 0.0 {
        return num_val(first_dep);
    }
    let remaining = depreciable - first_dep - (period - 1.0) * full;
    num_val(full.min(remaining.max(0.0)))
}

/// The declining method uses the purchase year's length, including for
/// multi-year stubs. Actual-day bases treat a February 29 endpoint as the 28th.
fn amor_fraction(sys: DateSystem, purchased: f64, first: f64, basis: u32) -> R<f64> {
    // Excel's AMORDEGRC calendar is one day ahead in 1904 workbooks.
    let offset = if sys == DateSystem::D1904 { 1.0 } else { 0.0 };
    let (purchased, first) = (purchased + offset, first + offset);
    let endpoint = |date| {
        if matches!(basis, 1 | 3) && matches!(ymd(sys, date)?, (_, 2, 29)) { Ok(date - 1.0) } else { Ok(date) }
    };
    Ok(day_count(sys, endpoint(purchased)?, endpoint(first)?, basis)? / year_basis(sys, basis, purchased)?)
}

pub(super) fn amordegrc(args: &[Arg], ctx: &mut dyn Ctx) -> R<Value> {
    let cost = num(args, 0)?;
    let purchased = date(args, 1)?;
    let first_period = date(args, 2)?;
    let salvage = num(args, 3)?;
    let period = num(args, 4)?.trunc();
    let rate = num(args, 5)?;
    let basis = basis_arg(args, 6)?;
    if cost <= 0.0
        || salvage < 0.0
        || salvage > cost
        || !(0.0..=MAX_AMOR_PERIOD).contains(&period)
        || rate <= 0.0
        || rate >= 0.5
        || first_period < purchased
        || basis == 2
    {
        return Err(CellError::Num);
    }
    let life = (1.0 / rate).ceil();
    if period > life || cost == salvage {
        return num_val(0.0);
    }
    let effective_rate = rate
        * if life <= 4.0 {
            1.5
        } else if life <= 6.0 {
            2.0
        } else {
            2.5
        };
    let fraction = amor_fraction(ctx.date_system(), purchased, first_period, basis)?;
    let first = (cost * effective_rate * if fraction == 0.0 { 1.0 } else { fraction }).min(cost - salvage).round();
    if period == 0.0 {
        return num_val(first);
    }
    let split = life - if fraction == 0.0 { 3.0 } else { 2.0 };
    let mut book = cost - first;
    for step in 1..=period as u32 {
        if book < salvage {
            return num_val(0.0);
        }
        // Both final instalments use the same half of the opening balance.
        // Rounding separately may make their sum one unit larger than that balance.
        if f64::from(step) == split {
            let half = book / 2.0;
            return num_val(if period == split || (period == split + 1.0 && half >= salvage) { half.round() } else { 0.0 });
        }
        // Only the first charge is rounded before updating the balance.
        let charge = book * effective_rate;
        if f64::from(step) == period {
            return num_val(charge.round());
        }
        book -= charge;
    }
    num_val(0.0)
}
