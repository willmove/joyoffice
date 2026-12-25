//! Window-independent preview state. No second editable document model.
pub mod advanced;
pub mod authoring;
pub mod editing;
pub mod epub;
pub mod equation;
pub mod formatting;
pub mod l10n;
mod legacy_recovery;
pub mod mail_merge;
pub mod markdown;
pub mod prefs;
#[cfg(any(windows, test))]
mod print_process;
pub mod printing;
pub mod proposal_target;
pub mod reader;
#[cfg(test)]
mod ribbon_tests;
pub mod storage;
pub mod visual;

pub use legacy_recovery::{legacy_recovery_directory, validate_legacy_recovery_record};

pub use joyoffice_theme::ThemePreset;
use l10n::Locale;
use prefs::{Loaded, PrefsStore};

pub struct CommandSpec {
    pub id: &'static str,
    pub enabled: bool,
}
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "file.new",
        enabled: true,
    },
    CommandSpec {
        id: "view.zoom_in",
        enabled: true,
    },
    CommandSpec {
        id: "view.zoom_out",
        enabled: true,
    },
    CommandSpec {
        id: "view.zoom_reset",
        enabled: true,
    },
    CommandSpec {
        id: "view.theme",
        enabled: true,
    },
    CommandSpec {
        id: "view.language",
        enabled: true,
    },
    CommandSpec {
        id: "file.open",
        enabled: false,
    },
    CommandSpec {
        id: "file.save",
        enabled: false,
    },
    CommandSpec {
        id: "edit.undo",
        enabled: false,
    },
    CommandSpec {
        id: "edit.redo",
        enabled: false,
    },
];

pub struct Shell {
    pub locale: Locale,
    pub dark: bool,
    pub theme: ThemePreset,
    pub document_tabs: bool,
    pub zoom: u16,
    pub document_number: u32,
    pub notice: Option<String>,
    store: Option<PrefsStore>,
    preferences: Option<Loaded>,
}

impl Default for Shell {
    fn default() -> Self {
        let (store, preferences) = prefs::default_config_dir().map_or((None, None), |root| {
            let store = PrefsStore::new(root.join("migration-preview"));
            let loaded = store.load_with_legacy(&root, Locale::ZhCn);
            (Some(store), Some(loaded))
        });
        let mut shell = Self {
            locale: preferences
                .as_ref()
                .map_or(Locale::ZhCn, |p| p.prefs.ui_locale),
            dark: false,
            theme: ThemePreset::VerdantLight,
            document_tabs: false,
            zoom: 100,
            document_number: 1,
            notice: None,
            store,
            preferences,
        };
        shell.reload_appearance();
        shell
    }
}

impl Shell {
    fn reload_appearance(&mut self) {
        if let Some(loaded) = &self.preferences {
            self.dark = loaded
                .prefs
                .unknown
                .iter()
                .any(|(k, v)| k == "preview.theme" && v == "dark");
            self.theme = loaded
                .prefs
                .unknown
                .iter()
                .find(|(k, _)| k == "appearance.theme")
                .and_then(|(_, v)| ThemePreset::from_id(v))
                .unwrap_or(ThemePreset::default_for(
                    joyoffice_theme::Brand::Word,
                    self.dark,
                ));
            self.dark = self.theme.is_dark();
            self.document_tabs = loaded
                .prefs
                .unknown
                .iter()
                .find(|(k, _)| k == "window.document_tabs")
                .is_some_and(|(_, v)| v.eq_ignore_ascii_case("true"));
        }
    }

    pub fn set_document_tabs(&mut self, enabled: bool) -> Result<(), String> {
        let previous = self.document_tabs;
        self.document_tabs = enabled;
        if let Err(error) = self.persist() {
            self.document_tabs = previous;
            return Err(error);
        }
        Ok(())
    }

