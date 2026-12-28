//! Safe native services and JoySheet-specific settings storage.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
pub mod printing;
pub mod windows;

#[cfg(test)]
#[path = "tests/appearance.rs"]
mod appearance_tests;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub dark: bool,
    pub theme: Option<String>,
    pub language: String,
    pub recent: Vec<String>,
    pub recent_fonts: Vec<String>,
    pub autosave: bool,
    pub formula_bar: bool,
    pub autocomplete: bool,
    pub recovery: bool,
    pub animations: bool,
    pub document_tabs: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            dark: false,
            theme: None,
            language: "zh".into(),
            recent: Vec::new(),
            recent_fonts: Vec::new(),
            autosave: false,
            formula_bar: true,
            autocomplete: true,
            recovery: true,
            animations: false,
            document_tabs: false,
        }
    }
}
pub fn config_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("JOYSHEET_CONFIG_DIR").filter(|p| !p.is_empty()) {
        return PathBuf::from(path);
    }
    if cfg!(target_os = "windows")
        && let Some(path) = std::env::var_os("LOCALAPPDATA").filter(|p| !p.is_empty())
    {
        PathBuf::from(path).join("Joysheet")
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Library/Application Support/Joysheet")
    } else if let Some(path) = std::env::var_os("XDG_CONFIG_HOME").filter(|p| !p.is_empty()) {
        PathBuf::from(path).join("joysheet")
    } else {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(".config").join("joysheet")
    }
}

/// An explicit allowlist prevents dropping executable files or folders into the document loader.
pub fn workbook_paths(paths: impl IntoIterator<Item = PathBuf>) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    for path in paths.into_iter().take(33) {
        if result.len() == 32 {
            return Err("Open at most 32 workbooks at once".into());
        }
        if !path.is_file()
            || !path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                ["xlsx", "xlsm", "xltx", "xltm", "xls", "xlsb", "ods", "csv", "tsv", "txt", "json"].iter().any(|v| e.eq_ignore_ascii_case(v))
            })
        {
            return Err(format!("Unsupported workbook: {}", path.display()));
        }
        result.push(path.to_string_lossy().into_owned());
    }
    if result.is_empty() {
        return Err("No workbook files supplied".into());
    }
    Ok(result)
}
pub fn local_open_path(value: &str) -> Result<PathBuf, String> {
    if value.starts_with("file:") {
        url::Url::parse(value).map_err(|e| e.to_string())?.to_file_path().map_err(|_| "Invalid file URL".into())
    } else if value.contains("://") {
        Err("Only local workbook file URLs are supported".into())
    } else {
        Ok(PathBuf::from(value))
    }
}
impl Preferences {
    pub fn theme_preset(&self) -> joyoffice_theme::ThemePreset {
        self.theme
            .as_deref()
            .and_then(joyoffice_theme::ThemePreset::from_id)
            .unwrap_or(joyoffice_theme::ThemePreset::default_for(joyoffice_theme::Brand::Sheet, self.dark))
    }

    pub fn set_theme(&mut self, theme: joyoffice_theme::ThemePreset) {
        self.theme = Some(theme.id().into());
        self.dark = theme.is_dark();
    }

    pub fn ui_locale(&self) -> joyoffice_l10n::UiLocale {
        joyoffice_l10n::UiLocale::from_tag(&self.language).unwrap_or_default()
    }

    pub fn set_locale(&mut self, locale: joyoffice_l10n::UiLocale) {
        self.language = locale.tag().into();
    }

