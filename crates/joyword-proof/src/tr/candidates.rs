//! Turkish spelling candidates in the order consumed by the review dialog.

use std::iter;

use crate::affix_suggest::Splice;

const ALPHABET: &str = "abcçdefgğhıijklmnoöprsştuüvyz";
// Each position has two spellings. The compatibility limit includes the original spelling.
const MAX_ACCENT_POSITIONS: usize = 10;

pub(super) fn visit_diacritics(word: &str, mut visit: impl FnMut(&str) -> bool) -> bool {
    let choices: Vec<_> = word
        .char_indices()
        .filter_map(|(start, letter)| {
            let alternate = match letter {
                'c' => 'ç',
                'ç' => 'c',
                'g' => 'ğ',
                'ğ' => 'g',
                'i' => 'ı',
                'ı' => 'i',
                'o' => 'ö',
                'ö' => 'o',
                's' => 'ş',
                'ş' => 's',
                'u' => 'ü',
                'ü' => 'u',
                _ => return None,
            };
            Some((start, start + letter.len_utf8(), alternate))
        })
        .take(MAX_ACCENT_POSITIONS)
        .collect();

    let mut candidate = String::with_capacity(word.len());
    // The rightmost eligible position changes first. Zero is the unmodified word.
    for mask in 1..1_u16 << choices.len() {
        candidate.clear();
        let mut copied = 0;
        for (&(start, end, alternate), bit) in choices.iter().zip((0..choices.len()).rev()) {
            if mask & (1 << bit) != 0 {
                candidate.push_str(&word[copied..start]);
                candidate.push(alternate);
                copied = end;
            }
        }
        candidate.push_str(&word[copied..]);
        if visit(&candidate) {
            return true;
        }
    }
    false
}

pub(super) fn visit_typos(word: &str, mut visit: impl FnMut(&str) -> bool) -> bool {
    let letters: Vec<_> = word.char_indices().collect();
    let mut edit = Splice::new(word);

    // Every adjacent swap precedes every deletion, substitution and insertion.
    for adjacent in letters.windows(2) {
        let (start, left) = adjacent[0];
        let (middle, right) = adjacent[1];
        if left != right && visit(edit.apply(start, middle + right.len_utf8(), [right, left])) {
            return true;
        }
    }
    for &(start, letter) in &letters {
        if visit(edit.apply(start, start + letter.len_utf8(), [])) {
            return true;
        }
    }
    for &(start, letter) in &letters {
        for replacement in ALPHABET
            .chars()
            .filter(|&replacement| replacement != letter)
        {
            if visit(edit.apply(start, start + letter.len_utf8(), [replacement])) {
                return true;
            }
        }
    }
    let boundaries = letters
        .iter()
        .map(|&(start, _)| start)
        .chain(iter::once(word.len()));
    for start in boundaries {
        for letter in ALPHABET.chars() {
            if visit(edit.apply(start, start, [letter])) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diacritic_order_budget_and_early_stop() {
        let mut candidates = Vec::new();
        assert!(!visit_diacritics("cş", |candidate| {
            candidates.push(candidate.to_owned());
            false
        }));
        assert_eq!(candidates, ["cs", "çş", "çs"]);

        let mut count = 0;
        assert!(!visit_diacritics("ccccccccccc", |candidate| {
            assert!(candidate.ends_with('c'));
            count += 1;
            false
        }));
        assert_eq!(count, 1023);
        assert!(visit_diacritics("cş", |candidate| {
            assert_eq!(candidate, "cs");
            true
        }));
    }
}
