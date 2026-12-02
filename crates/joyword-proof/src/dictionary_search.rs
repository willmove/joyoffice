//! Resolve Hunspell pairs using the product's installed-locale precedence.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

type Pair = (PathBuf, PathBuf);

pub(super) fn file_pair(directory: &Path, name: &str, installed_pack: bool) -> Option<Pair> {
    let affix = directory.join(format!("{name}.aff"));
    let dictionary = directory.join(format!("{name}.dic"));
    let regular = |path: &Path| {
        if installed_pack {
            path.symlink_metadata()
                .is_ok_and(|metadata| metadata.is_file())
        } else {
            path.is_file()
        }
    };
    (regular(&affix) && regular(&dictionary)).then_some((affix, dictionary))
}

fn unique_pairs<'a>(
    visits: impl Iterator<Item = (&'a PathBuf, &'a str, bool)>,
    limit: usize,
) -> Vec<Pair> {
    let mut seen = HashSet::new();
    visits
        .filter_map(|(folder, name, pack)| {
            let pair = file_pair(folder, name, pack)?;
            seen.insert(pair.1.clone()).then_some(pair)
        })
        .take(limit)
        .collect()
}

pub(super) fn prioritized(
    names: &[&str],
    user: &[PathBuf],
    regional: &[PathBuf],
    system: &[PathBuf],
    alternate: &[PathBuf],
    limit: usize,
) -> Vec<Pair> {
    let tag = |name: &str| name.to_ascii_lowercase().replace('_', "-");
    let primary = names.first().map(|name| tag(name));
    let (exact, fallback): (Vec<_>, Vec<_>) = names.iter().copied().partition(|name| {
        primary
            .as_ref()
            .is_some_and(|primary| *primary == tag(name))
    });
    let packs = [crate::packs::SPELLING];
    let passes = [
        (user, names, false),
        (regional, &packs[..], true),
        (system, &exact, false),
        (alternate, &packs[..], true),
        (system, &fallback, false),
    ];
    let visits = passes.into_iter().flat_map(|(folders, aliases, pack)| {
        folders
            .iter()
            .flat_map(move |folder| aliases.iter().map(move |alias| (folder, *alias, pack)))
    });
    unique_pairs(visits, limit)
}

pub(super) fn in_directories(dirs: &[PathBuf], names: &[&str], limit: usize) -> Vec<Pair> {
    let visits = names
        .iter()
        .flat_map(|&alias| dirs.iter().map(move |folder| (folder, alias, false)));
    unique_pairs(visits, limit)
}