    pub fn set_theme(&mut self, theme: ThemePreset) -> Result<(), String> {
        let previous = (self.theme, self.dark);
        self.theme = theme;
        self.dark = theme.is_dark();
        if let Err(error) = self.persist() {
            (self.theme, self.dark) = previous;
            return Err(error);
        }
        Ok(())
    }
    pub fn recovery_interval(&self) -> Option<std::time::Duration> {
        let minutes = self.preferences.as_ref()?.prefs.autosave_minutes;
        (minutes > 0).then(|| std::time::Duration::from_secs(u64::from(minutes) * 60))
    }

    pub fn new_page_preset(&self) -> Option<prefs::PagePreset> {
        self.preferences
            .as_ref()
            .map(|loaded| loaded.prefs.new_page)
    }

    pub fn review_author(&self) -> &str {
        self.preferences
            .as_ref()
            .map_or("", |loaded| loaded.prefs.author_name.trim())
    }

    pub fn apply_session_preferences(&self, reader: &mut reader::Reader) {
        reader.set_review_author(self.review_author());
        if let Some(loaded) = &self.preferences {
            reader.session.prefs.units = Some(loaded.prefs.units.engine_unit());
        }
    }

    pub fn save_general_preferences(
        &mut self,
        reader: &mut reader::Reader,
        author: &str,
        units: prefs::Units,
    ) -> Result<(), String> {
        if reader.is_composing() {
            return Err("Finish or cancel the composition first".into());
        }
        let (Some(store), Some(loaded)) = (&self.store, &self.preferences) else {
            return Err("Preferences directory unavailable".into());
        };
        let mut updated = loaded.clone();
        let author = if author != reader.engine().author {
            let normalized = joyword_engine::cmd::file::validate_author(reader.engine(), author)
                .map_err(|e| e.to_string())?;
            updated.prefs.author_name = normalized.clone();
            Some(normalized)
        } else {
            None
        };
        updated.prefs.units = units;
        store
            .save(&updated)
            .map_err(|e| format!("Preferences: {e}"))?;
        self.preferences = Some(updated);
        if let Some(author) = author {
            reader.set_review_author(&author);
        }
        reader.session.prefs.units = Some(units.engine_unit());
        Ok(())
    }

    pub fn recent_documents(&self) -> &[std::path::PathBuf] {
        self.preferences
            .as_ref()
            .map_or(&[], |loaded| loaded.prefs.recent.as_slice())
    }

    pub fn remember_document(&mut self, path: &std::path::Path) -> Result<(), String> {
        if let Some(loaded) = &self.preferences
            && loaded
                .prefs
                .recent
                .first()
                .is_none_or(|first| first != path)
        {
            let mut updated = loaded.clone();
            updated.prefs.add_recent(path.to_path_buf());
            if updated.writable {
                updated = self.persist_candidate(updated)?;
            }
            self.preferences = Some(updated);
        }
        Ok(())
    }

    pub fn set_locale(&mut self, locale: Locale) -> Result<(), String> {
        let previous = self.locale;
        self.locale = locale;
        if let Err(error) = self.persist() {
            self.locale = previous;
            return Err(error);
        }
        Ok(())
    }

