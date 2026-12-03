//! Tokenize proofing text without changing the original UTF-8 offsets.

use std::ops::Range;

/// Count bytes in the paragraph, including the whitespace used as a delimiter.
pub(super) fn tokens(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_inclusive(char::is_whitespace)
        .scan(0, |offset, span| {
            let start = *offset;
            *offset += span.len();
            Some((start, span.trim_end_matches(char::is_whitespace)))
        })
        .filter(|(_, token)| !token.is_empty())
}

pub(super) fn ranges(text: &str) -> impl Iterator<Item = Range<usize>> {
    let mut text = text.char_indices();
    std::iter::from_fn(move || {
        let mut start = None;
        let mut end = 0;
        for (offset, ch) in text.by_ref() {
            if ch.is_alphanumeric() || unicode_normalization::char::is_combining_mark(ch) {
                start.get_or_insert(offset);
                end = offset + ch.len_utf8();
            } else if start.is_some() && !matches!(ch, '-' | '\u{27}' | '\u{2019}') {
                break;
            }
        }
        start.map(|from| from..end)
    })
}

pub(crate) fn is_address(token: &str) -> bool {
    token.starts_with("www.") || token.contains("://") || token.contains('@')
}
