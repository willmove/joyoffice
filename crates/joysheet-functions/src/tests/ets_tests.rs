use super::*;
use crate::util::testutil::*;

thread_local! {
    pub(super) static INTERPOLATION_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn interpolation_preserves_gaps_and_endpoint_values() {
    for (slots, expected) in [
        (
            vec![None, Some(4.0), None, None, Some(13.0), Some(-2.0), None, Some(8.0), None, None],
            vec![4.0, 4.0, 7.0, 10.0, 13.0, -2.0, 3.0, 8.0, 8.0, 8.0],
        ),
        (vec![Some(-7.0), None, Some(4.0)], vec![-7.0, -1.5, 4.0]),
        (vec![Some(3.0), Some(-7.0), Some(2.0)], vec![3.0, -7.0, 2.0]),
        (vec![None, None, None], vec![0.0, 0.0, 0.0]),
        (vec![Some(6.0)], vec![6.0]),
        (vec![], vec![]),
    ] {
        assert_eq!(interpolate(&slots), expected, "{slots:?}");
    }
}

#[test]
fn interpolation_lookahead_work_is_linear() {
    let mut measured = Vec::new();
    for len in [2_000, 4_000] {
        let missing = len * 3 / 10;
        let gap = (len - missing) / 2..(len + missing) / 2;
        let expected: Vec<f64> = (0..len).map(|i| (3 * i + 5) as f64).collect();
        let slots: Vec<Option<f64>> = expected.iter().enumerate().map(|(i, &v)| (!gap.contains(&i)).then_some(v)).collect();
        INTERPOLATION_VISITS.with(|visits| visits.set(0));
        let actual = interpolate(&slots);
        let visits = INTERPOLATION_VISITS.with(|visits| visits.get());
        assert_eq!(actual, expected);
        measured.push((len, visits));
    }
    // Record both sizes before asserting the work bound, including on the old algorithm.
    eprintln!("interpolation lookahead visits (slots, visits): {measured:?}");
    for (len, visits) in measured {
        assert!(visits > 0 && visits <= 2 * len, "{len} slots required {visits} lookahead visits");
    }
}

#[test]
fn series_completes_a_long_gap_at_the_missing_point_limit() {
    let len = 2_000;
    let gap = 700..1_300; // Exactly 30% of the completed timeline.
    let mut times: Vec<f64> = (0..len).filter(|i| !gap.contains(i)).map(|i| (i + 1) as f64).collect();
    let mut values: Vec<f64> = times.iter().map(|t| 3.0 * t + 2.0).collect();
    let options = Options::default();
    let completed = series(&col(&values), &col(&times), &options, DateSystem::D1900).unwrap();
    let expected: Vec<f64> = (0..len).map(|i| (3 * i + 5) as f64).collect();
    assert_eq!(completed.y, expected);
    assert_eq!(completed.step, 1.0);
    assert_eq!(completed.horizon((len + 1) as f64), Ok(1.0));

    let zeroes = series(&col(&values), &col(&times), &Options { interpolate: false, ..options }, DateSystem::D1900).unwrap();
    for (i, &value) in zeroes.y.iter().enumerate() {
        assert_eq!(value, if gap.contains(&i) { 0.0 } else { expected[i] });
    }

    // Remove the first known point after the gap without changing either timeline endpoint.
    times.remove(gap.start);
    values.remove(gap.start);
    assert!(matches!(series(&col(&values), &col(&times), &options, DateSystem::D1900), Err(CellError::Num)));
}

fn range(xs: &[f64]) -> Arg {
    rf(col(xs))
}

fn timeline(n: usize) -> Vec<f64> {
    (1..=n).map(|t| t as f64).collect()
}

/// y = 3 + 2t plus a four-step season, over `n` points.
fn seasonal(n: usize) -> Vec<f64> {
    let pattern = [4.0, -2.0, 7.0, -9.0];
    (1..=n).map(|t| 3.0 + 2.0 * t as f64 + pattern[(t - 1) % 4]).collect()
}

#[test]
fn straight_line_forecasts_exactly() {
    let ys: Vec<f64> = (1..=20).map(|t| 3.0 + 2.0 * t as f64).collect();
    let ts = timeline(20);
    close_tol(ev("FORECAST.ETS", vec![n(25.0), range(&ys), range(&ts)]), 53.0, 1e-9);
    close_tol(ev("FORECAST.ETS", vec![n(20.5), range(&ys), range(&ts), n(0.0)]), 44.0, 1e-9);
    close(ev("FORECAST.ETS.SEASONALITY", vec![range(&ys), range(&ts)]), 0.0);
    close_tol(ev("FORECAST.ETS.CONFINT", vec![n(25.0), range(&ys), range(&ts)]), 0.0, 1e-9);
    close(ev("FORECAST.ETS.STAT", vec![range(&ys), range(&ts), n(8.0)]), 1.0);
    close_tol(ev("FORECAST.ETS.STAT", vec![range(&ys), range(&ts), n(6.0)]), 0.0, 1e-9);
    for (season, parameters) in [(0.0, [0.9, 0.001, 0.0]), (4.0, [0.751, 0.001, 0.001])] {
        for (index, parameter) in parameters.into_iter().enumerate() {
            close(ev("FORECAST.ETS.STAT", vec![range(&ys), range(&ts), n((index + 1) as f64), n(season)]), parameter);
        }
    }
    // Target dates are lifted over arrays.
    let v = ev("FORECAST.ETS", vec![av(row(&[21.0, 22.0])), range(&ys), range(&ts)]);
    let r = rows_of(&v);
    close_tol(r[0][0].clone(), 45.0, 1e-9);
    close_tol(r[0][1].clone(), 47.0, 1e-9);
}

#[test]
fn seasonal_series_is_detected_and_continued() {
    let ys = seasonal(24);
    let ts = timeline(24);
    close(ev("FORECAST.ETS.SEASONALITY", vec![range(&ys), range(&ts)]), 2.0);
    let quarterly: Vec<f64> = (0..24).map(|i| 15.0 + i as f64 + [0.0, 6.0, 0.0, -6.0][i % 4]).collect();
    close(ev("FORECAST.ETS.SEASONALITY", vec![range(&quarterly), range(&ts)]), 4.0);
    // t = 27 is the third position of the pattern: 3 + 54 + 7.
    close_tol(ev("FORECAST.ETS", vec![n(27.0), range(&ys), range(&ts), n(4.0)]), 64.0, 1e-7);
    close_tol(ev("FORECAST.ETS", vec![n(28.0), range(&ys), range(&ts), n(4.0)]), 50.0, 1e-7);
    close_tol(ev("FORECAST.ETS", vec![n(1.5), range(&ys), range(&ts), n(4.0)]), -0.5, 1e-9);
    // Timeline order does not matter.
    let mut rev_y = ys.clone();
    let mut rev_t = ts.clone();
    rev_y.reverse();
    rev_t.reverse();
    close_tol(ev("FORECAST.ETS", vec![n(27.0), range(&rev_y), range(&rev_t), n(4.0)]), 64.0, 1e-7);
}

#[test]
fn noisy_seasonal_fit_matches_excel_point_interval_and_tail_statistics() {
    let ys: Vec<_> = (0..24).map(|i| 31.0 + i as f64 + [8.0, -3.0, 4.0, -9.0][i % 4]).collect();
    let ts = timeline(ys.len());
    for (season, expected_forecast, expected_width, expected_rmse) in [
        (0.0, 60.107_258_994_727_395, 15.480_352_557_480_712, 7.234_601_607_819_641),
        (1.0, 67.579_050_511_087_6, 5.769_530_517_856_079, 2.756_555_295_532_11),
    ] {
        close(ev("FORECAST.ETS", vec![n(33.0), range(&ys), range(&ts), n(season)]), expected_forecast);
        close(ev("FORECAST.ETS.CONFINT", vec![n(33.0), range(&ys), range(&ts), n(0.95), n(season)]), expected_width);
        close(ev("FORECAST.ETS.STAT", vec![range(&ys), range(&ts), n(7.0), n(season)]), expected_rmse);
    }
}

#[test]
fn noisy_series_statistics_are_consistent() {
    // A seasonal series with deterministic pseudo-noise.
    let ys: Vec<f64> = seasonal(48).iter().enumerate().map(|(i, v)| v + ((i * 37 % 11) as f64 - 5.0) * 0.4).collect();
    let ts = timeline(48);
    let stat = |k: f64| match ev("FORECAST.ETS.STAT", vec![range(&ys), range(&ts), n(k)]) {
        Value::Number(x) => x,
        other => panic!("statistic {k}: {other:?}"),
    };
    for k in [1.0, 2.0, 3.0] {
        assert!((0.0..=1.0).contains(&stat(k)), "parameter {k} out of range");
    }
    let (mase, smape, mae, rmse) = (stat(4.0), stat(5.0), stat(6.0), stat(7.0));
    assert!(mae > 0.0 && rmse >= mae && mase > 0.0 && smape > 0.0 && smape < 2.0);
    let conf = |t: f64, c: f64| match ev("FORECAST.ETS.CONFINT", vec![n(t), range(&ys), range(&ts), n(c)]) {
        Value::Number(x) => x,
        other => panic!("confint: {other:?}"),
    };
    assert!(conf(49.0, 0.95) > 0.0);
    assert!(conf(60.0, 0.95) > conf(49.0, 0.95), "the interval widens with the horizon");
    assert!(conf(49.0, 0.99) > conf(49.0, 0.95));
    assert_eq!(conf(47.5, 0.95), 0.0);
    assert!((conf(48.25, 0.95) - 0.5 * conf(49.0, 0.95)).abs() < 1e-12);
    let variance_between_steps = (conf(49.0, 0.95).powi(2) + conf(50.0, 0.95).powi(2)) / 2.0;
    assert!((conf(49.5, 0.95).powi(2) - variance_between_steps).abs() < 1e-12);
    // The forecast stays close to the noise-free continuation.
    match ev("FORECAST.ETS", vec![n(51.0), range(&ys), range(&ts)]) {
        Value::Number(x) => assert!((x - (3.0 + 102.0 + 7.0)).abs() < 3.0, "forecast {x}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn monthly_dates_missing_points_and_duplicates() {
    // First of each month, 2024-01 … 2025-12 (serials of 1 Jan 2024 = 45292).
    let mut ts = Vec::new();
    let mut serial = 45292.0;
    for i in 0..24 {
        ts.push(serial);
        let (y, m) = (2024 + i / 12, (i % 12) as u32 + 1);
        serial += f64::from(joysheet_core::date::days_in_month(y, m));
    }
    let ys: Vec<f64> = (0..24).map(|i| 100.0 + 5.0 * i as f64).collect();
    // 2026-01-01 = 46023, 2026-03-01 = 46082.
    close_tol(ev("FORECAST.ETS", vec![n(46023.0), range(&ys), range(&ts), n(0.0)]), 220.0, 1e-9);
    close_tol(ev("FORECAST.ETS", vec![n(46082.0), range(&ys), range(&ts), n(0.0)]), 230.0, 1e-9);
    // Missing points are interpolated (or zero with data_completion 0).
    let gaps_t: Vec<f64> = [1.0, 2.0, 4.0, 5.0, 6.0, 8.0, 9.0, 10.0].to_vec();
    let gaps_y: Vec<f64> = gaps_t.iter().map(|t| 10.0 * t).collect();
    close_tol(ev("FORECAST.ETS", vec![n(12.0), range(&gaps_y), range(&gaps_t), n(0.0)]), 120.0, 1e-9);
    assert_ne!(ev("FORECAST.ETS", vec![n(12.0), range(&gaps_y), range(&gaps_t), n(0.0), n(0.0)]), Value::Number(120.0));
    // Duplicate time stamps are averaged by default, summed with aggregation 7.
    let dup_t = [1.0, 2.0, 2.0, 3.0, 4.0, 5.0];
    let dup_y = [2.0, 3.0, 5.0, 6.0, 8.0, 10.0];
    close_tol(ev("FORECAST.ETS", vec![n(6.0), range(&dup_y), range(&dup_t), n(0.0)]), 12.0, 1e-9);
    close_tol(ev("FORECAST.ETS.STAT", vec![range(&dup_y), range(&dup_t), n(8.0)]), 1.0, 1e-12);
    assert_ne!(ev("FORECAST.ETS", vec![n(6.0), range(&dup_y), range(&dup_t), n(0.0), n(1.0), n(7.0)]), Value::Number(12.0));
}

#[test]
fn documented_errors() {
    let ys = seasonal(12);
    let ts = timeline(12);
    let ets = |args: Vec<Arg>| ev("FORECAST.ETS", args);
    // Desktop Excel returns fitted points within the timeline.
    is_err(ets(vec![n(0.0), range(&ys), range(&ts)]), CellError::Num);
    let history = |target| ets(vec![n(target), range(&[2.0, 4.0, 6.0]), range(&[1.0, 2.0, 3.0]), n(0.0)]);
    close_tol(history(1.5), 3.0, 1e-12);
    close_tol(history(3.0), 6.0, 1e-12);
    // Timeline and values of different sizes.
    is_err(ets(vec![n(13.0), range(&ys), range(&ts[..11])]), CellError::NA);
    // No constant step.
    is_err(ets(vec![n(5.0), range(&[1.0, 2.0, 3.0]), range(&[1.0, 2.0, 4.5])]), CellError::Num);
    // Seasonality, completion, aggregation out of range.
    for (i, bad) in [(3, 8761.0), (3, -1.0), (4, 2.0), (5, 8.0)] {
        let mut args = vec![n(13.0), range(&ys), range(&ts), n(1.0), n(1.0), n(0.0)];
        args[i] = n(bad);
        is_err(ets(args), CellError::Num);
    }
    // More than 30% of the points missing.
    is_err(ets(vec![n(30.0), range(&[1.0, 2.0, 3.0]), range(&[1.0, 2.0, 20.0])]), CellError::Num);
    // Text time stamps; errors propagate.
    is_err(ets(vec![n(13.0), range(&[1.0, 2.0]), rf(arr(vec![vec![nv(1.0)], vec![tv("x")]]))]), CellError::Value);
    is_err(ets(vec![n(13.0), rf(arr(vec![vec![nv(1.0)], vec![Value::Error(CellError::Div0)]])), range(&[1.0, 2.0])]), CellError::Div0);
    // Confidence level outside (0, 1); statistic type outside 1–8.
    is_err(ev("FORECAST.ETS.CONFINT", vec![n(12.0), range(&ys), range(&ts)]), CellError::Num);
    is_err(ev("FORECAST.ETS.CONFINT", vec![n(13.0), range(&ys), range(&ts), n(1.0)]), CellError::Num);
    is_err(ev("FORECAST.ETS.CONFINT", vec![n(13.0), range(&ys), range(&ts), n(0.0)]), CellError::Num);
    is_err(ev("FORECAST.ETS.STAT", vec![range(&ys), range(&ts), n(9.0)]), CellError::Num);
    is_err(ev("FORECAST.ETS.STAT", vec![range(&ys), range(&ts), n(0.0)]), CellError::Num);
    // Hostile spans: a huge gap is rejected before anything is allocated.
    is_err(ets(vec![n(1e15), range(&[1.0, 2.0, 3.0]), range(&[0.0, 1.0, 1e12])]), CellError::Num);
    is_err(ets(vec![n(1e308), range(&ys), range(&ts)]), CellError::Num);
}

#[test]
fn timelines_continue_past_their_last_point() {
    let tl = Timeline::detect(&[3.0, 1.0, 2.0, 2.0, 5.0], DateSystem::D1900).expect("numeric step");
    assert_eq!(tl.after_last(1), Some(6.0));
    assert_eq!(tl.steps_after_last(8.5), Some(3.5));
    // Month ends: 2024-01-31 (45322), 2024-02-29 (45351), 2024-03-31 (45382).
    let tl = Timeline::detect(&[45322.0, 45351.0, 45382.0], DateSystem::D1900).expect("months");
    assert_eq!(tl.after_last(1), Some(45412.0)); // 2024-04-30
    assert_eq!(tl.steps_after_last(45412.0), Some(1.0));
    assert!(Timeline::detect(&[1.0, 2.0, 4.5], DateSystem::D1900).is_none());
    assert!(Timeline::detect(&[1.0, 2.0, 9.0], DateSystem::D1900).is_none(), "too many missing points");
    assert!(Timeline::detect(&[1.0], DateSystem::D1900).is_none());
    assert!(Timeline::detect(&[1.0, f64::NAN], DateSystem::D1900).is_none());
}

#[test]
fn excel_16_nonseasonal_noisy_short_series() {
    for (values, alpha, beta, first, second) in [
        (&[15.44, 0.47, 23.48, -0.37][..], 0.002, 0.001, 3.79963750134926, 0.8907903163228176),
        (&[39.23, 28.32, 8.42, -5.34, 25.84][..], 0.25, 0.001, 6.735638201380475, 1.7157585003526488),
        (&[1.94, 40.99, 24.4, -4.05, 30.33, 4.13][..], 0.25, 0.001, 1.6807009998724378, -1.5715432172017352),
    ] {
        let model = super::fit(values, 0);
        assert_eq!((model.alpha, model.beta), (alpha, beta));
        assert!((model.forecast(1.0) - first).abs() < 1e-10);
        assert!((model.forecast(2.0) - second).abs() < 1e-10);
    }
}

#[test]
fn short_seasonal_series_can_follow_a_change_in_level() {
    let values = [10.0, 16.0, 9.0, 15.0, 11.0, 21.0, 15.0, 22.0, 17.0, 23.0, 21.0, 25.0];
    let times = timeline(values.len());
    for season in [1.0, 2.0] {
        for (stat, expected) in [(1.0, 0.998), (2.0, 0.099), (7.0, 2.499_177_298_187_631_5)] {
            close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&times), n(stat), n(season)]), expected);
        }
    }
}

