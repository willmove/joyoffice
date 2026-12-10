//! Calendar and duration fields in SpreadsheetML chart number formats.

use std::fmt::Write;

use super::{next_character, read_until};

const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Clone, Copy)]
enum Field<'a> {
    Literal(&'a str),
    Year(usize),
    Month(usize),
    Minute(usize),
    Day(usize),
    Hour(usize),
    Second(usize),
    Elapsed(u64, usize),
    Meridiem(bool),
    Fraction(usize),
}

fn fields(mut input: &str) -> Option<Vec<Field<'_>>> {
    let mut result = Vec::new();
    while let Some(letter) = next_character(&mut input) {
        let rest = |input: &str, prefix: &str| {
            input
                .get(..prefix.len())
                .is_some_and(|part| part.eq_ignore_ascii_case(prefix))
        };
        let lower = letter.to_ascii_lowercase();
        let field = match lower.as_str() {
            "a" if rest(input, "m/pm") => {
                input = &input[4..];
                Field::Meridiem(false)
            }
            "a" if rest(input, "/p") => {
                input = &input[2..];
                Field::Meridiem(true)
            }
            "y" | "m" | "d" | "h" | "s" => {
                let width = 1 + input
                    .bytes()
                    .take_while(|b| b.eq_ignore_ascii_case(&lower.as_bytes()[0]))
                    .count();
                input = &input[width - 1..];
                match lower.as_str() {
                    "y" => Field::Year(width),
                    "m" => Field::Month(width),
                    "d" => Field::Day(width),
                    "h" => Field::Hour(width),
                    _ => Field::Second(width),
                }
            }
            "." if matches!(result.last(), Some(Field::Second(_) | Field::Elapsed(1, _)))
                && input.starts_with('0') =>
            {
                let digits = input.bytes().take_while(|&b| b == b'0').count();
                if digits > 3 {
                    return None;
                }
                input = &input[digits..];
                Field::Fraction(digits)
            }
            "[" => {
                let field = read_until(&mut input, ']');
                let unit = match field.to_ascii_lowercase().as_str() {
                    "h" | "hh" => 3600,
                    "m" | "mm" => 60,
                    "s" | "ss" => 1,
                    _ => continue, // Locale and color directives can precede date fields.
                };
                Field::Elapsed(unit, field.len())
            }
            "\"" => Field::Literal(read_until(&mut input, '"')),
            "\\" => Field::Literal(next_character(&mut input)?),
            "_" => {
                next_character(&mut input)?;
                Field::Literal(" ")
            }
            "*" => {
                next_character(&mut input)?;
                continue;
            }
            "0" | "#" | "?" | "@" | "%" => return None,
            _ if letter.as_bytes()[0].is_ascii_alphabetic() => return None,
            _ => Field::Literal(letter),
        };
        result.push(field);
    }
    result
        .iter()
        .any(|part| !matches!(part, Field::Literal(_)))
        .then_some(result)
}

