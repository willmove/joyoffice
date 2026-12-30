//! Multi-window and optional multi-tab document host for JoyDeck.
use super::*;
use joyoffice_ui::{
    Brand, DocumentTabActions, DocumentTabLabel, DocumentTabs, display_path, document_tab_bar,
    document_tabs_enabled,
};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug)]
pub(super) enum TabRequest {
    NewDocument,
    NewTemplate(&'static str),
    OpenPaths(Vec<PathBuf>),
    CloseConfirmed,
    CloseCancelled,
}

impl EventEmitter<TabRequest> for Viewer {}

/// Process-wide registry of open JoyDeck editor windows.
#[derive(Default)]
pub(super) struct DeckWindows {
    pub(super) windows: Vec<(AnyWindowHandle, WeakEntity<DeckTabs>)>,
    pub(super) active: Option<(AnyWindowHandle, WeakEntity<DeckTabs>)>,
    next_generation_block: u64,
}

impl Global for DeckWindows {}

impl DeckWindows {
    fn next_generation_base(cx: &mut App) -> u64 {
        if cx.try_global::<Self>().is_none() {
            cx.set_global(Self::default());
        }
        cx.update_global::<Self, _>(|reg, _| {
            if reg.next_generation_block == 0 {
                reg.next_generation_block = 1;
            }
            let base = reg.next_generation_block.saturating_mul(1_000_000);
            reg.next_generation_block = reg.next_generation_block.saturating_add(1);
            base
        })
    }

    pub(super) fn register(handle: AnyWindowHandle, view: &Entity<DeckTabs>, cx: &mut App) {
        if cx.try_global::<Self>().is_none() {
            cx.set_global(Self::default());
        }
        let weak = view.downgrade();
        cx.update_global::<Self, _>(|reg, _| {
            reg.windows
                .retain(|(h, w)| *h != handle && w.upgrade().is_some());
            reg.windows.push((handle, weak.clone()));
            reg.active = Some((handle, weak));
        });
    }

    pub(super) fn set_active(handle: AnyWindowHandle, weak: WeakEntity<DeckTabs>, cx: &mut App) {
        if cx.try_global::<Self>().is_none() {
            cx.set_global(Self::default());
        }
        cx.update_global::<Self, _>(|reg, _| {
            reg.active = Some((handle, weak));
        });
    }

    pub(super) fn unregister(handle: AnyWindowHandle, cx: &mut App) {
        if cx.try_global::<Self>().is_none() {
            return;
        }
        cx.update_global::<Self, _>(|reg, _| {
            reg.windows
                .retain(|(h, w)| *h != handle && w.upgrade().is_some());
            if reg.active.as_ref().is_some_and(|(h, _)| *h == handle) {
                reg.active = reg.windows.last().cloned();
            }
        });
    }

    pub(super) fn active_or_any(cx: &App) -> Option<(AnyWindowHandle, Entity<DeckTabs>)> {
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

    pub(super) fn live_windows(cx: &App) -> Vec<(AnyWindowHandle, Entity<DeckTabs>)> {
        let Some(reg) = cx.try_global::<Self>() else {
            return Vec::new();
        };
        reg.windows
            .iter()
            .filter_map(|(handle, weak)| weak.upgrade().map(|entity| (*handle, entity)))
            .collect()
    }
}

pub struct DeckTabs {
    tabs: DocumentTabs<Entity<Viewer>>,
    tab_subs: HashMap<u64, Subscription>,
    closing_window: bool,
    closing_tab: Option<u64>,
    dark: bool,
    pub(super) activation: Option<Subscription>,
}

fn canonical_path(path: &Path) -> PathBuf {
    joydeck_shell::editor::canonical_source(path).unwrap_or_else(|| path.to_path_buf())
}

pub(super) fn supported_deck_path(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        ext.eq_ignore_ascii_case("pptx")
            || ext.eq_ignore_ascii_case("joydeck")
            || ext.eq_ignore_ascii_case("deckcraft")
    })
}