#[test]
fn near_unit_level_needs_a_clear_validation_advantage() {
    let values = [-2.0, 5.0, 9.0, 8.4, 3.7, -2.0, 5.5];
    let times = timeline(values.len());
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&times), n(1.0), n(0.0)]), 0.9);
    close(ev("FORECAST.ETS", vec![n(8.0), range(&values), range(&times), n(0.0)]), 4.945556413423038);
    let values = [8.9, 15.4, 14.4, 13.7, 8.1, -0.499999999999998, 0.400000000000002, 7.3, 1.9, 4.3, 1.4, 10.9, 2.4, -1.2, 5.1, 2.4];
    let times = timeline(values.len());
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&times), n(1.0), n(0.0)]), 0.9);
    close(ev("FORECAST.ETS", vec![n(17.0), range(&values), range(&times), n(0.0)]), 1.8494896237922418);
}

#[test]
fn trailing_level_shift_retains_the_original_fit_errors() {
    let values =
        [-2.5, -3.5, -6.3, 3.6, 0.2, 5.0, -6.7, -3.6, -5.9, 4.0, -5.0, -2.2, 2.1, 6.6, 9.5, -0.1, -1.0, 49.5, 43.0, 44.9, 43.3, 34.8, 48.2, 39.8];
    let dates = timeline(values.len());
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(2.0), n(0.0)]), 0.001);
    close(ev("FORECAST.ETS", vec![n(25.0), range(&values), range(&dates), n(0.0)]), 42.15986956521737);
    close(ev("FORECAST.ETS.CONFINT", vec![n(33.0), range(&values), range(&dates), n(0.95), n(0.0)]), 49.362_304_851_821_61);
    let mut spike = values;
    spike[18..].fill(3.0);
    assert!(!sustained_level_shift(&spike));
}

