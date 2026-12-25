//! Document tabs shared by the desktop applications.
//!
//! [`DocumentTabs`] keeps the order and active entry of the documents shown in
//! one window; [`document_tab_bar`] presents them. Products keep their own
//! document views, save prompts, key bindings and focus routing, and call back
//! with the stable tab identities supplied here.
use crate::{IconName, Palette, UiLocale};
use gpui_kit::{
    App, ClickEvent, Div, FontWeight, Global, MouseButton, Role, SharedString, Stateful, Window,
    component::{Selectable, Sizable, button::Button, tooltip::Tooltip},
    div,
    prelude::*,
    px, rgb,
};
use std::rc::Rc;

/// Height of the document tab strip in logical pixels.
pub const DOCUMENT_TAB_BAR_HEIGHT: f32 = 32.0;

/// Process-wide document-tabs preference; disabled by default so each document
/// opens in its own independent window until enabled in preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppliedDocumentTabs(pub bool);
impl Global for AppliedDocumentTabs {}

/// Update the process-wide document-tabs setting and refresh every open window.
pub fn apply_document_tabs(enabled: bool, cx: &mut App) {
    cx.set_global(AppliedDocumentTabs(enabled));
    cx.refresh_windows();
}

/// Read the active document-tabs preference, defaulting to `false` (multi-window).
pub fn document_tabs_enabled(cx: &App) -> bool {
    cx.try_global::<AppliedDocumentTabs>()
        .is_some_and(|applied| applied.0)
}

/// Shared Settings/Options section for toggling multi-tab vs multi-window mode.
pub fn document_tabs_options_section<F>(
    enabled: bool,
    locale: UiLocale,
    palette: Palette,
    max_width: f32,
    on_toggle: F,
) -> Div
where
    F: Fn(bool, &mut Window, &mut App) + Clone + 'static,
{
    let (heading, toggle_label, description) = match locale {
        UiLocale::ZhCn => (
            "多标签页",
            if enabled {
                "✓ 在同一窗口中以多标签页打开文档"
            } else {
                "○ 在同一窗口中以多标签页打开文档"
            },
            if enabled {
                "已开启：新建或打开文档将在当前窗口的新标签页中显示。"
            } else {
                "默认关闭：新建或打开文档将以独立窗口（多实例）方式打开。"
            },
        ),
        UiLocale::En => (
            "Document tabs",
            if enabled {
                "✓ Open documents in tabs within one window"
            } else {
                "○ Open documents in tabs within one window"
            },
            if enabled {
                "Enabled: new and opened documents appear as tabs in the current window."
            } else {
                "Off by default: new and opened documents open in separate windows."
            },
        ),
    };
    let next = !enabled;
    div()
        .flex()
        .flex_col()
        .gap_2()
        .max_w(px(max_width))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.text))
                .child(heading),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(palette.muted))
                .whitespace_normal()
                .child(description),
        )
        .child(
            Button::new("setting-document-tabs")
                .accessibility_id("setting-document-tabs")
                .small()
                .w_full()
                .selected(enabled)
                .toggled(enabled)
                .accessibility_label(toggle_label)
                .label(toggle_label)
                .on_click(move |_, window, cx| on_toggle(next, window, cx)),
        )
}

/// Ordered documents of one window with at most one active entry.
///
/// Identities are never reused inside one collection, so delayed callbacks for
/// a closed tab cannot reach a document opened later.
#[derive(Debug, Clone)]
pub struct DocumentTabs<T> {
    entries: Vec<(u64, T)>,
    active: Option<u64>,
    next: u64,
}

impl<T> Default for DocumentTabs<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            active: None,
            next: 1,
        }
    }
}