impl DeckTabs {
    pub(super) fn new(dark: bool, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut host = Self {
            tabs: DocumentTabs::new(),
            tab_subs: HashMap::new(),
            closing_window: false,
            closing_tab: None,
            dark,
            activation: None,
        };
        let id = host.create_tab(true, w, cx);
        if let Some(view) = host.tabs.get(id).cloned() {
            cx.defer_in(w, move |_, w, cx| {
                let focus = view.read(cx).focus.clone();
                focus.focus(w, cx);
            });
        }
        host
    }

    pub(super) fn active_view(&self) -> Option<Entity<Viewer>> {
        self.tabs.active_value().cloned()
    }

    pub(super) fn shows_tab_bar(&self, cx: &App) -> bool {
        document_tabs_enabled(cx) || self.tabs.len() > 1
    }

    fn create_tab(&mut self, activate: bool, w: &mut Window, cx: &mut Context<Self>) -> u64 {
        let dark = self.dark;
        let gen_base = DeckWindows::next_generation_base(cx);
        let view = cx.new(|cx| {
            let mut v = Viewer::new(dark, w, cx);
            v.tabbed = true;
            v.generation = gen_base;
            v
        });
        view.update(cx, |s, cx| {
            s.install_notes(w, cx);
            s.install_file_search(w, cx);
            s.install_font_picker(w, cx);
            s.refresh_recent(cx);
        });
        let id = self.tabs.push(view.clone(), activate);
        let sub = cx.subscribe_in(&view, w, move |tabs, _, event, w, cx| {
            tabs.handle_tab_request(id, event, w, cx);
        });
        self.tab_subs.insert(id, sub);
        id
    }

    fn focus_active(&self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_view() {
            let focus = view.read(cx).focus.clone();
            focus.focus(w, cx);
        }
    }

    fn prepare_switch_away(&self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_view() {
            view.update(cx, |s, cx| {
                s.commit_notes(w, cx);
                s.end_inline(cx);
                s.drag = None;
                if s.motion_draft.is_some() {
                    s.cancel_motion(cx);
                }
            });
        }
    }

    pub(super) fn on_window_blur(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_view() {
            view.update(cx, |s, cx| {
                s.commit_notes(w, cx);
                s.end_inline(cx);
                if s.drag.take().is_some() || s.motion_draft.take().is_some() {
                    s.message = s.t("msg.gesture_cancelled_blur").into();
                    cx.notify();
                }
            });
        }
    }

    pub(super) fn init_blank_initial(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_view() {
            view.update(cx, |s, cx| s.init_new_document(w, cx));
        }
        cx.notify();
    }

    pub(super) fn init_template_initial(
        &mut self,
        name: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.active_view() {
            view.update(cx, |s, cx| s.init_template(name, w, cx));
        }
        cx.notify();
    }

    pub(super) fn new_blank_tab(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.closing_window {
            return;
        }
        if !document_tabs_enabled(cx) {
            let owner = cx.weak_entity();
            open_window(
                self.dark,
                (1440., 900.),
                cx,
                move |opened, cx| match opened {
                    Ok((handle, view)) => {
                        new_document(&view, handle, cx);
                        cx.activate(true);
                    }
                    Err(error) => {
                        let _ = owner.update(cx, |tabs, cx| {
                            if let Some(view) = tabs.active_view() {
                                view.update(cx, |s, cx| {
                                    s.message =
                                        s.tf("file.new_window_failed", &[("error", &error)]);
                                    cx.notify();
                                });
                            }
                        });
                    }
                },
            );
            return;
        }
        self.prepare_switch_away(w, cx);
        let id = self.create_tab(true, w, cx);
        if let Some(view) = self.tabs.get(id).cloned() {
            view.update(cx, |s, cx| s.init_new_document(w, cx));
        }
        self.focus_active(w, cx);
        cx.notify();
    }

