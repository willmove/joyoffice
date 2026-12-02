//! Interpret numeric SpreadsheetML format codes used by chart axes and labels.

use std::fmt::Write;

#[path = "chart_calendar.rs"]
mod calendar;
pub(crate) use calendar::advance_months;

#[derive(Clone, Copy)]
struct Marks {
    group: char,
    decimal: char,
}

impl Marks {
    fn for_language(language: Option<&str>) -> Self {
        let primary = language
            .and_then(|tag| tag.split(['-', '_']).next())
            .unwrap_or("en");
        let (group, decimal) = match primary.to_ascii_lowercase().as_str() {
            "az" | "be" | "bg" | "cs" | "et" | "fi" | "fr" | "hu" | "hy" | "ka" | "kk" | "lt"
            | "lv" | "nb" | "nn" | "no" | "pl" | "ru" | "sk" | "sv" | "uk" | "uz" => {
                ('\u{a0}', ',')
            }
            "da" | "de" | "el" | "es" | "hr" | "id" | "it" | "nl" | "pt" | "ro" | "sl" | "sr"
            | "tr" | "vi" => ('.', ','),
            _ => (',', '.'),
        };
        Self { group, decimal }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Element<'a> {
    Text(&'a str),
    Zero,
    Optional,
    Spaced,
    Radix,
    Comma,
    Percent,
}

impl Element<'_> {
    fn is_digit(self) -> bool {
        matches!(self, Self::Zero | Self::Optional | Self::Spaced)
    }
}

fn section_for(code: &str, number: f64) -> (&str, f64, bool, bool) {
    let mut sections = [None; 3];
    let mut start = 0;
    let mut current = 0;
    let (mut quotes, mut bracket, mut escaped) = (false, false, false);
    for (byte, letter) in code.char_indices() {
        if std::mem::take(&mut escaped) {
            continue;
        }
        match letter {
            '\\' if !quotes => escaped = true,
            '"' => quotes = !quotes,
            '[' if !quotes => bracket = true,
            ']' if !quotes => bracket = false,
            ';' if !quotes && !bracket => {
                sections[current] = Some(&code[start..byte]);
                current += 1;
                start = byte + 1;
                if current == sections.len() {
                    break;
                }
            }
            _ => {}
        }
    }
    if let Some(section) = sections.get_mut(current) {
        *section = Some(&code[start..]);
    }

    match sections {
        [_, Some(negative), _] if number < 0.0 => (negative, -number, false, false),
        [_, _, Some(zero)] if number == 0.0 => (zero, number, false, false),
        [Some(positive), _, _] => (positive, number.abs(), number < 0.0, current == 0),
        _ => (code, number.abs(), number < 0.0, true),
    }
}

fn next_character<'a>(input: &mut &'a str) -> Option<&'a str> {
    let size = input.chars().next()?.len_utf8();
    let (token, remainder) = input.split_at(size);
    *input = remainder;
    Some(token)
}

fn read_until<'a>(input: &mut &'a str, delimiter: char) -> &'a str {
    if let Some((text, remainder)) = input.split_once(delimiter) {
        *input = remainder;
        text
    } else {
        std::mem::take(input)
    }
}

fn read_elements(mut input: &str) -> Vec<Element<'_>> {
    let mut result = Vec::new();
    while let Some(letter) = next_character(&mut input) {
        let element = match letter {
            "\"" => Element::Text(read_until(&mut input, '"')),
            "\\" => {
                let Some(literal) = next_character(&mut input) else {
                    break;
                };
                Element::Text(literal)
            }
            "_" => {
                next_character(&mut input);
                Element::Text(" ")
            }
            "*" => {
                next_character(&mut input);
                continue;
            }
            "[" => {
                let field = read_until(&mut input, ']');
                let Some(symbol) = field
                    .strip_prefix('$')
                    .and_then(|text| text.split('-').next())
                else {
                    continue;
                };
                if symbol.is_empty() {
                    continue;
                }
                Element::Text(symbol)
            }
            "@" => continue,
            "#" => Element::Optional,
            "?" => Element::Spaced,
            "0" => Element::Zero,
            "," => Element::Comma,
            "." => Element::Radix,
            "%" => Element::Percent,
            literal => Element::Text(literal),
        };
        result.push(element);
    }
    result
}

fn general_number(value: f64, decimal: char) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if (1e-9..1e11).contains(&value) {
        let precision = (9 - value.log10().floor() as i32).clamp(0, 10) as usize;
        let formatted = format!("{value:.precision$}");
        let normalized = if precision > 0 {
            formatted.trim_end_matches('0').trim_end_matches('.')
        } else {
            &formatted
        };
        return normalized.replace('.', &decimal.to_string());
    }
    let formatted = format!("{value:.5E}");
    let Some((mantissa, exponent)) = formatted.split_once('E') else {
        return formatted;
    };
    let mantissa = mantissa
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', &decimal.to_string());
    let exponent = exponent.parse::<i32>().unwrap_or_default();
    format!("{mantissa}E{exponent:+03}")
}

