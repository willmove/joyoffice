#![forbid(unsafe_code)]
//! Native JoyDeck workspace; product state remains in the headless shell.
use gpui_kit::base::Disableable;
use gpui_kit::component::{
    Sizable, WindowExt,
    button::{Button, ButtonVariants},
    input::{Textarea, TextareaState},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use joydeck_shell::{PreviewDeck, PreviewSlide, WorkspaceState};
use joyoffice_ui::{Brand, Palette, ThemePreset, UiLocale, metrics};
use std::{cell::RefCell, rc::Rc};

pub(crate) mod l10n;
mod layout;
mod native_clipboard;
mod viewer;
use layout::WorkspaceLayout;

fn show_about(window: &mut Window, cx: &mut App) {
    let locale = joyoffice_ui::current_locale(cx);
    let title = l10n::t(locale, "app.about_title");
    let version = l10n::tf(
        locale,
        "app.about_version",
        &[("version", env!("CARGO_PKG_VERSION"))],
    );
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(title).child(version.clone())
    });
}

actions!(
    joydeck,
    [
        Quit,
        NextSlide,
        PreviousSlide,
        ZoomIn,
        ZoomOut,
        FitSlide,
        ToggleTheme,
        ToggleInspector,
        ToggleNotes,
        About
    ]
);

struct Workspace {
    preview: PreviewDeck,
    state: WorkspaceState,
    tab: &'static str,
    focus: FocusHandle,
    notes_input: Entity<TextareaState>,
    theme: ThemePreset,
    locale: UiLocale,
}

