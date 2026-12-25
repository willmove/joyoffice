use crate::storage::{
    load_document_tabs, load_locale, load_theme, save_document_tabs, save_locale, save_theme,
};
use joyoffice_l10n::UiLocale;
use joyoffice_theme::ThemePreset;

#[test]
fn appearance_store_round_trips_and_rejects_unknown_or_oversized_input() -> Result<(), String> {
    let root = std::env::temp_dir().join(format!(
        "joydeck-appearance-{}-{}",
        std::process::id(),
        crate::storage::test_preference_id()
    ));
    assert_eq!(load_theme(&root)?, ThemePreset::ClassicLight);
    for theme in ThemePreset::ALL {
        save_theme(&root, theme)?;
        assert_eq!(load_theme(&root)?, theme);
    }
    let path = root.join("appearance.v1");
    for invalid in ["future-theme".to_string(), "x".repeat(129)] {
        std::fs::write(&path, &invalid).map_err(|e| e.to_string())?;
        assert!(load_theme(&root).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).map_err(|e| e.to_string())?,
            invalid
        );
    }
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())
}

#[test]
fn language_store_round_trips_and_rejects_unknown_or_oversized_input() -> Result<(), String> {
    let root = std::env::temp_dir().join(format!(
        "joydeck-language-{}-{}",
        std::process::id(),
        crate::storage::test_preference_id()
    ));
    assert_eq!(load_locale(&root)?, UiLocale::ZhCn);
    for locale in UiLocale::ALL {
        save_locale(&root, locale)?;
        assert_eq!(load_locale(&root)?, locale);
    }
    let path = root.join("language.v1");
    for invalid in ["xx-ZZ".to_string(), "x".repeat(65)] {
        std::fs::write(&path, &invalid).map_err(|e| e.to_string())?;
        assert!(load_locale(&root).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).map_err(|e| e.to_string())?,
            invalid
        );
    }
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())
}

#[test]
fn document_tabs_store_defaults_off_round_trips_and_rejects_invalid_input() -> Result<(), String> {
    let root = std::env::temp_dir().join(format!(
        "joydeck-doc-tabs-{}-{}",
        std::process::id(),
        crate::storage::test_preference_id()
    ));
    assert!(!load_document_tabs(&root)?);
    save_document_tabs(&root, true)?;
    assert!(load_document_tabs(&root)?);
    save_document_tabs(&root, false)?;
    assert!(!load_document_tabs(&root)?);
    let path = root.join("document-tabs.v1");
    for invalid in ["yes".to_string(), "x".repeat(17)] {
        std::fs::write(&path, &invalid).map_err(|e| e.to_string())?;
        assert!(load_document_tabs(&root).is_err());
    }
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())
}
