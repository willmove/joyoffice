//! Mixed text and byte flags in a UTF-8 Hunspell affix file.

use super::dictionary_codec::{flag_bytes, text_and_flags};

const SINGLE_FLAGS: &[&str] = &[
    "CIRCUMFIX",
    "COMPOUNDBEGIN",
    "COMPOUNDEND",
    "COMPOUNDFLAG",
    "COMPOUNDFORBIDFLAG",
    "COMPOUNDLAST",
    "COMPOUNDFIRST",
    "COMPOUNDMIDDLE",
    "COMPOUNDPERMITFLAG",
    "COMPOUNDROOT",
    "FORBIDDENWORD",
    "FORCEUCASE",
    "GENERATE",
    "HU_KOTOHANGZO",
    "KEEPCASE",
    "LEMMA_PRESENT",
    "NEEDAFFIX",
    "NOSUGGEST",
    "ONLYINCOMPOUND",
    "ONLYROOT",
    "PSEUDOROOT",
    "SUBSTANDARD",
    "WARN",
];

fn separator(byte: &u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

#[derive(Clone)]
struct Fields<'a> {
    rest: &'a [u8],
    offset: usize,
}

impl<'a> Iterator for Fields<'a> {
    type Item = (usize, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let gap = self.rest.iter().take_while(|byte| separator(byte)).count();
        self.rest = &self.rest[gap..];
        self.offset += gap;
        let len = self
            .rest
            .iter()
            .position(separator)
            .unwrap_or(self.rest.len());
        if len == 0 {
            return None;
        }
        let (word, rest) = self.rest.split_at(len);
        let offset = self.offset;
        self.rest = rest;
        self.offset += len;
        Some((offset, word))
    }
}

pub(super) fn decode_affix(source: &[u8]) -> Result<String, String> {
    let mut result = String::with_capacity(source.len());
    for (index, line) in source.split_inclusive(|&byte| byte == b'\n').enumerate() {
        if line.is_ascii() {
            result.extend(line.iter().copied().map(char::from));
            continue;
        }
        let (body, ending) = line
            .strip_suffix(b"\n")
            .map_or((line, ""), |body| (body, "\n"));
        decode_line(body, &mut result, index + 1)?;
        result.push_str(ending);
    }
    Ok(result)
}

fn decode_line(body: &[u8], out: &mut String, line: usize) -> Result<(), String> {
    let mut fields = Fields {
        rest: body,
        offset: 0,
    };
    let Some((directive_offset, directive)) = fields.next() else {
        out.push_str(&String::from_utf8_lossy(body));
        return Ok(());
    };
    let directive = directive.strip_prefix(b"\xef\xbb\xbf").unwrap_or(directive);
    let location = || format!(".aff line {line}");
    let key = strict_text(directive, line)?;
    if key.starts_with('#') || matches!(key, "NAME" | "HOME" | "VERSION" | "LANG" | "AM") {
        out.push_str(&String::from_utf8_lossy(body));
        return Ok(());
    }

    let mut args = fields.clone().map(|(_, field)| field);
    let first = args.next();
    let second = args.next();
    let third = args.next();
    let comment_from = comment_after(key, first, second, third);
    let mut cursor = body.len() - fields.rest.len();
    out.push_str(strict_text(&body[..directive_offset], line)?);
    out.push_str(strict_text(&body[directive_offset..cursor], line)?);
    for (i, (offset, word)) in fields.enumerate() {
        out.push_str(strict_text(&body[cursor..offset], line)?);
        if i >= comment_from && word.starts_with(b"#") {
            out.push_str(&String::from_utf8_lossy(&body[offset..]));
            return Ok(());
        }
        match (key, i) {
            ("AF" | "COMPOUNDRULE" | "SYLLABLENUM", 0) => out.push_str(&flag_bytes(word)),
            ("PFX" | "SFX", 2) | ("CHECKCOMPOUNDPATTERN", 0 | 1) => {
                out.push_str(&text_and_flags(word, location)?);
            }
            ("PFX" | "SFX", 0) => out.push(char::from(word[0])),
            (key, 0) if SINGLE_FLAGS.contains(&key) => out.push(char::from(word[0])),
            _ => out.push_str(strict_text(word, line)?),
        }
        cursor = offset + word.len();
    }
    out.push_str(strict_text(&body[cursor..], line)?);
    Ok(())
}

fn strict_text(field: &[u8], line: usize) -> Result<&str, String> {
    std::str::from_utf8(field).map_err(|error| format!(".aff line {line}: not UTF-8: {error}"))
}

fn comment_after(
    key: &str,
    first: Option<&[u8]>,
    second: Option<&[u8]>,
    third: Option<&[u8]>,
) -> usize {
    let is_count = |word: Option<&[u8]>| {
        word.and_then(|value| std::str::from_utf8(value).ok())
            .is_some_and(|value| value.parse::<usize>().is_ok())
    };
    match key {
        "PFX" | "SFX" if matches!(second, Some(b"Y" | b"N")) && is_count(third) => 3,
        "PFX" | "SFX" => 4,
        "REP"
        | "ICONV"
        | "OCONV"
        | "PHONE"
        | "MAP"
        | "BREAK"
        | "AF"
        | "AM"
        | "COMPOUNDRULE"
        | "CHECKCOMPOUNDPATTERN"
            if is_count(first) && second.is_none_or(|word| word.starts_with(b"#")) =>
        {
            1
        }
        "REP" | "ICONV" | "OCONV" | "PHONE" => 2,
        "CHECKCOMPOUNDPATTERN" => 3,
        _ => 1,
    }
}