    pub(super) fn new_template_tab(
        &mut self,
        name: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing_window {
            return;
        }
        if !document_tabs_enabled(cx) {
            let owner = cx.weak_entity();
            open_window(
                self.dark,
                (1440., 900.),
                cx,
                move |opened, cx| match opened {
                    Ok((handle, view)) => {
                        let _ = handle.update(cx, |_, w, cx| {
                            view.update(cx, |s, cx| s.init_template_initial(name, w, cx));
                        });
                        cx.activate(true);
                    }
                    Err(error) => {
                        let _ = owner.update(cx, |tabs, cx| {
                            if let Some(view) = tabs.active_view() {
                                view.update(cx, |s, cx| {
                                    s.message =
                                        s.tf("file.new_window_failed", &[("error", &error)]);
                                    cx.notify();
                                });
                            }
                        });
                    }
                },
            );
            return;
        }
        self.prepare_switch_away(w, cx);
        let id = self.create_tab(true, w, cx);
        if let Some(view) = self.tabs.get(id).cloned() {
            view.update(cx, |s, cx| s.init_template(name, w, cx));
        }
        self.focus_active(w, cx);
        cx.notify();
    }

    pub(super) fn attach_shared_initial(
        &mut self,
        document: Entity<document_session::SharedDocument>,
        selection: Option<joydeck_engine::Selection>,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.active_view() {
            view.update(cx, |s, cx| {
                s.attach_document(document, selection, false, cx);
                s.generation += 1;
                s.refresh_pending = true;
                s.message = s.t("session.new_view_opened").into();
                cx.notify();
            });
        }
        cx.notify();
    }

    fn find_open_path(&self, path: &Path, cx: &App) -> Option<u64> {
        let target = canonical_path(path);
        self.tabs.find(|view| {
            view.read(cx)
                .document_path()
                .is_some_and(|existing| canonical_path(existing) == target)
        })
    }

    fn focus_existing_path_across_windows(
        &mut self,
        path: &Path,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(existing) = self.find_open_path(path, cx) {
            self.select_tab(existing, w, cx);
            return true;
        }
        let self_handle = w.window_handle();
        let target = canonical_path(path);
        for (handle, other) in DeckWindows::live_windows(cx) {
            if handle == self_handle {
                continue;
            }
            let found = other.read(cx).find_open_path(&target, cx);
            if let Some(tab_id) = found {
                let _ = handle.update(cx, |_, other_window, cx| {
                    other_window.activate_window();
                    cx.activate(true);
                    other.update(cx, |tabs, cx| tabs.select_tab(tab_id, other_window, cx));
                });
                return true;
            }
        }
        false
    }

    pub(super) fn open_paths_in_this_window(
        &mut self,
        paths: Vec<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing_window || paths.is_empty() {
            return;
        }
        for path in paths {
            if let Some(existing) = self.find_open_path(&path, cx) {
                self.select_tab(existing, w, cx);
                continue;
            }
            let target_id = if let Some(active_id) = self.tabs.active()
                && self
                    .tabs
                    .get(active_id)
                    .is_some_and(|v| v.read(cx).is_untouched_blank())
            {
                active_id
            } else {
                self.prepare_switch_away(w, cx);
                self.create_tab(true, w, cx)
            };
            if let Some(view) = self.tabs.get(target_id).cloned() {
                view.update(cx, |s, cx| s.load_in_tab(path, cx));
            }
        }
        self.focus_active(w, cx);
        cx.notify();
    }

    pub(super) fn open_paths(
        &mut self,
        paths: Vec<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing_window || paths.is_empty() {
            return;
        }
        let tabbed_mode = document_tabs_enabled(cx);
        for path in paths {
            if self.focus_existing_path_across_windows(&path, w, cx) {
                continue;
            }
            let active_blank = self
                .tabs
                .active_value()
                .is_some_and(|v| v.read(cx).is_untouched_blank());
            if active_blank || tabbed_mode {
                self.open_paths_in_this_window(vec![path], w, cx);
            } else {
                let dark = self.dark;
                open_window(dark, (1440., 900.), cx, move |opened, cx| {
                    if let Ok((handle, view)) = opened {
                        load_paths(&view, handle, vec![path], cx);
                        cx.activate(true);
                    }
                });
            }
        }
    }

