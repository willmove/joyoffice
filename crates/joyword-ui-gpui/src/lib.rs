mod advanced;
#[cfg(feature = "agent")]
mod agent;
#[cfg(feature = "agent")]
mod agent_port;
mod clipboard;
mod command_search;
mod contextual_ribbon;
mod control;
mod data_grid;
mod design_ribbon;
mod document_view;
mod draw_ribbon;
mod equation;
mod export;
mod file_page;
mod formatting;
mod forms;
mod gestures;
mod header_footer;
mod help_ribbon;
mod home_ribbon;
mod input;
mod insert;
mod layout_ribbon;
mod mailings_ribbon;
mod markdown;
mod object_ribbon;
mod objects;
mod page_index;
mod page_setup;
mod perf;
mod printing;
mod reference_ribbon;
mod review_ribbon;
mod ribbon;
mod save;
mod search;
mod styles;
mod tabs;
mod text_accessibility;
mod view_ribbon;
use document_view::{DocumentCanvas, DocumentChange, OpenSource};
use file_page::FileSection;
// GPUI desktop reader, sharing JoyOffice visual components.
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::{Disableable, Selectable, Sizable};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, FocusHandle, KeyBinding, Menu, MenuItem, Render, ScrollHandle,
    SharedString, Window, actions, div, px, rgb, size,
};
use gpui_kit as gpui;
use joyoffice_ui::{Brand, Palette, metrics};
use joyword_shell::Shell;

fn platform_shortcut(label: &str) -> String {
    if cfg!(target_os = "macos") {
        label.replace("Ctrl+", "⌘")
    } else {
        label.to_owned()
    }
}

actions!(
    joyword,
    [
        SearchCommands,
        InsertLink,
        FindDocument,
        ReplaceDocument,
        GoToPage,
        Quit,
        NewDocument,
        OpenDocument,
        SaveDocument,
        SaveAsDocument,
        PrintPreview,
        Undo,
        Redo,
        SelectAll,
        Copy,
        Cut,
        Paste,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        ToggleTheme,
        ToggleLanguage,
        ToggleRibbon,
        DocumentTab,
        DocumentBackTab,
        CloseTab,
        NextTab,
        PreviousTab
    ]
);

struct JoyWord {
    tabbed: bool,
    tab_bar_visible: bool,
    shell: Shell,
    focus: FocusHandle,
    scroll: ScrollHandle,
    ribbon_scroll: ScrollHandle,
    tab: usize,
    ribbon_collapsed: bool,
    developer_visible: bool,
    // Keep File selected when its page is collapsed over the document workspace.
    file_page: bool,
    file_section: FileSection,
    file_scroll: ScrollHandle,
    canvas: DocumentCanvas,
    markdown: Option<markdown::Draft>,
    input: Option<gpui::Entity<input::InputBridge>>,
    page_bounds: std::collections::BTreeMap<usize, Bounds<gpui::Pixels>>,
    dragging: bool,
    confirm_discard: bool,
    discard_focus: FocusHandle,
    replace_confirm: Option<(u64, u64)>,
    pending_document: Option<DocumentChange>,
    legacy_recovery: Option<std::path::PathBuf>,
    close_pending: bool,
    save_task: Option<gpui::Task<()>>,
    saving: bool,
    #[cfg(feature = "agent")]
    agent: agent_port::LocalAgent,
    #[cfg(windows)]
    printing: bool,
    caret_on: bool,
    blink: Option<gpui::Task<()>>,
    subscriptions: Vec<gpui::Subscription>,
    viewport_bounds: Option<Bounds<gpui::Pixels>>,
    reveal_input: bool,
    font_picker: formatting::FontSelect,
    format_state: Option<joyword_shell::formatting::FormatState>,
    font_document: Option<u64>,
    styles_open: bool,
    style_pick: Option<String>,
    style_catalog: Vec<joyword_shell::authoring::StyleInfo>,
    style_catalog_key: Option<(u64, u64)>,
    style_search: gpui::Entity<gpui::component::input::InputState>,
    command_search: gpui::Entity<gpui::component::input::InputState>,
    asset_task: Option<gpui::Task<()>>,
    asset_epoch: u64,
    gesture: Option<gestures::Gesture>,
    crop_mode: bool,
    advanced: advanced::Advanced,
    layout: layout_ribbon::LayoutControls,
}

impl JoyWord {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let font_picker = formatting::initial_font_picker(window, cx);
        let font_subscription = cx.subscribe_in(&font_picker, window, |v, _, event, w, cx| {
            if let gpui::component::select::SelectEvent::Confirm(Some(family)) = event {
                v.run_format(
                    "format.font",
                    &serde_json::json!({"name":family.to_string(), "eastAsia":family.to_string()}),
                    w,
                    cx,
                );
            }
        });
        let style_search = cx.new(|cx| {
            gpui::component::input::InputState::new(window, cx).placeholder("搜索全部样式")
        });
        let style_subscription = cx.subscribe(
            &style_search,
            |_, _, _: &gpui::component::input::InputEvent, cx| cx.notify(),
        );