impl<T> DocumentTabs<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a document and return its identity. The first tab is always active.
    pub fn push(&mut self, value: T, activate: bool) -> u64 {
        let id = self.next;
        self.next += 1;
        self.entries.push((id, value));
        if activate || self.active.is_none() {
            self.active = Some(id);
        }
        id
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.entries.iter().map(|(id, _)| *id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u64, &T)> {
        self.entries.iter().map(|(id, value)| (*id, value))
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.entries.iter().map(|(_, value)| value)
    }

    pub fn get(&self, id: u64) -> Option<&T> {
        self.entries
            .iter()
            .find_map(|(entry, value)| (*entry == id).then_some(value))
    }

    pub fn position(&self, id: u64) -> Option<usize> {
        self.entries.iter().position(|(entry, _)| *entry == id)
    }

    /// Identity of the first tab whose value satisfies `predicate`.
    pub fn find(&self, mut predicate: impl FnMut(&T) -> bool) -> Option<u64> {
        self.entries
            .iter()
            .find_map(|(id, value)| predicate(value).then_some(*id))
    }

    pub fn active(&self) -> Option<u64> {
        self.active
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active.and_then(|id| self.position(id))
    }

    pub fn active_value(&self) -> Option<&T> {
        self.active.and_then(|id| self.get(id))
    }

    /// Make `id` active. Unknown identities leave the selection unchanged.
    pub fn activate(&mut self, id: u64) -> bool {
        if self.position(id).is_none() {
            return false;
        }
        self.active = Some(id);
        true
    }

    /// Activate the tab at a zero-based position.
    pub fn activate_index(&mut self, index: usize) -> Option<u64> {
        let id = self.entries.get(index)?.0;
        self.active = Some(id);
        Some(id)
    }

    /// Activate the next or previous tab, wrapping at either end.
    pub fn cycle(&mut self, forward: bool) -> Option<u64> {
        let count = self.entries.len();
        if count == 0 {
            return None;
        }
        let current = self.active_index().unwrap_or(0);
        let index = if forward {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        self.activate_index(index)
    }

    /// Remove a tab and return its value. Closing the active tab selects its
    /// right neighbour, or the left one when it was the last tab.
    pub fn remove(&mut self, id: u64) -> Option<T> {
        let index = self.position(id)?;
        let (_, value) = self.entries.remove(index);
        if self.active == Some(id) {
            self.active = self
                .entries
                .get(index)
                .or_else(|| index.checked_sub(1).and_then(|i| self.entries.get(i)))
                .map(|(id, _)| *id);
        }
        Some(value)
    }

    /// Move a tab to a new position, clamped to the end of the strip.
    pub fn move_to(&mut self, id: u64, index: usize) -> bool {
        let Some(from) = self.position(id) else {
            return false;
        };
        let entry = self.entries.remove(from);
        let index = index.min(self.entries.len());
        self.entries.insert(index, entry);
        true
    }
}

/// What a product shows for one document tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentTabLabel {
    pub id: u64,
    pub title: SharedString,
    /// Full document location, shown as a tooltip when known.
    pub detail: Option<SharedString>,
    pub dirty: bool,
}

impl DocumentTabLabel {
    pub fn new(id: u64, title: impl Into<SharedString>) -> Self {
        Self {
            id,
            title: title.into(),
            detail: None,
            dirty: false,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }
}

/// Accessible name of the close button for one document tab.
pub fn close_tab_label(locale: UiLocale, title: &str) -> String {
    match locale {
        UiLocale::ZhCn => format!("关闭 {title}"),
        UiLocale::En => format!("Close {title}"),
    }
}

/// Accessible name of a document tab, including its unsaved state.
pub fn document_tab_name(locale: UiLocale, label: &DocumentTabLabel) -> String {
    match (locale, label.dirty) {
        (UiLocale::ZhCn, true) => format!("{}（未保存）", label.title),
        (UiLocale::En, true) => format!("{} (unsaved)", label.title),
        _ => label.title.to_string(),
    }
}

type TabCallback = Rc<dyn Fn(u64, &mut Window, &mut App)>;
type NewTabCallback = Rc<dyn Fn(&mut Window, &mut App)>;

/// Callbacks bound by the product that owns the documents.
pub struct DocumentTabActions {
    select: TabCallback,
    close: TabCallback,
    new: Option<NewTabCallback>,
}

impl DocumentTabActions {
    pub fn new(
        select: impl Fn(u64, &mut Window, &mut App) + 'static,
        close: impl Fn(u64, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            select: Rc::new(select),
            close: Rc::new(close),
            new: None,
        }
    }

