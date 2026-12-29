use gpui_kit::base::Disableable;
use gpui_kit::component::{
    WindowExt,
    button::Button,
    input::{Input, InputState, Textarea, TextareaState},
    menu::ContextMenuExt,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use joydeck_model::ShapeId;
use joydeck_shell::Document as Deck;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

actions!(
    viewer,
    [
        Open,
        Cancel,
        Previous,
        Next,
        First,
        Last,
        ZoomIn,
        ZoomOut,
        Fit,
        Report,
        EditTextLink,
        Save,
        UndoEdit,
        RedoEdit,
        AddSlide,
        DuplicateObject,
        DuplicateSlides,
        DeleteSlides,
        MoveForward,
        MoveBackward,
        NewDocument,
        DeleteObject,
        CloseEditor,
        NextCell,
        PreviousCell,
        SaveAs,
        ToggleRibbon,
        PresentStart,
        PresentCurrent,
        CloseTab,
        NextTab,
        PreviousTab
    ]
);
#[path = "animation_ui.rs"]
mod animation_ui;
#[path = "basic_edit.rs"]
mod basic_edit;
#[path = "free_motion.rs"]
mod free_motion;
#[path = "transition_sound.rs"]
mod transition_sound;
use basic_edit::BasicEdit;
#[path = "chrome.rs"]
mod chrome;
#[path = "chrome_edit.rs"]
mod chrome_edit;
#[path = "chrome_nav.rs"]
mod chrome_nav;
#[path = "content_ui.rs"]
mod content_ui;
#[path = "context_menu_ui.rs"]
mod context_menu_ui;
#[path = "delivery_ui.rs"]
mod delivery_ui;
#[path = "desktop_control.rs"]
pub(super) mod desktop_control;
#[path = "document_session.rs"]
mod document_session;
#[path = "document_ui.rs"]
mod document_ui;
#[path = "editor_actions.rs"]
mod editing;
#[path = "file_ui.rs"]
mod file_ui;
#[path = "format_painter.rs"]
mod format_painter;
#[path = "format_ui.rs"]
mod format_ui;
#[path = "inline_text.rs"]
mod inline;
#[path = "notes_resize.rs"]
mod notes_resize;
#[path = "organize_ui.rs"]
mod organize_ui;
#[path = "paragraph_ui.rs"]
mod paragraph_ui;
#[path = "review_ui.rs"]
mod review_ui;
#[path = "ribbon_reference.rs"]
mod ribbon_reference;
#[path = "ribbon_tabs.rs"]
mod ribbon_tabs;
#[path = "scene_benchmark.rs"]
mod scene_benchmark;
#[path = "scene_canvas.rs"]
mod scene_canvas;
#[path = "scene_view.rs"]
mod scene_view;
#[path = "selection_format.rs"]
mod selection_format;
#[path = "slideshow.rs"]
mod slideshow;
#[path = "tab_stops.rs"]
mod tab_stops;
#[path = "table_ui.rs"]
mod table_ui;
#[path = "tabs.rs"]
mod tabs;
pub use tabs::DeckTabs;
#[path = "text_field_ui.rs"]
mod text_field_ui;
#[path = "text_layout_ui.rs"]
mod text_layout_ui;
#[path = "text_link_ui.rs"]
mod text_link_ui;

// Document generation, page, raster width, font environment.
type ImageKey = (u64, usize, u32, u64);
pub struct Viewer {
    pub(super) tabbed: bool,
    pub(super) tab_bar_visible: bool,
    pending_source: Option<PathBuf>,
    comparison: Option<joydeck_shell::comparison::Comparison>,
    compare_task: Option<Task<()>>,
    recent_paths: Result<Vec<joydeck_shell::storage::RecentFile>, String>,
    recent_task: Option<Task<()>>,
    font_picker: Entity<
        gpui_kit::component::select::SelectState<
            gpui_kit::component::select::SearchableVec<SharedString>,
        >,
    >,
    font_names: Vec<SharedString>,
    font_subscription: Option<Subscription>,
    font_task: Option<Task<()>>,
    delivery_task: Option<Task<()>>,
    delivery_cancel: joydeck_shell::Cancellation,
    delivery_busy: bool,
    benchmark: Option<Box<scene_benchmark::Benchmark>>,
    benchmark_task: Option<Task<()>>,
    retired_images: Vec<Arc<RenderImage>>,
    gpu_document: u64,
    ribbon: ribbon_tabs::RibbonTab,
    ribbon_collapsed: bool,
    // Selection survives collapsing the File page back to the slide workspace.
    backstage: bool,
    file_page: file_ui::Page,
    file_scroll: ScrollHandle,
    file_templates_expanded: bool,
    file_search: Entity<InputState>,
    file_search_subscription: Option<Subscription>,
    template_previews: Vec<Result<Arc<RenderImage>, String>>,
    template_preview_task: Option<Task<()>>,
    sorter: bool,
    slide_selection: Vec<joydeck_model::SlideId>,
    slide_anchor: Option<joydeck_model::SlideId>,
    notes_visible: bool,
    notes_height: f32,
    notes_drag: Option<notes_resize::NotesDrag>,
    notes_syncing: bool,
    notes_loaded: Option<(u64, joydeck_model::SlideId, String)>,
    notes_subscription: Option<Subscription>,
    inspector: bool,
    /// Armed format painter holding the effective source run and paragraph formatting.
    painter: Option<format_painter::FormatPainter>,
    content_task: Option<Task<()>>,
    cpu_view: bool,
    scene: Option<(ImageKey, Arc<joydeck_render::scene::Scene>)>,
    scene_cache: Arc<std::sync::Mutex<joydeck_render::scene::Cache>>,
    gpu_cache: scene_canvas::GpuCache,
    scene_pending: Option<ImageKey>,
    scene_task: Option<Task<()>>,
    scene_busy: bool,
    scene_cancel: Arc<AtomicBool>,
    inline: Option<Box<inline::Inline>>,
    cell: Option<(ShapeId, usize, usize)>,
    cell_range: Option<(ShapeId, joydeck_engine::CellRange)>,
    notes_input: Entity<TextareaState>,
    editor: Option<document_session::ViewEditor>,
    document_observer: Option<Subscription>,
    save_input: Entity<InputState>,
    text_input: Entity<InputState>,
    save_task: Option<Task<()>>,
    save_picker_generation: Option<u64>,
    recovery_rows: Option<Vec<joydeck_shell::storage::Entry>>,
    refresh_pending: bool,
    pending_save_path: Option<String>,
    saving: bool,
    close_after_save: bool,
    close_ready: bool,
    pending_replace: Option<document_ui::ReplaceDocument>,
    replace_ready: bool,
    canvas_bounds: Bounds<Pixels>,
    zoom_bounds: Bounds<Pixels>,
    drag: Option<editing::Drag>,
    motion_draft: Option<free_motion::Draft>,
    dark: bool,
    theme: joyoffice_ui::ThemePreset,
    locale: joyoffice_ui::UiLocale,
    focus: FocusHandle,
    chart_data_focus: FocusHandle,
    deck: Option<Arc<Deck>>,
    source: Option<PathBuf>,
    page: usize,
    zoom: Option<f32>,
    generation: u64,
    read_request: u64,
    render_generation: u64,
    image: Option<(ImageKey, Arc<RenderImage>)>,
    pending: Option<ImageKey>,
    thumbnails: BTreeMap<usize, Arc<RenderImage>>,
    thumbnail_errors: BTreeSet<usize>,
    thumb_busy: bool,
    scroll: UniformListScrollHandle,
    page_scroll: ScrollHandle,
    ribbon_scroll: ScrollHandle,
    read_cancel: Arc<AtomicBool>,
    paint_cancel: Arc<AtomicBool>,
    thumbs_cancel: Arc<AtomicBool>,
    read_task: Option<Task<()>>,
    paint_task: Option<Task<()>>,
    thumbs_task: Option<Task<()>>,
    dialog_task: Option<Task<()>>,
    loading: bool,
    message: String,
    rasters: u64,
    started: Instant,
}
impl Drop for Viewer {
    fn drop(&mut self) {
        self.delivery_cancel.cancel();
        self.scene_cancel.store(true, Ordering::Relaxed);
        for token in [&self.read_cancel, &self.paint_cancel, &self.thumbs_cancel] {
            token.store(true, Ordering::Relaxed);
        }
    }
}
fn image_of(
    r: Raster,
    locale: joyoffice_ui::UiLocale,
) -> std::result::Result<Arc<RenderImage>, String> {
    let pixels = image::RgbaImage::from_raw(r.width, r.height, r.bgra)
        .ok_or_else(|| crate::l10n::t(locale, "msg.preview_size_mismatch").to_owned())?;
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}
impl Viewer {
    fn new(dark: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let locale = joyoffice_ui::current_locale(cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let font_picker = cx.new(|cx| {
            gpui_kit::component::select::SelectState::new(
                gpui_kit::component::select::SearchableVec::new(Vec::new()),
                None,
                window,
                cx,
            )
            .searchable(true)
        });
        Self {
            tabbed: false,
            tab_bar_visible: false,
            pending_source: None,
            comparison: None,
            compare_task: None,
            recent_paths: Ok(vec![]),
            recent_task: None,
            font_picker,
            font_names: Vec::new(),
            font_subscription: None,
            font_task: None,
            delivery_task: None,
            delivery_cancel: Default::default(),
            delivery_busy: false,
            benchmark: None,
            benchmark_task: None,
            retired_images: vec![],
            gpu_document: 0,
            ribbon: ribbon_tabs::RibbonTab::Home,
            ribbon_collapsed: false,
            backstage: false,
            file_page: file_ui::Page::Home,
            file_scroll: ScrollHandle::new(),
            file_templates_expanded: true,
            file_search: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(crate::l10n::t(locale, "nav.search_files_placeholder"))
            }),
            file_search_subscription: None,
            template_previews: vec![],
            template_preview_task: None,
            sorter: false,
            slide_selection: vec![],
            slide_anchor: None,
            notes_visible: true,
            notes_height: notes_resize::NOTES_DEFAULT_HEIGHT,
            notes_drag: None,
            notes_syncing: false,
            notes_loaded: None,
            notes_subscription: None,
            inspector: false,
            painter: None,
            content_task: None,
            cpu_view: false,
            scene: None,
            scene_cache: Arc::default(),
            gpu_cache: scene_canvas::GpuCache::default(),
            scene_pending: None,
            scene_task: None,
            scene_busy: false,
            scene_cancel: Arc::new(AtomicBool::new(false)),
            inline: None,
            cell: None,
            cell_range: None,
            notes_input: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder(crate::l10n::t(locale, "nav.notes_placeholder"))
                    .auto_grow(1, 3)
            }),
            editor: None,
            document_observer: None,
            save_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(crate::l10n::t(locale, "nav.save_path_placeholder"))
            }),
            text_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(crate::l10n::t(locale, "nav.text_edit_placeholder"))
            }),
            save_task: None,
            save_picker_generation: None,
            recovery_rows: None,
            refresh_pending: false,
            pending_save_path: None,
            saving: false,
            close_after_save: false,
            close_ready: false,
            pending_replace: None,
            replace_ready: false,
            canvas_bounds: Bounds::default(),
            zoom_bounds: Bounds::default(),
            drag: None,
            motion_draft: None,
            dark,
            theme: cx.global::<joyoffice_ui::AppliedTheme>().0,
            locale,
            focus,
            chart_data_focus: cx.focus_handle(),
            deck: None,
            source: None,
            page: 0,
            zoom: None,
            generation: 0,
            read_request: 0,
            render_generation: 0,
            image: None,
            pending: None,
            thumbnails: BTreeMap::new(),
            thumbnail_errors: BTreeSet::new(),
            thumb_busy: false,
            scroll: UniformListScrollHandle::new(),
            page_scroll: ScrollHandle::new(),
            ribbon_scroll: ScrollHandle::new(),
            read_cancel: Arc::new(AtomicBool::new(false)),
            paint_cancel: Arc::new(AtomicBool::new(false)),
            thumbs_cancel: Arc::new(AtomicBool::new(false)),
            read_task: None,
            paint_task: None,
            thumbs_task: None,
            dialog_task: None,
            loading: false,
            message: crate::l10n::t(locale, "msg.welcome").into(),
            rasters: 0,
            started: Instant::now(),
        }
    }
    pub(super) fn document_path(&self) -> Option<&std::path::Path> {
        self.source.as_deref().or(self.pending_source.as_deref())
    }
    pub(super) fn is_untouched_blank(&self) -> bool {
        !self.loading
            && !self.is_saving()
            && self.source.is_none()
            && self.pending_source.is_none()
            && self.inline.is_none()
            && self.editor.as_ref().is_none_or(|e| {
                !e.session.dirty() && e.session.revision() == 0 && !e.has_other_views()
            })
    }
    pub(super) fn tab_title(&self, locale: joyoffice_ui::UiLocale) -> String {
        if self.deck.is_none()
            && let Some(path) = &self.pending_source
            && let Some(name) = path.file_name()
        {
            return name.to_string_lossy().into_owned();
        }
        let name = self
            .deck
            .as_ref()
            .map(|d| d.info.name.as_str())
            .unwrap_or("JoyDeck");
        if self.source.is_none()
            && (name == "Untitled.joydeck" || name == "演示文稿1" || name == "Presentation1")
        {
            crate::l10n::t(locale, "app.default_presentation").to_owned()
        } else {
            name.to_owned()
        }
    }
    pub(super) fn load_in_tab(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.load_path_with_discard(path, false, cx);
    }
    pub(super) fn finish_close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabbed {
            self.gpu_cache.clear(w);
            cx.emit(tabs::TabRequest::CloseConfirmed);
        } else {
            w.remove_window();
        }
    }
    pub(super) fn open(&mut self, _: &Open, w: &mut Window, cx: &mut Context<Self>) {
        let tabbed = self.tabbed;
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: tabbed,
            prompt: Some(self.t("msg.open_prompt").into()),
        });
        let window = w.window_handle();
        let read_request = self.read_request;
        self.dialog_task = Some(cx.spawn(async move |view, cx| {
            let result = receiver.await;
            let _ = window.update(cx, |_, w, cx| {
                let _ = view.update(cx, |s, cx| {
                    if s.read_request != read_request {
                        return;
                    }
                    match result {
                        Ok(Ok(Some(paths))) => {
                            if tabbed {
                                if !paths.is_empty() {
                                    cx.emit(tabs::TabRequest::OpenPaths(paths));
                                }
                            } else if let Some(path) = paths.into_iter().next() {
                                s.open_path(path, w, cx);
                            }
                        }
                        Ok(Ok(None)) => {}
                        _ => {
                            s.message = s.t("msg.picker_failed").into();
                            cx.notify();
                        }
                    }
                });
            });
        }));
    }
    pub(super) fn open_path(&mut self, path: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if self.tabbed {
            cx.emit(tabs::TabRequest::OpenPaths(vec![path]));
            return;
        }
        if !self.confirm_replace(document_ui::ReplaceDocument::Path(path.clone()), w, cx) {
            self.load(path, cx);
        }
    }
    pub(super) fn stop_read(&mut self) {
        self.read_cancel.store(true, Ordering::Relaxed);
        self.read_request += 1;
        self.read_task = None;
        self.loading = false;
        self.pending_source = None;
    }
    pub(super) fn start_read(&mut self) -> (u64, joydeck_shell::Cancellation) {
        self.stop_read();
        self.read_cancel = Arc::new(AtomicBool::new(false));
        self.loading = true;
        (
            self.read_request,
            joydeck_shell::Cancellation::from_flag(self.read_cancel.clone()),
        )
    }
    fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.load_path_with_discard(path, false, cx);
    }
    pub(super) fn load_path_with_discard(
        &mut self,
        path: PathBuf,
        discard: bool,
        cx: &mut Context<Self>,
    ) {
        if !discard && self.block_replace(cx) {
            return;
        }
        if self.is_saving() || self.composing() {
            return;
        }
        self.end_inline(cx);
        let revision = self.editor.as_ref().map(|e| e.session.revision());
        let (request, cancel) = self.start_read();
        self.pending_source = Some(path.clone());
        self.started = Instant::now();
        self.message = self.t("msg.opening_bg").into();
        eprintln!("R6/R7 open_started=true request={request}");
        self.read_task = Some(cx.spawn(async move |view, cx| {
            let source = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let root = joydeck_shell::editor::recovery_root();
                    let editor = if source == std::path::Path::new("@bundled") {
                        joydeck_shell::Document::from_bytes(
                            "r1-preview.deckcraft".into(),
                            include_bytes!("../../../tests/fixtures/joydeck/r1-preview.deckcraft")
                                .to_vec(),
                            &cancel,
                        )
                        .and_then(|doc| {
                            joydeck_shell::editor::Editor::from_document_cancellable(
                                doc, root, &cancel,
                            )
                        })
                    } else {
                        joydeck_shell::editor::Editor::prepare_open(&source, root, &cancel)
                    }?;
                    let identity = editor.source_identity();
                    let deck = editor.display()?;
                    cancel.check()?;
                    Ok::<_, String>((editor, deck, identity))
                })
                .await;
            let _ = view.update(cx, |s, cx| {
                if s.read_request != request {
                    eprintln!("R6/R7 stale_open_discarded=true");
                    return;
                }
                s.loading = false;
                s.pending_source = None;
                match result {
                    Ok((editor, deck, identity)) => {
                        if revision != s.editor.as_ref().map(|e| e.session.revision())
                            || s.composing()
                            || s.is_saving()
                        {
                            s.message = s.t("msg.open_stale").into();
                            cx.notify();
                            return;
                        }
                        let recent = editor
                            .source
                            .clone()
                            .map(|p| (editor.recovery.root.clone(), p));
                        let (document, deck) = if let Some(existing) = identity
                            .as_deref()
                            .and_then(|path| document_session::SharedDocument::find(path, cx))
                            .filter(|candidate| {
                                s.editor.as_ref().is_none_or(|current| {
                                    current.document != *candidate || current.has_other_views()
                                })
                            }) {
                            cx.background_executor()
                                .spawn(async move { drop(editor) })
                                .detach();
                            let display = existing.read(cx).display();
                            (existing, display)
                        } else {
                            (
                                document_session::SharedDocument::create(editor, identity, cx),
                                Ok(deck),
                            )
                        };
                        let deck = match deck {
                            Ok(deck) => deck,
                            Err(error) => {
                                s.message = error;
                                cx.notify();
                                return;
                            }
                        };
                        s.delivery_cancel.cancel();
                        s.generation += 1;
                        s.cell = None;
                        s.cell_range = None;
                        s.slide_selection.clear();
                        s.slide_anchor = None;
                        s.drag = None;
                        s.backstage = false;
                        s.attach_document(document, None, discard, cx);
                        cx.background_executor()
                            .spawn(async move {
                                if let Some((root, path)) = recent
                                    && let Err(e) =
                                        joydeck_shell::storage::remember_file(&root, &path)
                                {
                                    eprintln!("JoyDeck recent file update failed: {e}");
                                }
                            })
                            .detach();
                        s.paint_cancel.store(true, Ordering::Relaxed);
                        s.thumbs_cancel.store(true, Ordering::Relaxed);
                        s.render_generation += 1;
                        let pages = deck.info.slides.len();
                        s.deck = Some(Arc::new(deck));
                        s.page = 0;
                        s.zoom = None;
                        s.image = None;
                        s.pending = None;
                        s.thumbnails.clear();
                        s.thumbnail_errors.clear();
                        s.thumb_busy = false;
                        s.thumbs_task = None;
                        s.thumbs_cancel = Arc::new(AtomicBool::new(false));
                        s.scroll.scroll_to_item(0, ScrollStrategy::Top);
                        let pages_s = pages.to_string();
                        s.message = s.tf("msg.opened_pages", &[("pages", &pages_s)]);
                        eprintln!(
                            "R6/R7 opened=true pages={} elapsed_ms={}",
                            pages,
                            s.started.elapsed().as_millis()
                        );
                    }
                    Err(error) => {
                        s.message = s.tf("msg.open_failed", &[("error", &error)]);
                        eprintln!("R6/R7 open_failed=true reason={error}");
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
    pub(super) fn cancel_read(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            self.stop_read();
            self.message = self.t("msg.open_cancelled").into();
            eprintln!("R6/R7 open_cancelled=true");
            cx.notify();
        }
    }
    fn cancel(&mut self, _: &Cancel, w: &mut Window, cx: &mut Context<Self>) {
        if self.backstage {
            self.close_file_page(w, cx);
        } else if self.loading {
            self.cancel_read(cx);
        } else if self.painter.is_some() && !self.composing() {
            self.cancel_format_painter(cx);
        } else if self.inline.is_some() {
            self.cancel_inline(cx);
        } else if self.motion_draft.is_some() {
            self.cancel_motion(cx);
        } else if self.drag.take().is_some() {
            self.message = self.t("msg.gesture_cancelled").into();
            cx.notify();
        }
    }
    fn select(&mut self, page: usize, cx: &mut Context<Self>) {
        self.end_inline(cx);
        self.cell = None;
        self.cell_range = None;
        if let Some(d) = &self.deck {
            let page = page.min(d.info.slides.len() - 1);
            if page != self.page {
                self.paint_cancel.store(true, Ordering::Relaxed);
                self.pending = None;
            }
            self.page = page;
            if let Some(editor) = &mut self.editor {
                let _ = editor.session.select(page, vec![]);
                if let Some(slide) = editor.session.model().slides.get(page) {
                    self.slide_selection = vec![slide.id];
                    self.slide_anchor = Some(slide.id);
                }
            }
            self.drag = None;
            self.scroll.scroll_to_item(self.page, ScrollStrategy::Top);
            cx.notify();
        }
    }
    fn previous(&mut self, _: &Previous, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.page.saturating_sub(1), cx);
    }
    fn next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.page + 1, cx);
    }
    fn first(&mut self, _: &First, _: &mut Window, cx: &mut Context<Self>) {
        self.select(0, cx);
    }
    fn last(&mut self, _: &Last, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &self.deck {
            self.select(d.info.slides.len() - 1, cx);
        }
    }
    fn scale(&self, window: &Window) -> f32 {
        if let Some(zoom) = self.zoom {
            return zoom;
        }
        let Some(d) = &self.deck else {
            return 1.;
        };
        let sz = window.viewport_size();
        let inspector = if self.inspector { 264. } else { 0. };
        let tab_bar = if self.tab_bar_visible {
            joyoffice_ui::DOCUMENT_TAB_BAR_HEIGHT
        } else {
            0.
        };
        ((f32::from(sz.width) - self.rail_width(window) - 96. - inspector).max(64.)
            / (d.info.width_pt as f32))
            .min(
                (f32::from(sz.height)
                    - tab_bar
                    - notes_resize::FIT_CHROME_HEIGHT
                    - notes_resize::fit_chrome(self.notes_visible, self.notes_height))
                .max(64.)
                    / (d.info.height_pt as f32),
            )
            .clamp(0.01, 4.)
    }
    fn zoom_in(&mut self, _: &ZoomIn, w: &mut Window, cx: &mut Context<Self>) {
        self.zoom = Some((self.scale(w) + 0.25).clamp(0.25, 4.));
        cx.notify();
    }
    fn zoom_out(&mut self, _: &ZoomOut, w: &mut Window, cx: &mut Context<Self>) {
        self.zoom = Some((self.scale(w) - 0.25).clamp(0.25, 4.));
        cx.notify();
    }
    fn fit(&mut self, _: &Fit, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom = None;
        cx.notify();
    }
    fn report(&mut self, _: &Report, window: &mut Window, cx: &mut Context<Self>) {
        let total = self.deck.as_ref().map_or(0, |d| d.info.warnings.len());
        let rows: Vec<String> = self
            .deck
            .as_ref()
            .map(|d| d.info.warnings.iter().take(200).cloned().collect())
            .unwrap_or_default();
        let title = self.t("msg.compat_title");
        let total_s = total.to_string();
        let summary = self.tf("msg.compat_summary", &[("total", &total_s)]);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title(title).child(summary.clone()).child(
                div()
                    .id("report-body")
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(rows.iter().map(|s| div().text_sm().child(s.clone()))),
            )
        });
    }
    fn request_image(&mut self, width: u32, cx: &mut Context<Self>) {
        let Some(deck) = self.deck.clone() else {
            return;
        };
        let key = (
            self.render_generation,
            self.page,
            width,
            joydeck_fonts::FontDb::global().environment_revision(),
        );
        if self.image.as_ref().is_some_and(|(k, _)| *k == key) {
            self.pending = Some(key);
            return;
        }
        if self.pending == Some(key) {
            return;
        }
        self.paint_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.paint_cancel = cancel.clone();
        self.pending = Some(key);
        let locale = self.locale;
        self.paint_task = Some(cx.spawn(async move |view, cx| {
            let started = Instant::now();
            let result = cx
                .background_executor()
                .spawn(async move {
                    render_doc(&deck, key.1, key.2, &cancel).and_then(|r| image_of(r, locale))
                })
                .await;
            let _ = view.update(cx, |s, cx| {
                if s.pending != Some(key)
                    || s.render_generation != key.0
                    || s.page != key.1
                    || joydeck_fonts::FontDb::global().environment_revision() != key.3
                {
                    return;
                }
                // Keep key until another request; render failure must not cause an infinite retry loop.
                match result {
                    Ok(r) => {
                        s.image = Some((key, r));
                        s.rasters += 1;
                        eprintln!(
                            "R6/R7 raster page={} width={} elapsed_ms={} count={}",
                            key.1 + 1,
                            key.2,
                            started.elapsed().as_millis(),
                            s.rasters
                        );
                    }
                    Err(e) => s.message = s.tf("msg.preview_failed", &[("error", &e)]),
                }
                cx.notify();
            });
        }));
    }
    fn request_thumbnails(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        if self.thumb_busy {
            return;
        }
        let Some(deck) = self.deck.clone() else {
            return;
        };
        let pages: Vec<_> = range
            .filter(|p| !self.thumbnails.contains_key(p) && !self.thumbnail_errors.contains(p))
            .take(12)
            .collect();
        if pages.is_empty() {
            return;
        }
        self.thumb_busy = true;
        let generation = self.render_generation;
        let font_revision = joydeck_fonts::FontDb::global().environment_revision();
        let cancel = self.thumbs_cancel.clone();
        self.thumbs_task = Some(cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let mut out = Vec::new();
                    for p in pages {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        out.push((p, render_doc(&deck, p, 176, &cancel)));
                    }
                    out
                })
                .await;
            let _ = view.update(cx, |s, cx| {
                if s.render_generation != generation {
                    return;
                }
                s.thumb_busy = false;
                if joydeck_fonts::FontDb::global().environment_revision() != font_revision {
                    cx.notify();
                    return;
                }
                for (p, r) in result {
                    let Ok(image) = r.and_then(|r| image_of(r, s.locale)) else {
                        s.thumbnail_errors.insert(p);
                        continue;
                    };
                    if s.thumbnails.len() >= 32
                        && let Some(key) =
                            s.thumbnails.keys().copied().max_by_key(|k| k.abs_diff(p))
                    {
                        s.thumbnails.remove(&key);
                    }
                    s.thumbnails.insert(p, image);
                }
                cx.notify();
            });
        }));
    }
}
impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI Kit refreshes every window when its application theme or locale changes.
        self.theme = cx.global::<joyoffice_ui::AppliedTheme>().0;
        self.dark = self.theme.is_dark();
        self.locale = joyoffice_ui::current_locale(cx);
        let tab_bar = if self.tab_bar_visible {
            joyoffice_ui::DOCUMENT_TAB_BAR_HEIGHT
        } else {
            0.
        };
        // A shorter window must not squeeze the slide canvas out of the workspace.
        self.notes_height = notes_resize::clamp_height(
            self.notes_height,
            (f32::from(window.viewport_size().height) - tab_bar).max(0.),
        );
        if self.close_ready {
            self.close_ready = false;
            cx.defer_in(window, |s, w, cx| {
                if !s.is_saving() && !s.requires_save_prompt() {
                    s.finish_close(w, cx);
                }
            });
        }
        self.sync_font_picker(window, cx);
        for image in self.retired_images.drain(..) {
            let _ = window.drop_image(image);
        }
        if self.gpu_document != self.generation {
            self.gpu_document = self.generation;
            self.scene_cancel.store(true, Ordering::Relaxed);
            self.scene = None;
            self.scene_pending = None;
            self.scene_cache = Arc::default();
            self.gpu_cache.clear(window);
            self.benchmark = None;
        }
        let palette = self.palette();
        if let Some(path) = self.pending_save_path.take() {
            self.save_input
                .update(cx, |s, cx| s.set_value(path, window, cx));
        }
        if self.refresh_pending {
            self.refresh_pending = false;
            self.sync_editor(window, cx);
        }
        if self.replace_ready {
            self.replace_ready = false;
            if let Some(action) = self.pending_replace.take() {
                self.continue_replace(action, window, cx);
            }
        }
        self.sync_notes(window, cx);
        self.validate_motion(cx);
        self.show_recoveries(window, cx);
        let scale = self.scale(window);
        if !self.tabbed
            && let Some(e) = &self.editor
        {
            window.set_window_title(&format!(
                "{}{} - JoyDeck",
                self.document_name(),
                if e.session.dirty() { " *" } else { "" }
            ));
        }
        let deck = self.deck.clone();
        if let Some(d) = &deck {
            let width = ((d.info.width_pt as f32) * scale * window.scale_factor())
                .ceil()
                .clamp(1., 4096.) as u32;
            if self.benchmark.is_some() { /* Benchmark owns its immutable frame sequence. */
            } else if self.cpu_view || self.inline.is_some() {
                self.request_image(width, cx);
            } else {
                self.request_scene(width, cx);
            }
        }
        let count = deck.as_ref().map_or(0, |d| d.info.slides.len());
        let sz = window.viewport_size();
        let aw = (f32::from(sz.width)
            - self.rail_width(window)
            - if self.inspector { 264. } else { 0. })
        .max(64.);
        let ah = (f32::from(sz.height)
            - tab_bar
            - notes_resize::WORKSPACE_CHROME_HEIGHT
            - if self.notes_visible {
                self.notes_height
            } else {
                0.
            })
        .max(64.);
        let slide_canvas = if let Some(d) = &deck {
            let (w, h) = (
                (d.info.width_pt as f32) * scale,
                (d.info.height_pt as f32) * scale,
            );
            let current = self.image.as_ref().filter(|(key, _)| {
                (self.cpu_view || self.inline.is_some())
                    && (key.0 == self.render_generation || self.inline.is_some())
                    && key.1 == self.page
                    && key.3 == joydeck_fonts::FontDb::global().environment_revision()
            });
            div()
                .id("page-viewport")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, w, cx| s.focus.focus(w, cx)),
                )
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_scroll()
                .track_scroll(&self.page_scroll)
                .bg(rgb(palette.canvas))
                .child(
                    div()
                        .w(px((w + 64.).max(aw)))
                        .h(px((h + 64.).max(ah)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .id("editable-page")
                                .when(self.motion_draft.is_some(), |d| {
                                    d.cursor(CursorStyle::Crosshair)
                                })
                                .relative()
                                .w(px(w))
                                .h(px(h))
                                .bg(rgb(0xffffff))
                                .shadow_sm()
                                .overflow_hidden()
                                .children(current.map(|(_, i)| {
                                    img(i.clone())
                                        .w(px(w))
                                        .h(px(h))
                                        .object_fit(ObjectFit::Contain)
                                }))
                                .child(
                                    canvas(
                                        cx.processor(|s, bounds, _, _| {
                                            s.canvas_bounds = bounds;
                                        }),
                                        {
                                            let paint = cx.processor(move |s, bounds, w, cx| {
                                                s.paint_scene(bounds, scale, w);
                                                s.paint_benchmark(bounds, scale, w, cx);
                                                s.paint_inline(bounds, scale, w, cx);
                                                s.paint_selection_frame(bounds, scale, w);
                                                s.paint_motion(bounds, w);
                                            });
                                            move |bounds, _, w, cx| paint(bounds, w, cx)
                                        },
                                    )
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full(),
                                )
                                .children(self.placeholder_overlays(scale, cx))
                                .children(self.selection_overlays(scale, 0x7a7a7a))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |s, event, w, cx| {
                                        if s.motion_draft.is_some() {
                                            s.motion_down(event, w, cx)
                                        } else {
                                            s.pointer_down(event, scale, w, cx)
                                        }
                                    }),
                                )
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |s, event, w, cx| {
                                        if s.motion_draft.is_some() {
                                            s.cancel_motion(cx);
                                            cx.stop_propagation()
                                        } else {
                                            s.pointer_context_down(event, scale, w, cx)
                                        }
                                    }),
                                )
                                .context_menu({
                                    let view = cx.entity().downgrade();
                                    move |menu, w, cx| {
                                        Viewer::build_canvas_context_menu(view.clone(), menu, w, cx)
                                    }
                                }),
                        ),
                )
                .into_any_element()
        } else {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_4()
                .bg(rgb(palette.canvas))
                .child(div().text_3xl().child("JoyDeck"))
                .child(self.t("msg.empty_headline"))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(self.t("msg.empty_subline")),
                )
                .child(
                    Button::new("empty-open")
                        .label(self.t("msg.empty_open_btn"))
                        .on_click(cx.listener(|s, _, w, cx| s.open(&Open, w, cx))),
                )
                .into_any_element()
        };
        self.register_basic_actions(div().id("viewer"), cx)
            .role(Role::Group)
            .accessibility_id("joydeck-editor")
            .aria_label(self.document_name().to_owned())
            .key_context("Viewer")
            .when(self.inline.is_some(), |d| {
                d.key_context("Viewer InlineText")
            })
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(palette.chrome))
            .text_color(rgb(palette.text))
            .font_family(if cfg!(target_os = "windows") {
                "Microsoft YaHei"
            } else {
                "sans-serif"
            })
            .capture_any_mouse_down(
                cx.listener(|s, _, w, cx| s.cancel_composition_on_pointer(w, cx)),
            )
            .when(self.save_unavailable().is_none(), |d| {
                d.on_action(cx.listener(Self::save))
                    .on_action(cx.listener(Self::save_as))
            })
            .on_action(cx.listener(|s, _: &NextCell, w, cx| s.next_cell(false, w, cx)))
            .on_action(cx.listener(|s, _: &PreviousCell, w, cx| s.next_cell(true, w, cx)))
            .on_key_down(cx.listener(|s, e, w, cx| {
                if s.motion_draft.is_some() {
                    s.motion_key(e, w, cx)
                } else {
                    s.inline_key(e, w, cx)
                }
            }))
            .on_action(cx.listener(Self::new_document))
            .on_action(cx.listener(Self::edit_text_link))
            .on_action(cx.listener(Self::request_close))
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::previous))
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::first))
            .on_action(cx.listener(Self::last))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::fit))
            .on_action(cx.listener(Self::report))
            .on_action(cx.listener(|s, _: &ToggleRibbon, _, cx| {
                s.ribbon_collapsed = !s.ribbon_collapsed;
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &PresentStart, _, cx| s.start_show(true, false, cx)))
            .on_action(cx.listener(|s, _: &PresentCurrent, _, cx| s.start_show(false, false, cx)))
            .child(
                canvas(|_, _, _| (), {
                    let capture = cx.processor(|s, (), w, cx| s.capture_gesture(w, cx));
                    let notes = cx.processor(|s, (), w, cx| s.capture_notes_gesture(w, cx));
                    move |_, (), w, cx| {
                        capture((), w, cx);
                        notes((), w, cx);
                    }
                })
                .absolute()
                .size_full(),
            )
            .child(self.title_chrome(cx))
            .child(self.editor_ribbon(window, cx))
            .child(if self.backstage_visible() {
                self.file_backstage(window, cx)
            } else if self.sorter {
                self.slide_sorter(cx)
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .overflow_hidden()
                    .child(self.slide_rail(window, count, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(slide_canvas)
                            .when(self.notes_visible, |d| d.child(self.notes_pane(cx))),
                    )
                    .children((self.inspector).then(|| self.content_inspector(cx)))
                    .into_any_element()
            })
            .when(!self.backstage_visible(), |d| {
                d.child(self.status_chrome(scale, cx))
            })
    }
}
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextCell, Some("Viewer && InlineText && !Input")),
        KeyBinding::new(
            "shift-tab",
            PreviousCell,
            Some("Viewer && InlineText && !Input"),
        ),
        KeyBinding::new("ctrl-o", Open, Some("Viewer")),
        KeyBinding::new("ctrl-s", Save, Some("Viewer")),
        KeyBinding::new("ctrl-shift-s", SaveAs, Some("Viewer")),
        KeyBinding::new("cmd-shift-s", SaveAs, Some("Viewer")),
        KeyBinding::new("ctrl-f1", ToggleRibbon, Some("Viewer")),
        #[cfg(target_os = "macos")]
        KeyBinding::new("cmd-f1", ToggleRibbon, Some("Viewer")),
        KeyBinding::new("f5", PresentStart, Some("Viewer")),
        KeyBinding::new("shift-f5", PresentCurrent, Some("Viewer")),
        KeyBinding::new("cmd-s", Save, Some("Viewer")),
        KeyBinding::new("ctrl-z", UndoEdit, Some("Viewer && !Input")),
        KeyBinding::new("cmd-z", UndoEdit, Some("Viewer && !Input")),
        KeyBinding::new("cmd-shift-z", RedoEdit, Some("Viewer && !Input")),
        KeyBinding::new(
            "cmd-n",
            NewDocument,
            Some("Viewer && !Input && !InlineText"),
        ),
        KeyBinding::new("ctrl-y", RedoEdit, Some("Viewer && !Input")),
        KeyBinding::new("ctrl-shift-z", RedoEdit, Some("Viewer && !Input")),
        KeyBinding::new(
            "cmd-d",
            DuplicateObject,
            Some("Viewer && !Input && !InlineText"),
        ),
        KeyBinding::new(
            "ctrl-d",
            DuplicateObject,
            Some("Viewer && !Input && !InlineText"),
        ),
        KeyBinding::new("cmd-m", AddSlide, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("ctrl-m", AddSlide, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new(
            "delete",
            DeleteObject,
            Some("Viewer && !Input && !InlineText"),
        ),
        KeyBinding::new(
            "ctrl-n",
            NewDocument,
            Some("Viewer && !Input && !InlineText"),
        ),
        KeyBinding::new("ctrl-w", CloseTab, Some("DeckWindow")),
        KeyBinding::new("cmd-w", CloseTab, Some("DeckWindow")),
        KeyBinding::new("ctrl-tab", NextTab, Some("DeckWindow")),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, Some("DeckWindow")),
        KeyBinding::new("ctrl-pagedown", NextTab, Some("DeckWindow")),
        KeyBinding::new("ctrl-pageup", PreviousTab, Some("DeckWindow")),
        KeyBinding::new(
            "ctrl-n",
            NewDocument,
            Some("DeckWindow && !Input && !InlineText"),
        ),
        KeyBinding::new(
            "cmd-n",
            NewDocument,
            Some("DeckWindow && !Input && !InlineText"),
        ),
        KeyBinding::new("ctrl-o", Open, Some("DeckWindow")),
        KeyBinding::new("cmd-o", Open, Some("DeckWindow")),
        KeyBinding::new("cmd-o", Open, Some("Viewer")),
        KeyBinding::new("ctrl-k", EditTextLink, Some("Viewer && !Input")),
        KeyBinding::new("cmd-k", EditTextLink, Some("Viewer && !Input")),
        KeyBinding::new("escape", Cancel, Some("Viewer")),
        KeyBinding::new("pageup", Previous, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("pagedown", Next, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("left", Previous, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("right", Next, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("up", Previous, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("down", Next, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("home", First, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("end", Last, Some("Viewer && !Input && !InlineText")),
        KeyBinding::new("ctrl-=", ZoomIn, Some("Viewer && !Input")),
        KeyBinding::new("ctrl--", ZoomOut, Some("Viewer && !Input")),
        KeyBinding::new("ctrl-0", Fit, Some("Viewer && !Input")),
    ]);
}
#[cfg(target_os = "macos")]
pub(super) fn bind_native_menus(locale: joyoffice_ui::UiLocale, cx: &mut App) {
    let t = |key: &'static str| crate::l10n::t(locale, key);
    cx.set_menus([
        Menu::new("JoyDeck").items([MenuItem::action(t("menu.quit"), super::Quit)]),
        Menu::new(t("menu.file")).items([
            MenuItem::action(t("menu.new"), NewDocument),
            MenuItem::action(t("menu.open"), Open),
            MenuItem::action(t("menu.save"), Save),
            MenuItem::action(t("menu.save_as"), SaveAs),
            MenuItem::separator(),
            MenuItem::action(t("menu.close"), CloseEditor),
        ]),
        Menu::new(t("menu.edit")).items([
            MenuItem::action(t("menu.undo"), UndoEdit),
            MenuItem::action(t("menu.redo"), RedoEdit),
            MenuItem::separator(),
            MenuItem::action(t("menu.duplicate_object"), DuplicateObject),
            MenuItem::action(t("menu.delete_object"), DeleteObject),
            MenuItem::action(t("menu.move_forward"), MoveForward),
            MenuItem::action(t("menu.move_backward"), MoveBackward),
        ]),
        Menu::new(t("menu.slide")).items([
            MenuItem::action(t("menu.new_slide"), AddSlide),
            MenuItem::action(t("menu.duplicate_slide"), DuplicateSlides),
            MenuItem::action(t("menu.delete_slide"), DeleteSlides),
        ]),
    ]);
}

pub fn open_window(
    dark: bool,
    dimensions: (f32, f32),
    cx: &mut App,
    ready: impl FnOnce(joyoffice_ui::WindowResult<DeckTabs>, &mut App) + 'static,
) {
    joyoffice_ui::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(dimensions.0), px(dimensions.1)),
                cx,
            ))),
            window_min_size: Some(size(px(800.), px(600.))),
            titlebar: Some(gpui::TitlebarOptions {
                appears_transparent: cfg!(target_os = "macos"),
                ..Default::default()
            }),
            ..joyoffice_ui::product_window_options(joyoffice_ui::Brand::Deck)
        },
        cx,
        move |w, cx| {
            w.set_window_title("JoyDeck");
            let view = cx.new(|cx| DeckTabs::new(dark, w, cx));
            view.update(cx, |s, cx| {
                s.activation = Some(cx.observe_window_activation(w, |s, w, cx| {
                    if w.is_window_active() {
                        tabs::DeckWindows::set_active(
                            w.window_handle(),
                            cx.entity().downgrade(),
                            cx,
                        );
                    } else {
                        s.on_window_blur(w, cx);
                    }
                }));
            });
            let weak = view.downgrade();
            w.on_window_should_close(cx, move |w, cx| {
                weak.update(cx, |s, cx| s.request_window_close(false, w, cx))
                    .unwrap_or(true)
            });
            view
        },
        move |result, cx| {
            if let Ok((handle, view)) = &result {
                tabs::DeckWindows::register(*handle, view, cx);
            }
            ready(result, cx);
        },
    );
}

