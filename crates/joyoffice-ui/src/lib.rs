//! Product-neutral presentation primitives. No editor, command or persistence state.
//!
//! Applications select their brand and own accessibility, focus routing and
//! activation. These surfaces supply shared visuals and native icon resources.
pub use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Icon,
    input::{Input, InputState},
};
use gpui_kit::{Div, ParentElement, Styled, div, px, rgb};
use std::path::Path;

pub use joyoffice_l10n::{Catalog, CatalogSet, L10nIssue, Plural, UiLocale};
pub use joyoffice_theme::{Brand, Palette, ThemePreset};
mod updates;
pub use updates::{start_updates, update_section};
mod appearance;
pub use appearance::{AppliedTheme, apply_theme, theme_preview, theme_preview_for};
mod language;
pub use language::{
    AppliedLocale, apply_locale, current_locale, language_header_trigger, language_menu,
    language_options_section, language_status_trigger, theme_label,
};
mod ribbon;
pub use ribbon::{ribbon_group, ribbon_group_footer};
mod save_changes;
pub use save_changes::{
    open_save_conflict_dialog, save_changes_backdrop, save_changes_panel, save_conflict_status,
};
mod document_tabs;
pub use document_tabs::{
    AppliedDocumentTabs, DOCUMENT_TAB_BAR_HEIGHT, DocumentTabActions, DocumentTabLabel,
    DocumentTabs, apply_document_tabs, close_tab_label, document_tab_bar, document_tab_name,
    document_tabs_enabled, document_tabs_options_section,
};
mod save_dialog;
pub use save_dialog::prompt_for_document_path;
mod branding;
pub use branding::{product_logo, product_window_options};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux_graphics;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use linux_graphics::prepare_desktop_graphics;
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
pub fn prepare_desktop_graphics() -> Result<(), String> {
    Ok(())
}

/// The Kit task must live until the native window and its root view are ready.
/// Publish the handle only on the UI thread, after the opening frame.
pub type WindowResult<V> = Result<(gpui_kit::AnyWindowHandle, gpui_kit::Entity<V>), String>;

pub fn open_window<V: gpui_kit::Render>(
    options: gpui_kit::WindowOptions,
    cx: &mut gpui_kit::App,
    build: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::Entity<V> + 'static,
    ready: impl FnOnce(WindowResult<V>, &mut gpui_kit::App) + 'static,
) {
    let opening = gpui_kit::open_window(options, cx, build);
    cx.spawn(async move |cx| {
        let result = opening.await.map_err(|error| error.to_string());
        cx.update(move |cx| ready(result, cx));
    })
    .detach();
}

/// Call from the launch callback if the first window could not be opened.
/// Linux starts calloop *after* this callback and clears earlier stop requests.
pub fn quit_after_startup_failure(cx: &gpui_kit::App) {
    #[cfg(target_os = "linux")]
    cx.spawn(async |cx| {
        cx.update(|cx| cx.quit());
    })
    .detach();
    #[cfg(not(target_os = "linux"))]
    cx.quit();
}

/// Human-readable label for an existing path. Use the original path for I/O.
pub fn display_path(path: &Path) -> String {
    let display = path.to_string_lossy();
    #[cfg(windows)]
    if let Some(std::path::Component::Prefix(prefix)) = path.components().next() {
        use std::path::Prefix::{VerbatimDisk, VerbatimUNC};
        match prefix.kind() {
            VerbatimDisk(_) => return display[4..].to_owned(),
            VerbatimUNC(_, _) => return format!(r"\\{}", &display[8..]),
            _ => {}
        }
    }
    display.into_owned()
}

/// Logical pixels; document zoom never changes application chrome dimensions.
pub mod metrics {
    pub const CONTROL: f32 = 30.0;
    pub const HEADER: f32 = 48.0;
    pub const TAB: f32 = 36.0;
    pub const STATUS: f32 = 32.0;
    pub const ICON: f32 = 18.0;
    pub const RADIUS: f32 = 6.0;
    pub const CARD_RADIUS: f32 = 10.0;
}

pub fn control(palette: Palette, enabled: bool, selected: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .h(px(metrics::CONTROL))
        .px_2()
        .gap_2()
        .rounded(px(metrics::RADIUS))
        .border_1()
        .border_color(if selected {
            rgb(palette.accent).into()
        } else {
            gpui_kit::transparent_black()
        })
        .bg(if selected {
            rgb(palette.selected).into()
        } else {
            gpui_kit::transparent_black()
        })
        .text_color(rgb(if !enabled {
            palette.disabled
        } else if selected {
            palette.accent
        } else {
            palette.text
        }))
        .text_size(px(13.0))
}

pub fn card(palette: Palette) -> Div {
    div()
        .bg(rgb(palette.surface))
        .text_color(rgb(palette.text))
        .border_1()
        .border_color(rgb(palette.border))
        .rounded(px(metrics::CARD_RADIUS))
}

/// A section heading inside a task pane or form. Identity stays with the caller.
pub fn section(palette: Palette, title: impl Into<gpui_kit::SharedString>) -> Div {
    div()
        .pt_3()
        .pb_1()
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(rgb(palette.text))
        .child(title.into())
}

/// Keep labels and their controls together when a form reflows or scrolls.
pub fn field(palette: Palette, label: impl Into<gpui_kit::SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .min_w_0()
        .text_size(px(12.0))
        .text_color(rgb(palette.muted))
        .child(label.into())
}

/// Use a stable identifier independent of the translated name. Clearing through
/// Kit emits the same change event as editing, so filters stay in sync.
pub fn search_input(
    state: &gpui_kit::Entity<InputState>,
    id: &'static str,
    label: impl Into<gpui_kit::SharedString>,
) -> Input {
    Input::new(state)
        .id(id)
        .accessibility_id(id)
        .aria_label(label)
        .role(gpui_kit::Role::SearchInput)
        .cleanable(true)
}

pub fn icon(name: IconName, size: f32, color: u32) -> Icon {
    Icon::new(name).size(px(size)).text_color(rgb(color))
}