    pub(super) fn select_tab(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active() == Some(id) {
            return;
        }
        self.prepare_switch_away(w, cx);
        if self.tabs.activate(id) {
            self.focus_active(w, cx);
            cx.notify();
        }
    }

    pub(super) fn cycle_tab(&mut self, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 {
            return;
        }
        self.prepare_switch_away(w, cx);
        if self.tabs.cycle(forward).is_some() {
            self.focus_active(w, cx);
            cx.notify();
        }
    }

    pub(super) fn request_close_tab(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.tabs.get(id).cloned() else {
            return;
        };
        let needs_ui = view.update(cx, |s, cx| {
            let composing = s.composing()
                || s.notes_input
                    .update(cx, |i, cx| i.marked_text_range(w, cx).is_some());
            if composing {
                return true;
            }
            s.commit_notes(w, cx);
            s.requires_save_prompt() || s.is_saving()
        });
        if needs_ui && self.tabs.active() != Some(id) {
            self.prepare_switch_away(w, cx);
            self.tabs.activate(id);
        }
        self.closing_tab = Some(id);
        view.update(cx, |s, cx| s.request_close(&CloseEditor, w, cx));
        cx.notify();
    }

    pub(super) fn request_close_active_tab(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.active() {
            self.request_close_tab(id, w, cx);
        }
    }

    /// Returns `true` if all tabs are clean and the OS window may close immediately.
    pub(super) fn request_window_close(
        &mut self,
        remove_if_done: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.closing_window = true;
        while let Some(id) = self.tabs.active().or_else(|| self.tabs.ids().next()) {
            let Some(view) = self.tabs.get(id).cloned() else {
                break;
            };
            let needs_prompt = view.update(cx, |s, cx| {
                let composing = s.composing()
                    || s.notes_input
                        .update(cx, |i, cx| i.marked_text_range(w, cx).is_some());
                if composing {
                    s.message = s.t("msg.finish_ime_short").into();
                    cx.notify();
                    return true;
                }
                s.commit_notes(w, cx);
                s.requires_save_prompt() || s.is_saving()
            });
            if needs_prompt {
                self.tabs.activate(id);
                self.closing_tab = Some(id);
                view.update(cx, |s, cx| s.request_close(&CloseEditor, w, cx));
                self.focus_active(w, cx);
                cx.notify();
                return false;
            }
            view.update(cx, |s, _| {
                s.stop_read();
                s.gpu_cache.clear(w);
            });
            self.tabs.remove(id);
            self.tab_subs.remove(&id);
        }
        self.closing_window = false;
        self.closing_tab = None;
        DeckWindows::unregister(w.window_handle(), cx);
        if remove_if_done {
            w.remove_window();
        }
        true
    }

