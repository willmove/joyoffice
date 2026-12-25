//! Multi-window and optional multi-tab document host for JoyWord.
use crate::document_view::OpenSource;
use crate::{CloseTab, JoyWord, NewDocument, NextTab, OpenDocument, PreviousTab, Quit, control};
use gpui::prelude::*;
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, EventEmitter, Global, KeyBinding, Render,
    SharedString, Subscription, WeakEntity, Window, WindowBounds, WindowOptions, div, px, rgb,
    size,
};
use gpui_kit as gpui;
use joyoffice_ui::{
    Brand, DocumentTabActions, DocumentTabLabel, DocumentTabs, Palette, ThemePreset, UiLocale,
    apply_document_tabs, display_path, document_tab_bar, document_tabs_enabled,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(crate) enum TabRequest {
    Open(OpenSource),
    OpenFiles(Vec<PathBuf>),
    CloseConfirmed,
    CloseCancelled,
    ThemeChanged(ThemePreset),
    LocaleChanged(UiLocale),
    DocumentTabsChanged(bool),
    PreferencesChanged,
    LegacyRecoveryUsed,
}

impl EventEmitter<TabRequest> for JoyWord {}

/// Process-wide registry of open JoyWord windows so multi-window mode can
/// deduplicate already-open paths, propagate preferences, and route `--control`.
#[derive(Default)]
pub(crate) struct WordWindows {
    pub(crate) windows: Vec<(AnyWindowHandle, WeakEntity<WordTabs>)>,
    pub(crate) active: Option<(AnyWindowHandle, WeakEntity<WordTabs>)>,
    pub(crate) next_untitled: u32,
}

impl Global for WordWindows {}

impl WordWindows {
    fn next_number(cx: &mut App) -> u32 {
        cx.update_global::<Self, _>(|reg, _| {
            if reg.next_untitled == 0 {
                reg.next_untitled = 1;
            }
            let n = reg.next_untitled;
            reg.next_untitled = reg.next_untitled.saturating_add(1);
            n
        })
    }

    fn register(handle: AnyWindowHandle, view: &Entity<WordTabs>, cx: &mut App) {
        let weak = view.downgrade();
        cx.update_global::<Self, _>(|reg, _| {
            reg.windows
                .retain(|(h, w)| *h != handle && w.upgrade().is_some());
            reg.windows.push((handle, weak.clone()));
            reg.active = Some((handle, weak));
        });
    }

    fn set_active(handle: AnyWindowHandle, weak: WeakEntity<WordTabs>, cx: &mut App) {
        cx.update_global::<Self, _>(|reg, _| {
            reg.active = Some((handle, weak));
        });
    }

    fn unregister(handle: AnyWindowHandle, cx: &mut App) {
        cx.update_global::<Self, _>(|reg, _| {
            reg.windows
                .retain(|(h, w)| *h != handle && w.upgrade().is_some());
            if reg.active.as_ref().is_some_and(|(h, _)| *h == handle) {
                reg.active = reg.windows.last().cloned();
            }
        });
    }

    pub(crate) fn active_or_any(cx: &App) -> Option<(AnyWindowHandle, Entity<WordTabs>)> {
        let reg = cx.try_global::<Self>()?;
        if let Some((handle, weak)) = &reg.active
            && let Some(entity) = weak.upgrade()
        {
            return Some((*handle, entity));
        }
        reg.windows
            .iter()
            .rev()
            .find_map(|(handle, weak)| weak.upgrade().map(|entity| (*handle, entity)))
    }

    pub(crate) fn live_windows(cx: &App) -> Vec<(AnyWindowHandle, Entity<WordTabs>)> {
        let Some(reg) = cx.try_global::<Self>() else {
            return Vec::new();
        };
        reg.windows
            .iter()
            .filter_map(|(handle, weak)| weak.upgrade().map(|entity| (*handle, entity)))
            .collect()
    }
}

pub(crate) fn open_word_window(
    sources: Vec<OpenSource>,
    cx: &mut App,
    ready: impl FnOnce(joyoffice_ui::WindowResult<WordTabs>, &mut App) + 'static,
) {
    let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
    joyoffice_ui::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(700.0), px(500.0))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("JoyWord".into()),
                ..Default::default()
            }),
            ..joyoffice_ui::product_window_options(Brand::Word)
        },
        cx,
        move |window, cx| {
            let view = cx.new(|cx| WordTabs::new(sources, window, cx));
            let close_view = view.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                let _ = close_view.update(cx, |this, cx| {
                    this.request_window_close(window, cx);
                });
                false
            });
            view
        },
        move |result, cx| {
            if let Ok((handle, view)) = &result {
                WordWindows::register(*handle, view, cx);
            }
            ready(result, cx);
        },
    );
}