impl Workspace {
    fn new(preview: PreviewDeck, dark: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut state = WorkspaceState::new();
        state.dark = dark;
        Self {
            preview,
            state,
            theme: cx.global::<joyoffice_ui::AppliedTheme>().0,
            locale: joyoffice_ui::current_locale(cx),
            tab: "home",
            focus,
            notes_input: cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 5)),
        }
    }
    fn t(&self, key: &'static str) -> &'static str {
        l10n::t(self.locale, key)
    }
    fn select_locale(&mut self, locale: UiLocale, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) =
            joydeck_shell::storage::save_locale(&joydeck_shell::editor::recovery_root(), locale)
        {
            eprintln!("JoyDeck language: {error}");
            return;
        }
        self.locale = locale;
        joyoffice_ui::apply_locale(locale, cx);
        window.set_window_title(l10n::t(locale, "app.sample_window_title"));
        cx.notify();
    }
    fn palette(&self) -> Palette {
        self.theme.palette(Brand::Deck)
    }
    fn next(&mut self, _: &NextSlide, _: &mut Window, cx: &mut Context<Self>) {
        self.state.step(1, self.preview.slides.len());
        cx.notify();
    }
    fn previous(&mut self, _: &PreviousSlide, _: &mut Window, cx: &mut Context<Self>) {
        self.state.step(-1, self.preview.slides.len());
        cx.notify();
    }
    fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.state.zoom_by(1.25);
        cx.notify();
    }
    fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.state.zoom_by(0.8);
        cx.notify();
    }
    fn fit(&mut self, _: &FitSlide, _: &mut Window, cx: &mut Context<Self>) {
        self.state.zoom = 1.0;
        cx.notify();
    }
    fn theme(&mut self, _: &ToggleTheme, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme.with_dark(!self.state.dark);
        if let Err(error) =
            joydeck_shell::storage::save_theme(&joydeck_shell::editor::recovery_root(), theme)
        {
            eprintln!("JoyDeck appearance: {error}");
            return;
        }
        self.theme = theme;
        self.state.dark = theme.is_dark();
        apply_theme(theme, Some(window), cx);
        cx.notify();
    }
    fn inspector(&mut self, _: &ToggleInspector, _: &mut Window, cx: &mut Context<Self>) {
        self.state.inspector = !self.state.inspector;
        cx.notify();
    }
    fn notes(&mut self, _: &ToggleNotes, _: &mut Window, cx: &mut Context<Self>) {
        self.state.notes = !self.state.notes;
        cx.notify();
    }
    fn about(&mut self, _: &About, window: &mut Window, cx: &mut Context<Self>) {
        show_about(window, cx);
    }
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        div()
            .h(px(metrics::HEADER))
            .flex_shrink_0()
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(p.header))
            .border_b_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(joyoffice_ui::product_logo(joyoffice_ui::Brand::Deck, 30.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("JoyDeck"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(p.muted))
                            .child(self.preview.title.clone()),
                    )
                    .child(
                        div()
                            .rounded_full()
                            .px_2()
                            .py_1()
                            .text_size(px(10.))
                            .bg(rgb(p.selected))
                            .text_color(rgb(p.accent))
                            .child(self.t("sample.badge")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child({
                        let view = cx.entity().downgrade();
                        joyoffice_ui::language_menu(
                            "sample-language",
                            self.locale,
                            p,
                            joyoffice_ui::language_header_trigger(
                                "sample-language-trigger",
                                self.locale,
                                p,
                            ),
                            move |locale, w, cx| {
                                let _ = view.update(cx, |s, cx| s.select_locale(locale, w, cx));
                            },
                        )
                    })
                    .child(
                        Button::new("header-theme")
                            .small()
                            .ghost()
                            .label(if self.state.dark {
                                self.t("sample.light")
                            } else {
                                self.t("sample.dark")
                            })
                            .on_click(cx.listener(|s, _, w, cx| s.theme(&ToggleTheme, w, cx))),
                    )
                    .child(
                        Button::new("header-about")
                            .small()
                            .ghost()
                            .label(self.t("sample.about"))
                            .on_click(cx.listener(|s, _, w, cx| s.about(&About, w, cx))),
                    ),
            )
    }
    fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        div()
            .flex()
            .flex_shrink_0()
            .h(px(metrics::TAB))
            .px_3()
            .items_center()
            .gap_1()
            .bg(rgb(p.chrome))
            .border_b_1()
            .border_color(rgb(p.border))
            .children(
                [
                    ("file", "tab.file"),
                    ("home", "tab.home"),
                    ("insert", "tab.insert"),
                    ("design", "tab.design"),
                    ("transitions", "tab.transitions"),
                    ("animations", "tab.animations"),
                    ("show", "tab.show"),
                    ("view", "tab.view"),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (tab, key))| {
                    Button::new(("ribbon-tab", i))
                        .small()
                        .ghost()
                        .label(self.t(key))
                        .text_color(rgb(if self.tab == tab { p.accent } else { p.text }))
                        .bg(if self.tab == tab {
                            rgb(p.selected).into()
                        } else {
                            transparent_black()
                        })
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.tab = tab;
                            cx.notify();
                        }))
                }),
            )
    }
    fn ribbon(&self, height: f32, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let mut ribbon = div()
            .h(px(height))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .bg(rgb(p.surface))
            .border_b_1()
            .border_color(rgb(p.border));
        if self.tab == "view" || self.tab == "home" {
            ribbon = ribbon
                .child(
                    Button::new("ribbon-previous")
                        .outline()
                        .label(self.t("sample.prev"))
                        .disabled(self.state.page() == 0)
                        .on_click(cx.listener(|s, _, w, cx| s.previous(&PreviousSlide, w, cx))),
                )
                .child(
                    Button::new("ribbon-next")
                        .outline()
                        .label(self.t("sample.next"))
                        .disabled(self.state.page() + 1 >= self.preview.slides.len())
                        .on_click(cx.listener(|s, _, w, cx| s.next(&NextSlide, w, cx))),
                )
                .child(div().w(px(1.)).h(px(30.)).bg(rgb(p.border)))
                .child(
                    Button::new("ribbon-fit")
                        .ghost()
                        .label(self.t("sample.fit"))
                        .on_click(cx.listener(|s, _, w, cx| s.fit(&FitSlide, w, cx))),
                )
                .child(
                    Button::new("ribbon-pane")
                        .ghost()
                        .label(self.t("sample.inspector"))
                        .on_click(cx.listener(|s, _, w, cx| s.inspector(&ToggleInspector, w, cx))),
                )
                .child(
                    Button::new("ribbon-notes")
                        .ghost()
                        .label(self.t("sample.notes"))
                        .on_click(cx.listener(|s, _, w, cx| s.notes(&ToggleNotes, w, cx))),
                );
        } else {
            let actions: &[&str] = match self.tab {
                "file" => &[
                    "sample.stub.new",
                    "sample.stub.open",
                    "sample.stub.save",
                    "sample.stub.export",
                ],
                "insert" => &[
                    "sample.stub.textbox",
                    "sample.stub.shapes",
                    "sample.stub.picture",
                    "sample.stub.table",
                    "sample.stub.chart",
                ],
                "design" => &[
                    "sample.stub.theme",
                    "sample.stub.colors",
                    "sample.stub.master",
                    "sample.stub.slide_size",
                ],
                "transitions" => &[
                    "sample.stub.transition",
                    "sample.stub.duration",
                    "sample.stub.apply_all",
                ],
                "animations" => &[
                    "sample.stub.add_anim",
                    "sample.stub.anim_pane",
                    "sample.stub.preview",
                ],
                _ => &[
                    "sample.stub.from_start",
                    "sample.stub.from_current",
                    "sample.stub.presenter",
                ],
            };
            ribbon = ribbon
                .children(actions.iter().enumerate().map(|(i, key)| {
                    Button::new(("pending-action", i))
                        .outline()
                        .label(self.t(key))
                        .disabled(true)
                }))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(self.t("sample.migrating")),
                );
        }
        ribbon
    }
    fn thumbnails(&self, width: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let count_s = self.preview.slides.len().to_string();
        div()
            .id("slide-rail")
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .overflow_y_scroll()
            .bg(rgb(p.chrome))
            .border_r_1()
            .border_color(rgb(p.border))
            .px_3()
            .py_4()
            .child(
                div()
                    .mb_4()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(l10n::tf(
                        self.locale,
                        "sample.slides_count",
                        &[("count", &count_s)],
                    )),
            )
            .children(self.preview.slides.iter().enumerate().map(|(i, slide)| {
                let selected = self.state.page() == i;
                div()
                    .id(("thumbnail", i))
                    .mb_4()
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.state.select(i, s.preview.slides.len());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .border_2()
                            .border_color(rgb(if selected { p.accent } else { p.border }))
                            .rounded(px(5.))
                            .overflow_hidden()
                            .child(slide_element(
                                slide,
                                (width - 28.) / self.preview.width,
                                i,
                                true,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(11.))
                            .text_color(rgb(if selected { p.accent } else { p.muted }))
                            .child(format!("{}", i + 1))
                            .child(slide.title.clone()),
                    )
            }))
    }
    fn inspector_panel(&self, width: f32) -> Div {
        let p = self.palette();
        let current = self.preview.slides.get(self.state.page());
        joyoffice_ui::card(p)
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .rounded_none()
            .border_r_0()
            .border_t_0()
            .border_b_0()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.t("sample.props_heading")),
            )
            .child(
                joyoffice_ui::field(p, self.t("sample.field_title")).child(
                    div()
                        .text_color(rgb(p.text))
                        .child(current.map(|s| s.title.clone()).unwrap_or_default()),
                ),
            )
            .child(joyoffice_ui::field(p, self.t("sample.field_canvas")).child(
                div().text_color(rgb(p.text)).child(format!(
                    "{} × {} · 16:9",
                    self.preview.width, self.preview.height
                )),
            ))
            .child(
                joyoffice_ui::field(p, self.t("sample.field_theme")).child(
                    div().flex().gap_2().children(
                        [p.accent, 0x146c43, 0x315fa8, 0xe8c170, 0x26352d]
                            .into_iter()
                            .map(|c| div().size(px(27.)).rounded(px(5.)).bg(rgb(c))),
                    ),
                ),
            )
            .child(joyoffice_ui::section(p, self.t("sample.preview_section")))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .line_height(px(21.))
                    .child(self.t("sample.preview_desc1")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .line_height(px(21.))
                    .child(self.t("sample.preview_desc2")),
            )
    }
    fn status(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let cur_s = (self.state.page() + 1).to_string();
        let tot_s = self.preview.slides.len().to_string();
        div()
            .h(px(metrics::STATUS))
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(p.border))
            .bg(rgb(p.surface))
            .px_3()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(11.))
            .text_color(rgb(p.muted))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .items_center()
                    .child(l10n::tf(
                        self.locale,
                        "status.slide_of",
                        &[("current", &cur_s), ("total", &tot_s)],
                    ))
                    .child(self.t("sample.readonly_badge")),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        Button::new("status-notes")
                            .xsmall()
                            .ghost()
                            .label(self.t("sample.notes"))
                            .on_click(cx.listener(|s, _, w, cx| s.notes(&ToggleNotes, w, cx))),
                    )
                    .child(
                        Button::new("status-pane")
                            .xsmall()
                            .ghost()
                            .label(self.t("sample.inspector"))
                            .on_click(
                                cx.listener(|s, _, w, cx| s.inspector(&ToggleInspector, w, cx)),
                            ),
                    )
                    .child(
                        Button::new("zoom-out")
                            .xsmall()
                            .ghost()
                            .label("−")
                            .on_click(cx.listener(|s, _, w, cx| s.zoom_out(&ZoomOut, w, cx))),
                    )
                    .child(
                        div()
                            .w(px(42.))
                            .text_center()
                            .child(format!("{:.0}%", self.state.zoom * 100.)),
                    )
                    .child(
                        Button::new("zoom-in")
                            .xsmall()
                            .ghost()
                            .label("＋")
                            .on_click(cx.listener(|s, _, w, cx| s.zoom_in(&ZoomIn, w, cx))),
                    )
                    .child(
                        Button::new("status-fit")
                            .xsmall()
                            .ghost()
                            .label(self.t("sample.fit_short"))
                            .on_click(cx.listener(|s, _, w, cx| s.fit(&FitSlide, w, cx))),
                    ),
            )
    }
}