    pub fn load() -> Self {
        let mut prefs: Self =
            std::fs::read(config_dir().join("preferences.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        prefs.dark = prefs.theme_preset().is_dark();
        prefs
    }
    pub fn save(&self) -> Result<(), String> {
        let dir = config_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let temporary = dir.join(format!("preferences-{}.tmp", std::process::id()));
        std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&temporary, dir.join("preferences.json")).map_err(|e| e.to_string())
    }
    pub fn remember(&mut self, path: String) {
        self.recent.retain(|p| p != &path);
        self.recent.insert(0, path);
        self.recent.truncate(20);
    }
    pub fn remember_font(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 255 || name.chars().any(char::is_control) {
            return;
        }
        self.recent_fonts.retain(|f| f.to_lowercase() != name.to_lowercase());
        self.recent_fonts.insert(0, name.to_string());
        self.recent_fonts.truncate(8);
    }
}
pub async fn pick_open() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("JoySheet — 打开工作簿 / Open workbook")
        .add_filter("Workbooks", &["xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv", "json"])
        .pick_file()
        .await
        .map(|file| file.path().to_path_buf())
}
pub async fn pick_save(name: &str) -> Option<PathBuf> {
    pick_save_in(name, None).await
}
pub async fn pick_save_in(name: &str, directory: Option<&std::path::Path>) -> Option<PathBuf> {
    pick_save_in_for_locale(name, directory, joyoffice_l10n::UiLocale::En).await
}
pub async fn pick_save_in_for_locale(name: &str, directory: Option<&std::path::Path>, locale: joyoffice_l10n::UiLocale) -> Option<PathBuf> {
    let workbook = if locale.is_zh_cn() { "Excel 工作簿 (*.xlsx)" } else { "Excel Workbook (*.xlsx)" };
    let dialog = rfd::AsyncFileDialog::new();
    let dialog = match directory {
        Some(directory) => dialog.set_directory(directory),
        None => dialog,
    };
    dialog
        .set_title("JoySheet — 另存为 / Save as")
        .set_file_name(name)
        .add_filter(workbook, &["xlsx"])
        .add_filter("CSV", &["csv"])
        .add_filter("PDF", &["pdf"])
        .save_file()
        .await
        .map(|file| file.path().to_path_buf())
}
pub async fn pick_embedded() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().set_title("插入对象 — 由文件创建 / Create from file").pick_file().await.map(|f| f.path().to_path_buf())
}
pub async fn pick_extracted(name: &str) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().set_title("保存嵌入文件 / Save embedded file").set_file_name(name).save_file().await.map(|f| f.path().to_path_buf())
}
pub async fn pick_picture() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("插入图片 / Insert picture")
        .add_filter("Pictures", &["png", "jpg", "jpeg"])
        .pick_file()
        .await
        .map(|f| f.path().to_path_buf())
}
#[derive(Default)]
pub struct Clipboard {
    inner: Option<arboard::Clipboard>,
}

#[derive(PartialEq, Eq)]
pub struct ClipboardContent {
    pub text: String,
    pub html: Option<String>,
}

// arboard 3.7.0 wraps the fragment in a UTF-8 document on NSPasteboard.
// Predict exactly what we wrote. Reading back here could remember another
// application's intervening copy as our own, even with different HTML.
fn exported_html(fragment: &str) -> String {
    #[cfg(target_os = "macos")]
    {
        format!(r#"<html><head><meta http-equiv="content-type" content="text/html; charset=utf-8"></head><body>{fragment}</body></html>"#)
    }
    #[cfg(not(target_os = "macos"))]
    {
        fragment.to_owned()
    }
}

// Windows on the same engine share its rich clipboard, even with separate native handles.
static LAST_WRITTEN: std::sync::Mutex<Option<ClipboardContent>> = std::sync::Mutex::new(None);
impl Clipboard {
    fn native(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.inner.is_none() {
            self.inner = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        self.inner.as_mut().ok_or_else(|| "clipboard unavailable".into())
    }
    pub fn write(&mut self, text: &str, html: Option<&str>) -> Result<(), String> {
        match html {
            Some(html) => self.native()?.set_html(html, Some(text)).map_err(|e| e.to_string())?,
            None => self.native()?.set_text(text).map_err(|e| e.to_string())?,
        }
        *LAST_WRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(ClipboardContent { text: text.into(), html: html.map(exported_html) });
        Ok(())
    }
    pub fn read_external(&mut self) -> Option<ClipboardContent> {
        let native = self.native().ok()?;
        let text = native.get_text().ok()?;
        let html = native.get().html().ok().filter(|html| html.len() <= 16 * 1024 * 1024);
        let content = ClipboardContent { text, html };
        // Preserve the in-process workbook clipboard while both exported
        // flavors still match. Identical display text can have different HTML.
        let last = LAST_WRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (last.as_ref() != Some(&content)).then_some(content)
    }
}