        let command_search = cx.new(|cx| {
            gpui::component::input::InputState::new(window, cx)
                .placeholder("搜索命令 / Search commands")
        });
        let command_subscription = cx.subscribe(
            &command_search,
            |_, _, _: &gpui::component::input::InputEvent, cx| cx.notify(),
        );
        let layout = layout_ribbon::LayoutControls::new(window, cx);
        let mut subscriptions = vec![font_subscription, style_subscription, command_subscription];
        for (index, input) in layout.inputs.iter().enumerate() {
            subscriptions.push(cx.subscribe_in(input, window, move |v, _, event, w, cx| {
                v.layout_input_event(index, event, w, cx);
            }));
        }
        let shell = Shell::default();
        joyoffice_ui::apply_theme(shell.theme, Brand::Word, Some(window), cx);
        joyoffice_ui::apply_locale(shell.locale, cx);
        JoyWord {
            tabbed: false,
            tab_bar_visible: false,
            shell,
            focus,
            scroll: ScrollHandle::new(),
            ribbon_scroll: ScrollHandle::new(),
            tab: 0,
            ribbon_collapsed: false,
            developer_visible: false,
            file_page: false,
            file_section: FileSection::default(),
            file_scroll: ScrollHandle::new(),
            canvas: DocumentCanvas::default(),
            markdown: None,
            input: None,
            page_bounds: Default::default(),
            dragging: false,
            confirm_discard: false,
            discard_focus: cx.focus_handle(),
            replace_confirm: None,
            pending_document: None,
            legacy_recovery: None,
            close_pending: false,
            save_task: None,
            saving: false,
            #[cfg(feature = "agent")]
            agent: Default::default(),
            #[cfg(windows)]
            printing: false,
            caret_on: true,
            blink: None,
            subscriptions,
            viewport_bounds: None,
            reveal_input: false,
            font_picker,
            format_state: None,
            font_document: None,
            styles_open: false,
            style_pick: None,
            style_catalog: Vec::new(),
            style_catalog_key: None,
            style_search,
            command_search,
            asset_task: None,
            asset_epoch: 0,
            gesture: None,
            crop_mode: false,
            advanced: advanced::Advanced::default(),
            layout,
        }
    }
    fn palette(&self) -> Palette {
        self.shell.theme.palette(Brand::Word)
    }
    fn select_theme(
        &mut self,
        theme: joyoffice_ui::ThemePreset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.shell.set_theme(theme) {
            Ok(()) => {
                self.shell.notice = None;
                joyoffice_ui::apply_theme(theme, Brand::Word, Some(window), cx);
                if self.tabbed {
                    cx.emit(tabs::TabRequest::ThemeChanged(theme));
                }
            }
            Err(error) => self.shell.notice = Some(error),
        }
        cx.notify();
    }
    fn select_locale(
        &mut self,
        locale: joyoffice_ui::UiLocale,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.shell.set_locale(locale) {
            Ok(()) => {
                self.shell.notice = None;
                joyoffice_ui::apply_locale(locale, cx);
                if self.tabbed {
                    cx.emit(tabs::TabRequest::LocaleChanged(locale));
                } else {
                    window.set_window_title(&self.document_title());
                }
            }
            Err(error) => self.shell.notice = Some(error),
        }
        cx.notify();
    }
    fn select_document_tabs(
        &mut self,
        enabled: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.shell.set_document_tabs(enabled) {
            Ok(()) => {
                self.shell.notice = None;
                joyoffice_ui::apply_document_tabs(enabled, cx);
                if self.tabbed {
                    cx.emit(tabs::TabRequest::DocumentTabsChanged(enabled));
                }
            }
            Err(error) => self.shell.notice = Some(error),
        }
        cx.notify();
    }
    fn execute(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "markdown.edit" => {
                self.start_markdown(window, cx);
                return;
            }
            "markdown.new" => {
                window.focus(&self.focus, cx);
                self.begin_open(
                    OpenSource::Template {
                        name: "Untitled.md".into(),
                        bytes: b"",
                    },
                    cx,
                );
                return;
            }
            "file.recover_latest" => {
                if let Some(id) = self.canvas.reader.as_ref().and_then(|r| r.recovery_first()) {
                    self.engine_command(
                        "file.recover",
                        &serde_json::json!({"restore":id}),
                        window,
                        cx,
                    );
                }
                return;
            }
            "file.confirm_original" => {
                window.focus(&self.focus, cx);
                self.confirm_original(window, cx);
                return;
            }
            "file.cancel_replace" => {
                self.replace_confirm = None;
                window.focus(&self.focus, cx);
                cx.notify();
                return;
            }
            "file.save" => {
                self.save_document(false, window, cx);
                return;
            }
            "file.save_as" => {
                self.save_document(true, window, cx);
                return;
            }
            "file.new" => {
                self.begin_open(OpenSource::Blank, cx);
                return;
            }
            "file.discard" => {
                self.discard_pending(window, cx);
                return;
            }
            "file.keep" => {
                if self.saving {
                    return;
                }
                let was_closing = self.close_pending;
                self.confirm_discard = false;
                self.replace_confirm = None;
                self.pending_document = None;
                self.close_pending = false;
                window.focus(&self.focus, cx);
                if self.tabbed && was_closing {
                    cx.emit(tabs::TabRequest::CloseCancelled);
                }
                cx.notify();
                return;
            }
            "edit.undo" | "edit.redo" | "select.all" => {
                self.engine_command(id, &serde_json::json!({}), window, cx);
                window.focus(&self.focus, cx);
                return;
            }
            "edit.copy" | "edit.cut" | "edit.paste" => {
                self.clipboard(id, window, cx);
                return;
            }
            "file.open" => {
                self.pick_open(cx);
                return;
            }
            "file.cancel_open" => {
                self.cancel_open(cx);
                return;
            }
            "view.next_page" => {
                self.page_step(1, cx);
                return;
            }
            "view.previous_page" => {
                self.page_step(-1, cx);
                return;
            }
            _ => {}
        }
        if matches!(id, "view.zoom_in" | "view.zoom_out" | "view.zoom_reset") {
            let value = match id {
                "view.zoom_in" => self.shell.zoom.saturating_add(10).min(500),
                "view.zoom_out" => self.shell.zoom.saturating_sub(10).max(10),
                _ => 100,
            };
            self.run_format("view.zoom", &serde_json::json!({"value":value}), window, cx);
            return;
        }
        match self.shell.execute(id) {
            Ok(()) => {
                self.shell.notice = None;
                if id == "view.theme" {
                    joyoffice_ui::apply_theme(self.shell.theme, Brand::Word, Some(window), cx);
                    if self.tabbed {
                        cx.emit(tabs::TabRequest::ThemeChanged(self.shell.theme));
                    }
                }
                if id == "view.language" {
                    joyoffice_ui::apply_locale(self.shell.locale, cx);
                    if self.tabbed {
                        cx.emit(tabs::TabRequest::LocaleChanged(self.shell.locale));
                    }
                }
                if id == "file.new" {
                    self.file_page = false;
                    self.begin_open(OpenSource::Blank, cx);
                }
                if !self.tabbed {
                    window.set_window_title(&self.document_title());
                }
            }
            Err(error) => self.shell.notice = Some(error),
        }
        cx.notify();
    }
    fn button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        command: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = self.palette();
        let label = label.into();
        let accessible: SharedString = match command {
            "edit.undo" => self.shell.tr("撤销", "Undo").into(),
            "edit.redo" => self.shell.tr("重做", "Redo").into(),
            "view.theme" => self.shell.tr("切换外观", "Appearance").into(),
            _ => label.clone(),
        };
        let enabled = match command {
            "view.zoom_in" | "view.zoom_out" | "view.zoom_reset" => self.format_ready("view.zoom"),
            "edit.undo" => self.canvas.reader.as_ref().is_some_and(|r| r.can_undo()),
            "edit.redo" => self.canvas.reader.as_ref().is_some_and(|r| r.can_redo()),
            "edit.copy" | "edit.cut" => self
                .canvas
                .reader
                .as_ref()
                .is_some_and(|r| !r.engine().sel.is_collapsed()),
            "file.save" | "file.save_as" => self.save_available(),
            _ => true,
        };
        if !enabled {
            return joyoffice_ui::control(p, false, false)
                .id(id)
                .role(gpui::Role::Button)
                .aria_label(accessible.clone())
                .a11y_synthetic_children(|b| b.parent_node().set_disabled())
                .child(label);
        }
        joyoffice_ui::control(p, true, false)
            .id(id)
            .occlude()
            .role(gpui::Role::Button)
            .aria_label(accessible.clone())
            .key_context("JoyWordControl")
            .tab_stop(true)
            .focus(move |s| s.border_color(rgb(p.accent)))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(p.hover)))
            .on_click(cx.listener(move |this, _, window, cx| this.execute(command, window, cx)))
            .on_key_down(
                cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        this.execute(command, window, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .child(label)
    }
    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let p = self.palette();
        let tr = |zh, en| self.shell.tr(zh, en);
        div()
            .h(px(30.))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .gap_2()
            .bg(rgb(p.header))
            .child(joyoffice_ui::product_logo(joyoffice_ui::Brand::Word, 20.))
            .child(
                div()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(p.accent))
                    .child("JoyWord"),
            )
            .child(self.button("new-header", tr("新建", "New"), "file.new", cx))
            .child(self.button("open-header", tr("打开", "Open"), "file.open", cx))
            .child(self.button("save-header", tr("保存", "Save"), "file.save", cx))
            .child(self.button("undo-header", "↶", "edit.undo", cx))
            .child(self.button("redo-header", "↷", "edit.redo", cx))
            .child(div().w(px(1.)).h(px(18.)).bg(rgb(p.border)))
            .child(
                div()
                    .max_w(px(280.))
                    .truncate()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(self.document_title()),
            )
            .child(div().flex_1())
            .child(
                joyoffice_ui::control(p, true, false)
                    .id("command-search")
                    .role(gpui::Role::Button)
                    .aria_label(tr("搜索命令", "Search commands"))
                    .tab_stop(true)
                    .w(px(236.))
                    .justify_start()
                    .bg(rgb(p.surface))
                    .text_color(rgb(p.muted))
                    .cursor_pointer()
                    .focus(move |s| s.border_color(rgb(p.accent)))
                    .child(if cfg!(target_os = "macos") {
                        tr("搜索命令   ⌘⇧P", "Search commands   ⌘⇧P")
                    } else {
                        tr("搜索命令   Ctrl+K", "Search commands   Ctrl+K")
                    })
                    .on_click(cx.listener(|v, _, w, cx| v.open_command_search(w, cx)))
                    .on_key_down(cx.listener(|v, e: &gpui::KeyDownEvent, w, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            v.open_command_search(w, cx);
                            cx.stop_propagation();
                        }
                    })),
            )
            .child({
                let view = cx.entity().downgrade();
                joyoffice_ui::language_menu(
                    "language",
                    self.shell.locale,
                    p,
                    joyoffice_ui::language_header_trigger("language-trigger", self.shell.locale, p),
                    move |locale, w, cx| {
                        let _ = view.update(cx, |v, cx| v.select_locale(locale, w, cx));
                    },
                )
            })
            .child(self.button(
                "theme",
                if self.shell.dark { "☀" } else { "◐" },
                "view.theme",
                cx,
            ))
    }
    fn ribbon(&self, cx: &mut Context<Self>) -> gpui::Div {
        let p = self.palette();
        let tr = |zh, en| self.shell.tr(zh, en);
        let tabs = [
            (None, "文件", "File"),
            (Some(0), "开始", "Home"),
            (Some(1), "插入", "Insert"),
            (Some(10), "绘图", "Draw"),
            (Some(11), "设计", "Design"),
            (Some(2), "布局", "Layout"),
            (Some(3), "引用", "References"),
            (Some(8), "邮件", "Mailings"),
            (Some(4), "审阅", "Review"),
            (Some(5), "视图", "View"),
            (Some(12), "帮助", "Help"),
            (Some(9), "开发工具", "Developer"),
            (Some(7), "图片格式", "Picture Format"),
            (Some(13), "表设计", "Table Design"),
            (Some(6), "表布局", "Table Layout"),
            (Some(14), "形状格式", "Shape Format"),
            (Some(15), "SmartArt设计", "SmartArt Design"),
            (Some(16), "图表设计", "Chart Design"),
            (Some(equation::TAB), "公式设计", "Equation Design"),
        ];
        let tab_row = div()
            .id("ribbon-tabs")
            .overflow_x_scroll()
            .flex()
            .flex_shrink_0()
            .h(px(28.))
            .items_center()
            .px_3()
            .gap_0()
            .bg(rgb(p.chrome))
            .role(gpui::Role::TabList)
            .aria_label(tr("功能区", "Ribbon"))
            .children(
                tabs.into_iter()
                    .filter(|(index, _, _)| self.ribbon_tab_visible(*index))
                    .enumerate()
                    .map(|(position, (index, zh, en))| {
                        let label = tr(zh, en);
                        let active = if self.file_page {
                            index.is_none()
                        } else {
                            index == Some(self.tab)
                        };
                        let activate =
                            move |v: &mut JoyWord, w: &mut Window, cx: &mut Context<Self>| {
                                v.ribbon_collapsed = false;
                                v.ribbon_scroll.set_offset(gpui::point(px(0.), px(0.)));
                                if let Some(index) = index {
                                    v.tab = index;
                                    v.file_page = false;
                                    cx.notify();
                                } else {
                                    v.open_file_page(w, cx);
                                }
                            };
                        div()
                            .id(("ribbon-tab", position))
                            .role(gpui::Role::Tab)
                            .aria_label(label)
                            .aria_selected(active)
                            .tab_stop(true)
                            .h_full()
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .border_b_2()
                            .border_color(rgb(if active { p.accent } else { p.chrome }))
                            .when(active, |el| {
                                el.font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.accent))
                            })
                            .focus(move |el| el.bg(rgb(p.hover)))
                            .child(label)
                            .on_click(cx.listener(move |v, event: &gpui::ClickEvent, w, cx| {
                                if active && event.click_count() == 2 {
                                    v.ribbon_collapsed = !v.ribbon_collapsed;
                                    cx.notify();
                                } else if !active {
                                    activate(v, w, cx);
                                }
                            }))
                            .on_key_down(cx.listener(move |v, e: &gpui::KeyDownEvent, w, cx| {
                                match e.keystroke.key.as_str() {
                                    "enter" | "space" => activate(v, w, cx),
                                    _ => return,
                                }
                                cx.stop_propagation();
                            }))
                    }),
            )
            .child(div().flex_1())
            .child(
                Button::new("ribbon-collapse")
                    .ghost()
                    .xsmall()
                    .p_0()
                    .w(px(24.))
                    .h(px(22.))
                    .icon(if self.ribbon_collapsed {
                        joyoffice_ui::IconName::ChevronDown
                    } else {
                        joyoffice_ui::IconName::ChevronUp
                    })
                    .accessibility_label(tr("折叠或展开功能区", "Collapse or Expand Ribbon"))
                    .tooltip(platform_shortcut("Ctrl+F1"))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.ribbon_collapsed = !v.ribbon_collapsed;
                        cx.notify();
                    })),
            );
        let editing_header = self
            .canvas
            .reader
            .as_ref()
            .is_some_and(|r| r.engine().in_header_footer());
        let ribbon = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(tab_row)
            .when(editing_header && !self.file_page, |ribbon| {
                ribbon.child(self.header_footer_ribbon(cx))
            });
        if self.ribbon_collapsed || self.file_page {
            return ribbon;
        }
        let mut groups = div()
            .id("ribbon-controls")
            .flex()
            .items_center()
            .overflow_x_scroll()
            .track_scroll(&self.ribbon_scroll)
            .flex_1()
            .min_w_0()
            .h(px(100.0))
            .flex_shrink_0()
            .bg(rgb(p.surface))
            .border_b_1()
            .border_color(rgb(p.border));
        groups = match self.tab {
            0 => groups
                .child(self.home_ribbon(cx))
                .when(cfg!(feature = "agent"), |group| {
                    #[cfg(feature = "agent")]
                    return group.child(self.agent_controls(cx));
                    #[cfg(not(feature = "agent"))]
                    group
                }),
            1 => groups.child(self.insert_ribbon(cx)),
            2 => groups.child(self.layout_ribbon(cx)),
            3 => groups.child(self.references_ribbon(cx)),
            4 => groups.child(self.review_ribbon(cx)),
            5 => groups.child(self.view_ribbon(cx)),
            8 => groups.child(self.mailings_ribbon(cx)),
            9 => groups.child(self.developer_ribbon(cx)),
            10 => groups.child(self.draw_ribbon(cx)),
            11 => groups.child(self.design_ribbon(cx)),
            12 => groups.child(self.help_ribbon(cx)),
            13 => groups.child(self.table_design_ribbon(cx)),
            6 => groups.child(self.table_tools(cx)),
            7 => groups.child(self.picture_tools(cx)),
            equation::TAB => groups.child(self.equation_ribbon(cx)),
            14..=16 => groups.child(self.object_ribbon(cx)),
            _ => groups,
        };
        let offset = self.ribbon_scroll.offset().x;
        let max = self.ribbon_scroll.max_offset().x;
        ribbon.child(
            div()
                .flex()
                .w_full()
                .min_w_0()
                .child(
                    Button::new("ribbon-scroll-left")
                        .ghost()
                        .w(px(20.))
                        .h(px(100.))
                        .px_0()
                        .label("‹")
                        .accessibility_label("向左滚动功能区")
                        .disabled(offset >= px(-1.))
                        .on_click(cx.listener(|v, _, _, cx| {
                            let p = v.ribbon_scroll.offset();
                            v.ribbon_scroll
                                .set_offset(gpui::point((p.x + px(280.)).min(px(0.)), p.y));
                            cx.notify();
                        })),
                )
                .child(groups)
                .child(
                    Button::new("ribbon-scroll-right")
                        .ghost()
                        .w(px(20.))
                        .h(px(100.))
                        .px_0()
                        .label("›")
                        .accessibility_label("向右滚动功能区")
                        .disabled(-offset >= max - px(1.))
                        .on_click(cx.listener(|v, _, _, cx| {
                            let p = v.ribbon_scroll.offset();
                            v.ribbon_scroll.set_offset(gpui::point(
                                (p.x - px(280.)).max(-v.ribbon_scroll.max_offset().x),
                                p.y,
                            ));
                            cx.notify();
                        })),
                ),
        )
    }
}