#[test]
fn a_long_validation_window_can_identify_responsive_trend() {
    let values = [
        4.8053, 8.3218, 12.6465, 5.7417, -3.4223, -11.3756, -20.5688, -27.3334, -18.5709, -12.4355, -18.447, -8.7185, -16.7803, -17.7816, -23.026,
        -25.7528, -34.4423, -27.7511, -24.574, -27.3125, -35.0972, -29.4142, -34.6229, -24.9928, -17.1221, -12.9414, -7.8696, -9.2273, -0.8658,
        0.5799, -4.6372, -0.3431, -0.6768, 8.6196, 16.8189, 17.717, 11.2173, 14.6981, 18.7779, 17.0266,
    ];
    let dates = timeline(values.len());
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(2.0), n(0.0)]), 0.099);
    close(ev("FORECAST.ETS", vec![n(41.0), range(&values), range(&dates), n(0.0)]), 18.639285113848747);
}

#[test]
fn fast_drift_keeps_its_innovations_and_projects_the_end_of_a_long_walk() {
    let values = [
        -58, -113, -181, -156, -76, 8, 49, 130, 34, 43, 65, 139, 187, 155, 235, 279, 370, 362, 419, 332, 371, 432, 489, 486, 565, 647, 744, 673, 606,
        639, 552, 468, 568, 478, 476, 456, 411, 441, 384, 379, 356, 355, 317, 263, 353, 334, 400, 474, 488, 485, 508, 568, 619, 684, 619, 607, 607,
        558, 617, 697, 692, 730, 799, 736, 690, 764, 724, 729, 770, 693, 643, 733, 654, 570, 537, 447, 543, 632, 574, 477, 526,
    ]
    .map(|x| f64::from(x) / 10.0);
    let dates = timeline(values.len());
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(1.0), n(0.0)]), 0.998);
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(2.0), n(0.0)]), 0.001);
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(7.0), n(0.0)]), 8.530_118_317_691_675);
    close(ev("FORECAST.ETS", vec![n(82.0), range(&values), range(&dates), n(0.0)]), 53.383_992_773_261_07);
    close(ev("FORECAST.ETS.CONFINT", vec![n(90.0), range(&values), range(&dates), n(0.95), n(0.0)]), 41.189_558_383_509_6);
}

