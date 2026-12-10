//! Turkish hyphenation by rule ([`ProofLang::Tr`](crate::ProofLang::Tr)).
//!
//! Turkish words are split at syllables according to Turkish Language Association (TDK) rules.
//! Because Turkish syllable boundaries are fully regular, they can be determined directly by rule
//! without needing external pattern files or word lists:
//! - Turkish vowels: `a`, `e`, `ı`, `i`, `o`, `ö`, `u`, `ü`, and `â`, `î`, `û` (`hi-kâ-ye`,
//!   `dük-kân`), lowercase and uppercase.
//! - A single consonant between two vowels joins the following syllable (`ba-lık`, `a-ra-ba`).
//! - Of two consonants between two vowels, the first stays with the preceding syllable and the
//!   second joins the next (`öğ-ren-ci`, `sev-gi`, `kar-deş`).
//! - Of three consonants between two vowels, the first two stay with the preceding syllable and the
//!   third joins the next (`türk-çe`, `alt-lık`, `sürp-riz`).
//! - In compound words, syllable division follows pronunciation across the boundary (`ba-şöğ-ret-men`,
//!   `il-ko-kul`), which matches the general vowel/consonant distribution rules.
//!
//! A single letter left at the end or start of a line is ruled out by the paragraph's
//! [`Limits`](crate::hyphen::Limits).

/// Is `c` a Turkish vowel?
pub fn is_vowel(c: char) -> bool {
    matches!(
        c,
        'a' | 'e'
            | 'ı'
            | 'i'
            | 'o'
            | 'ö'
            | 'u'
            | 'ü'
            | 'â'
            | 'î'
            | 'û'
            | 'A'
            | 'E'
            | 'I'
            | 'İ'
            | 'O'
            | 'Ö'
            | 'U'
            | 'Ü'
            | 'Â'
            | 'Î'
            | 'Û'
    )
}

/// Is `c` a Turkish letter?
pub(crate) fn is_letter(c: char) -> bool {
    c.is_alphabetic()
}

/// Break points of a Turkish word (char indices; a hyphen goes before that char).
/// Empty for words with fewer than two vowels or containing non-alphabetic characters.
pub fn points(word: &[char]) -> Vec<usize> {
    let mut boundaries = Vec::new();
    let mut previous = None;
    for (at, &letter) in word.iter().enumerate() {
        if !is_letter(letter) {
            return Vec::new();
        }
        if is_vowel(letter) {
            if let Some(vowel) = previous {
                // In a consonant cluster the final consonant opens the next syllable.
                boundaries.push(if at == vowel + 1 { at } else { at - 1 });
            }
            previous = Some(at);
        }
    }
    boundaries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(w: &str) -> String {
        let chars: Vec<char> = w.chars().collect();
        let pts = points(&chars);
        let mut out = String::new();
        for (i, c) in chars.iter().enumerate() {
            if pts.contains(&i) {
                out.push('-');
            }
            out.push(*c);
        }
        out
    }

    #[test]
    fn syllables_follow_turkish_rules() {
        assert_eq!(split("balık"), "ba-lık");
        assert_eq!(split("araba"), "a-ra-ba");
        assert_eq!(split("öğrenci"), "öğ-ren-ci");
        assert_eq!(split("altlık"), "alt-lık");
        assert_eq!(split("sevgi"), "sev-gi");
        assert_eq!(split("türkçe"), "türk-çe");
        assert_eq!(split("saat"), "sa-at");
        assert_eq!(split("şiir"), "şi-ir");
        assert_eq!(split("ilkokul"), "il-ko-kul");
        assert_eq!(split("başöğretmen"), "ba-şöğ-ret-men");
    }

    /// CodeRabbit on craft-libs#484: `â`, `î` and `û` are vowels, and the module doc's examples
    /// are the ones the rules give.
    #[test]
    fn circumflex_vowels_and_doc_examples() {
        assert_eq!(split("dükkân"), "dük-kân");
        assert_eq!(split("hikâye"), "hi-kâ-ye");
        assert_eq!(split("kâğıt"), "kâ-ğıt");
        assert_eq!(split("millî"), "mil-lî");
        assert_eq!(split("kardeş"), "kar-deş");
        assert_eq!(split("sürpriz"), "sürp-riz");
    }

    #[test]
    fn short_or_non_words_stay_unsplit() {
        assert_eq!(split(""), "");
        assert_eq!(split("a"), "a");
        assert_eq!(split("ve"), "ve");
        assert_eq!(split("Türk"), "Türk");
        assert_eq!(split("123"), "123");
        assert_eq!(split("araba-ev"), "araba-ev");
    }
}