impl Render for JoyWord {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.markdown.is_some() && !self.inline_markdown() {
            return self.markdown_workspace(window, cx);
        }
        self.sync_view_zoom();
        self.prepare_canvas(window, cx);
        self.sync_format(window, cx);
        self.sync_contextual_tab();
        if self.tab == 2 {
            self.sync_layout_controls(window, cx);
        }
        self.sync_advanced();
        if !self.tabbed {
            window.set_window_title(&self.document_title());
        }
        if self.confirm_discard && !self.discard_focus.contains_focused(window, cx) {
            window.focus(&self.discard_focus, cx);
        }
        let p = self.palette();
        let mut content = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .font_family(if cfg!(target_os = "windows") {
                "Microsoft YaHei UI"
            } else {
                "sans-serif"
            })
            .text_size(px(13.0))
            .when(
                self.canvas.reader.is_none() || self.file_page_visible(),
                |el| el.track_focus(&self.focus),
            )
            .key_context(if self.confirm_discard {
                "JoyWordSaveChanges"
            } else if !self.file_page_visible() && self.focus.is_focused(window) {
                "JoyWord JoyWordEditor"
            } else {
                "JoyWord"
            });
        // A pending save decision owns keyboard and menu actions until resolved.
        if !self.confirm_discard {
            content = content
                .when(!self.tabbed, |el| {
                    el.on_drop(cx.listener(|v, paths: &gpui::ExternalPaths, _, cx| {
                        if let [path] = paths.paths() {
                            v.begin_open(OpenSource::File(path.clone()), cx);
                        } else {
                            v.shell.notice = Some(
                                v.shell
                                    .tr("请拖入一个本地文档", "Drop one local document")
                                    .into(),
                            );
                            cx.notify();
                        }
                    }))
                    .on_action(
                        cx.listener(|this, _: &Quit, window, cx| this.request_close(window, cx)),
                    )
                })
                .on_action(cx.listener(|v, _: &SearchCommands, w, cx| v.open_command_search(w, cx)))
                .on_action(cx.listener(|v, _: &InsertLink, w, cx| v.insert_link_form(w, cx)))
                .on_action(cx.listener(|v, _: &ToggleRibbon, _, cx| {
                    v.ribbon_collapsed = !v.ribbon_collapsed;
                    cx.notify();
                }))
                .on_action(cx.listener(|v, _: &FindDocument, w, cx| v.open_find(false, w, cx)))
                .on_action(cx.listener(|v, _: &ReplaceDocument, w, cx| v.open_find(true, w, cx)))
                .on_action(cx.listener(|v, _: &GoToPage, w, cx| v.open_go_to(w, cx)))
                .on_action(cx.listener(|v, _: &PrintPreview, w, cx| v.open_print_preview(w, cx)))
                .on_action(cx.listener(|v, _: &DocumentTab, w, cx| v.document_tab(false, w, cx)))
                .on_action(cx.listener(|v, _: &DocumentBackTab, w, cx| v.document_tab(true, w, cx)))
                .on_action(cx.listener(|this, _: &NewDocument, window, cx| {
                    this.execute("file.new", window, cx)
                }))
                .on_action(cx.listener(|this, _: &OpenDocument, _, cx| this.pick_open(cx)))
                .on_action(
                    cx.listener(|this, _: &SaveDocument, w, cx| this.save_document(false, w, cx)),
                )
                .on_action(
                    cx.listener(|this, _: &SaveAsDocument, w, cx| this.save_document(true, w, cx)),
                )
                .on_action(cx.listener(|this, _: &Undo, window, cx| {
                    this.engine_command("edit.undo", &serde_json::json!({}), window, cx)
                }))
                .on_action(cx.listener(|this, _: &Redo, window, cx| {
                    this.engine_command("edit.redo", &serde_json::json!({}), window, cx)
                }))
                .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                    this.engine_command("select.all", &serde_json::json!({}), window, cx)
                }))
                .on_action(
                    cx.listener(|this, _: &Copy, window, cx| {
                        this.clipboard("edit.copy", window, cx)
                    }),
                )
                .on_action(
                    cx.listener(|this, _: &Cut, window, cx| this.clipboard("edit.cut", window, cx)),
                )
                .on_action(cx.listener(|this, _: &Paste, window, cx| {
                    this.clipboard("edit.paste", window, cx)
                }))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    if this.file_page_visible() && event.keystroke.key == "escape" {
                        if this.confirm_discard {
                            this.execute("file.keep", window, cx);
                        } else if this.replace_confirm.is_some() {
                            this.execute("file.cancel_replace", window, cx);
                        } else {
                            this.return_to_document(window, cx);
                        }
                        cx.stop_propagation();
                    } else {
                        this.document_key(event, window, cx);
                    }
                }))
                .on_action(cx.listener(|this, _: &ZoomIn, window, cx| {
                    this.execute("view.zoom_in", window, cx)
                }))
                .on_action(cx.listener(|this, _: &ZoomOut, window, cx| {
                    this.execute("view.zoom_out", window, cx)
                }))
                .on_action(cx.listener(|this, _: &ZoomReset, window, cx| {
                    this.execute("view.zoom_reset", window, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| {
                    this.execute("view.theme", window, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleLanguage, window, cx| {
                    this.execute("view.language", window, cx)
                }));
        }
        content = content
            .when(self.file_page || !self.view_focus(), |el| {
                el.child(self.header(cx)).child(self.ribbon(cx))
            })
            .when(self.view_focus(), |el| el.child(self.focus_bar(cx)));
        if !self.file_page_visible()
            && self.crop_mode
            && self
                .canvas
                .reader
                .as_ref()
                .is_some_and(|r| r.picture_info().is_some())
        {
            content = content.child(
                div()
                    .px_4()
                    .py_1()
                    .bg(rgb(p.selected))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child("拖动图片边缘的黑色裁剪把手；松开应用，Esc 结束。")
                    .child(
                        Button::new("finish-picture-crop")
                            .label("完成裁剪")
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.crop_mode = false;
                                cx.notify();
                            })),
                    ),
            );
        }
        if !self.file_page_visible()
            && self
                .canvas
                .reader
                .as_ref()
                .is_some_and(|r| r.engine().painter.is_some())
        {
            content = content.child(
                div()
                    .px_4()
                    .py_1()
                    .bg(rgb(p.selected))
                    .child("格式刷已开启：拖选目标文字或单击目标段落；Esc 结束。"),
            );
        }
        if !self.file_page_visible()
            && self
                .canvas
                .reader
                .as_ref()
                .and_then(|r| r.recovery_first())
                .is_some()
        {
            content = content.child(
                div()
                    .p_2()
                    .bg(rgb(p.selected))
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(self.shell.tr(
                        "发现未保存的恢复副本。恢复后请另存为 DOCX。",
                        "An unsaved recovery copy is available. Save As after restoring.",
                    ))
                    .child(self.button(
                        "recover-latest",
                        self.shell.tr("恢复最新副本", "Recover latest"),
                        "file.recover_latest",
                        cx,
                    )),
            );
        }
        if !self.file_page_visible()
            && let Some(path) = self.legacy_recovery.as_ref()
        {
            let path = path.clone();
            content = content.child(
                div()
                    .p_2()
                    .bg(rgb(p.selected))
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(self.shell.tr(
                        "发现旧版恢复日志。恢复后请另存为 DOCX。",
                        "A legacy recovery journal was found. Save As after restoring.",
                    ))
                    .child(
                        Button::new("recover-legacy")
                            .label(self.shell.tr("恢复旧版副本", "Recover legacy copy"))
                            .disabled(self.saving || self.canvas.loading || self.close_pending)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.begin_open(OpenSource::LegacyRecovery(path.clone()), cx);
                            })),
                    ),
            );
        }
        if self.replace_confirm.is_some() && !self.confirm_discard {
            content=content.child(div().p_3().bg(rgb(p.selected)).flex().flex_col().gap_2()
                .child(self.shell.tr("替换原文件：当前组件无法验证文件所有者、ACL 与全部扩展属性。建议另存副本。","Replace original: ownership, ACLs and all extended attributes cannot be verified. Save a copy is recommended."))
                .child(div().flex().gap_3()
                    .child(self.button("metadata-save-copy",self.shell.tr("另存副本","Save a copy"),"file.save_as",cx))
                    .child(self.button("metadata-confirm",self.shell.tr("确认替换原文件","Confirm replace original"),"file.confirm_original",cx))
                    .child(self.button("metadata-cancel",self.shell.tr("取消","Cancel"),"file.cancel_replace",cx))));
        }
        if self.file_page_visible() && self.canvas.loading {
            content = content.child(
                div()
                    .px_4()
                    .py_1()
                    .flex()
                    .gap_3()
                    .items_center()
                    .bg(rgb(p.selected))
                    .child(self.document_status())
                    .child(self.button(
                        "file-cancel-open",
                        self.shell.tr("取消", "Cancel"),
                        "file.cancel_open",
                        cx,
                    )),
            );
        }
        if !self.confirm_discard
            && let Some(note) = &self.shell.notice
        {
            content = content.child(div().p_3().bg(rgb(p.selected)).child(note.clone()));
        }
        if self.file_page_visible() {
            return content
                .child(self.render_file_page(cx))
                .when(self.confirm_discard, |el| {
                    el.child(self.render_save_changes_dialog(cx))
                });
        }
        content
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(self.view_navigation(), |s| {
                        s.child(self.navigation_panel(cx))
                    })
                    .child(self.document_workspace(cx))
                    .when(self.styles_open && !self.view_focus(), |s| {
                        s.child(self.styles_panel(cx))
                    })
                    .when(self.advanced.pane.is_some() && !self.view_focus(), |s| {
                        s.child(self.advanced_panel(cx))
                    }),
            )
            .child(
                div()
                    .flex()
                    .id("document-status")
                    .role(gpui::Role::Status)
                    .h(px(25.0))
                    .flex_shrink_0()
                    .px_4()
                    .items_center()
                    .justify_between()
                    .bg(rgb(p.surface))
                    .border_t_1()
                    .border_color(rgb(p.border))
                    .text_color(rgb(p.muted))
                    .child(self.document_status())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.button("zoom-out", "−", "view.zoom_out", cx))
                            .child(self.button(
                                "zoom-reset",
                                format!("{}%", self.shell.zoom),
                                "view.zoom_reset",
                                cx,
                            ))
                            .child(self.button("zoom-in", "+", "view.zoom_in", cx)),
                    ),
            )
            .when(self.confirm_discard, |el| {
                el.child(self.render_save_changes_dialog(cx))
            })
    }
}