    /// Show a trailing "new document" button that calls `new`.
    pub fn on_new(mut self, new: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.new = Some(Rc::new(new));
        self
    }
}

/// A horizontal strip with one tab per open document.
///
/// Clicking a tab selects it, the close button or a middle click closes it.
/// Tabs keep stable element identities so keyboard focus survives reordering.
pub fn document_tab_bar(
    palette: Palette,
    locale: UiLocale,
    tabs: &[DocumentTabLabel],
    active: Option<u64>,
    actions: DocumentTabActions,
) -> Stateful<Div> {
    let strip_name = match locale {
        UiLocale::ZhCn => "打开的文档",
        UiLocale::En => "Open documents",
    };
    let new_name = match locale {
        UiLocale::ZhCn => "新建文档标签页",
        UiLocale::En => "New document tab",
    };
    let mut strip = div()
        .id("joyoffice-document-tabs")
        .debug_selector(|| "joyoffice-document-tabs".into())
        .role(Role::TabList)
        .aria_label(strip_name)
        .flex()
        .flex_shrink_0()
        .items_end()
        .w_full()
        .min_w_0()
        .h(px(DOCUMENT_TAB_BAR_HEIGHT))
        .px_2()
        .gap(px(2.))
        .bg(rgb(palette.chrome))
        .border_b_1()
        .border_color(rgb(palette.border))
        .overflow_x_scroll()
        .text_size(px(12.));
    for label in tabs {
        strip = strip.child(document_tab(
            palette,
            locale,
            label,
            active == Some(label.id),
            &actions,
        ));
    }
    if let Some(new) = actions.new.clone() {
        strip = strip.child(
            div()
                .id("joyoffice-document-tab-new")
                .debug_selector(|| "joyoffice-document-tab-new".into())
                .role(Role::Button)
                .aria_label(new_name)
                .tab_stop(true)
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(px(24.))
                .mb(px(3.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(palette.hover)))
                .focus(move |s| s.border_1().border_color(rgb(palette.accent)))
                .child(crate::icon(IconName::Plus, 14., palette.muted))
                .tooltip(move |window, cx| Tooltip::new(new_name).build(window, cx))
                .on_click({
                    let new = new.clone();
                    move |_: &ClickEvent, window, cx| new(window, cx)
                })
                .on_key_down(move |event, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        new(window, cx);
                        cx.stop_propagation();
                    }
                }),
        );
    }
    strip
}

