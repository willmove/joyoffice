//! Turkish spelling suggestions, ranked by likelihood.
//!
//! Common corrections, diacritic repairs, detached particles and single edits are
//! tried in that order. Suggestions keep Turkish casing and dictionary spellings.

use std::{borrow::Cow, collections::HashSet};

use super::candidates::{visit_diacritics, visit_typos};
use super::dict::TrDict;

/// Common misspellings and their canonical replacements in Turkish.
const COMMON_REPLACEMENTS: &[(&str, &str)] = &[
    ("yalnış", "yanlış"),
    ("yanlız", "yalnız"),
    ("herşey", "her şey"),
    ("herkez", "herkes"),
    ("bir kaç", "birkaç"),
    ("birşey", "bir şey"),
    ("tabiki", "tabii ki"),
    ("orjinal", "orijinal"),
    ("kiprik", "kirpik"),
    ("şöför", "şoför"),
    ("sarmısak", "sarımsak"),
    ("makina", "makine"),
    ("ünvan", "unvan"),
    ("labaratuvar", "laboratuvar"),
    ("laboratuar", "laboratuvar"),
    ("gardolap", "gardırop"),
    ("egzozt", "egzoz"),
    ("egsoz", "egzoz"),
    ("gelcen", "geleceksin"),
    ("gelecen", "geleceksin"),
    ("gitcen", "gideceksin"),
    ("gidecen", "gideceksin"),
    ("yapcan", "yapacaksın"),
    ("yapacan", "yapacaksın"),
    ("edecen", "edeceksin"),
    ("deyil", "değil"),
];

/// Bound the work while allowing long Turkish inflections.
const MAX_LETTERS: usize = 64;

/// Produce spelling suggestions for a misspelled Turkish word.
pub fn suggest(word: &str, max: usize) -> Vec<String> {
    let dict = super::dictionary();
    suggest_with(&dict, word, max)
}

/// Suggest with a given dictionary.
pub fn suggest_with(d: &TrDict, word: &str, max: usize) -> Vec<String> {
    let n = word.chars().count();
    if n == 0 || n > MAX_LETTERS || max == 0 {
        return Vec::new();
    }

    let mut suggestions = Vec::new();
    let mut seen = HashSet::new();

    let lower = turkish_to_lower(word);

    let mut record = |entry: &str| {
        if seen.insert(entry.to_owned()) {
            suggestions.push(match_casing(word, entry));
        }
        suggestions.len() >= max
    };
    for &(misspelling, replacement) in COMMON_REPLACEMENTS {
        if lower == misspelling && record(replacement) {
            return suggestions;
        }
    }
    // Only the correction table handles inputs like "bir kaç".
    if word.contains(char::is_whitespace) {
        return suggestions;
    }

    if !d.is_empty()
        && visit_diacritics(&lower, |candidate| {
            dictionary_entry(d, candidate).is_some_and(|entry| record(&entry))
        })
    {
        return suggestions;
    }

    for particle in ["de", "da", "mi", "mı", "mu", "mü"] {
        if let Some(stem) = lower.strip_suffix(particle)
            && stem.len() > 1
            && (d.is_empty() || d.contains(stem))
            && record(&format!("{stem} {particle}"))
        {
            return suggestions;
        }
    }

    if !d.is_empty()
        && visit_typos(&lower, |candidate| {
            dictionary_entry(d, candidate).is_some_and(|entry| record(&entry))
        })
    {
        return suggestions;
    }

    let capitalized = super::grammar::turkish_capitalize(&lower);
    if capitalized != word
        && (d.is_empty() || d.contains(&capitalized))
        && seen.insert(capitalized.clone())
    {
        suggestions.push(capitalized);
    }
    suggestions
}

/// Turkish lowercase with dotted/dotless I support.
pub fn turkish_to_lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'I' => out.push('ı'),
            'İ' => out.push('i'),
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

/// Turkish uppercase with dotted/dotless I support (`i` -> `İ`, `ı` -> `I`).
pub fn turkish_to_upper(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'i' => out.push('İ'),
            'ı' => out.push('I'),
            other => out.extend(other.to_uppercase()),
        }
    }
    out
}

/// `cand` (lower case) as the dictionary writes it: itself, or capitalized for a name
/// (`İstanbul`), which a lower-case lookup doesn't find.
fn dictionary_entry<'a>(dict: &TrDict, candidate: &'a str) -> Option<Cow<'a, str>> {
    if dict.contains(candidate) {
        return Some(Cow::Borrowed(candidate));
    }
    let capitalized = super::grammar::turkish_capitalize(candidate);
    dict.contains(&capitalized)
        .then_some(Cow::Owned(capitalized))
}