fn bind_document_keys(cx: &mut App) {
    // Kit Root handles Tab as focus traversal before raw key-down listeners run.
    // Match the editor's exact focus only; controls and modal inputs keep native Tab.
    cx.bind_keys([
        KeyBinding::new("ctrl-s", SaveDocument, Some("JoyWordMarkdown")),
        KeyBinding::new("cmd-s", SaveDocument, Some("JoyWordMarkdown")),
        KeyBinding::new("ctrl-shift-s", SaveAsDocument, Some("JoyWordMarkdown")),
        KeyBinding::new("cmd-shift-s", SaveAsDocument, Some("JoyWordMarkdown")),
        KeyBinding::new("tab", DocumentTab, Some("JoyWordEditor")),
        KeyBinding::new("shift-tab", DocumentBackTab, Some("JoyWordEditor")),
        KeyBinding::new("ctrl-f", FindDocument, Some("JoyWordEditor")),
        KeyBinding::new("cmd-f", FindDocument, Some("JoyWordEditor")),
        KeyBinding::new("ctrl-h", ReplaceDocument, Some("JoyWordEditor")),
        KeyBinding::new("f5", GoToPage, Some("JoyWordEditor")),
        KeyBinding::new("ctrl-p", PrintPreview, Some("JoyWordEditor")),
        KeyBinding::new("cmd-p", PrintPreview, Some("JoyWordEditor")),
    ]);
}