pub(crate) fn request_quit_all(cx: &mut App) {
    let windows = WordWindows::live_windows(cx);
    if windows.is_empty() {
        cx.quit();
        return;
    }
    for (handle, tabs) in windows {
        let _ = handle.update(cx, |_, window, cx| {
            tabs.update(cx, |this, cx| {
                this.request_window_close(window, cx);
            });
        });
    }
}

pub(crate) struct WordTabs {
    tabs: DocumentTabs<Entity<JoyWord>>,
    tab_subs: HashMap<u64, Subscription>,
    closing_window: bool,
    closing_tab: Option<u64>,
    legacy_recovery: Option<PathBuf>,
    theme: ThemePreset,
    locale: UiLocale,
    _activation: Subscription,
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn clone_source(source: &OpenSource) -> OpenSource {
    match source {
        OpenSource::File(p) => OpenSource::File(p.clone()),
        OpenSource::LegacyRecovery(p) => OpenSource::LegacyRecovery(p.clone()),
        OpenSource::Blank => OpenSource::Blank,
        OpenSource::Template { name, bytes } => OpenSource::Template {
            name: name.clone(),
            bytes,
        },
    }
}

pub(crate) fn bind_tab_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-w", CloseTab, Some("JoyWordWindow")),
        KeyBinding::new("cmd-w", CloseTab, Some("JoyWordWindow")),
        KeyBinding::new("ctrl-tab", NextTab, Some("JoyWordWindow")),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, Some("JoyWordWindow")),
        KeyBinding::new("ctrl-pagedown", NextTab, Some("JoyWordWindow")),
        KeyBinding::new("ctrl-pageup", PreviousTab, Some("JoyWordWindow")),
        KeyBinding::new("ctrl-n", NewDocument, Some("JoyWordWindow")),
        KeyBinding::new("cmd-n", NewDocument, Some("JoyWordWindow")),
        KeyBinding::new("ctrl-o", OpenDocument, Some("JoyWordWindow")),
        KeyBinding::new("cmd-o", OpenDocument, Some("JoyWordWindow")),
        KeyBinding::new("cmd-q", Quit, Some("JoyWordWindow")),
        KeyBinding::new("ctrl-q", Quit, Some("JoyWordWindow")),
    ]);
}

impl WordTabs {
    pub(crate) fn new(
        sources: Vec<OpenSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        if cx.try_global::<WordWindows>().is_none() {
            cx.set_global(WordWindows::default());
        }
        let initial_shell = joyword_shell::Shell::default();
        let theme = initial_shell.theme;
        let locale = initial_shell.locale;
        if cx
            .try_global::<joyoffice_ui::AppliedDocumentTabs>()
            .is_none()
        {
            cx.set_global(joyoffice_ui::AppliedDocumentTabs(
                initial_shell.document_tabs,
            ));
        }
        joyoffice_ui::apply_theme(theme, Brand::Word, Some(window), cx);
        joyoffice_ui::apply_locale(locale, cx);
        let activation = cx.observe_window_activation(window, |tabs, window, cx| {
            if window.is_window_active() {
                WordWindows::set_active(window.window_handle(), cx.entity().downgrade(), cx);
            } else {
                tabs.cancel_active_preedit(window, cx);
            }
        });
        let mut host = Self {
            tabs: DocumentTabs::new(),
            tab_subs: HashMap::new(),
            closing_window: false,
            closing_tab: None,
            legacy_recovery: None,
            theme,
            locale,
            _activation: activation,
        };
        let sources = if sources.is_empty() {
            vec![OpenSource::Blank]
        } else {
            sources
        };
        for source in sources {
            host.open_source_in_this_window(source, window, cx);
        }
        host.probe_legacy_recovery(cx);
        host
    }