#[cfg(target_os = "macos")]
pub fn open_system_documents(
    paths: Vec<PathBuf>,
    dark: bool,
    dimensions: (f32, f32),
    cx: &mut App,
) {
    if paths.is_empty() {
        return;
    }
    if let Some((handle, view)) = tabs::DeckWindows::active_or_any(cx)
        && handle
            .update(cx, |_, w, cx| {
                w.activate_window();
                cx.activate(true);
                view.update(cx, |s, cx| s.open_paths(paths.clone(), w, cx));
            })
            .is_ok()
    {
        return;
    }
    if joyoffice_ui::document_tabs_enabled(cx) {
        open_window(dark, dimensions, cx, move |opened, cx| match opened {
            Ok((handle, view)) => {
                load_paths(&view, handle, paths, cx);
                cx.activate(true);
            }
            Err(error) => eprintln!("JoyDeck could not open a window for the document: {error}"),
        });
    } else {
        for path in paths {
            open_window(dark, dimensions, cx, move |opened, cx| match opened {
                Ok((handle, view)) => {
                    load_paths(&view, handle, vec![path], cx);
                    cx.activate(true);
                }
                Err(error) => {
                    eprintln!("JoyDeck could not open a window for the document: {error}")
                }
            });
        }
    }
}

pub fn quit(cx: &mut App) {
    let windows = tabs::DeckWindows::live_windows(cx);
    if windows.is_empty() {
        cx.quit();
        return;
    }
    for (handle, view) in windows {
        let _ = handle.update(cx, |_, w, cx| {
            view.update(cx, |s, cx| s.request_window_close(true, w, cx));
        });
    }
}
pub fn new_document(view: &Entity<DeckTabs>, handle: AnyWindowHandle, cx: &mut App) {
    let _ = handle.update(cx, |_, w, cx| {
        view.update(cx, |s, cx| s.init_blank_initial(w, cx))
    });
}
pub fn load_paths(
    view: &Entity<DeckTabs>,
    handle: AnyWindowHandle,
    paths: Vec<PathBuf>,
    cx: &mut App,
) {
    let _ = handle.update(cx, |_, w, cx| {
        view.update(cx, |s, cx| s.open_paths_in_this_window(paths, w, cx))
    });
}