/// Original preview content painted with native GPUI layout elements.
fn slide_element(slide: &PreviewSlide, scale: f32, index: usize, thumbnail: bool) -> Div {
    let scale = scale.max(0.01);
    let mut page = div()
        .relative()
        .w(px(960. * scale))
        .h(px(540. * scale))
        .flex_shrink_0()
        .overflow_hidden()
        .bg(rgb(0xffffff))
        .text_color(rgb(0x26352d))
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .w(px(12. * scale))
                .h_full()
                .bg(rgb(slide.accent)),
        )
        .child(
            div()
                .absolute()
                .left(px(60. * scale))
                .top(px(55. * scale))
                .text_size(px(14. * scale))
                .text_color(rgb(slide.accent))
                .font_weight(FontWeight::SEMIBOLD)
                .child("J O Y D E C K"),
        )
        .child(
            div()
                .absolute()
                .left(px(60. * scale))
                .top(px(118. * scale))
                .text_size(px(44. * scale))
                .font_weight(FontWeight::BOLD)
                .child(slide.title.clone()),
        )
        .child(
            div()
                .absolute()
                .left(px(62. * scale))
                .top(px(196. * scale))
                .text_size(px(20. * scale))
                .text_color(rgb(0x5b6b63))
                .child(slide.subtitle.clone()),
        )
        .child(
            div()
                .absolute()
                .left(px(62. * scale))
                .bottom(px(38. * scale))
                .text_size(px(12. * scale))
                .text_color(rgb(0x7c8982))
                .child(format!(
                    "JOYOFFICE                                  {:02}",
                    index + 1
                )),
        );
    for (i, point) in slide.points.iter().take(3).enumerate() {
        page = page.child(
            div()
                .absolute()
                .left(px((62. + i as f32 * 280.) * scale))
                .top(px(310. * scale))
                .w(px(250. * scale))
                .h(px(100. * scale))
                .rounded(px(9. * scale))
                .bg(rgb(0xf3f6f4))
                .flex()
                .flex_col()
                .justify_center()
                .px(px(22. * scale))
                .gap(px(10. * scale))
                .child(
                    div()
                        .w(px(28. * scale))
                        .h(px(4. * scale))
                        .rounded_full()
                        .bg(rgb(slide.accent)),
                )
                .child(
                    div()
                        .text_size(px(21. * scale))
                        .font_weight(FontWeight::MEDIUM)
                        .child(point.clone()),
                ),
        );
    }
    if !thumbnail {
        page = page.shadow_lg();
    }
    page
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.locale = joyoffice_ui::current_locale(cx);
        let p = self.palette();
        let layout = WorkspaceLayout::new(
            f32::from(window.viewport_size().width),
            f32::from(window.viewport_size().height),
            self.state.inspector,
            self.state.notes,
            self.tab == "home",
        );
        let scale = layout.fit(self.preview.width, self.preview.height) * self.state.zoom;
        let mut center = div().flex_1().min_w_0().h_full().flex().flex_col().child(
            div()
                .id("slide-stage")
                .flex_1()
                .min_h_0()
                .overflow_scroll()
                .bg(rgb(p.canvas))
                .child(
                    div()
                        .min_w_full()
                        .min_h_full()
                        .w(px(self.preview.width * scale + layout.padding * 2.))
                        .h(px(self.preview.height * scale + layout.padding * 2.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .children(
                            self.preview
                                .slides
                                .get(self.state.page())
                                .map(|s| slide_element(s, scale, self.state.page(), false)),
                        ),
                ),
        );
        center = center.child(
            div()
                .h(px(layout.notes))
                .flex_shrink_0()
                .border_t_1()
                .border_color(rgb(p.border))
                .bg(rgb(p.surface))
                .px_3()
                .py_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    Button::new("notes-toggle")
                        .xsmall()
                        .ghost()
                        .label(if self.state.notes {
                            self.t("sample.notes_header")
                        } else {
                            self.t("sample.notes_placeholder")
                        })
                        .on_click(cx.listener(|s, _, w, cx| s.notes(&ToggleNotes, w, cx))),
                )
                .when(self.state.notes, |el| {
                    el.child(
                        Textarea::new(&self.notes_input)
                            .accessibility_id("speaker-notes")
                            .aria_label(self.t("sample.notes_header"))
                            .w_full()
                            .flex_1(),
                    )
                }),
        );
        div()
            .id("joydeck-workspace")
            .track_focus(&self.focus)
            .key_context("Workspace")
            .size_full()
            .font_family(if cfg!(target_os = "windows") {
                "Microsoft YaHei"
            } else if cfg!(target_os = "macos") {
                "Helvetica"
            } else {
                "DejaVu Sans"
            })
            .text_size(px(if layout.compact { 12. } else { 13. }))
            .text_color(rgb(p.text))
            .bg(rgb(p.surface))
            .flex()
            .flex_col()
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::previous))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::fit))
            .on_action(cx.listener(Self::theme))
            .on_action(cx.listener(Self::inspector))
            .on_action(cx.listener(Self::notes))
            .on_action(cx.listener(Self::about))
            .child(self.header(cx))
            .child(self.tabs(cx))
            .child(self.ribbon(layout.ribbon, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.thumbnails(layout.rail, cx))
                    .child(center)
                    .when(self.state.inspector, |el| {
                        el.child(self.inspector_panel(layout.pane))
                    }),
            )
            .child(self.status(cx))
    }
}