pub fn run() {
    if let Err(error) = try_run() {
        eprintln!("JoyWord: {error}");
    }
}

pub fn try_run() -> Result<(), String> {
    joyoffice_ui::prepare_desktop_graphics()?;
    let failure = std::rc::Rc::new(std::cell::Cell::new(None));
    let startup_failure = failure.clone();
    #[cfg(not(target_arch = "wasm32"))]
    joyword_shell::authoring::configure_language_packs(true);
    let application = gpui_kit::application();
    #[cfg(target_os = "macos")]
    let open_requests = {
        let (send, receive) = async_channel::bounded(16);
        application.on_open_urls(move |urls| {
            let paths: Vec<std::path::PathBuf> = urls
                .iter()
                .filter_map(|value| {
                    let path = url::Url::parse(value).ok()?.to_file_path().ok()?;
                    path.extension()
                        .is_some_and(|ext| {
                            ext.eq_ignore_ascii_case("docx")
                                || ext.eq_ignore_ascii_case("md")
                                || ext.eq_ignore_ascii_case("markdown")
                        })
                        .then_some(path)
                })
                .collect();
            if !paths.is_empty() && send.try_send(paths).is_err() {
                eprintln!("JoyWord could not queue a macOS document open request");
            }
        });
        receive
    };
    application
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            joyoffice_ui::start_updates(
                joyoffice_ui::Brand::Word,
                joyword_shell::prefs::default_config_dir(),
                cx,
            );
            bind_document_keys(cx);
            tabs::bind_tab_keys(cx);

            cx.bind_keys([
                KeyBinding::new("ctrl-s", SaveDocument, Some("JoyWord")),
                KeyBinding::new("ctrl-shift-s", SaveAsDocument, Some("JoyWord")),
                KeyBinding::new("f12", SaveAsDocument, Some("JoyWord")),
                KeyBinding::new("ctrl-z", Undo, Some("JoyWord")),
                KeyBinding::new("ctrl-y", Redo, Some("JoyWord")),
                KeyBinding::new("ctrl-shift-z", Redo, Some("JoyWord")),
                KeyBinding::new("ctrl-a", SelectAll, Some("JoyWord")),
                KeyBinding::new("ctrl-c", Copy, Some("JoyWord")),
                KeyBinding::new("ctrl-x", Cut, Some("JoyWord")),
                KeyBinding::new("ctrl-v", Paste, Some("JoyWord")),
                KeyBinding::new("cmd-s", SaveDocument, Some("JoyWord")),
                KeyBinding::new("cmd-shift-s", SaveAsDocument, Some("JoyWord")),
                KeyBinding::new("cmd-z", Undo, Some("JoyWord")),
                KeyBinding::new("cmd-shift-z", Redo, Some("JoyWord")),
                KeyBinding::new("cmd-a", SelectAll, Some("JoyWord")),
                KeyBinding::new("cmd-c", Copy, Some("JoyWord")),
                KeyBinding::new("cmd-x", Cut, Some("JoyWord")),
                KeyBinding::new("cmd-v", Paste, Some("JoyWord")),
                KeyBinding::new("ctrl-k", SearchCommands, Some("JoyWord")),
                KeyBinding::new("ctrl-f1", ToggleRibbon, Some("JoyWord")),
                KeyBinding::new("cmd-shift-p", SearchCommands, Some("JoyWord")),
                KeyBinding::new("cmd-k", InsertLink, Some("JoyWordEditor")),
                KeyBinding::new("cmd-f1", ToggleRibbon, Some("JoyWord")),
                KeyBinding::new("ctrl-n", NewDocument, Some("JoyWord")),
                KeyBinding::new("ctrl-o", OpenDocument, Some("JoyWord")),
                KeyBinding::new("cmd-o", OpenDocument, Some("JoyWord")),
                KeyBinding::new("cmd-n", NewDocument, Some("JoyWord")),
                KeyBinding::new("cmd-q", Quit, Some("JoyWord")),
                KeyBinding::new("ctrl-=", ZoomIn, Some("JoyWord")),
                KeyBinding::new("ctrl--", ZoomOut, Some("JoyWord")),
                KeyBinding::new("ctrl-0", ZoomReset, Some("JoyWord")),
            ]);
            cx.set_menus(vec![
                #[cfg(target_os = "macos")]
                Menu {
                    name: "JoyWord".into(),
                    disabled: false,
                    items: vec![MenuItem::action("退出 JoyWord", Quit)],
                },
                Menu {
                    name: "文件".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action("新建", NewDocument),
                        MenuItem::action("打开文档…", OpenDocument),
                        MenuItem::action("保存", SaveDocument),
                        MenuItem::action("另存为…", SaveAsDocument),
                        MenuItem::action("打印预览…", PrintPreview),
                        MenuItem::separator(),
                        MenuItem::action("关闭标签页", CloseTab),
                        #[cfg(not(target_os = "macos"))]
                        MenuItem::action("退出", Quit),
                    ],
                },
                Menu {
                    name: "编辑".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action("撤销", Undo),
                        MenuItem::action("重做", Redo),
                        MenuItem::separator(),
                        MenuItem::action("剪切", Cut),
                        MenuItem::action("复制", Copy),
                        MenuItem::action("粘贴", Paste),
                        MenuItem::action("全选", SelectAll),
                        MenuItem::action("查找…", FindDocument),
                    ],
                },
                Menu {
                    name: "插入".into(),
                    disabled: false,
                    items: vec![MenuItem::action("超链接…", InsertLink)],
                },
                Menu {
                    name: "视图".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action("Zoom In", ZoomIn),
                        MenuItem::action("Zoom Out", ZoomOut),
                        MenuItem::action("Actual Size", ZoomReset),
                        MenuItem::action("Appearance", ToggleTheme),
                        MenuItem::action("Language", ToggleLanguage),
                    ],
                },
            ]);
            let initial_shell = Shell::default();
            joyoffice_ui::apply_document_tabs(initial_shell.document_tabs, cx);
            cx.set_global(tabs::WordWindows::default());
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let (port, sources) = startup_options(std::env::args_os().skip(1));
            let batches: Vec<Vec<OpenSource>> = if initial_shell.document_tabs {
                vec![sources]
            } else {
                sources.into_iter().map(|source| vec![source]).collect()
            };
            let control_port = std::rc::Rc::new(std::cell::Cell::new(port));
            #[cfg(target_os = "macos")]
            listen_for_system_open(cx, open_requests);
            for (index, batch) in batches.into_iter().enumerate() {
                let startup_failure = startup_failure.clone();
                let control_port = control_port.clone();
                tabs::open_word_window(batch, cx, move |result, cx| match result {
                    Ok(_) => {
                        if let Some(port) = control_port.take() {
                            tabs::install_control(port, cx);
                        }
                        cx.activate(true);
                    }
                    Err(error) => {
                        if index == 0 && cx.windows().is_empty() {
                            startup_failure.set(Some(format!("could not open a window: {error}")));
                            joyoffice_ui::quit_after_startup_failure(cx);
                        } else {
                            eprintln!("JoyWord could not open a window: {error}");
                        }
                    }
                });
            }
        });
    failure.take().map_or(Ok(()), Err)
}