    pub fn tr(&self, zh: &'static str, en: &'static str) -> &'static str {
        if self.locale == Locale::ZhCn { zh } else { en }
    }
    pub fn title(&self) -> String {
        format!(
            "{} {} — JoyWord",
            self.tr("未命名", "Untitled"),
            self.document_number
        )
    }
    pub fn execute(&mut self, id: &str) -> Result<(), String> {
        let spec = COMMANDS
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| format!("Unknown command: {id}"))?;
        if !spec.enabled {
            return Err(self
                .tr(
                    "此功能尚未接入，当前桌面为 DOCX 只读预览。",
                    "This feature is not connected. This desktop provides read-only DOCX preview.",
                )
                .into());
        }
        let previous_appearance = (self.locale, self.dark, self.theme);
        match id {
            "file.new" => {
                self.document_number = self
                    .document_number
                    .checked_add(1)
                    .ok_or("Document counter exhausted")?
            }
            "view.zoom_in" => self.zoom = self.zoom.saturating_add(10).min(200),
            "view.zoom_out" => self.zoom = self.zoom.saturating_sub(10).max(50),
            "view.zoom_reset" => self.zoom = 100,
            "view.theme" => {
                self.dark = !self.dark;
                self.theme = self.theme.with_dark(self.dark);
            }
            "view.language" => self.locale = self.locale.next(),
            _ => return Err(format!("Command is not implemented: {id}")),
        }
        if matches!(id, "view.theme" | "view.language")
            && let Err(error) = self.persist()
        {
            (self.locale, self.dark, self.theme) = previous_appearance;
            return Err(error);
        }
        Ok(())
    }
    fn persist(&mut self) -> Result<(), String> {
        if let Some(loaded) = &self.preferences {
            self.preferences = Some(self.persist_candidate(loaded.clone())?);
        }
        Ok(())
    }

    fn persist_candidate(&self, mut loaded: Loaded) -> Result<Loaded, String> {
        if let Some(store) = &self.store {
            loaded.prefs.ui_locale = self.locale;
            loaded.prefs.unknown.retain(|(k, _)| {
                k != "preview.theme" && k != "appearance.theme" && k != "window.document_tabs"
            });
            loaded
                .prefs
                .unknown
                .push(("appearance.theme".into(), self.theme.id().into()));
            loaded.prefs.unknown.push((
                "preview.theme".into(),
                if self.dark { "dark" } else { "light" }.into(),
            ));
            loaded.prefs.unknown.push((
                "window.document_tabs".into(),
                if self.document_tabs { "true" } else { "false" }.into(),
            ));
            store
                .save(&loaded)
                .map_err(|e| format!("Preferences: {e}"))?;
        }
        Ok(loaded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn isolated() -> Shell {
        Shell {
            locale: Locale::ZhCn,
            dark: false,
            theme: ThemePreset::VerdantLight,
            document_tabs: false,
            zoom: 100,
            document_number: 1,
            notice: None,
            store: None,
            preferences: None,
        }
    }
    #[test]
    fn unavailable_commands_do_not_mutate_preview() {
        let mut shell = isolated();
        assert!(shell.execute("file.save").is_err());
        assert!(shell.execute("format.bold").is_err());
        assert_eq!(shell.document_number, 1);
        assert_eq!(shell.zoom, 100);
    }
    #[test]
    fn zoom_is_bounded_and_new_does_not_create_editable_state() -> Result<(), String> {
        let mut shell = isolated();
        for _ in 0..100 {
            shell.execute("view.zoom_out")?;
        }
        assert_eq!(shell.zoom, 50);
        for _ in 0..100 {
            shell.execute("view.zoom_in")?;
        }
        assert_eq!(shell.zoom, 200);
        shell.execute("file.new")?;
        assert_eq!(shell.document_number, 2);
        Ok(())
    }

    #[test]
    fn saved_page_preset_applies_to_new_documents() -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let legacy = root.path().join("preferences.conf");
        let store = PrefsStore::new(root.path().join("migration-preview"));
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let settings = "schema=1\nui.locale=en\nnew.page=A4\n";
        std::fs::write(&legacy, settings)?;
        let mut active = store.load_with_legacy(root.path(), Locale::ZhCn);
        let shell = Shell {
            preferences: Some(active.clone()),
            ..isolated()
        };
        let a4 = reader::Reader::blank_with_preset(shell.new_page_preset(), &cancel)?;
        assert!((a4.summary.pages[0].width - 595.28).abs() < 0.05);
        assert!((a4.summary.pages[0].height - 841.89).abs() < 0.05);
        let destination = root.path().join("A4.docx");
        a4.save_job(destination.clone(), true)?.run()?;
        let reopened = reader::Reader::open(&destination, &cancel)?;
        assert!((reopened.summary.pages[0].width - 595.28).abs() < 0.05);

        active.prefs.new_page = prefs::PagePreset::Letter;
        store.save(&active)?;
        let shell = Shell {
            preferences: Some(store.load_with_legacy(root.path(), Locale::ZhCn)),
            ..isolated()
        };
        let letter = reader::Reader::blank_with_preset(shell.new_page_preset(), &cancel)?;
        assert_eq!(letter.summary.pages[0].width, 612.0);
        assert_eq!(letter.summary.pages[0].height, 792.0);
        assert_eq!(std::fs::read_to_string(legacy)?, settings);
        Ok(())
    }

    #[test]
    fn general_preferences_apply_after_successful_save() -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let legacy = root.path().join("preferences.conf");
        let settings = "schema=1\nauthor.name=Before\nunits=pt\nfuture.key=keep\n";
        std::fs::write(&legacy, settings)?;
        let store = PrefsStore::new(root.path().join("migration-preview"));
        let mut shell = Shell {
            preferences: Some(store.load_with_legacy(root.path(), Locale::ZhCn)),
            store: Some(store),
            ..isolated()
        };
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let mut reader = reader::Reader::blank(&cancel)?;
        shell.apply_session_preferences(&mut reader);
        assert_eq!(reader.engine().author, "Before");
        assert_eq!(reader.engine().units(), joyword_geom::Unit::Points);

        shell.save_general_preferences(&mut reader, "  审阅者  ", prefs::Units::Millimeters)?;
        assert_eq!(reader.engine().author, "审阅者");
        assert_eq!(reader.engine().units(), joyword_geom::Unit::Millimeters);
        assert!(!reader.is_dirty());
        let active = root.path().join("migration-preview/preferences.conf");
        let saved = std::fs::read_to_string(&active)?;
        assert!(saved.contains("author.name=审阅者\n"));
        assert!(saved.contains("units=mm\n"));
        assert!(saved.contains("future.key=keep\n"));
        assert_eq!(std::fs::read_to_string(legacy)?, settings);

        reader.execute("review.restrict", &serde_json::json!({"mode": "readOnly"}))?;
        assert!(
            shell
                .save_general_preferences(&mut reader, "Unauthorized", prefs::Units::Inches)
                .is_err()
        );
        assert_eq!(reader.engine().author, "审阅者");
        assert_eq!(reader.engine().units(), joyword_geom::Unit::Millimeters);
        assert_eq!(std::fs::read_to_string(&active)?, saved);

        let mut new_reader = reader::Reader::blank(&cancel)?;
        shell.apply_session_preferences(&mut new_reader);
        std::fs::remove_file(&active)?;
        std::fs::create_dir(&active)?;
        assert!(
            shell
                .save_general_preferences(&mut new_reader, "Unwritten", prefs::Units::Centimeters)
                .is_err()
        );
        assert_eq!(shell.review_author(), "审阅者");
        assert_eq!(new_reader.engine().author, "审阅者");
        assert_eq!(new_reader.engine().units(), joyword_geom::Unit::Millimeters);
        Ok(())
    }

    #[test]
    fn failed_appearance_save_keeps_shell_and_preferences_unchanged()
    -> Result<(), Box<dyn std::error::Error>> {
        for command in ["view.theme", "view.language"] {
            let root = tempfile::tempdir()?;
            let store = PrefsStore::new(root.path());
            let path = store.path();
            std::fs::write(&path, "schema=1\nui.locale=zh-CN\n")?;
            let mut shell = Shell {
                preferences: Some(store.load(Locale::ZhCn)),
                store: Some(store),
                ..isolated()
            };
            let before = shell.preferences.clone();
            let external = "schema=1\nauthor.name=External\n";
            std::fs::write(&path, external)?;
            assert!(shell.execute(command).is_err());
            assert_eq!(shell.locale, Locale::ZhCn);
            assert!(!shell.dark);
            assert_eq!(shell.preferences, before);
            assert_eq!(std::fs::read_to_string(&path)?, external);
        }
        Ok(())
    }

    #[test]
    fn preset_save_failure_rolls_back_and_legacy_dark_preferences_still_load()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let store = PrefsStore::new(root.path());
        let path = store.path();
        std::fs::write(&path, "schema=1\npreview.theme=dark\ncustom.setting=keep\n")?;
        let mut shell = Shell {
            preferences: Some(store.load(Locale::ZhCn)),
            store: Some(store),
            ..isolated()
        };
        shell.reload_appearance();
        assert_eq!(shell.theme, ThemePreset::VerdantDark);
        let external = "schema=1\nauthor.name=External\n";
        std::fs::write(&path, external)?;
        assert!(shell.set_theme(ThemePreset::SandstoneLight).is_err());
        assert_eq!(shell.theme, ThemePreset::VerdantDark);
        assert!(shell.dark);
        assert_eq!(std::fs::read_to_string(path)?, external);
        Ok(())
    }

    #[test]
    fn failed_recent_save_can_retry_the_same_path_after_lock_release()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let store = PrefsStore::new(root.path());
        let path = store.path();
        let mut shell = Shell {
            preferences: Some(store.load(Locale::ZhCn)),
            store: Some(store),
            ..isolated()
        };
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.path().join(".preferences-save.lock"))?;
        lock.try_lock()?;
        let recent = root.path().join("document.docx");
        assert!(shell.remember_document(&recent).is_err());
        assert!(shell.recent_documents().is_empty());
        assert!(!path.exists());
        drop(lock);
        shell.remember_document(&recent)?;
        assert_eq!(shell.recent_documents(), std::slice::from_ref(&recent));
        let reloaded = PrefsStore::new(root.path()).load(Locale::ZhCn);
        assert_eq!(reloaded.prefs.recent, [recent]);
        Ok(())
    }

    #[test]
    fn appearance_commands_commit_and_persist_repeated_successful_changes()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let store = PrefsStore::new(root.path());
        let mut shell = Shell {
            preferences: Some(store.load(Locale::ZhCn)),
            store: Some(store),
            ..isolated()
        };
        shell.set_theme(ThemePreset::AzureDark)?;
        assert!(shell.dark);
        shell.execute("view.language")?;
        assert_eq!(shell.locale, Locale::En);
        shell.execute("view.theme")?;
        assert!(!shell.dark);
        assert_eq!(shell.theme, ThemePreset::AzureLight);
        shell.reload_appearance();
        assert_eq!(shell.theme, ThemePreset::AzureLight);
        let reloaded = PrefsStore::new(root.path()).load(Locale::ZhCn);
        assert_eq!(reloaded.prefs.ui_locale, Locale::En);
        assert!(
            reloaded
                .prefs
                .unknown
                .contains(&("preview.theme".into(), "light".into()))
        );
        Ok(())
    }

    #[test]
    fn document_tabs_defaults_off_and_persists_round_trip() -> Result<(), Box<dyn std::error::Error>>
    {
        let root = tempfile::tempdir()?;
        let store = PrefsStore::new(root.path());
        let mut shell = Shell {
            preferences: Some(store.load(Locale::ZhCn)),
            store: Some(store),
            ..isolated()
        };
        shell.reload_appearance();
        assert!(!shell.document_tabs);
        shell.set_document_tabs(true)?;
        assert!(shell.document_tabs);
        let store2 = PrefsStore::new(root.path());
        let mut reloaded = Shell {
            preferences: Some(store2.load(Locale::ZhCn)),
            store: Some(store2),
            ..isolated()
        };
        reloaded.reload_appearance();
        assert!(reloaded.document_tabs);
        reloaded.set_document_tabs(false)?;
        let store3 = PrefsStore::new(root.path());
        let mut reloaded_off = Shell {
            preferences: Some(store3.load(Locale::ZhCn)),
            store: Some(store3),
            ..isolated()
        };
        reloaded_off.reload_appearance();
        assert!(!reloaded_off.document_tabs);
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod test_support {
    /// rustix::mkfifoat is not exported on Apple targets. Use the system utility
    /// for test fixtures on Unix, keeping FIFO coverage enabled on macOS too.
    pub(crate) fn make_fifo(path: &std::path::Path) -> std::io::Result<()> {
        if !path.is_absolute() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "FIFO fixture path must be absolute",
            ));
        }
        let output = std::process::Command::new("/usr/bin/mkfifo")
            .args(["-m", "600"])
            .arg(path)
            .output()?;
        if !output.status.success() {
            return Err(std::io::Error::other(format!(
                "mkfifo fixture failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(())
    }
}