fn apply_theme(theme: ThemePreset, window: Option<&mut Window>, cx: &mut App) {
    joyoffice_ui::apply_theme(theme, Brand::Deck, window, cx);
}

pub fn run(arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let root = joydeck_shell::editor::recovery_root();
    let mut theme = joydeck_shell::storage::load_theme(&root).unwrap_or_else(|error| {
        eprintln!("JoyDeck appearance: {error}");
        ThemePreset::ClassicLight
    });
    let mut locale = joydeck_shell::storage::load_locale(&root).unwrap_or_else(|error| {
        eprintln!("JoyDeck language: {error}");
        UiLocale::default()
    });
    let document_tabs = joydeck_shell::storage::load_document_tabs(&root).unwrap_or_else(|error| {
        eprintln!("JoyDeck document tabs: {error}");
        false
    });
    let mut window_size = (1440., 900.);
    let mut inputs = Vec::new();
    let mut sample_workspace = false;
    let mut control_root = None;
    for arg in arguments {
        match arg.as_str() {
            "--dark" => theme = theme.with_dark(true),
            "--light" => theme = theme.with_dark(false),
            "--sample-workspace" => sample_workspace = true,
            "--help" => {
                println!(
                    "JoyDeck [INPUT.pptx|INPUT.joydeck|INPUT.deckcraft ...] [--dark|--light] [--theme=PRESET] [--lang=LOCALE] [--window-size=WIDTHxHEIGHT] [--control-stdio=AUTHORIZED_ROOT]\nR8 native ribbon editor, save/reopen and recovery. --sample-workspace opens the R0 UI sample."
                );
                return Ok(());
            }
            "--version" => {
                println!("JoyDeck {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ if arg.starts_with("--theme=") => {
                theme = ThemePreset::from_id(arg.trim_start_matches("--theme="))
                    .ok_or("unknown application theme")?;
            }
            _ if arg.starts_with("--lang=") => {
                locale = UiLocale::from_tag(arg.trim_start_matches("--lang="))
                    .ok_or("unsupported application language")?;
            }
            _ if arg.starts_with("--control-stdio=") => {
                let root = std::path::PathBuf::from(arg.trim_start_matches("--control-stdio="));
                joydeck_shell::automation::Dispatcher::new(&root)?;
                control_root = Some(root);
            }
            _ if arg.starts_with("--window-size=") => {
                let value = arg.trim_start_matches("--window-size=");
                let (width, height) = value
                    .split_once('x')
                    .ok_or("window size must be WIDTHxHEIGHT")?;
                let width: u32 = width.parse().map_err(|_| "invalid window width")?;
                let height: u32 = height.parse().map_err(|_| "invalid window height")?;
                if !(800..=8192).contains(&width) || !(600..=8192).contains(&height) {
                    return Err("window size must be between 800x600 and 8192x8192".into());
                }
                window_size = (width as f32, height as f32);
            }
            _ if !arg.starts_with('-') => inputs.push(std::path::PathBuf::from(arg)),
            _ => return Err(format!("unsupported argument: {arg}; use --help")),
        }
    }
    if sample_workspace && control_root.is_some() {
        return Err("desktop control requires the editor workspace".into());
    }
    let dark = theme.is_dark();
    joyoffice_ui::prepare_desktop_graphics()?;
    let preview = PreviewDeck::bundled()?;
    let failure = Rc::new(RefCell::new(None));
    let startup_failure = failure.clone();
    let application = gpui_kit::application();
    #[cfg(target_os = "macos")]
    let open_requests = {
        let (send, receive) = async_channel::bounded(16);
        if !sample_workspace {
            application.on_open_urls(move |urls| {
                let paths: Vec<std::path::PathBuf> = urls
                    .iter()
                    .filter_map(|value| {
                        let path = url::Url::parse(value).ok()?.to_file_path().ok()?;
                        path.extension()
                            .is_some_and(|ext| {
                                ext.eq_ignore_ascii_case("pptx")
                                    || ext.eq_ignore_ascii_case("joydeck")
                                    || ext.eq_ignore_ascii_case("deckcraft")
                            })
                            .then_some(path)
                    })
                    .collect();
                if !paths.is_empty() && send.try_send(paths).is_err() {
                    eprintln!("JoyDeck could not queue a macOS document open request");
                }
            });
        }
        receive
    };
    application
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_theme(theme, None, cx);
            joyoffice_ui::apply_locale(locale, cx);
            joyoffice_ui::apply_document_tabs(document_tabs, cx);
            if !sample_workspace {
                joyoffice_ui::start_updates(
                    joyoffice_ui::Brand::Deck,
                    Some(joydeck_shell::editor::recovery_root()),
                    cx,
                );
            }
            viewer::bind(cx);
            #[cfg(target_os = "macos")]
            if !sample_workspace {
                viewer::bind_native_menus(locale, cx);
            }
            cx.on_action(move |_: &Quit, cx| {
                if sample_workspace {
                    cx.quit()
                } else {
                    viewer::quit(cx)
                }
            });
            cx.bind_keys([
                KeyBinding::new("ctrl-q", Quit, None),
                KeyBinding::new("cmd-q", Quit, None),
                KeyBinding::new("pagedown", NextSlide, Some("Workspace")),
                KeyBinding::new("pageup", PreviousSlide, Some("Workspace")),
                KeyBinding::new("ctrl-0", FitSlide, Some("Workspace")),
                KeyBinding::new("ctrl-shift-t", ToggleTheme, Some("Workspace")),
            ]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let window_failure = startup_failure.clone();
            let opened_once = Rc::new(std::cell::Cell::new(false));
            let finish = move |result: std::result::Result<(), String>, cx: &mut App| match result {
                Ok(_) => {
                    if !opened_once.replace(true) {
                        eprintln!(
                            "JoyDeck window opened · GPUI Kit {} / GPUI {}",
                            joydeck_shell::GPUI_KIT_VERSION,
                            joydeck_shell::GPUI_VERSION
                        );
                    }
                    cx.activate(true);
                }
                Err(error) => {
                    if cx.windows().is_empty() {
                        *window_failure.borrow_mut() = Some(error);
                        joyoffice_ui::quit_after_startup_failure(cx);
                    } else {
                        eprintln!("JoyDeck window open error: {error}");
                    }
                }
            };
            #[cfg(target_os = "macos")]
            if !sample_workspace {
                cx.spawn(async move |cx| {
                    while let Ok(paths) = open_requests.recv().await {
                        cx.update(|cx| {
                            viewer::open_system_documents(paths, dark, window_size, cx);
                        });
                    }
                })
                .detach();
            }
            if !sample_workspace {
                let control_root = Rc::new(RefCell::new(control_root));
                let batches: Vec<Vec<std::path::PathBuf>> = if inputs.is_empty() {
                    vec![Vec::new()]
                } else if document_tabs {
                    vec![inputs]
                } else {
                    inputs.into_iter().map(|path| vec![path]).collect()
                };
                for batch in batches {
                    let finish = finish.clone();
                    let control_root = control_root.clone();
                    let startup_failure = startup_failure.clone();
                    viewer::open_window(dark, window_size, cx, move |opened, cx| {
                        let (handle, view) = match opened {
                            Ok(window) => window,
                            Err(error) => return finish(Err(error), cx),
                        };
                        if !batch.is_empty() {
                            viewer::load_paths(&view, handle, batch, cx);
                        } else {
                            viewer::new_document(&view, handle, cx);
                        }
                        if let Some(root) = control_root.borrow_mut().take()
                            && let Err(error) = viewer::desktop_control::install(root, cx)
                        {
                            *startup_failure.borrow_mut() = Some(error);
                        }
                        finish(Ok(()), cx);
                    });
                }
            } else {
                joyoffice_ui::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                            None,
                            size(px(window_size.0), px(window_size.1)),
                            cx,
                        ))),
                        window_min_size: Some(size(px(800.), px(600.))),
                        ..joyoffice_ui::product_window_options(joyoffice_ui::Brand::Deck)
                    },
                    cx,
                    move |window, cx| {
                        window.set_window_title(l10n::t(locale, "app.sample_window_title"));
                        cx.new(|cx| Workspace::new(preview, dark, window, cx))
                    },
                    move |result, cx| finish(result.map(|_| ()), cx),
                );
            }
        });
    match failure.borrow_mut().take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