#[cfg(target_os = "macos")]
fn listen_for_system_open(cx: &App, requests: async_channel::Receiver<Vec<std::path::PathBuf>>) {
    cx.spawn(async move |cx| {
        while let Ok(paths) = requests.recv().await {
            if paths.is_empty() {
                continue;
            }
            cx.update(|cx| {
                if let Some((handle, view)) = tabs::WordWindows::active_or_any(cx) {
                    let _ = handle.update(cx, |_, window, cx| {
                        window.activate_window();
                        cx.activate(true);
                        view.update(cx, |this, cx| {
                            this.open_system_files(paths.clone(), window, cx);
                        });
                    });
                } else {
                    let batches: Vec<Vec<OpenSource>> = if joyoffice_ui::document_tabs_enabled(cx) {
                        vec![paths.into_iter().map(OpenSource::File).collect()]
                    } else {
                        paths
                            .into_iter()
                            .map(|path| vec![OpenSource::File(path)])
                            .collect()
                    };
                    for batch in batches {
                        tabs::open_word_window(batch, cx, |res, cx| {
                            if res.is_ok() {
                                cx.activate(true);
                            }
                        });
                    }
                }
            });
        }
    })
    .detach();
}

/// Match the JoyOffice launch convention, including an optional `--` before
/// a file name that starts with a hyphen. Multiple paths open in separate tabs.
fn startup_options(
    args: impl IntoIterator<Item = std::ffi::OsString>,
) -> (Option<u16>, Vec<OpenSource>) {
    let mut options = true;
    let mut port = None;
    let mut paths = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if options && arg == "--" {
            options = false;
        } else if options && arg == "--control" {
            port = args
                .next()
                .and_then(|v| v.to_str()?.parse().ok())
                .filter(|p| *p != 0);
        } else if !options || !arg.to_string_lossy().starts_with('-') {
            paths.push(OpenSource::File(arg.into()));
        }
    }
    if paths.is_empty() {
        paths.push(OpenSource::Blank);
    }
    (port, paths)
}

