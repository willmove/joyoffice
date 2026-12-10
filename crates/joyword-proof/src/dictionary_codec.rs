//! Dictionary character sets and byte-oriented UTF-8 flag fields.

/// ISO 8859-2 code points 0xA0..=0xFF (0x00..=0x9F map to themselves).
const ISO_8859_2_HIGH: &str = "\u{a0}Ą˘Ł¤ĽŚ§¨ŠŞŤŹ\u{ad}ŽŻ°ą˛ł´ľśˇ¸šşťź˝žżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";

/// ISO 8859-7 (Greek) code points 0xA0..=0xFF; 0xAE, 0xD2 and 0xFF are unassigned and all read
/// as U+FFFD. From the
/// Unicode Consortium's mapping file `MAPPINGS/ISO8859/8859-7.TXT` (2003 edition, with € ₯ ͺ).
/// The encoding of the Greek dictionary (`SET ISO8859-7`).
const ISO_8859_7_HIGH: &str = "\u{a0}‘’£€₯¦§¨©ͺ«¬\u{ad}\u{fffd}―°±²³΄΅Ά·ΈΉΊ»Ό½ΎΏΐΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡ\u{fffd}ΣΤΥΦΧΨΩΪΫάέήίΰαβγδεζηθικλμνξοπρςστυφχψωϊϋόύώ\u{fffd}";

/// ISO 8859-15 (Latin-9) code points 0xA0..=0xFF: ISO 8859-1 with € Š š Ž ž Œ œ Ÿ in eight
/// places. From the Unicode Consortium's mapping file `MAPPINGS/ISO8859/8859-15.TXT`. The
/// encoding of the Estonian dictionary (`SET ISO8859-15`).
const ISO_8859_15_HIGH: &str = "\u{a0}¡¢£€¥Š§š©ª«¬\u{ad}®¯°±²³Žµ¶·ž¹º»ŒœŸ¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ";

/// KOI8-R code points 0x80..=0xFF (0x00..=0x7F are ASCII): the encoding of older Russian
/// dictionaries.
const KOI8_R_HIGH: &str = "─│┌┐└┘├┤┬┴┼▀▄█▌▐░▒▓⌠■∙√≈≤≥\u{a0}⌡°²·÷═║╒ё╓╔╕╖╗╘╙╚╛╜╝╞╟╠╡Ё╢╣╤╥╦╧╨╩╪╫╬©юабцдефгхийклмнопярстужвьызшэщчъЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ";

/// Windows-1251 code points 0x80..=0xFF (0x98 is unassigned): the other one Russian dictionaries
/// use.
const CP1251_HIGH: &str = "ЂЃ‚ѓ„…†‡€‰Љ‹ЊЌЋЏђ‘’“”•–—\u{fffd}™љ›њќћџ\u{a0}ЎўЈ¤Ґ¦§Ё©Є«¬\u{ad}®Ї°±Ііґµ¶·ё№є»јЅѕїАБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмнопрстуфхцчшщъыьэюя";

const ISO_8859_9_HIGH: &str = "\u{a0}¡¢£¤¥¦§¨©ª«¬\u{ad}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏĞÑÒÓÔÕÖ×ØÙÚÛÜİŞßàáâãäåæçèéêëìíîïğñòóôõö÷øùúûüışÿ";