fn append_literals(out: &mut String, elements: &[Element<'_>], show_percent: bool) {
    for element in elements {
        match element {
            Element::Text(text) => out.push_str(text),
            Element::Percent if show_percent => out.push('%'),
            _ => {}
        }
    }
}

struct DecimalPattern<'a, 'b> {
    prefix: &'a [Element<'b>],
    suffix: &'a [Element<'b>],
    min_whole: usize,
    whole_width: usize,
    min_fraction: usize,
    max_fraction: usize,
    group: bool,
    scale: usize,
    percent: bool,
}

impl<'a, 'b> DecimalPattern<'a, 'b> {
    fn read(elements: &'a [Element<'b>]) -> Option<Self> {
        let first = elements.iter().position(|e| e.is_digit())?;
        let last = elements.iter().rposition(|e| e.is_digit())?;
        let prefix = &elements[..first];
        let suffix = &elements[last + 1..];
        let whole = &elements[first..=last];
        let point = whole
            .iter()
            .position(|e| *e == Element::Radix)
            .unwrap_or(whole.len());
        let (integral, fraction) = whole.split_at(point);
        Some(Self {
            prefix,
            suffix,
            min_whole: integral.iter().filter(|e| **e == Element::Zero).count(),
            // Engineering notation also counts placeholders before a leading decimal.
            whole_width: elements
                .iter()
                .take_while(|e| **e != Element::Radix)
                .filter(|e| e.is_digit())
                .count(),
            min_fraction: fraction.iter().filter(|e| **e == Element::Zero).count(),
            max_fraction: fraction.iter().filter(|e| e.is_digit()).count(),
            group: integral.iter().any(|e| match e {
                Element::Comma => true,
                Element::Text(text) => text.trim().is_empty(),
                _ => false,
            }),
            scale: suffix.iter().take_while(|e| **e == Element::Comma).count(),
            percent: elements.contains(&Element::Percent),
        })
    }

    fn append(&self, out: &mut String, value: f64, marks: Marks) {
        let multiplier = if self.percent { 100.0 } else { 1.0 };
        let scaled = value * multiplier / 1000_f64.powi(self.scale as i32);
        let scaled = if scaled.is_finite() { scaled } else { 0.0 };
        let precision = self.max_fraction;
        let repr = format!("{scaled:.precision$}");
        let (whole, fraction) = repr.split_once('.').unwrap_or((&repr, ""));
        let whole = whole.trim_start_matches('0');
        let fraction = fraction.trim_end_matches('0');
        let trailing_zeroes = self.min_fraction.saturating_sub(fraction.len());
        let padding = self.min_whole.saturating_sub(whole.len());
        let digits = std::iter::repeat_n(b'0', padding).chain(whole.bytes());
        let width = padding + whole.len();

        append_literals(out, self.prefix, true);
        for (offset, digit) in digits.enumerate() {
            if self.group && offset != 0 && (width - offset).is_multiple_of(3) {
                out.push(marks.group);
            }
            out.push(char::from(digit));
        }
        if !fraction.is_empty() || trailing_zeroes > 0 {
            out.push(marks.decimal);
            out.push_str(fraction);
            out.extend(std::iter::repeat_n('0', trailing_zeroes));
        }
        append_literals(out, self.suffix, true);
    }
}

struct ScientificPattern<'a, 'b> {
    mantissa: DecimalPattern<'a, 'b>,
    probe_precision: usize,
    marker: &'b str,
    signed: bool,
    width: usize,
    suffix: &'a [Element<'b>],
}