struct Raster {
    width: u32,
    height: u32,
    bgra: Vec<u8>,
}
fn render_doc(
    deck: &Deck,
    page: usize,
    width: u32,
    cancel: &Arc<AtomicBool>,
) -> std::result::Result<Raster, String> {
    let scale = (f64::from(width) / deck.info.width_pt)
        .min(8.)
        .min(8192. / deck.info.height_pt)
        .min((16_000_000. / (deck.info.width_pt * deck.info.height_pt)).sqrt())
        .max(0.05);
    let mut r = deck.render(
        page,
        scale,
        &joydeck_shell::Cancellation::from_flag(cancel.clone()),
    )?;
    for pixel in r.pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok(Raster {
        width: r.width,
        height: r.height,
        bgra: r.pixels,
    })
}

impl Viewer {
    pub(super) fn t(&self, key: &'static str) -> &'static str {
        crate::l10n::t(self.locale, key)
    }

    pub(super) fn tf(&self, key: &str, args: &[(&str, &str)]) -> String {
        crate::l10n::tf(self.locale, key, args)
    }

    fn palette(&self) -> joyoffice_ui::Palette {
        self.theme.palette(joyoffice_ui::Brand::Deck)
    }

    fn select_theme(
        &mut self,
        theme: joyoffice_ui::ThemePreset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match joydeck_shell::storage::save_theme(&joydeck_shell::editor::recovery_root(), theme) {
            Ok(()) => {
                self.theme = theme;
                self.dark = theme.is_dark();
                crate::apply_theme(theme, Some(window), cx);
            }
            Err(error) => self.message = self.tf("save.appearance_failed", &[("error", &error)]),
        }
        cx.notify();
    }

    pub(super) fn select_locale(
        &mut self,
        locale: joyoffice_ui::UiLocale,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match joydeck_shell::storage::save_locale(&joydeck_shell::editor::recovery_root(), locale) {
            Ok(()) => {
                self.locale = locale;
                self.template_previews.clear();
                self.template_preview_task = None;
                joyoffice_ui::apply_locale(locale, cx);
                #[cfg(target_os = "macos")]
                bind_native_menus(locale, cx);
            }
            Err(error) => self.message = self.tf("save.language_failed", &[("error", &error)]),
        }
        cx.notify();
    }

    pub(super) fn select_document_tabs(
        &mut self,
        enabled: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match joydeck_shell::storage::save_document_tabs(
            &joydeck_shell::editor::recovery_root(),
            enabled,
        ) {
            Ok(()) => {
                joyoffice_ui::apply_document_tabs(enabled, cx);
            }
            Err(error) => self.message = error,
        }
        cx.notify();
    }
}

impl Viewer {
    pub(super) fn document_name(&self) -> &str {
        let name = self
            .deck
            .as_ref()
            .map(|d| d.info.name.as_str())
            .unwrap_or("JoyDeck");
        if self.source.is_none()
            && (name == "Untitled.joydeck" || name == "演示文稿1" || name == "Presentation1")
        {
            self.t("app.default_presentation")
        } else {
            name
        }
    }
}