fn document_tab(
    palette: Palette,
    locale: UiLocale,
    label: &DocumentTabLabel,
    active: bool,
    actions: &DocumentTabActions,
) -> Stateful<Div> {
    let id = label.id;
    let name = document_tab_name(locale, label);
    let close_name = close_tab_label(locale, &label.title);
    let detail = label.detail.clone();
    let select = actions.select.clone();
    let close = actions.close.clone();
    let close_middle = actions.close.clone();
    let select_key = actions.select.clone();
    let close_key = actions.close.clone();
    let close_button = div()
        .id(("joyoffice-document-tab-close", id))
        .role(Role::Button)
        .aria_label(SharedString::from(close_name.clone()))
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded(px(4.))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(palette.pressed)))
        .child(crate::icon(IconName::Close, 12., palette.muted))
        .tooltip(move |window, cx| Tooltip::new(close_name.clone()).build(window, cx))
        .on_click(move |_: &ClickEvent, window, cx| {
            cx.stop_propagation();
            close(id, window, cx);
        });
    div()
        .id(("joyoffice-document-tab", id))
        .debug_selector(move || format!("joyoffice-document-tab-{id}"))
        .role(Role::Tab)
        .aria_label(SharedString::from(name))
        .aria_selected(active)
        .tab_stop(true)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .h(px(DOCUMENT_TAB_BAR_HEIGHT - 4.))
        .min_w(px(96.))
        .max_w(px(220.))
        .pl_3()
        .pr_1()
        .rounded_t(px(6.))
        .border_t_2()
        .border_color(rgb(if active {
            palette.accent
        } else {
            palette.chrome
        }))
        .bg(rgb(if active {
            palette.header
        } else {
            palette.chrome
        }))
        .text_color(rgb(if active { palette.text } else { palette.muted }))
        .when(active, |el| el.font_weight(FontWeight::SEMIBOLD))
        .when(!active, move |el| {
            el.hover(move |s| s.bg(rgb(palette.hover)))
        })
        .focus(move |s| s.text_color(rgb(palette.accent)))
        .cursor_pointer()
        .when(label.dirty, move |el| {
            el.child(
                div()
                    .flex_shrink_0()
                    .text_color(rgb(palette.accent))
                    .child("●"),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(label.title.clone()),
        )
        .child(close_button)
        .when_some(detail, |el, detail| {
            el.tooltip(move |window, cx| Tooltip::new(detail.clone()).build(window, cx))
        })
        .on_click(move |_: &ClickEvent, window, cx| select(id, window, cx))
        .on_mouse_down(MouseButton::Middle, move |_, window, cx| {
            cx.stop_propagation();
            close_middle(id, window, cx);
        })
        .on_key_down(
            move |event, window, cx| match event.keystroke.key.as_str() {
                "enter" | "space" => {
                    select_key(id, window, cx);
                    cx.stop_propagation();
                }
                "delete" => {
                    close_key(id, window, cx);
                    cx.stop_propagation();
                }
                _ => {}
            },
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_tab_becomes_active_and_identities_are_not_reused() {
        let mut tabs = DocumentTabs::new();
        let a = tabs.push("a", false);
        let b = tabs.push("b", false);
        assert_eq!(tabs.active(), Some(a));
        assert_eq!(tabs.remove(b), Some("b"));
        let c = tabs.push("c", true);
        assert_ne!(b, c);
        assert_eq!(tabs.active_value(), Some(&"c"));
        assert_eq!(tabs.ids().collect::<Vec<_>>(), vec![a, c]);
    }

    #[test]
    fn closing_the_active_tab_selects_a_neighbour() {
        let mut tabs = DocumentTabs::new();
        let a = tabs.push("a", true);
        let b = tabs.push("b", true);
        let c = tabs.push("c", true);
        assert!(tabs.activate(b));
        tabs.remove(b);
        assert_eq!(tabs.active(), Some(c), "right neighbour first");
        tabs.remove(c);
        assert_eq!(tabs.active(), Some(a), "left neighbour at the end");
        tabs.remove(a);
        assert_eq!(tabs.active(), None);
        assert!(tabs.is_empty());
    }

    #[test]
    fn closing_an_inactive_tab_keeps_the_selection() {
        let mut tabs = DocumentTabs::new();
        let a = tabs.push("a", true);
        let b = tabs.push("b", false);
        tabs.remove(b);
        assert_eq!(tabs.active(), Some(a));
        assert_eq!(tabs.remove(b), None);
        assert!(!tabs.activate(b));
    }

    #[test]
    fn cycling_wraps_in_both_directions() {
        let mut tabs = DocumentTabs::new();
        let a = tabs.push(1, true);
        let b = tabs.push(2, false);
        let c = tabs.push(3, false);
        assert_eq!(tabs.cycle(true), Some(b));
        assert_eq!(tabs.cycle(true), Some(c));
        assert_eq!(tabs.cycle(true), Some(a));
        assert_eq!(tabs.cycle(false), Some(c));
        assert_eq!(DocumentTabs::<u8>::new().cycle(true), None);
    }

    #[test]
    fn lookup_and_reordering_keep_identities() {
        let mut tabs = DocumentTabs::new();
        let a = tabs.push("a.docx", true);
        let b = tabs.push("b.docx", false);
        let c = tabs.push("c.docx", false);
        assert_eq!(tabs.find(|v| *v == "b.docx"), Some(b));
        assert!(tabs.move_to(c, 0));
        assert_eq!(tabs.ids().collect::<Vec<_>>(), vec![c, a, b]);
        assert!(tabs.move_to(c, 99));
        assert_eq!(tabs.ids().collect::<Vec<_>>(), vec![a, b, c]);
        assert_eq!(tabs.activate_index(2), Some(c));
        assert_eq!(tabs.active_index(), Some(2));
        assert_eq!(tabs.activate_index(3), None);
    }

    #[test]
    fn accessible_names_are_localized() {
        let label = DocumentTabLabel::new(1, "报告.docx").dirty(true);
        assert_eq!(
            document_tab_name(UiLocale::ZhCn, &label),
            "报告.docx（未保存）"
        );
        assert_eq!(
            document_tab_name(UiLocale::En, &label),
            "报告.docx (unsaved)"
        );
        assert_eq!(close_tab_label(UiLocale::En, "a.xlsx"), "Close a.xlsx");
        assert_eq!(close_tab_label(UiLocale::ZhCn, "a.xlsx"), "关闭 a.xlsx");
    }
}
