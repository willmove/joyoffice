//! Multi-window and optional multi-tab workbook host for JoySheet.
use crate::desktop::{After, Desktop, NativeFocus, NativeWindows};
use gpui_kit::{prelude::*, *};
use joyoffice_ui::{Brand, DocumentTabActions, DocumentTabLabel, DocumentTabs, document_tab_bar, document_tabs_enabled};
use joysheet_app::{AppSnapshot, EngineClient};
use joysheet_protocol::CommandTarget;
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetTabEvent {
    CloseCancelled,
}

impl EventEmitter<SheetTabEvent> for Desktop {}

struct SheetTab {
    window_id: u64,
    desktop: Entity<Desktop>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct TabSyncPlan {
    replaced: Vec<(u64, usize, u64)>,
    removed: Vec<(u64, u64)>,
    added: Vec<u64>,
}

fn plan_tab_sync(existing: &[(u64, u64)], snapshot_windows: &[u64], hosted_elsewhere: &HashSet<u64>) -> TabSyncPlan {
    let live: HashSet<u64> = snapshot_windows.iter().copied().collect();
    let local: HashSet<u64> = existing.iter().map(|(_, wid)| *wid).collect();
    let mut removed: Vec<(usize, u64, u64)> =
        existing.iter().enumerate().filter(|(_, (_, wid))| !live.contains(wid)).map(|(index, (tab_id, wid))| (index, *tab_id, *wid)).collect();
    let mut added: Vec<u64> = snapshot_windows.iter().copied().filter(|wid| !local.contains(wid) && !hosted_elsewhere.contains(wid)).collect();
    let mut replaced = Vec::new();
    if removed.len() == 1 && added.len() == 1 {
        let (index, old_tab_id, _) = removed.remove(0);
        let new_wid = added.remove(0);
        replaced.push((old_tab_id, index, new_wid));
    }
    TabSyncPlan { replaced, removed: removed.into_iter().map(|(_, tab_id, wid)| (tab_id, wid)).collect(), added }
}

/// Open one native OS window hosting `window_ids` (one window per workbook in
/// default multi-window mode, or multiple tabs when `document_tabs` is enabled).
pub fn open_window_for(engine: EngineClient, window_ids: Vec<u64>, cx: &mut App, ready: impl FnOnce(Result<(), String>, &mut App) + 'static) {
    let mut reserved = Vec::new();
    cx.update_global::<NativeWindows, _>(|windows, _| {
        for id in window_ids {
            if windows.begin_open(id) {
                reserved.push(id);
            }
        }
    });
    if reserved.is_empty() {
        return;
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.0), px(900.0)), cx))),
        titlebar: Some(TitlebarOptions { title: Some("JoySheet".into()), ..Default::default() }),
        ..joyoffice_ui::product_window_options(Brand::Sheet)
    };
    let registry_engine = engine.clone();
    let build_ids = reserved.clone();
    joyoffice_ui::open_window(
        options,
        cx,
        move |window, cx| cx.new(|cx| SheetTabs::new(engine, build_ids, window, cx)),
        move |opened, cx| {
            let (handle, _) = match opened {
                Ok(opened) => opened,
                Err(error) => {
                    cx.update_global::<NativeWindows, _>(|windows, _| {
                        for id in &reserved {
                            windows.finish_open(*id);
                        }
                    });
                    return ready(Err(error), cx);
                }
            };
            let latest = registry_engine.latest();
            let live_ids: Vec<u64> = reserved.iter().copied().filter(|id| latest.window(*id).is_some()).collect();
            if live_ids.is_empty() {
                cx.update_global::<NativeWindows, _>(|windows, _| {
                    for id in &reserved {
                        windows.unregister(*id);
                    }
                });
                let _ = handle.update(cx, |_, window, _| window.remove_window());
                if latest.windows.is_empty() {
                    cx.quit();
                }
                return;
            }
            let native = handle
                .update(cx, |_, window, _| {
                    raw_window_handle::HasWindowHandle::window_handle(window).ok().and_then(|h| match h.as_raw() {
                        raw_window_handle::RawWindowHandle::Win32(w) => Some(w.hwnd.get() as u64),
                        _ => None,
                    })
                })
                .ok()
                .flatten();
            cx.update_global::<NativeWindows, _>(|windows, _| {
                for id in &reserved {
                    if live_ids.contains(id) {
                        windows.register(*id, handle, native);
                    } else {
                        windows.unregister(*id);
                    }
                }
            });
            ready(Ok(()), cx);
        },
    );
}