pub(super) enum Encoding {
    ByteFlags,
    Utf8,
    Legacy { first: usize, mapping: &'static str },
}

impl Encoding {
    pub(super) fn read(affix: &[u8]) -> Result<Self, String> {
        let (mut charset, mut flags) = (None, None);
        for line in affix.split(|&byte| byte == b'\n') {
            let line = line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(line);
            let Some(split) = line.iter().position(|b| matches!(b, b' ' | b'\t')) else {
                continue;
            };
            let (key, rest) = line.split_at(split);
            let field = match key {
                b"SET" if charset.is_none() => &mut charset,
                b"FLAG" if flags.is_none() => &mut flags,
                _ => continue,
            };
            *field = rest
                .split(|b| matches!(b, b' ' | b'\t' | b'\r'))
                .find(|word| !word.is_empty());
            if charset.is_some() && flags.is_some() {
                break;
            }
        }
        let name = String::from_utf8_lossy(charset.unwrap_or(b"UTF-8")).to_ascii_uppercase();
        let (first, mapping) = match name.as_str() {
            "UTF-8" if flags.is_some_and(|word| !word.eq_ignore_ascii_case(b"DEFAULT")) => {
                return Ok(Self::Utf8);
            }
            "UTF-8" => return Ok(Self::ByteFlags),
            "ISO8859-1" | "ISO-8859-1" => (256, ""),
            "ISO8859-2" | "ISO-8859-2" => (160, ISO_8859_2_HIGH),
            "ISO8859-7" | "ISO-8859-7" => (160, ISO_8859_7_HIGH),
            "ISO8859-9" | "ISO-8859-9" => (160, ISO_8859_9_HIGH),
            "ISO8859-15" | "ISO-8859-15" => (160, ISO_8859_15_HIGH),
            "KOI8-R" | "KOI8R" => (128, KOI8_R_HIGH),
            "CP1251" | "WINDOWS-1251" | "MICROSOFT-CP1251" => (128, CP1251_HIGH),
            _ => return Err(format!("unsupported encoding {name}")),
        };
        Ok(Self::Legacy { first, mapping })
    }
}

pub(super) fn decode_legacy(
    affix: &[u8],
    dictionary: &[u8],
    first: usize,
    mapping: &str,
) -> (String, String) {
    let mut table = [char::REPLACEMENT_CHARACTER; 256];
    for (byte, ch) in (0u8..=u8::MAX).zip(&mut table[..first]) {
        *ch = char::from(byte);
    }
    for (ch, decoded) in table[first..].iter_mut().zip(mapping.chars()) {
        *ch = decoded;
    }
    let convert = |bytes: &[u8]| bytes.iter().map(|&byte| table[usize::from(byte)]).collect();
    (convert(affix), convert(dictionary))
}

pub(super) fn flag_bytes(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

fn append_entry(
    out: &mut String,
    field: &[u8],
    where_at: impl FnOnce() -> String,
) -> Result<(), String> {
    let mut iter = field.iter().enumerate().peekable();
    let marker = loop {
        match iter.next() {
            Some((_, b'\\')) if iter.peek().is_some_and(|(_, value)| **value == b'/') => {
                iter.next();
            }
            Some((i, b'/')) => break i,
            Some(_) => (),
            None => break field.len(),
        }
    };
    let (prefix, flags) = field.split_at(marker);
    let prefix = std::str::from_utf8(prefix)
        .map_err(|error| format!("{}: not UTF-8: {error}", where_at()))?;
    out.push_str(prefix);
    out.extend(flags.iter().copied().map(char::from));
    Ok(())
}

pub(super) fn text_and_flags(
    field: &[u8],
    where_at: impl FnOnce() -> String,
) -> Result<String, String> {
    let mut out = String::with_capacity(field.len());
    append_entry(&mut out, field, where_at)?;
    Ok(out)
}

pub(super) fn decode_entries(input: &[u8]) -> Result<String, String> {
    let mut out = String::with_capacity(input.len());
    for (line_number, bytes) in input.split_inclusive(|&byte| byte == b'\n').enumerate() {
        // ASCII records are valid regardless of flag dialect and retain
        // all trivia verbatim.
        if bytes.is_ascii() {
            out.extend(bytes.iter().copied().map(char::from));
            continue;
        }
        let (body, newline) = bytes
            .strip_suffix(b"\n")
            .map_or((bytes, ""), |line| (line, "\n"));
        let (entry, rest) = body.split_at(super::dic_entry_end(body));
        let location = || format!(".dic line {}", line_number + 1);
        append_entry(&mut out, entry, location)?;
        let rest = std::str::from_utf8(rest)
            .map_err(|error| format!("{}: not UTF-8: {error}", location()))?;
        out.push_str(rest);
        out.push_str(newline);
    }
    Ok(out)
}