#[cfg(test)]
mod startup_tests {
    use super::*;

    #[test]
    fn no_file_starts_a_blank_document() {
        let (port, sources) = startup_options([]);
        assert_eq!(port, None);
        assert!(matches!(sources.as_slice(), [OpenSource::Blank]));
        let (port, sources) = startup_options(["--control".into(), "12345".into()]);
        assert_eq!(port, Some(12345));
        assert!(matches!(sources.as_slice(), [OpenSource::Blank]));
    }

    #[test]
    fn explicit_document_and_recovery_paths_take_precedence() {
        for name in ["工作文档.docx", "-恢复.jwr"] {
            let args = ["--control", "12345", "--", name];
            let (port, sources) = startup_options(args.map(Into::into));
            assert_eq!(port, Some(12345));
            assert!(matches!(
                sources.as_slice(),
                [OpenSource::File(path)] if path == std::path::Path::new(name)
            ));
        }
    }

    #[test]
    fn multiple_startup_paths_open_in_order() {
        let args = ["first.docx", "second.docx", "--", "-third.jwr"];
        let (port, sources) = startup_options(args.map(Into::into));
        assert_eq!(port, None);
        assert_eq!(sources.len(), 3);
        assert!(matches!(
            sources.as_slice(),
            [
                OpenSource::File(a),
                OpenSource::File(b),
                OpenSource::File(c),
            ] if a == std::path::Path::new("first.docx")
                && b == std::path::Path::new("second.docx")
                && c == std::path::Path::new("-third.jwr")
        ));
    }
}
