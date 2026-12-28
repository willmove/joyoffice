//! Simplified Chinese CHAR/CODE conventions observed in Excel for Mac.
//! Use the GB 2312 rows shared with GBK and adapt the punctuation and
//! single-byte forms. See Unicode's VENDORS/APPLE/CHINSIMP.TXT and the
//! supplementary Excel probes in the compatibility report.

use encoding_rs::GBK;

// Mac canonical characters, including forms GBK represents at other positions.
const FORMS: &[(u16, char)] =
    &[(0xa1ab, '〜'), (0xa1ad, '⋯'), (0xa1e9, '¢'), (0xa1ea, '£'), (0xa3a4, '¥'), (0xa3fe, '‾'), (0xa8bc, 'ḿ'), (0xa8bf, 'ǹ')];

fn shared_row(lead: u8, trail: u8) -> bool {
    matches!(lead, 0xa1..=0xa9 | 0xb0..=0xf7) && (0xa1..=0xfe).contains(&trail)
}

pub(super) fn decode(code: u16) -> Option<char> {
    let [lead, trail] = code.to_be_bytes();
    match lead {
        0 => Some(match trail {
            129..=254 => ' ',
            _ => char::from(trail),
        }),
        1..=0x80 => None,
        0x81 if trail == 0 => None,
        0x81 => Some('\u{f880}'),
        0x82 => Some('\u{f881}'),
        0xa0 => Some('\u{a0}'),
        0xfd => Some('©'),
        0xfe => Some('™'),
        0xff => Some('…'),
        _ => {
            // Excel accepts both the 7-bit and the EUC form of a trail byte.
            let bytes = [lead, trail | 0x80];
            if let Some(&(_, ch)) = FORMS.iter().find(|&&(n, _)| n == u16::from_be_bytes(bytes)) {
                return Some(ch);
            }
            if !shared_row(lead, bytes[1]) {
                return Some(char::REPLACEMENT_CHARACTER);
            }
            GBK.decode_without_bom_handling(&bytes).0.chars().next()
        }
    }
}

pub(super) fn encode(ch: char) -> u16 {
    match ch {
        '\0'..='\u{80}' | 'ÿ' => return ch as u16,
        '…' => return 255,
        '™' | '©' | '\u{a0}' => return 0,
        '―' => return 0xa1aa,
        _ => {}
    }
    if let Some(&(code, _)) = FORMS.iter().find(|&&(_, c)| c == ch) {
        return code;
    }
    let mut buf = [0; 4];
    let (bytes, _, errors) = GBK.encode(ch.encode_utf8(&mut buf));
    match bytes.as_ref() {
        [hi, lo] if !errors && shared_row(*hi, *lo) => u16::from_be_bytes([*hi, *lo]),
        _ => u16::from(b'_'),
    }
}