    fn probe_legacy_recovery(&self, cx: &mut Context<Self>) {
        cx.spawn(async |tabs, cx| {
            let path = cx
                .background_executor()
                .spawn(async { joyword_shell::legacy_recovery_directory() })
                .await;
            if let Some(path) = path {
                let _ = tabs.update(cx, |this, cx| {
                    this.legacy_recovery = Some(path.clone());
                    for view in this.tabs.values() {
                        view.update(cx, |v, cx| {
                            v.legacy_recovery = Some(path.clone());
                            cx.notify();
                        });
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn palette(&self) -> Palette {
        self.theme.palette(Brand::Word)
    }

    pub(crate) fn shows_tab_bar(&self, cx: &App) -> bool {
        document_tabs_enabled(cx) || self.tabs.len() > 1
    }

    pub(crate) fn active_view(&self) -> Option<Entity<JoyWord>> {
        self.tabs.active_value().cloned()
    }

    #[cfg(test)]
    pub(crate) fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    #[cfg(test)]
    pub(crate) fn active_tab_id(&self) -> Option<u64> {
        self.tabs.active()
    }

    fn active_blocks_navigation(&self, cx: &App) -> bool {
        self.tabs.active_value().is_some_and(|v| {
            let view = v.read(cx);
            view.confirm_discard || view.replace_confirm.is_some()
        })
    }

    fn cancel_active_preedit(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_view() {
            view.update(cx, |v, cx| v.cancel_preedit(window, cx));
        }
    }

    fn focus_active(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_view() {
            let focus = {
                let v = view.read(cx);
                if v.confirm_discard {
                    v.discard_focus.clone()
                } else {
                    v.focus.clone()
                }
            };
            window.focus(&focus, cx);
        }
    }

    fn create_tab(&mut self, activate: bool, window: &mut Window, cx: &mut Context<Self>) -> u64 {
        let number = WordWindows::next_number(cx);
        let legacy = self.legacy_recovery.clone();
        let theme = self.theme;
        let locale = self.locale;
        let doc_tabs = document_tabs_enabled(cx);
        let view = cx.new(|cx| {
            let mut v = JoyWord::new(window, cx);
            v.tabbed = true;
            v.shell.document_number = number;
            v.shell.theme = theme;
            v.shell.dark = theme.is_dark();
            v.shell.locale = locale;
            v.shell.document_tabs = doc_tabs;
            v.legacy_recovery = legacy;
            v
        });
        view.update(cx, |this, cx| {
            this.start_blink(cx);
            let focus = this.focus.clone();
            this.subscriptions
                .push(cx.on_blur(&focus, window, |v, window, cx| v.cancel_preedit(window, cx)));
        });
        let id = self.tabs.push(view.clone(), activate);
        let sub = cx.subscribe_in(&view, window, move |tabs, _, event, window, cx| {
            tabs.handle_tab_request(id, event, window, cx);
        });
        self.tab_subs.insert(id, sub);
        id
    }

    fn find_open_path(&self, path: &Path, cx: &App) -> Option<u64> {
        let target = canonical_or_raw(path);
        self.tabs.find(|view| {
            view.read(cx)
                .document_path()
                .is_some_and(|existing| canonical_or_raw(existing) == target)
        })
    }

    fn focus_existing_path_across_windows(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(existing) = self.find_open_path(path, cx) {
            self.select_tab(existing, window, cx);
            return true;
        }
        let self_handle = window.window_handle();
        let target = canonical_or_raw(path);
        for (handle, other) in WordWindows::live_windows(cx) {
            if handle == self_handle {
                continue;
            }
            let found = other.read(cx).find_open_path(&target, cx);
            if let Some(tab_id) = found {
                let _ = handle.update(cx, |_, other_window, cx| {
                    other_window.activate_window();
                    cx.activate(true);
                    other.update(cx, |tabs, cx| {
                        tabs.select_tab(tab_id, other_window, cx);
                    });
                });
                return true;
            }
        }
        false
    }

    fn open_source_in_this_window(
        &mut self,
        source: OpenSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match source {
            OpenSource::File(path) => {
                if let Some(existing) = self.find_open_path(&path, cx) {
                    self.select_tab(existing, window, cx);
                    return;
                }
                let target_id = if let Some(active_id) = self.tabs.active()
                    && self
                        .tabs
                        .get(active_id)
                        .is_some_and(|v| v.read(cx).is_untouched_blank())
                {
                    active_id
                } else {
                    self.cancel_active_preedit(window, cx);
                    self.create_tab(true, window, cx)
                };
                if let Some(view) = self.tabs.get(target_id).cloned() {
                    view.update(cx, |v, cx| v.open_in_tab(OpenSource::File(path), cx));
                }
                self.focus_active(window, cx);
                cx.notify();
            }
            OpenSource::LegacyRecovery(path) => {
                let target_id = if let Some(active_id) = self.tabs.active()
                    && self
                        .tabs
                        .get(active_id)
                        .is_some_and(|v| v.read(cx).is_untouched_blank())
                {
                    active_id
                } else {
                    self.cancel_active_preedit(window, cx);
                    self.create_tab(true, window, cx)
                };
                if let Some(view) = self.tabs.get(target_id).cloned() {
                    view.update(cx, |v, cx| {
                        v.open_in_tab(OpenSource::LegacyRecovery(path), cx)
                    });
                }
                self.focus_active(window, cx);
                cx.notify();
            }
            other @ (OpenSource::Blank | OpenSource::Template { .. }) => {
                self.cancel_active_preedit(window, cx);
                let id = self.create_tab(true, window, cx);
                if let Some(view) = self.tabs.get(id).cloned() {
                    view.update(cx, |v, cx| v.open_in_tab(other, cx));
                }
                self.focus_active(window, cx);
                cx.notify();
            }
        }
    }

    pub(crate) fn open_source(
        &mut self,
        source: OpenSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing_window || self.active_blocks_navigation(cx) {
            return;
        }
        let tabbed_mode = document_tabs_enabled(cx);
        match source {
            OpenSource::File(path) => {
                if self.focus_existing_path_across_windows(&path, window, cx) {
                    return;
                }
                let active_blank = self
                    .tabs
                    .active_value()
                    .is_some_and(|v| v.read(cx).is_untouched_blank());
                if active_blank || tabbed_mode {
                    self.open_source_in_this_window(OpenSource::File(path), window, cx);
                } else {
                    self.cancel_active_preedit(window, cx);
                    let owner = cx.weak_entity();
                    open_word_window(vec![OpenSource::File(path)], cx, move |result, cx| {
                        match result {
                            Ok(_) => cx.activate(true),
                            Err(error) => {
                                let _ = owner.update(cx, |tabs, cx| {
                                    tabs.set_control_notice(
                                        format!("Could not open window: {error}"),
                                        cx,
                                    );
                                });
                            }
                        }
                    });
                }
            }
            OpenSource::LegacyRecovery(path) => {
                let active_blank = self
                    .tabs
                    .active_value()
                    .is_some_and(|v| v.read(cx).is_untouched_blank());
                if active_blank || tabbed_mode {
                    self.open_source_in_this_window(OpenSource::LegacyRecovery(path), window, cx);
                } else {
                    self.cancel_active_preedit(window, cx);
                    open_word_window(vec![OpenSource::LegacyRecovery(path)], cx, |result, cx| {
                        if result.is_ok() {
                            cx.activate(true);
                        }
                    });
                }
            }
            other @ (OpenSource::Blank | OpenSource::Template { .. }) => {
                if tabbed_mode {
                    self.open_source_in_this_window(other, window, cx);
                } else {
                    self.cancel_active_preedit(window, cx);
                    let owner = cx.weak_entity();
                    open_word_window(vec![other], cx, move |result, cx| match result {
                        Ok(_) => cx.activate(true),
                        Err(error) => {
                            let _ = owner.update(cx, |tabs, cx| {
                                tabs.set_control_notice(
                                    format!("Could not open window: {error}"),
                                    cx,
                                );
                            });
                        }
                    });
                }
            }
        }
    }

    pub(crate) fn open_files(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        for path in paths {
            self.open_source(OpenSource::File(path), window, cx);
        }
    }

    pub(crate) fn select_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active() == Some(id) || self.active_blocks_navigation(cx) {
            return;
        }
        self.cancel_active_preedit(window, cx);
        if self.tabs.activate(id) {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn cycle_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 || self.active_blocks_navigation(cx) {
            return;
        }
        self.cancel_active_preedit(window, cx);
        if self.tabs.cycle(forward).is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn request_close_tab(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.tabs.get(id).cloned() else {
            return;
        };
        if self.active_blocks_navigation(cx) && self.tabs.active() != Some(id) {
            return;
        }
        let needs_ui = {
            let v = view.read(cx);
            v.is_dirty() || v.saving || v.markdown.is_some() || v.confirm_discard
        };
        if needs_ui && self.tabs.active() != Some(id) {
            self.cancel_active_preedit(window, cx);
            self.tabs.activate(id);
        }
        self.closing_tab = Some(id);
        view.update(cx, |v, cx| v.request_close(window, cx));
        cx.notify();
    }

    pub(crate) fn request_close_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.active() {
            self.request_close_tab(id, window, cx);
        }
    }

    pub(crate) fn request_window_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.closing_window = true;
        self.advance_window_close(window, cx);
    }

    fn finish_window_removal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.closing_window = false;
        self.closing_tab = None;
        WordWindows::unregister(window.window_handle(), cx);
        window.remove_window();
    }

    fn advance_window_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(id) = self.tabs.active().or_else(|| self.tabs.ids().next()) {
            let Some(view) = self.tabs.get(id).cloned() else {
                break;
            };
            let needs_prompt = {
                let v = view.read(cx);
                v.is_dirty() || v.saving || v.markdown.is_some() || v.confirm_discard
            };
            if needs_prompt {
                self.tabs.activate(id);
                self.closing_tab = Some(id);
                view.update(cx, |v, cx| v.request_close(window, cx));
                self.focus_active(window, cx);
                cx.notify();
                return;
            }
            view.update(cx, |v, cx| {
                v.cancel_open(cx);
                v.clear_images(cx);
                if let Some(r) = v.canvas.reader.as_mut() {
                    r.finish_recovery(false);
                }
            });
            self.tabs.remove(id);
            self.tab_subs.remove(&id);
        }
        if self.tabs.is_empty() {
            self.finish_window_removal(window, cx);
        }
    }

    fn sync_all_tabs(
        &mut self,
        skip: Option<u64>,
        theme: Option<ThemePreset>,
        locale: Option<UiLocale>,
        document_tabs: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        if let Some(theme) = theme {
            self.theme = theme;
        }
        if let Some(locale) = locale {
            self.locale = locale;
        }
        for (tab_id, view) in self.tabs.iter() {
            if Some(tab_id) != skip {
                view.update(cx, |v, cx| {
                    v.sync_shared_preferences(theme, locale, document_tabs);
                    cx.notify();
                });
            }
        }
        cx.notify();
    }

    fn broadcast_preferences(
        &mut self,
        origin_tab: u64,
        theme: Option<ThemePreset>,
        locale: Option<UiLocale>,
        document_tabs: Option<bool>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_all_tabs(Some(origin_tab), theme, locale, document_tabs, cx);
        let self_handle = window.window_handle();
        for (handle, other) in WordWindows::live_windows(cx) {
            if handle != self_handle {
                other.update(cx, |tabs, cx| {
                    tabs.sync_all_tabs(None, theme, locale, document_tabs, cx);
                });
            }
        }
    }

    fn handle_tab_request(
        &mut self,
        id: u64,
        event: &TabRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TabRequest::Open(source) => {
                self.open_source(clone_source(source), window, cx);
            }
            TabRequest::OpenFiles(paths) => {
                self.open_files(paths.clone(), window, cx);
            }
            TabRequest::CloseConfirmed => {
                if let Some(view) = self.tabs.remove(id) {
                    view.update(cx, |v, cx| {
                        v.cancel_open(cx);
                        v.clear_images(cx);
                    });
                }
                self.tab_subs.remove(&id);
                if self.closing_tab == Some(id) {
                    self.closing_tab = None;
                }
                if self.tabs.is_empty() {
                    self.finish_window_removal(window, cx);
                } else if self.closing_window {
                    self.advance_window_close(window, cx);
                } else {
                    self.focus_active(window, cx);
                    cx.notify();
                }
            }
            TabRequest::CloseCancelled => {
                if self.closing_tab == Some(id) {
                    self.closing_tab = None;
                }
                self.closing_window = false;
                cx.notify();
            }
            TabRequest::ThemeChanged(theme) => {
                self.broadcast_preferences(id, Some(*theme), None, None, window, cx);
            }
            TabRequest::LocaleChanged(locale) => {
                self.broadcast_preferences(id, None, Some(*locale), None, window, cx);
            }
            TabRequest::DocumentTabsChanged(enabled) => {
                apply_document_tabs(*enabled, cx);
                self.broadcast_preferences(id, None, None, Some(*enabled), window, cx);
            }
            TabRequest::PreferencesChanged => {
                self.broadcast_preferences(id, None, None, None, window, cx);
            }
            TabRequest::LegacyRecoveryUsed => {
                self.legacy_recovery = None;
                for view in self.tabs.values() {
                    view.update(cx, |v, cx| {
                        v.legacy_recovery = None;
                        cx.notify();
                    });
                }
                let self_handle = window.window_handle();
                for (handle, other) in WordWindows::live_windows(cx) {
                    if handle != self_handle {
                        other.update(cx, |tabs, cx| {
                            tabs.legacy_recovery = None;
                            for view in tabs.tabs.values() {
                                view.update(cx, |v, cx| {
                                    v.legacy_recovery = None;
                                    cx.notify();
                                });
                            }
                            cx.notify();
                        });
                    }
                }
                cx.notify();
            }
        }
    }

    pub(crate) fn control_request(
        &mut self,
        request: &serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<serde_json::Value, String> {
        let Some(view) = self.active_view() else {
            return Err("no active document".into());
        };
        view.update(cx, |v, cx| v.control_request(request, window, cx))
    }

    pub(crate) fn set_control_notice(&mut self, notice: String, cx: &mut Context<Self>) {
        if let Some(view) = self.active_view() {
            view.update(cx, |v, cx| {
                v.shell.notice = Some(notice);
                cx.notify();
            });
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn open_system_files(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.active_view() {
            let busy = {
                let v = view.read(cx);
                v.saving || v.close_pending
            };
            if busy {
                view.update(cx, |v, cx| {
                    v.shell.notice = Some(
                        v.shell
                            .tr(
                                "请先完成保存或关闭，再重新打开文档。",
                                "Finish saving or closing before retrying the open request.",
                            )
                            .into(),
                    );
                    cx.notify();
                });
                return;
            }
        }
        self.open_files(paths, window, cx);
    }

    fn tab_labels(&self, cx: &App) -> Vec<DocumentTabLabel> {
        self.tabs
            .iter()
            .map(|(id, view)| {
                let v = view.read(cx);
                let mut label = DocumentTabLabel::new(id, SharedString::from(v.tab_title()))
                    .dirty(v.is_dirty());
                if let Some(path) = v.document_path() {
                    label = label.detail(SharedString::from(display_path(path)));
                }
                label
            })
            .collect()
    }
}

impl Render for WordTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(active) = self.active_view() {
            let title = active.read(cx).document_title();
            window.set_window_title(&title);
        } else {
            window.set_window_title("JoyWord");
        }
        let p = self.palette();
        let show_tab_bar = self.shows_tab_bar(cx);
        let active_view = self.active_view();
        if let Some(view) = &active_view
            && view.read(cx).tab_bar_visible != show_tab_bar
        {
            view.update(cx, |v, _| v.tab_bar_visible = show_tab_bar);
        }
        let tab_bar = show_tab_bar.then(|| {
            let labels = self.tab_labels(cx);
            let active_id = self.tabs.active();
            let host_select = cx.entity().downgrade();
            let host_close = cx.entity().downgrade();
            let host_new = cx.entity().downgrade();
            let actions = DocumentTabActions::new(
                move |id, window, cx| {
                    let _ = host_select.update(cx, |tabs, cx| tabs.select_tab(id, window, cx));
                },
                move |id, window, cx| {
                    let _ =
                        host_close.update(cx, |tabs, cx| tabs.request_close_tab(id, window, cx));
                },
            )
            .on_new(move |window, cx| {
                let _ = host_new.update(cx, |tabs, cx| {
                    tabs.open_source(OpenSource::Blank, window, cx)
                });
            });
            document_tab_bar(p, self.locale, &labels, active_id, actions)
        });
        div()
            .id("joyword-tabs-root")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .key_context("JoyWordWindow")
            .on_drop(
                cx.listener(|tabs, paths: &gpui::ExternalPaths, window, cx| {
                    let files: Vec<PathBuf> = paths.paths().to_vec();
                    if files.is_empty() {
                        return;
                    }
                    tabs.open_files(files, window, cx);
                }),
            )
            .on_action(cx.listener(|tabs, _: &CloseTab, window, cx| {
                tabs.request_close_active_tab(window, cx);
            }))
            .on_action(cx.listener(|tabs, _: &NextTab, window, cx| {
                tabs.cycle_tab(true, window, cx);
            }))
            .on_action(cx.listener(|tabs, _: &PreviousTab, window, cx| {
                tabs.cycle_tab(false, window, cx);
            }))
            .on_action(cx.listener(|tabs, _: &NewDocument, window, cx| {
                tabs.open_source(OpenSource::Blank, window, cx);
            }))
            .on_action(cx.listener(|tabs, _: &OpenDocument, _, cx| {
                if let Some(view) = tabs.active_view() {
                    view.update(cx, |v, cx| v.pick_open(cx));
                }
            }))
            .on_action(cx.listener(|_, _: &Quit, _, cx| {
                request_quit_all(cx);
            }))
            .children(tab_bar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .children(active_view),
            )
    }
}

pub(crate) fn install_control(port: u16, cx: &mut App) {
    control::install_tabs(port, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    fn wait_for_open(view: &Entity<JoyWord>, cx: &mut gpui::VisualTestContext) {
        for _ in 0..200 {
            cx.run_until_parked();
            let ready = cx.update(|_, cx| {
                let v = view.read(cx);
                !v.canvas.loading && v.canvas.reader.is_some()
            });
            if ready {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("document did not finish opening");
    }

    #[gpui::test]
    fn word_tabs_default_off_and_enabled_open_dedup_cycle_and_close_dirty(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_tab_keys(cx);
            apply_document_tabs(false, cx);
        });
        let dir = std::env::temp_dir().join(format!("joyword-tabs-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let doc_a = dir.join("alpha.docx");
        let doc_b = dir.join("beta.docx");
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let r_a = joyword_shell::reader::Reader::blank(&cancel).unwrap();
        r_a.save_job(doc_a.clone(), true).unwrap().run().unwrap();
        let r_b = joyword_shell::reader::Reader::blank(&cancel).unwrap();
        r_b.save_job(doc_b.clone(), true).unwrap().run().unwrap();

        let (tabs, cx) = cx.add_window_view(|w, cx| WordTabs::new(vec![OpenSource::Blank], w, cx));
        let first_view = cx.update(|_, cx| tabs.read(cx).active_view().unwrap());
        wait_for_open(&first_view, cx);

        // With document_tabs off by default, the single-document window hides the tab bar.
        assert!(!cx.update(|_, cx| tabs.read(cx).shows_tab_bar(cx)));

        // Enable document tabs dynamically -> tab bar becomes visible.
        cx.update(|_, cx| apply_document_tabs(true, cx));
        assert!(cx.update(|_, cx| tabs.read(cx).shows_tab_bar(cx)));

        // Opening a file into an untouched blank tab reuses that tab.
        let first_id = cx.update(|_, cx| tabs.read(cx).active_tab_id().unwrap());
        cx.update(|w, cx| {
            tabs.update(cx, |t, cx| {
                t.open_source(OpenSource::File(doc_a.clone()), w, cx);
            });
        });
        assert_eq!(cx.update(|_, cx| tabs.read(cx).tab_count()), 1);
        assert_eq!(
            cx.update(|_, cx| tabs.read(cx).active_tab_id()),
            Some(first_id)
        );
        wait_for_open(&first_view, cx);

        // Opening a second file creates a second tab and activates it.
        cx.update(|w, cx| {
            tabs.update(cx, |t, cx| {
                t.open_source(OpenSource::File(doc_b.clone()), w, cx);
            });
        });
        assert_eq!(cx.update(|_, cx| tabs.read(cx).tab_count()), 2);
        let second_id = cx.update(|_, cx| tabs.read(cx).active_tab_id().unwrap());
        assert_ne!(first_id, second_id);
        let second_view = cx.update(|_, cx| tabs.read(cx).active_view().unwrap());
        wait_for_open(&second_view, cx);

        // Re-opening doc_a activates the first tab without creating a third.
        cx.update(|w, cx| {
            tabs.update(cx, |t, cx| {
                t.open_source(OpenSource::File(doc_a.clone()), w, cx);
            });
        });
        assert_eq!(cx.update(|_, cx| tabs.read(cx).tab_count()), 2);
        assert_eq!(
            cx.update(|_, cx| tabs.read(cx).active_tab_id()),
            Some(first_id)
        );

        // Cycling moves to the second tab and wraps back.
        cx.update(|w, cx| tabs.update(cx, |t, cx| t.cycle_tab(true, w, cx)));
        assert_eq!(
            cx.update(|_, cx| tabs.read(cx).active_tab_id()),
            Some(second_id)
        );
        cx.update(|w, cx| tabs.update(cx, |t, cx| t.cycle_tab(false, w, cx)));
        assert_eq!(
            cx.update(|_, cx| tabs.read(cx).active_tab_id()),
            Some(first_id)
        );

        // Dirtying the second tab and closing it triggers confirm_discard; cancelling keeps it.
        cx.update(|_, cx| {
            second_view.update(cx, |v, _| {
                v.canvas
                    .reader
                    .as_mut()
                    .unwrap()
                    .execute("text.insert", &serde_json::json!({"text": "edited"}))
                    .unwrap();
            });
        });
        cx.update(|w, cx| tabs.update(cx, |t, cx| t.request_close_tab(second_id, w, cx)));
        assert_eq!(
            cx.update(|_, cx| tabs.read(cx).active_tab_id()),
            Some(second_id)
        );
        assert!(cx.update(|_, cx| second_view.read(cx).confirm_discard));
        cx.update(|w, cx| second_view.update(cx, |v, cx| v.execute("file.keep", w, cx)));
        assert_eq!(cx.update(|_, cx| tabs.read(cx).tab_count()), 2);
        assert!(!cx.update(|_, cx| second_view.read(cx).confirm_discard));

        // Discarding removes the dirty tab and returns focus to the first tab.
        cx.update(|w, cx| tabs.update(cx, |t, cx| t.request_close_tab(second_id, w, cx)));
        cx.update(|w, cx| second_view.update(cx, |v, cx| v.discard_pending(w, cx)));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, cx| tabs.read(cx).tab_count()), 1);
        assert_eq!(
            cx.update(|_, cx| tabs.read(cx).active_tab_id()),
            Some(first_id)
        );

        // Disabling document tabs again hides the tab bar once only 1 tab remains.
        cx.update(|_, cx| apply_document_tabs(false, cx));
        assert!(!cx.update(|_, cx| tabs.read(cx).shows_tab_bar(cx)));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