    fn handle_tab_request(
        &mut self,
        id: u64,
        event: &TabRequest,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TabRequest::NewDocument => self.new_blank_tab(w, cx),
            TabRequest::NewTemplate(name) => self.new_template_tab(name, w, cx),
            TabRequest::OpenPaths(paths) => self.open_paths(paths.clone(), w, cx),
            TabRequest::CloseConfirmed => {
                if let Some(view) = self.tabs.remove(id) {
                    view.update(cx, |s, _| {
                        s.stop_read();
                        s.gpu_cache.clear(w);
                    });
                }
                self.tab_subs.remove(&id);
                if self.closing_tab == Some(id) {
                    self.closing_tab = None;
                }
                if self.tabs.is_empty() {
                    self.closing_window = false;
                    DeckWindows::unregister(w.window_handle(), cx);
                    w.remove_window();
                } else if self.closing_window {
                    self.request_window_close(true, w, cx);
                } else {
                    self.focus_active(w, cx);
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
        }
    }

    fn tab_labels(&self, locale: joyoffice_ui::UiLocale, cx: &App) -> Vec<DocumentTabLabel> {
        self.tabs
            .iter()
            .map(|(id, view)| {
                let s = view.read(cx);
                let title = s.tab_title(locale);
                let dirty = s.editor.as_ref().is_some_and(|e| e.session.dirty());
                let mut label = DocumentTabLabel::new(id, SharedString::from(title)).dirty(dirty);
                if let Some(path) = s.document_path() {
                    label = label.detail(SharedString::from(display_path(path)));
                }
                label
            })
            .collect()
    }
}

impl Render for DeckTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<joyoffice_ui::AppliedTheme>().0;
        self.dark = theme.is_dark();
        let locale = joyoffice_ui::current_locale(cx);
        let palette = theme.palette(Brand::Deck);
        let show_tab_bar = self.shows_tab_bar(cx);
        let active_view = self.active_view();
        if let Some(active) = &active_view {
            if active.read(cx).tab_bar_visible != show_tab_bar {
                active.update(cx, |s, _| s.tab_bar_visible = show_tab_bar);
            }
            let s = active.read(cx);
            let dirty = s.editor.as_ref().is_some_and(|e| e.session.dirty());
            window.set_window_title(&format!(
                "{}{} - JoyDeck",
                s.tab_title(locale),
                if dirty { " *" } else { "" }
            ));
        } else {
            window.set_window_title("JoyDeck");
        }
        let tab_bar = show_tab_bar.then(|| {
            let labels = self.tab_labels(locale, cx);
            let active_id = self.tabs.active();
            let host_select = cx.entity().downgrade();
            let host_close = cx.entity().downgrade();
            let host_new = cx.entity().downgrade();
            let actions = DocumentTabActions::new(
                move |id, w, cx| {
                    let _ = host_select.update(cx, |tabs, cx| tabs.select_tab(id, w, cx));
                },
                move |id, w, cx| {
                    let _ = host_close.update(cx, |tabs, cx| tabs.request_close_tab(id, w, cx));
                },
            )
            .on_new(move |w, cx| {
                let _ = host_new.update(cx, |tabs, cx| tabs.new_blank_tab(w, cx));
            });
            document_tab_bar(palette, locale, &labels, active_id, actions)
                .when(cfg!(target_os = "macos"), |d| d.pl(px(82.)))
        });
        div()
            .id("joydeck-tabs-root")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette.chrome))
            .text_color(rgb(palette.text))
            .key_context("DeckWindow")
            .on_drop(cx.listener(|tabs, paths: &ExternalPaths, w, cx| {
                let supported: Vec<PathBuf> = paths
                    .paths()
                    .iter()
                    .filter(|p| supported_deck_path(p))
                    .cloned()
                    .collect();
                if !supported.is_empty() {
                    tabs.open_paths(supported, w, cx);
                }
            }))
            .on_action(cx.listener(|tabs, _: &CloseTab, w, cx| {
                tabs.request_close_active_tab(w, cx);
            }))
            .on_action(cx.listener(|tabs, _: &NextTab, w, cx| {
                tabs.cycle_tab(true, w, cx);
            }))
            .on_action(cx.listener(|tabs, _: &PreviousTab, w, cx| {
                tabs.cycle_tab(false, w, cx);
            }))
            .on_action(cx.listener(|tabs, _: &NewDocument, w, cx| {
                tabs.new_blank_tab(w, cx);
            }))
            .on_action(cx.listener(|tabs, _: &Open, w, cx| {
                if let Some(view) = tabs.active_view() {
                    view.update(cx, |s, cx| s.open(&Open, w, cx));
                }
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

#[cfg(test)]
mod tests {
    use super::supported_deck_path;
    use std::path::Path;

    #[core::prelude::v1::test]
    fn supported_deck_path_filters_presentation_extensions() {
        assert!(supported_deck_path(Path::new("deck.pptx")));
        assert!(supported_deck_path(Path::new("DECK.PPTX")));
        assert!(supported_deck_path(Path::new("notes.joydeck")));
        assert!(supported_deck_path(Path::new("legacy.deckcraft")));
        assert!(!supported_deck_path(Path::new("doc.docx")));
        assert!(!supported_deck_path(Path::new("sheet.xlsx")));
    }
}