fn resolve_minutes(parts: &mut [Field<'_>]) {
    let mut previous = None;
    for index in 0..parts.len() {
        let part = parts[index];
        if let Field::Month(width @ (1 | 2)) = part {
            let next = parts[index + 1..]
                .iter()
                .find(|p| !matches!(p, Field::Literal(_)));
            if matches!(previous, Some(Field::Hour(_) | Field::Elapsed(3600, _)))
                || matches!(next, Some(Field::Second(_) | Field::Elapsed(1, _)))
            {
                parts[index] = Field::Minute(width);
            }
        }
        if !matches!(part, Field::Literal(_)) {
            previous = Some(parts[index]);
        }
    }
}

#[derive(Default)]
struct Date {
    year: u64,
    month: usize,
    day: u64,
    weekday: usize,
}

fn days_before_year(year: u64) -> u64 {
    let last = year - 1;
    last * 365 + last / 4 - last / 100 + last / 400
}

impl Date {
    fn from_serial(serial: u64, date_1904: bool) -> Option<Self> {
        let weekday = ((serial + if date_1904 { 5 } else { 6 }) % 7) as usize;
        if !date_1904 && matches!(serial, 0 | 60) {
            let (month, day) = if serial == 60 { (2, 29) } else { (1, 0) };
            return Some(Self {
                year: 1900,
                month,
                day,
                weekday,
            });
        }
        let days = if date_1904 {
            days_before_year(1904) + serial
        } else {
            days_before_year(1900) + serial - 1 - u64::from(serial > 60)
        };
        if days >= days_before_year(10_000) {
            return None;
        }

        let mut lower = 1900;
        let mut upper = 10_000;
        while upper - lower > 1 {
            let middle = (lower + upper) / 2;
            if days_before_year(middle) <= days {
                lower = middle;
            } else {
                upper = middle;
            }
        }
        let february = days_before_year(lower + 1) - days_before_year(lower) - 337;
        let mut remaining = days - days_before_year(lower);
        let lengths = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for (index, length) in lengths.into_iter().enumerate() {
            if remaining < length {
                return Some(Self {
                    year: lower,
                    month: index + 1,
                    day: remaining + 1,
                    weekday,
                });
            }
            remaining -= length;
        }
        None
    }
}

pub(crate) fn advance_months(serial: f64, months: u32, date_1904: bool) -> Option<f64> {
    if !(0.0..=2_958_465.0).contains(&serial) {
        return None;
    }
    if months == 0 {
        return Some(serial);
    }
    let date = Date::from_serial(serial as u64, date_1904)?;
    let month_index = date.year * 12 + date.month as u64 - 1 + u64::from(months);
    let (year, month) = (month_index / 12, (month_index % 12) as usize);
    if year >= 10_000 {
        return None;
    }
    let calendar = |year, month| {
        days_before_year(year)
            + [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][month]
            + u64::from(month >= 2 && days_before_year(year + 1) - days_before_year(year) == 366)
    };
    let start = calendar(year, month);
    let end = match month {
        11 => days_before_year(year + 1),
        _ => calendar(year, month + 1),
    };
    if !date_1904 && year == 1900 && month == 1 && date.day >= 29 {
        return Some(60.0 + serial.fract());
    }
    let day = date.day.clamp(1, end - start);
    let offset = if date_1904 {
        start + day - 1 - days_before_year(1904)
    } else {
        start + day - days_before_year(1900) + u64::from(year > 1900 || month >= 2)
    };
    Some(offset as f64 + serial.fract())
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const ZH_MONTHS: [&str; 12] = [
    "一月",
    "二月",
    "三月",
    "四月",
    "五月",
    "六月",
    "七月",
    "八月",
    "九月",
    "十月",
    "十一月",
    "十二月",
];
const ZH_WEEKDAYS: [&str; 7] = ["日", "一", "二", "三", "四", "五", "六"];

fn number(out: &mut String, value: u64, width: usize) {
    let width = width.clamp(1, 4);
    let _ = write!(out, "{value:0width$}");
}

pub(super) fn format(
    section: &str,
    magnitude: f64,
    negative: bool,
    date_1904: bool,
    language: Option<&str>,
) -> Option<String> {
    let mut parts = fields(section)?;
    resolve_minutes(&mut parts);
    let last_precision = parts.iter().find_map(|part| match part {
        Field::Fraction(digits) => Some(*digits),
        _ => None,
    });
    let calendar = parts
        .iter()
        .any(|p| matches!(p, Field::Year(_) | Field::Month(_) | Field::Day(_)));
    if (negative && !date_1904) || magnitude > 3_652_426.0 {
        return Some("########".into());
    }
    let resolution = 10_u64.pow(last_precision.unwrap_or(0) as u32);
    // First round to seconds (or their displayed fractional precision), then
    // omit any smaller units. The carry at midnight also applies to date-only labels.
    let subday = (magnitude.fract() * (SECONDS_PER_DAY * resolution) as f64).round() as u64;
    let total = magnitude.floor() as u64 * SECONDS_PER_DAY + subday / resolution;
    let date = if calendar {
        match Date::from_serial(total / SECONDS_PER_DAY, date_1904) {
            Some(date) => date,
            None => return Some("########".into()),
        }
    } else {
        Date::default()
    };

    let hour = total / 3600 % 24;
    let twelve_hour = parts.iter().any(|p| matches!(p, Field::Meridiem(_)));
    let chinese = language
        .and_then(|tag| tag.split(['-', '_']).next())
        .is_some_and(|tag| tag.eq_ignore_ascii_case("zh"));
    let mut out = if negative {
        "-".to_owned()
    } else {
        String::new()
    };
    for part in parts {
        match part {
            Field::Literal(text) => out.push_str(text),
            Field::Year(width) if width < 4 => number(&mut out, date.year % 100, 2),
            Field::Year(_) => number(&mut out, date.year, 4),
            Field::Month(width @ (1 | 2)) => number(&mut out, date.month as u64, width),
            Field::Month(width) => {
                let month = date.month.saturating_sub(1);
                let name = if chinese {
                    ZH_MONTHS[month]
                } else {
                    MONTHS[month]
                };
                let count = match width {
                    3 if !chinese => 3,
                    5 => 1,
                    _ => name.chars().count(),
                };
                out.extend(name.chars().take(count));
            }
            Field::Day(width @ (1 | 2)) => number(&mut out, date.day, width),
            Field::Day(width) if chinese => {
                out.push_str(if width == 3 { "周" } else { "星期" });
                out.push_str(ZH_WEEKDAYS[date.weekday]);
            }
            Field::Day(3) => out.push_str(&WEEKDAYS[date.weekday][..3]),
            Field::Day(_) => out.push_str(WEEKDAYS[date.weekday]),
            Field::Hour(width) => number(
                &mut out,
                if twelve_hour {
                    (hour + 11) % 12 + 1
                } else {
                    hour
                },
                width,
            ),
            Field::Minute(width) => number(&mut out, total / 60 % 60, width),
            Field::Second(width) => number(&mut out, total % 60, width),
            Field::Elapsed(unit, width) => number(&mut out, total / unit, width),
            Field::Meridiem(short) => {
                out.push_str(match (short, hour < 12) {
                    (true, true) => "A",
                    (true, false) => "P",
                    (false, true) => "AM",
                    (false, false) => "PM",
                });
            }
            Field::Fraction(width) => {
                out.push('.');
                number(&mut out, subday % resolution, width);
            }
        }
    }
    Some(out.trim().to_owned())
}
