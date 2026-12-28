use crate::util::testutil::*;
use crate::{Arg, CalculationProfile};
use joysheet_core::{CellError, Value};

fn evaluate(name: &str, args: &[Arg], legacy_utf16: bool, mainland_china: bool) -> Value {
    let profile = CalculationProfile::ExcelMac { legacy_utf16, mainland_china };
    crate::call(crate::lookup(name).unwrap(), args, &mut TestCtx { profile, ..TestCtx::default() })
}

fn mac(name: &str, args: &[Arg]) -> Value {
    evaluate(name, args, true, true)
}

#[test]
fn criteria_use_literal_tildes_and_type_sensitive_exclusions() {
    let range = arr(vec![vec![tv("a~b"), tv("İzmir"), tv("01"), nv(1.0)]]);
    let count = |pattern| mac("COUNTIF", &[rf(range.clone()), t(pattern)]);
    for (pattern, expected) in [("a~~b", 0.0), ("a~b", 1.0), ("i*", 0.0), ("*izmir*", 0.0), ("İ*", 1.0), (">=", 0.0), ("=1", 2.0), ("<>1", 3.0)] {
        assert_eq!(count(pattern), nv(expected), "{pattern}");
    }
    is_err(mac("SEARCH", &[t("i*"), t("İstanbul")]), CellError::Value);
    close(mac("SEARCH", &[t("a~~b"), t("a~b")]), 1.0);
}

#[test]
fn each_ifs_pair_enforces_the_utf16_limit() {
    let check = |suffix: &str| {
        let criterion = format!("{}{suffix}", "😀".repeat(127));
        mac("COUNTIFS", &[rf(col(&[2.])), t(">0"), rf(tv(&criterion)), t(&criterion)])
    };
    close(check("a"), 1.);
    is_err(check("😀"), CellError::Value);
}

#[test]
fn text_positions_follow_workbook_version() {
    let half = mac("MID", &[t("😀"), n(1.), n(1.)]);
    close(mac("LEN", &[Arg::val(half)]), 1.);
    close(mac("LEN", &[t("_x1234_")]), 7.);
    let s = "X😀Z";
    for (name, args, old, new) in [
        ("LEN", vec![t(s)], nv(4.), nv(3.)),
        ("MID", vec![t(s), n(2.), n(2.)], tv("😀"), tv("😀Z")),
        ("MID", vec![t(s), n(2.), n(1.)], tv("_xD83D_"), tv("😀")),
        ("REPLACE", vec![t(s), n(2.), n(1.), t("!")], tv("X!_xDE00_Z"), tv("X!Z")),
        ("FIND", vec![t("Z"), t(s), n(2.)], nv(4.), nv(3.)),
        ("SEARCH", vec![t("?z"), t(s)], nv(3.), nv(2.)),
        ("LEFT", vec![t(s), n(2.)], tv("X😀"), tv("X😀")),
    ] {
        assert_eq!(mac(name, &args), old, "{name}");
        assert_eq!(evaluate(name, &args, false, true), new, "{name}");
    }
}

#[test]
fn regional_currency_and_double_byte_character_codes() {
    is_text(mac("DOLLAR", &[n(-12.)]), "(¥12.00)");
    is_text(mac("USDOLLAR", &[n(12.)]), "$12.00");
    is_text(evaluate("DOLLAR", &[n(12.)], true, false), "$12.00");
    for (s, code) in [("中", 54992.), ("£", 41450.), ("¥", 41892.), ("⋯", 41389.), ("ü", 43193.), ("Ａ", 41921.), ("\u{80}", 128.)] {
        is_text(mac("CHAR", &[n(code)]), s);
        close(mac("CODE", &[t(s)]), code);
    }
    close(mac("CODE", &[t("丂")]), 95.);
    close(mac("CODE", &[t("￡")]), 41450.);
    is_err(mac("CHAR", &[n(256.)]), CellError::Value);
    is_text(mac("CHAR", &[n(129.)]), " ");
    close(mac("CODE", &[t("€")]), 95.);
    close(evaluate("CODE", &[t("€")], true, false), 128.);
}

#[test]
fn polar_results_keep_the_small_component() {
    is_text(mac("IMSQRT", &[t("-9")]), "1.83697019872103E-16+3i");
    is_text(mac("IMPOWER", &[t("1+j"), n(8.)]), "16-3.91886975727153E-15j");
    is_text(ev("IMSQRT", vec![t("-9")]), "3i");
}

#[test]
fn bessel_transition_and_higher_orders() {
    for (x, order, expected) in [
        (1., 3., [0.019563353982687996, -5.821517632262671, 0.022168424403983256, 7.101262769335824]),
        (2.3, 2., [0.41391458970875217, -0.4726168566767928, 1.0054316669125958, 0.1617333633782021]),
        (3.75, 1., [0.033229349105749206, 0.41586877803575617, 7.78001515135595, 0.016638191885751462]),
        (8., 1., [0.2346283865070744, -0.1580604618351462, 399.87313478959214, 0.00015536921660488915]),
        (15., 3., [-0.1940180897065945, -0.07511482224468628, 249218.4171465139, 1.3120866884953882e-7]),
    ] {
        for (name, wanted) in ["BESSELJ", "BESSELY", "BESSELI", "BESSELK"].into_iter().zip(expected) {
            close_tol(mac(name, &[n(x), n(order)]), wanted, 1e-12);
        }
    }
    close_tol(mac("BESSELJ", &[n(0.), n(0.)]), 1.00000000283141, 1e-12);
    is_err(mac("BESSELK", &[n(0.), n(1.)]), CellError::Num);
    is_err(mac("BESSELJ", &[n(1.), n(100001.)]), CellError::Num);
}