/// Match original casing on suggestion.
fn match_casing(orig: &str, cand: &str) -> String {
    let mut letters = orig.chars().filter(|c| c.is_alphabetic()).peekable();
    if letters.peek().is_some() && letters.all(char::is_uppercase) {
        turkish_to_upper(cand)
    } else if orig.chars().next().is_some_and(char::is_uppercase) {
        super::grammar::turkish_capitalize(cand)
    } else {
        cand.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CodeRabbit on craft-libs#484/#489: a suggestion in capitals uses Turkish capitals
    /// (`İ`, not `I`), and no table entry suggests the word itself.
    #[test]
    fn capitals_are_turkish_and_no_entry_suggests_itself() {
        assert_eq!(match_casing("KİTAPP", "kitap"), "KİTAP");
        assert_eq!(match_casing("ISTANBUL", "istanbul"), "İSTANBUL");
        assert_eq!(match_casing("KAPI", "kapı"), "KAPI");
        assert_eq!(turkish_to_upper("ıiçşğüö"), "IİÇŞĞÜÖ");
        let d = TrDict::from_hunspell("SET UTF-8\n", "2\nkitap\nistanbul\n").unwrap();
        assert!(suggest_with(&d, "KİTAPP", 3).contains(&"KİTAP".to_string()));
        assert!(COMMON_REPLACEMENTS.iter().all(|(a, b)| a != b));
    }

    #[test]
    fn common_replacements_are_suggested() {
        let sugs = suggest("yalnış", 3);
        assert!(sugs.contains(&"yanlış".to_string()));

        let sugs2 = suggest("herkez", 3);
        assert!(sugs2.contains(&"herkes".to_string()));
    }

    #[test]
    fn detached_suffix_is_suggested() {
        let sugs = suggest("geldinmi", 3);
        assert!(sugs.contains(&"geldin mi".to_string()));
    }

    /// craft-libs#496 review: the particle is `de`/`da` whatever consonant comes before it. `te`
    /// and `ta` are only the locative suffix after a voiceless consonant (`kitapta`), written
    /// attached, so `kitapte` is never offered as `kitap te`.
    #[test]
    fn the_detached_particle_is_never_te_or_ta() {
        let d = TrDict::from_hunspell("SET UTF-8\n", "2\nkitap\nsonra\n").unwrap();
        assert!(suggest_with(&d, "kitapde", 8).contains(&"kitap de".to_string()));
        for w in ["kitapte", "kitapta"] {
            let sugs = suggest_with(&d, w, 8);
            assert!(
                !sugs.iter().any(|s| s == "kitap te" || s == "kitap ta"),
                "{w}: {sugs:?}"
            );
        }
    }

    #[test]
    fn overlong_words_get_no_suggestions_promptly() {
        let d = TrDict::from_hunspell(
            "SET UTF-8\nSFX 1 Y 1\nSFX 1 0 lar .\n",
            "2\nkitap/1\nsonra\n",
        )
        .unwrap();
        assert!(suggest_with(&d, "sorna", 3).contains(&"sonra".to_string()));
        assert!(suggest_with(&d, "kitaplr", 3).contains(&"kitaplar".to_string()));
        let t = std::time::Instant::now();
        let long = "a".repeat(100_000);
        assert!(suggest_with(&d, &long, 8).is_empty());
        assert!(!d.contains(&long) && !d.contains(&format!("kitap{long}")));
        assert!(!super::super::is_correct_with(&d, &long));
        // Tens of milliseconds with the caps; without them this ran for over 5 minutes.
        assert!(t.elapsed().as_secs_f64() < 10.0, "{:?}", t.elapsed());
    }

    /// craft-libs#495 review: a name in the dictionary (`İstanbul`, `Ankara`) is found by the
    /// diacritic and typo steps from a lower-case slip, in its dictionary case.
    #[test]
    fn capitalized_stems_are_suggested() {
        let d = TrDict::from_hunspell("SET UTF-8\n", "2\nİstanbul\nAnkara\n").unwrap();
        assert!(
            suggest_with(&d, "istanbu", 3).contains(&"İstanbul".to_string()),
            "{:?}",
            suggest_with(&d, "istanbu", 3)
        );
        assert!(
            suggest_with(&d, "ankraa", 3).contains(&"Ankara".to_string()),
            "{:?}",
            suggest_with(&d, "ankraa", 3)
        );
        assert!(
            suggest_with(&d, "Istanbul", 3).contains(&"İstanbul".to_string()),
            "{:?}",
            suggest_with(&d, "Istanbul", 3)
        );
    }

    #[test]
    fn two_words_get_only_the_tables_replacement() {
        let d = TrDict::from_hunspell("SET UTF-8\n", "2\nbirkaç\nsonra\n").unwrap();
        assert_eq!(suggest_with(&d, "bir kaç", 3), vec!["birkaç".to_string()]);
        // craft-libs#487 review: the table keeps the word's case.
        assert_eq!(suggest_with(&d, "Bir kaç", 3), vec!["Birkaç".to_string()]);
        assert_eq!(suggest_with(&d, "BİR KAÇ", 3), vec!["BİRKAÇ".to_string()]);
        assert_eq!(suggest_with(&d, "Herşey", 3), vec!["Her şey".to_string()]);
        assert!(suggest_with(&d, "sorna sorna", 3).is_empty());
    }

    #[test]
    fn turkish_to_lower_handles_i() {
        assert_eq!(turkish_to_lower("IŞIK"), "ışık");
        assert_eq!(turkish_to_lower("İSTANBUL"), "istanbul");
    }

    #[test]
    fn typo_transposition_is_suggested() {
        crate::tr::test_dict::install();
        let sugs = suggest("sorna", 3);
        assert!(
            sugs.contains(&"sonra".to_string()),
            "sorna should suggest sonra, got {sugs:?}"
        );

        let sugs_gelcen = suggest("gelcen", 3);
        assert!(
            sugs_gelcen.contains(&"geleceksin".to_string()),
            "gelcen should suggest geleceksin, got {sugs_gelcen:?}"
        );
    }
}