#[test]
fn long_noisy_series_projects_the_observed_endpoint_when_trailing_drift_resumes() {
    // Excel 16, archived 81-point long-endpoint sample, row 154.
    let values = [
        -3.3, 1.882, 4.964, 1.946, 2.928, -8.29, -6.808, -8.526, -5.544, 2.938, -6.78, 4.002, 8.284, 0.666, 8.448, -2.97, -6.588, -7.206, -2.924,
        1.058, -9.36, -8.178, 3.004, 0.686, -9.432, 3.95, -8.768, -0.386, 6.396, -0.022, -8.04, 5.342, -4.176, -1.994, -4.312, -8.43, -1.148, 5.734,
        4.616, -6.702, 6.38, 6.362, 7.044, -8.274, 7.508, -2.31, 2.672, -5.746, -8.364, 5.218, 2.8, -10.018, -4.436, -1.854, -5.072, 0.01, -0.308,
        -9.726, -9.844, -0.962, 0.62, -3.798, -3.416, -1.534, 1.048, -9.07, 6.312, -1.406, 7.376, -9.242, 2.84, 5.422, 0.304, -9.714, -10.432, -0.95,
        4.332, 1.714, -10.504, -9.022, -9.44,
    ];
    let dates = timeline(values.len());
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(1.0), n(0.0)]), 0.1);
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(2.0), n(0.0)]), 1E-3);
    close(ev("FORECAST.ETS.STAT", vec![range(&values), range(&dates), n(7.0), n(0.0)]), 6.705_000_703_924_567);
    close_tol(ev("FORECAST.ETS", vec![n(82.0), range(&values), range(&dates), n(0.0)]), -9.464_919_602_529_369, 1e-9);
    close_tol(ev("FORECAST.ETS", vec![n(83.0), range(&values), range(&dates), n(0.0)]), -9.489_839_205_058_717, 1e-9);
}