pub struct SheetTabs {
    engine: EngineClient,
    snapshot: Arc<AppSnapshot>,
    tabs: DocumentTabs<SheetTab>,
    tab_subs: HashMap<u64, Subscription>,
    closing_window: bool,
    allow_close: bool,
    native_hwnd: Option<u64>,
    _subscriptions: Vec<Subscription>,
}

impl SheetTabs {
    pub fn new(engine: EngineClient, initial_ids: Vec<u64>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let native_hwnd = raw_window_handle::HasWindowHandle::window_handle(window).ok().and_then(|h| match h.as_raw() {
            raw_window_handle::RawWindowHandle::Win32(w) => Some(w.hwnd.get() as u64),
            _ => None,
        });
        let snapshot = engine.latest();
        let mut subscriptions = Vec::new();
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                return;
            }
            let Some(active_wid) = this.tabs.active_value().map(|t| t.window_id) else {
                return;
            };
            let latest = this.engine.latest();
            let accept = cx.update_global::<NativeFocus, _>(|focus, _| {
                focus.observe(&latest);
                if latest.active_window == Some(active_wid) {
                    focus.waiting = None;
                    false
                } else {
                    focus.waiting.is_none() && this.snapshot.active_window == latest.active_window
                }
            });
            if accept {
                let _ = this.engine.submit(
                    "__joysheet.nativeActivate",
                    json!({"window": active_wid, "previousActive": latest.active_window}),
                    CommandTarget::default(),
                );
            }
        }));
        let entity = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            entity
                .update(cx, |this, cx| {
                    if this.allow_close {
                        return true;
                    }
                    this.request_window_close(window, cx);
                    false
                })
                .unwrap_or(true)
        });
        let updates = engine.subscribe();
        cx.spawn_in(window, async move |this, cx| {
            while updates.recv().await.is_ok() {
                if this.update_in(cx, |this, window, cx| this.sync(window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                if this.update_in(cx, |this, window, cx| this.sync(window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut host = Self {
            engine,
            snapshot: snapshot.clone(),
            tabs: DocumentTabs::new(),
            tab_subs: HashMap::new(),
            closing_window: false,
            allow_close: false,
            native_hwnd,
            _subscriptions: subscriptions,
        };
        for wid in initial_ids {
            let activate = snapshot.active_window == Some(wid);
            host.add_tab_for_window(wid, activate, window, cx);
        }
        if let Some(active_wid) = snapshot.active_window
            && let Some(tab_id) = host.find_tab_by_window(active_wid)
        {
            host.tabs.activate(tab_id);
        }
        host.update_window_title(window);
        host.focus_active(window, cx);
        host
    }

    fn shows_tab_bar(&self, cx: &App) -> bool {
        document_tabs_enabled(cx) || self.tabs.len() > 1
    }

    fn register_native_window(&self, window_id: u64, window: &Window, cx: &mut App) {
        let handle = window.window_handle();
        let hwnd = self.native_hwnd;
        cx.update_global::<NativeWindows, _>(|windows, _| {
            windows.register(window_id, handle, hwnd);
        });
    }

    fn unregister_native_window(&self, window_id: u64, cx: &mut App) {
        cx.update_global::<NativeWindows, _>(|windows, _| {
            windows.unregister(window_id);
        });
    }

    fn add_tab_for_window(&mut self, window_id: u64, activate: bool, window: &mut Window, cx: &mut Context<Self>) -> u64 {
        let engine = self.engine.clone();
        let desktop = cx.new(|cx| Desktop::new(engine, Some(window_id), window, cx));
        self.register_native_window(window_id, window, cx);
        let tab_id = self.tabs.push(SheetTab { window_id, desktop: desktop.clone() }, activate);
        let sub = cx.subscribe_in(&desktop, window, move |this, _, event, _, cx| match event {
            SheetTabEvent::CloseCancelled => {
                this.closing_window = false;
                cx.notify();
            }
        });
        self.tab_subs.insert(tab_id, sub);
        tab_id
    }

    fn remove_tab(&mut self, tab_id: u64, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.remove(tab_id) {
            tab.desktop.update(cx, |desktop, _| {
                desktop.finish_for_close();
            });
            self.unregister_native_window(tab.window_id, cx);
        }
        self.tab_subs.remove(&tab_id);
    }

    fn find_tab_by_window(&self, window_id: u64) -> Option<u64> {
        self.tabs.find(|tab| tab.window_id == window_id)
    }

    fn active_desktop(&self) -> Option<Entity<Desktop>> {
        self.tabs.active_value().map(|t| t.desktop.clone())
    }

    fn active_blocks_navigation(&self, cx: &App) -> bool {
        self.tabs.active_value().is_some_and(|t| {
            let d = t.desktop.read(cx);
            d.confirm_close || d.close_saving || d.trust_request.is_some()
        })
    }

    fn focus_active(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(desktop) = self.active_desktop() {
            desktop.update(cx, |d, cx| {
                if d.confirm_close {
                    window.focus(&d.close_focus, cx);
                } else if !d.palette_open && d.trust_request.is_none() {
                    d.focus_grid(window, cx);
                }
            });
        }
    }

    fn update_window_title(&self, window: &mut Window) {
        let title = self
            .tabs
            .active_value()
            .and_then(|tab| self.snapshot.window(tab.window_id))
            .map(|v| format!("{}{} — JoySheet", if v.dirty { "● " } else { "" }, v.title))
            .unwrap_or_else(|| "JoySheet".into());
        window.set_window_title(&title);
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let latest = self.engine.latest();
        let wants_focus = cx.update_global::<NativeFocus, _>(|focus, _| {
            focus.observe(&latest);
            if let Some(waiting) = focus.waiting
                && self.find_tab_by_window(waiting).is_some()
            {
                if window.is_window_active() {
                    focus.waiting = None;
                } else {
                    return true;
                }
            }
            false
        });
        if wants_focus {
            window.activate_window();
        }
        if latest.sequence == self.snapshot.sequence {
            return;
        }
        // The host and its desktops subscribe independently. If the host wakes
        // first, let the old desktop deliver the open result before dropping it.
        // Keep our old sequence so the next sync retries the replacement.
        if self.tabs.iter().any(|(_, tab)| {
            latest.window(tab.window_id).is_none() && tab.desktop.read(cx).barriers.iter().any(crate::control::Barrier::awaiting_open)
        }) {
            return;
        }
        let prior_active_tab = self.tabs.active();
        let prior_engine_active = self.snapshot.active_window;
        self.snapshot = latest;
        let existing: Vec<(u64, u64)> = self.tabs.iter().map(|(id, t)| (id, t.window_id)).collect();
        let local_wids: HashSet<u64> = existing.iter().map(|(_, wid)| *wid).collect();
        let hosted_elsewhere = cx.global::<NativeWindows>().hosted_or_opening_except(&local_wids);
        let snapshot_wids: Vec<u64> = self.snapshot.windows.iter().map(|w| w.window).collect();
        let plan = plan_tab_sync(&existing, &snapshot_wids, &hosted_elsewhere);
        for (old_tab_id, old_index, new_wid) in plan.replaced {
            if cx.update_global::<NativeWindows, _>(|w, _| w.begin_open(new_wid)) {
                let activate = self.snapshot.active_window == Some(new_wid) || self.tabs.active() == Some(old_tab_id);
                let new_tab_id = self.add_tab_for_window(new_wid, activate, window, cx);
                self.tabs.move_to(new_tab_id, old_index);
                self.remove_tab(old_tab_id, cx);
            }
        }
        let tabbed_mode = document_tabs_enabled(cx);
        let preferred_for_tabs =
            window.is_window_active() || prior_engine_active.is_some_and(|wid| local_wids.contains(&wid)) || hosted_elsewhere.is_empty();
        for wid in plan.added {
            if tabbed_mode && preferred_for_tabs {
                if cx.update_global::<NativeWindows, _>(|w, _| w.begin_open(wid)) {
                    let activate = self.snapshot.active_window == Some(wid);
                    self.add_tab_for_window(wid, activate, window, cx);
                }
            } else if !tabbed_mode {
                let owner = self.active_desktop().map(|d| d.downgrade());
                open_window_for(self.engine.clone(), vec![wid], cx, move |opened, cx| {
                    if let Err(error) = opened
                        && let Some(owner) = owner
                    {
                        let _ = owner.update(cx, |s, cx| {
                            s.alert(error);
                            cx.notify();
                        });
                    }
                });
            }
        }
        for (tab_id, _) in plan.removed {
            self.remove_tab(tab_id, cx);
        }
        if self.tabs.is_empty() {
            self.allow_close = true;
            window.remove_window();
            if self.snapshot.windows.is_empty() {
                cx.quit();
            }
            return;
        }
        if let Some(active_wid) = self.snapshot.active_window
            && let Some(tab_id) = self.find_tab_by_window(active_wid)
        {
            self.tabs.activate(tab_id);
        }
        self.update_window_title(window);
        if self.tabs.active() != prior_active_tab {
            self.focus_active(window, cx);
        }
        if self.closing_window {
            self.advance_window_close(window, cx);
        }
        cx.notify();
    }

    fn select_tab(&mut self, tab_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active() == Some(tab_id) || self.active_blocks_navigation(cx) {
            return;
        }
        let Some(window_id) = self.tabs.get(tab_id).map(|t| t.window_id) else {
            return;
        };
        if self.tabs.activate(tab_id) {
            if let Err(error) = self.engine.submit("window.activate", json!({"window": window_id}), CommandTarget::default())
                && let Some(desktop) = self.active_desktop()
            {
                desktop.update(cx, |d, _| d.alert(error));
            }
            self.update_window_title(window);
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    fn cycle_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 || self.active_blocks_navigation(cx) {
            return;
        }
        if let Some(next_id) = self.tabs.cycle(forward)
            && let Some(window_id) = self.tabs.get(next_id).map(|t| t.window_id)
        {
            if let Err(error) = self.engine.submit("window.activate", json!({"window": window_id}), CommandTarget::default())
                && let Some(desktop) = self.active_desktop()
            {
                desktop.update(cx, |d, _| d.alert(error));
            }
            self.update_window_title(window);
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_blocks_navigation(cx) {
            return;
        }
        if let Some(desktop) = self.active_desktop() {
            desktop.update(cx, |d, cx| {
                d.commit(After::Command("file.new".into(), json!({})), window, cx);
            });
        } else {
            let _ = self.engine.submit("file.new", json!({}), CommandTarget::default());
        }
    }

    fn tab_needs_prompt(&self, tab_id: u64, cx: &App) -> bool {
        let Some(tab) = self.tabs.get(tab_id) else {
            return false;
        };
        let dirty_view = self.snapshot.window(tab.window_id).is_some_and(|v| v.dirty);
        let d = tab.desktop.read(cx);
        dirty_view || d.draft.is_some() || d.confirm_close || d.close_saving
    }

    fn request_close_tab(&mut self, tab_id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_blocks_navigation(cx) && self.tabs.active() != Some(tab_id) {
            return;
        }
        let Some((window_id, desktop)) = self.tabs.get(tab_id).map(|t| (t.window_id, t.desktop.clone())) else {
            return;
        };
        if !self.tab_needs_prompt(tab_id, cx) {
            let _ = self.engine.submit("window.close", json!({"force": false}), CommandTarget { window: Some(window_id), doc: None });
            return;
        }
        if self.tabs.active() != Some(tab_id) {
            self.tabs.activate(tab_id);
            let _ = self.engine.submit("window.activate", json!({"window": window_id}), CommandTarget::default());
            self.update_window_title(window);
        }
        desktop.update(cx, |d, cx| d.commit(After::Close(false), window, cx));
        cx.notify();
    }

    fn request_window_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.closing_window = true;
        self.advance_window_close(window, cx);
    }

    fn advance_window_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Prompt dirty tabs first without closing clean tabs prematurely if the user cancels.
        let ordered: Vec<u64> = self.tabs.active().into_iter().chain(self.tabs.ids().filter(|id| Some(*id) != self.tabs.active())).collect();
        for tab_id in &ordered {
            if self.tab_needs_prompt(*tab_id, cx) {
                let Some((window_id, desktop)) = self.tabs.get(*tab_id).map(|t| (t.window_id, t.desktop.clone())) else {
                    continue;
                };
                if self.tabs.active() != Some(*tab_id) {
                    self.tabs.activate(*tab_id);
                    let _ = self.engine.submit("window.activate", json!({"window": window_id}), CommandTarget::default());
                    self.update_window_title(window);
                }
                desktop.update(cx, |d, cx| {
                    if !d.confirm_close && !d.close_saving {
                        d.commit(After::Close(false), window, cx);
                    } else if d.confirm_close {
                        window.focus(&d.close_focus, cx);
                    }
                });
                cx.notify();
                return;
            }
        }
        // Every remaining tab is clean and has no uncommitted draft: close all of them.
        for tab_id in ordered {
            if let Some(window_id) = self.tabs.get(tab_id).map(|t| t.window_id) {
                let _ = self.engine.submit("window.close", json!({"force": false}), CommandTarget { window: Some(window_id), doc: None });
            }
        }
    }

    fn tab_labels(&self, cx: &App) -> Vec<DocumentTabLabel> {
        self.tabs
            .iter()
            .map(|(tab_id, tab)| {
                let view = self.snapshot.window(tab.window_id);
                let title = view.map(|v| v.title.clone()).unwrap_or_else(|| "JoySheet".into());
                let draft_dirty = tab.desktop.read(cx).draft.as_ref().is_some_and(|d| d.text != d.original);
                let dirty = view.is_some_and(|v| v.dirty) || draft_dirty;
                let mut label = DocumentTabLabel::new(tab_id, SharedString::from(title)).dirty(dirty);
                if let Some(path) = view.and_then(|v| v.path.as_ref()) {
                    label = label.detail(SharedString::from(path.clone()));
                }
                label
            })
            .collect()
    }
}

impl Render for SheetTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let preferences = &cx.global::<crate::SharedPreferences>().0;
        let palette = preferences.theme_preset().palette(Brand::Sheet);
        let locale = preferences.ui_locale();
        self.update_window_title(window);
        let show_tab_bar = self.shows_tab_bar(cx);
        let tab_bar = show_tab_bar.then(|| {
            let labels = self.tab_labels(cx);
            let active_id = self.tabs.active();
            let host_select = cx.entity().downgrade();
            let host_close = cx.entity().downgrade();
            let host_new = cx.entity().downgrade();
            let actions = DocumentTabActions::new(
                move |id, window, cx| {
                    let _ = host_select.update(cx, |this, cx| this.select_tab(id, window, cx));
                },
                move |id, window, cx| {
                    let _ = host_close.update(cx, |this, cx| this.request_close_tab(id, window, cx));
                },
            )
            .on_new(move |window, cx| {
                let _ = host_new.update(cx, |this, cx| this.new_tab(window, cx));
            });
            document_tab_bar(palette, locale, &labels, active_id, actions)
        });
        let active_desktop = self.active_desktop();
        div()
            .id("joysheet-tabs-root")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette.canvas))
            .text_color(rgb(palette.text))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let mods = event.keystroke.modifiers;
                if mods.control && !mods.alt && !mods.platform && event.keystroke.key == "tab" {
                    this.cycle_tab(!mods.shift, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::NewWorkbook, window, cx| {
                this.new_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::OpenWorkbook, window, cx| {
                if let Some(desktop) = this.active_desktop() {
                    desktop.update(cx, |d, cx| d.pick_open(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &crate::CloseWorkbook, window, cx| {
                if let Some(id) = this.tabs.active() {
                    this.request_close_tab(id, window, cx);
                }
            }))
            .children(tab_bar)
            .child(div().relative().flex_1().min_h_0().w_full().children(active_desktop))
    }
}

#[cfg(test)]
mod tests {
    use super::{HashSet, plan_tab_sync};

    #[core::prelude::v1::test]
    fn blank_replacement_reuses_exact_tab_slot() {
        let existing = vec![(1, 10)];
        let snapshot = vec![11];
        let plan = plan_tab_sync(&existing, &snapshot, &HashSet::new());
        assert_eq!(plan.replaced, vec![(1, 0, 11)]);
        assert!(plan.removed.is_empty());
        assert!(plan.added.is_empty());
    }

    #[core::prelude::v1::test]
    fn opening_and_closing_multiple_workbooks_tracks_deltas() {
        let existing = vec![(1, 10), (2, 11)];
        let snapshot = vec![10, 12, 13];
        let plan = plan_tab_sync(&existing, &snapshot, &HashSet::new());
        assert!(plan.replaced.is_empty());
        assert_eq!(plan.removed, vec![(2, 11)]);
        assert_eq!(plan.added, vec![12, 13]);
    }

    #[core::prelude::v1::test]
    fn windows_hosted_in_other_os_windows_are_not_duplicated() {
        let existing = vec![(1, 10)];
        let snapshot = vec![10, 20, 30];
        let elsewhere = HashSet::from([20]);
        let plan = plan_tab_sync(&existing, &snapshot, &elsewhere);
        assert!(plan.replaced.is_empty());
        assert!(plan.removed.is_empty());
        assert_eq!(plan.added, vec![30]);
    }
}