impl<'a, 'b> ScientificPattern<'a, 'b> {
    fn read(elements: &'a [Element<'b>]) -> Option<Self> {
        let exponent = elements
            .iter()
            .position(|element| matches!(element, Element::Text("E" | "e")))?;
        let Element::Text(marker) = elements[exponent] else {
            return None;
        };
        let signed = match elements.get(exponent + 1)? {
            Element::Text("+") => true,
            Element::Text("-") => false,
            _ => return None,
        };
        let remaining = &elements[exponent + 2..];
        let width = remaining.iter().take_while(|e| e.is_digit()).count();
        if width == 0 {
            return None;
        }
        let (digits, suffix) = remaining.split_at(width);
        let body = &elements[..exponent];
        let mantissa = DecimalPattern::read(body)?;
        let probe_precision = body
            .iter()
            .skip_while(|e| **e != Element::Radix)
            .filter(|e| e.is_digit())
            .count();
        let width = digits.iter().filter(|e| **e == Element::Zero).count();
        Some(Self {
            mantissa,
            probe_precision,
            marker,
            signed,
            width,
            suffix,
        })
    }

    fn append(&self, out: &mut String, value: f64, marks: Marks) {
        let (fraction, power) = scientific_components(value, self.probe_precision);
        let width = self.mantissa.whole_width.max(1) as i32;
        let shift = power.rem_euclid(width);
        let exponent = power - shift;
        self.mantissa
            .append(out, fraction * 10_f64.powi(shift), marks);
        out.push_str(self.marker);
        if exponent < 0 {
            out.push('-');
        } else if self.signed {
            out.push('+');
        }
        let _ = write!(
            out,
            "{:0width$}",
            exponent.unsigned_abs(),
            width = self.width
        );
        append_literals(out, self.suffix, true);
    }
}

fn scientific_components(value: f64, precision: usize) -> (f64, i32) {
    if value == 0.0 {
        return (0.0, 0);
    }
    let mut exponent = value.log10().floor() as i32;
    let estimate = if exponent < -300 {
        (value * 1e300) / 10_f64.powi(exponent + 300)
    } else {
        value / 10_f64.powi(exponent)
    };
    let mut digits = estimate;
    if !digits.is_finite() {
        digits = 0.0;
        exponent = 0;
    }
    if digits >= 10.0 {
        digits /= 10.0;
        exponent += 1;
    } else if digits < 1.0 {
        digits *= 10.0;
        exponent -= 1;
    }
    if format!("{digits:.precision$}").starts_with("10") {
        (digits / 10.0, exponent + 1)
    } else {
        (digits, exponent)
    }
}

/// Format an axis tick or data label using the chart's saved numeric code.
pub fn format(code: &str, number: f64, language: Option<&str>) -> String {
    format_at_epoch(code, number, language, false)
}

/// Interpret a chart's number format in its saved 1900 or 1904 date system.
pub fn format_at_epoch(code: &str, number: f64, language: Option<&str>, date_1904: bool) -> String {
    if !number.is_finite() {
        return String::new();
    }
    let marks = Marks::for_language(language);
    let (section, magnitude, negative, only_section) = section_for(code, number);
    if let Some(result) = calendar::format(section, magnitude, negative, date_1904, language) {
        return result;
    }
    let code = section.trim();
    let mut output = String::new();
    let mut show_sign = negative;
    if code.eq_ignore_ascii_case("general") || (only_section && code.is_empty()) {
        output = general_number(magnitude, marks.decimal);
    } else {
        let elements = read_elements(section);
        if let Some(scientific) = ScientificPattern::read(&elements) {
            scientific.append(&mut output, magnitude, marks);
        } else if let Some(decimal) = DecimalPattern::read(&elements) {
            decimal.append(&mut output, magnitude, marks);
        } else {
            append_literals(&mut output, &elements, false);
            show_sign = false;
        }
    }
    let trimmed = output.trim();
    if show_sign && !trimmed.is_empty() {
        format!("-{trimmed}")
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test fixtures use explicit failure assertions"
)]
mod tests {
    use super::*;

    const RUB: &str = r#"_-* #\ ##0\ "₽"_-;\-* #\ ##0\ "₽"_-;_-* "-"??\ "₽"_-;_-@_-"#;

    #[test]
    fn scientific_subnormal() {
        assert_eq!(format("0.00E+00", 5e-324, None), "4.94E-324");
        assert_eq!(format("0.00E+00", f64::MIN_POSITIVE, None), "2.23E-308");
    }

    #[test]
    fn russian_accounting_roubles() {
        assert_eq!(format(RUB, 800_000.0, Some("ru-RU")), "800\u{a0}000 ₽");
        assert_eq!(
            format(RUB, 1_234_567.0, Some("ru-RU")),
            "1\u{a0}234\u{a0}567 ₽"
        );
        assert_eq!(format(RUB, -5_000.0, Some("ru-RU")), "-5\u{a0}000 ₽");
        assert_eq!(format(RUB, 0.0, Some("ru-RU")), "- ₽");
    }

