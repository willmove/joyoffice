//! Per-language Hunspell loading, caching and session overrides.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::affix::AffixDict;

/// A dictionary a language reads: the affix engine's ([`AffixDict`]) or its Turkish adapter.
pub(crate) trait Dictionary: Default + Send + Sync {
    /// The installed `.aff` and `.dic` files, read.
    fn load(aff: &Path, dic: &Path) -> Result<Self, String>;
    /// Hunspell `.aff` and `.dic` text (decoded to UTF-8), parsed.
    fn parse(aff: &str, dic: &str) -> Result<Self, String>;
    /// No words: the language has no spelling marks.
    fn is_empty(&self) -> bool;
}

impl Dictionary for AffixDict {
    fn load(aff: &Path, dic: &Path) -> Result<Self, String> {
        crate::hunspell::load(aff, dic)
    }

    fn parse(aff: &str, dic: &str) -> Result<Self, String> {
        AffixDict::from_hunspell(aff, dic, &[])
    }

    fn is_empty(&self) -> bool {
        AffixDict::is_empty(self)
    }
}

/// What every language's slot answers, whatever its dictionary type (the language table in
/// lib.rs holds them side by side).
pub(crate) trait Slot: Sync {
    /// See [`DictSlot::name`].
    fn name(&self) -> &'static str;
    /// See [`DictSlot::installed_path`].
    fn installed_path(&self) -> Option<PathBuf>;
    /// See [`DictSlot::has_dictionary`].
    fn has_dictionary(&self) -> bool;
    /// See [`DictSlot::reload`].
    fn reload(&self);
    /// See [`DictSlot::names`].
    #[cfg(test)]
    fn names(&self) -> &'static [&'static str];
}

impl<D: Dictionary> Slot for DictSlot<D> {
    fn name(&self) -> &'static str {
        DictSlot::name(self)
    }

    fn installed_path(&self) -> Option<PathBuf> {
        DictSlot::installed_path(self)
    }

    fn has_dictionary(&self) -> bool {
        DictSlot::has_dictionary(self)
    }

    fn reload(&self) {
        DictSlot::reload(self);
    }

    #[cfg(test)]
    fn names(&self) -> &'static [&'static str] {
        DictSlot::names(self)
    }
}

/// Each installed-folder selection owns a separate lazy load. Readers can
/// finish using an old selection while a reload or override is published.
enum DictionaryGeneration<D> {
    Discovered(OnceLock<Arc<D>>),
    Override(Arc<D>),
}

impl<D> DictionaryGeneration<D> {
    fn ready(&self) -> Option<&Arc<D>> {
        match self {
            Self::Discovered(value) => value.get(),
            Self::Override(value) => Some(value),
        }
    }

    fn get(&self, load: impl FnOnce() -> D) -> &Arc<D> {
        match self {
            Self::Discovered(value) => value.get_or_init(|| Arc::new(load())),
            Self::Override(value) => value,
        }
    }
}

/// A language's active dictionary source.
pub(crate) struct DictSlot<D> {
    names: &'static [&'static str],
    english: &'static str,
    current: RwLock<Option<Arc<DictionaryGeneration<D>>>>,
}