#[test]
fn responsive_residual_fit_reports_the_projected_trend() {
    // Excel 16 returns the full-series drift for this unseasonal forecast
    // but scores the residual history using the responsive smoothing fit.
    let series = [
        54.743397846,
        54.435052469,
        46.387082196,
        60.373784423,
        58.134972068,
        57.897532696,
        56.451088864,
        60.192882233,
        50.839320296,
        52.631045593,
        61.587726425,
        57.311340797,
        58.931704281,
        56.830154263,
        54.971062292,
        55.24479681,
        59.100165759,
        58.801722536,
        60.583724815,
        65.128586229,
        59.031532628,
        57.932245902,
        62.524787105,
        65.117812152,
        66.584738362,
        67.724441681,
        72.018665795,
        73.054344598,
        71.397842717,
        68.493946628,
        74.489335791,
        62.832565052,
        57.40244597,
        84.90744155844264,
    ];
    let result = fit(&series, 0);
    assert_eq!(result.beta, 0.001);
    assert!((result.forecast(1.0) - 85.482_047_096_397_82).abs() < 1e-9);
    assert!((result.forecast(2.0) - 86.056_652_634_352_99).abs() < 1e-9);
}

#[test]
fn subsecond_serials_do_not_drift_off_the_forecast_grid() {
    for sys in [DateSystem::D1900, DateSystem::D1904] {
        let step = 0.25 / 86400.;
        let mut times = (0..10_000).map(|i| 45_000. + f64::from(i) * step).collect::<Vec<_>>();
        let grid = Timeline::detect(&times, sys).unwrap();
        let next = 45_000. + 10_000. * step;
        assert!((grid.steps_after_last(next).unwrap() - 1.).abs() < 5e-6);
        assert!((grid.after_last(1).unwrap() - next).abs() < 2e-11);
        times[100] += step / 100.;
        assert!(Timeline::detect(&times, sys).is_none());
    }
}

#[test]
fn duplicate_timestamp_medians_do_not_overflow() {
    let options = Options { aggregate: Aggregate::Median, ..Options::default() };
    let values = col(&[1e308, 1e308, 2., 4.]);
    let timeline = col(&[1., 1., 2., 2.]);
    let result = series(&values, &timeline, &options, DateSystem::D1900).unwrap();
    assert_eq!(result.y, [1e308, 3.]);
}