    #[test]
    fn common_codes() {
        assert_eq!(format("#,##0", 7000.0, Some("ru-RU")), "7\u{a0}000");
        assert_eq!(format("#,##0", 7000.0, Some("en-US")), "7,000");
        assert_eq!(format("#,##0", 7000.0, Some("de-DE")), "7.000");
        assert_eq!(format("0.0%", 0.125, Some("ru-RU")), "12,5%");
        assert_eq!(format("0.0%", 0.125, None), "12.5%");
        assert_eq!(format("0%", 0.0, None), "0%");
        assert_eq!(format("General", 2.5, Some("ru-RU")), "2,5");
        assert_eq!(format("General", 400_000.0, Some("ru-RU")), "400000");
        assert_eq!(format("General", 1.5e12, None), "1.5E+12");
        assert_eq!(format("General", 1e-10, None), "1E-10");
        assert_eq!(format("General", -2.5e-12, None), "-2.5E-12");
        assert_eq!(format("General", 1e100, None), "1E+100");
        assert_eq!(format("0.00", 1.23456, None), "1.23");
        assert_eq!(format("#,##0.0#", 1234.5, None), "1,234.5");
        assert_eq!(format("#,##0,", 12_345_678.0, None), "12,346");
        assert_eq!(
            format("[$₽-419]#,##0", 1500.0, Some("ru-RU")),
            "₽1\u{a0}500"
        );
        assert_eq!(format("0;[Red]-0", -3.0, None), "-3");
        assert_eq!(format("0;0", -3.0, None), "3");
        assert_eq!(format("0", -3.0, None), "-3");
        assert_eq!(format("\"x\"0", 5.0, None), "x5");
    }

    #[test]
    fn trailing_commas_with_decimals() {
        assert_eq!(format("0.0,,", 15_000_000.0, Some("en-US")), "15.0");
        assert_eq!(format("0.00,\"K\"", 15_000.0, Some("en-US")), "15.00K");
    }

    #[test]
    fn explicit_empty_sections_hide_their_values() {
        for v in [3.0, -3.0, 0.0, -0.0] {
            assert_eq!(format(";;;", v, None), "", "all sections empty: {v}");
        }
        for (code, positive, negative, zero) in [
            (";0;0", "", "3", "0"),
            ("0;;0", "3", "", "0"),
            ("0;-0;", "3", "-3", ""),
            (";0", "", "3", ""),
            (r#"";"0;;"#, ";3", "", ""),
            (r"\;0;;", ";3", "", ""),
        ] {
            assert_eq!(format(code, 3.0, None), positive, "positive: {code}");
            assert_eq!(format(code, -3.0, None), negative, "negative: {code}");
            assert_eq!(format(code, 0.0, None), zero, "zero: {code}");
        }
        assert_eq!(format("0;-0;", -0.0, None), "");
    }

    #[test]
    fn blank_whole_codes_and_general_keep_their_fallback() {
        for code in ["", " \t", "General", " general "] {
            assert_eq!(format(code, 2.5, None), "2.5", "{code:?}");
            assert_eq!(format(code, -2.5, None), "-2.5", "{code:?}");
            assert_eq!(format(code, 0.0, None), "0", "{code:?}");
            assert_eq!(format(code, 2.5, Some("de-DE")), "2,5", "{code:?}");
        }
    }

    #[test]
    fn scientific_formats() {
        assert_eq!(format("0.00E+00", 1234.0, None), "1.23E+03");
        assert_eq!(format("0.00E+00", 1234.0, Some("ru-RU")), "1,23E+03");
        assert_eq!(format("0.00E+00", 0.00012, None), "1.20E-04");
        assert_eq!(format("0.00E+00", -1234.0, None), "-1.23E+03");
        assert_eq!(format("0.00E+00", 0.0, None), "0.00E+00");
        assert_eq!(format("0.0E+000", 5e10, None), "5.0E+010");
        assert_eq!(format("0.0E-0", 1234.0, None), "1.2E3");
        assert_eq!(format("0.0E-0", 0.0012, None), "1.2E-3");
        assert_eq!(format("0E+00", 9999.0, None), "1E+04");
        assert_eq!(format("0.00E+00", 9.999, None), "1.00E+01");
        assert_eq!(format("0.00e+00", 1234.0, None), "1.23e+03");
        assert_eq!(format("##0.0E+0", 12_345.0, None), "12.3E+3");
        assert_eq!(format("##0.0E+0", 0.012, None), "12.0E-3");
        assert_eq!(format("##0.0E+0", 999.96, None), "1.0E+3");
    }

    #[test]
    fn never_panics() {
        for code in [
            "",
            ";",
            ";;;",
            "\"",
            "[",
            "\\",
            "0.",
            ".",
            "#,",
            "%",
            "_",
            "*",
            "@",
            "0E+00",
            "[$",
            "\"unterminated",
        ] {
            for v in [0.0, -1.5, 1e300, f64::NAN, f64::INFINITY, 1e-300] {
                let _ = format(code, v, Some("ru"));
            }
        }
    }
}
