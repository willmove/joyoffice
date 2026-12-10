//! Select spelling and hyphenation data from an installed pack inventory.

use std::collections::{BTreeMap, BTreeSet};

use super::{Holds, InstalledPack, is_locale};
use crate::lang::{effective_script, region};

pub(super) fn tag(name: &str) -> String {
    name.to_ascii_lowercase().replace('_', "-")
}

fn primary(tag: &str) -> &str {
    tag.split('-').next().unwrap_or_default()
}

// The catalog's bare Spanish and German packs serve Spain and Germany.
pub(super) fn region_of(locale: &str) -> &str {
    match locale {
        "es" => "es-es",
        "de" => "de-de",
        other => other,
    }
}

fn plain_language(locale: &str) -> Option<&str> {
    let language = primary(locale);
    (effective_script(locale) == effective_script(language)).then_some(language)
}

pub(super) fn region_locales(names: &[&str]) -> Vec<String> {
    let Some(name) = names.first() else {
        return Vec::new();
    };
    let locale = tag(name);
    let base = if region(name).is_none() {
        plain_language(&locale).filter(|language| *language != locale)
    } else {
        None
    };
    std::iter::once(locale.as_str())
        .chain(base)
        .filter(|candidate| is_locale(candidate))
        .map(str::to_owned)
        .collect()
}

pub(super) fn spelling_locales(names: &[&str]) -> Vec<String> {
    let tags = names.iter().map(|name| tag(name)).collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    tags.iter()
        .map(String::as_str)
        .chain(tags.iter().filter_map(|locale| plain_language(locale)))
        .filter(|candidate| is_locale(candidate) && seen.insert(*candidate))
        .map(str::to_owned)
        .collect()
}

#[derive(Default)]
pub(super) struct PackSelection {
    regions: BTreeMap<String, Vec<usize>>,
    scripts: Vec<Option<String>>,
}

impl PackSelection {
    pub(super) fn build(packs: &[(InstalledPack, Holds)]) -> Self {
        let mut selection = Self::default();
        for (index, (pack, _)) in packs.iter().enumerate() {
            selection
                .regions
                .entry(region_of(&pack.locale).to_owned())
                .or_default()
                .push(index);
            selection.scripts.push(effective_script(&pack.locale));
        }
        selection
    }

    pub(super) fn exact(
        &self,
        packs: &[(InstalledPack, Holds)],
        locales: &[String],
        accepts: impl Fn(&Holds) -> bool,
    ) -> Vec<usize> {
        let mut seen = BTreeSet::new();
        locales
            .iter()
            .filter_map(|locale| {
                self.regions
                    .get(locale)?
                    .iter()
                    .copied()
                    .find(|&index| accepts(&packs[index].1))
            })
            .filter(|&index| seen.insert(index))
            .collect()
    }

    pub(super) fn regional(
        &self,
        packs: &[(InstalledPack, Holds)],
        locales: &[String],
        accepts: impl Fn(&Holds) -> bool,
    ) -> Vec<usize> {
        let request = locales
            .iter()
            .map(|locale| (primary(locale), effective_script(locale)))
            .collect::<BTreeSet<_>>();
        let mut found = self.exact(packs, locales, &accepts);
        let selected = found.iter().copied().collect::<BTreeSet<_>>();
        for (index, ((pack, holds), script)) in packs.iter().zip(&self.scripts).enumerate() {
            if accepts(holds)
                && request.iter().any(|(language, expected)| {
                    *language == primary(&pack.locale) && expected == script
                })
                && !selected.contains(&index)
            {
                found.push(index);
            }
        }
        found
    }
}