impl<D: Dictionary> DictSlot<D> {
    pub(crate) const fn new(names: &'static [&'static str], english: &'static str) -> Self {
        Self {
            names,
            english,
            current: RwLock::new(None),
        }
    }

    fn read(&self) -> RwLockReadGuard<'_, Option<Arc<DictionaryGeneration<D>>>> {
        self.current.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Option<Arc<DictionaryGeneration<D>>>> {
        self.current.write().unwrap_or_else(PoisonError::into_inner)
    }

    fn generation(&self) -> Arc<DictionaryGeneration<D>> {
        if let Some(active) = self.read().as_ref() {
            return Arc::clone(active);
        }
        Arc::clone(
            self.write()
                .get_or_insert_with(|| Arc::new(DictionaryGeneration::Discovered(OnceLock::new()))),
        )
    }

    pub(crate) fn name(&self) -> &'static str {
        self.names.first().copied().unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn names(&self) -> &'static [&'static str] {
        self.names
    }

    pub(crate) fn get(&self) -> Arc<D> {
        let generation = self.generation();
        if let Some(ready) = generation.ready() {
            return Arc::clone(ready);
        }
        // Only the first reader of this generation does discovery and parsing.
        // It does so without holding the source lock.
        let loaded = generation.get(|| self.load_from_folder());
        let active = self.read();
        Arc::clone(
            active
                .as_deref()
                .and_then(DictionaryGeneration::ready)
                .unwrap_or(loaded),
        )
    }

    fn load_from_folder(&self) -> D {
        let name = self.name();
        let Some((aff, dic)) = crate::hunspell::find(self.names) else {
            crate::hunspell::clear_load_error(name);
            log::info!(
                "{} spelling: no Hunspell {name} dictionary installed",
                self.english
            );
            return D::default();
        };
        let result = D::load(&aff, &dic);
        match crate::hunspell::note_load(name, &dic, result) {
            Ok(dictionary) => dictionary,
            Err(error) => {
                log::warn!("{} spelling: {error}", self.english);
                D::default()
            }
        }
    }

    /// Parse before switching sources, so a rejected install leaves the active
    /// dictionary available.
    pub(crate) fn install(&self, aff: &str, dic: &str) -> Result<(), String> {
        let dictionary = Arc::new(D::parse(aff, dic)?);
        *self.write() = Some(Arc::new(DictionaryGeneration::Override(dictionary)));
        Ok(())
    }

    pub(crate) fn reload(&self) {
        *self.write() = None;
    }

    pub(crate) fn installed_path(&self) -> Option<PathBuf> {
        if matches!(
            self.read().as_deref(),
            Some(DictionaryGeneration::Override(_))
        ) {
            return None;
        }
        crate::hunspell::find(self.names).map(|(_, dictionary)| dictionary)
    }

    pub(crate) fn has_dictionary(&self) -> bool {
        !self.get().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_override_keeps_the_current_dictionary() -> Result<(), String> {
        let slot: DictSlot<AffixDict> = DictSlot::new(&["zz_SLOT_TEST"], "Test");
        assert!(!slot.has_dictionary());
        slot.install("", "1\nkot\n")?;
        assert!(slot.install("FLAG bogus\n", "1\npoo\n").is_err());
        assert!(slot.get().check("kot"));
        assert_eq!(slot.installed_path(), None);
        slot.reload();
        assert!(!slot.has_dictionary());
        Ok(())
    }

    #[test]
    fn a_retired_load_cannot_fill_the_new_generation() {
        let slot: DictSlot<AffixDict> = DictSlot::new(&["zz_SLOT_RELOAD_TEST"], "Test");
        let retired = slot.generation();
        slot.reload();
        let current = slot.generation();
        assert!(!Arc::ptr_eq(&retired, &current));
        let _ = retired.get(AffixDict::default);
        assert!(current.ready().is_none());
        let published = slot.get();
        assert!(
            current
                .ready()
                .is_some_and(|cached| Arc::ptr_eq(cached, &published))
        );
    }

    #[test]
    fn concurrent_readers_share_one_discovered_dictionary() -> Result<(), String> {
        use std::sync::{
            Barrier,
            atomic::{AtomicUsize, Ordering},
        };
        let generation = DictionaryGeneration::<usize>::Discovered(OnceLock::new());
        let read_barrier = Barrier::new(4);
        let parses = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            let threads: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        read_barrier.wait();
                        Arc::clone(generation.get(|| parses.fetch_add(1, Ordering::Relaxed)))
                    })
                })
                .collect();
            let values: Vec<_> = threads
                .into_iter()
                .map(|thread| {
                    thread
                        .join()
                        .map_err(|_| "dictionary reader panicked".to_owned())
                })
                .collect::<Result<_, _>>()?;
            assert_eq!(parses.load(Ordering::Relaxed), 1);
            assert!(
                values
                    .windows(2)
                    .all(|pair| Arc::ptr_eq(&pair[0], &pair[1]))
            );
            Ok(())
        })
    }
}
