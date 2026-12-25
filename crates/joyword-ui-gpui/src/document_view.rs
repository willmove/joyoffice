//! Desktop document pipeline adapted from JoyOffice's generation-gated canvas.
use super::*;
use crate::page_index::PageIndex;
use gpui::{
    ContentMask, Corners, DevicePixels, ObjectFit, Pixels, RenderImage, Size, Task, canvas, point,
};
use joyword_render::requests::RasterRequestGate;
use joyword_shell::reader::{MAX_CACHE_PIXELS, MAX_PAGE_PIXELS, RasterScene, Reader};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Debug)]
pub(super) enum OpenSource {
    File(PathBuf),
    LegacyRecovery(PathBuf),
    Blank,
    Template { name: String, bytes: &'static [u8] },
}

pub(super) enum DocumentChange {
    Open(OpenSource),
    Close,
}
#[derive(Clone, PartialEq)]
struct RasterKey {
    epoch: u64,
    zoom: u16,
    dpi: u32,
    page: usize,
}
struct CachedPage {
    image: Arc<RenderImage>,
    pixels: u64,
    last_used: u64,
    epoch: u64,
}

fn native_raster_bounds(
    bounds: Bounds<Pixels>,
    raster: Size<DevicePixels>,
    dpi: f32,
) -> Option<Bounds<Pixels>> {
    let device_page = bounds.size.map(|length| f32::from(length) * dpi);
    let raster = raster.map(|length| length.0 as f32);
    // A full-resolution raster rounds the page extent up. Smaller rasters can
    // come from the pixel budget and still need to be fitted into the page.
    if (device_page.width - raster.width).abs() > 1.0
        || (device_page.height - raster.height).abs() > 1.0
    {
        return None;
    }
    Some(Bounds {
        origin: bounds.origin.map(|offset| {
            let device = f32::from(offset) * dpi;
            // Match GPUI's page and content-mask rounding at a half pixel.
            px((device.abs() - 0.5).ceil().copysign(device) / dpi)
        }),
        size: raster.map(|length| px(length / dpi)),
    })
}

fn page_raster(image: Arc<RenderImage>) -> impl gpui::IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let raster = image.size(0);
            let (clip, destination) =
                match native_raster_bounds(bounds, raster, window.scale_factor()) {
                    // Keep layout coordinates for the page and its editing overlays. Clip
                    // the rounded-up texture edge without fitting and filtering the pixels.
                    Some(destination) => (destination, destination),
                    None => (bounds, ObjectFit::Contain.get_bounds(bounds, raster)),
                };
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let _ = window.paint_image(clip, destination, Corners::default(), image, 0, false);
            });
        },
    )
    .size_full()
}

pub(super) struct DocumentCanvas {
    pub(super) reader: Option<Reader>,
    pub(super) preview: Option<Reader>,
    images: BTreeMap<(u16, u32, usize), CachedPage>,
    index: PageIndex,
    scene: Option<RasterScene>,
    previous_scene: Option<RasterScene>,
    active_raster: Option<(RasterKey, Arc<AtomicBool>)>,
    wanted: Vec<usize>,
    access: u64,
    pub(super) input_paint: Option<std::time::Instant>,
    open_paint: Option<std::time::Instant>,
    scroll_paint: Option<std::time::Instant>,
    pub(super) epoch: u64,
    pub(super) load_gate: RasterRequestGate<()>,
    raster_gate: RasterRequestGate<RasterKey>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) load_task: Option<Task<()>>,
    pub(super) raster_task: Option<Task<()>>,
    pub(super) dialog_task: Option<Task<()>>,
    pub(super) loading: bool,
    pub(super) pending_path: Option<PathBuf>,
    pub(super) scale_key: Option<(u16, u32)>,
    pub(super) dpi: f32,
    pub(super) viewport: f32,
    pub(super) a11y_active: bool,
    pub(super) failed: BTreeMap<usize, String>,
}
impl Default for DocumentCanvas {
    fn default() -> Self {
        Self {
            reader: None,
            preview: None,
            images: BTreeMap::new(),
            index: PageIndex::default(),
            scene: None,
            previous_scene: None,
            active_raster: None,
            wanted: Vec::new(),
            access: 0,
            input_paint: None,
            open_paint: None,
            scroll_paint: None,
            epoch: 0,
            load_gate: Default::default(),
            raster_gate: Default::default(),
            cancel: Arc::new(AtomicBool::new(false)),
            load_task: None,
            raster_task: None,
            dialog_task: None,
            loading: false,
            pending_path: None,
            scale_key: None,
            dpi: 1.0,
            viewport: 600.0,
            a11y_active: false,
            failed: BTreeMap::new(),
        }
    }
}
impl DocumentCanvas {
    pub(super) fn factor(&self, zoom: u16) -> f32 {
        f32::from(zoom) / 100.0 * 96.0 / 72.0
    }
    pub(super) fn top(&self, page: usize, zoom: u16) -> f32 {
        self.index.top(page, self.factor(zoom))
    }
    fn range(&self, scroll: f32, zoom: u16) -> std::ops::Range<usize> {
        self.index.visible(self.factor(zoom), scroll, self.viewport)
    }
    fn discard_scene(&mut self) {
        if let Some((_, cancel)) = &self.active_raster {
            cancel.store(true, Ordering::Relaxed);
        }
        self.scene = None;
        self.previous_scene = None;
    }
    pub(super) fn invalidate_scene(&mut self) {
        self.discard_scene();
        self.index = self
            .preview
            .as_ref()
            .or(self.reader.as_ref())
            .map_or_else(PageIndex::default, |r| PageIndex::new(&r.summary.pages));
    }
    pub(super) fn invalidate_after_edit(&mut self) {
        if self.refresh_changed_page() {
            return;
        }
        let previous = self.scene.take();
        self.invalidate_scene();
        if self
            .images
            .values()
            .any(|entry| entry.epoch.checked_add(1) == Some(self.epoch))
        {
            self.previous_scene = previous;
        }
        self.failed.clear();
    }
    fn refresh_changed_page(&mut self) -> bool {
        let Some(pages) = self.reader.as_ref().and_then(|reader| {
            self.scene
                .as_ref()
                .and_then(|scene| reader.changed_pages_from(scene))
        }) else {
            return false;
        };
        // Page count and heights can change even when only one section was laid out.
        self.invalidate_scene();
        perf::layout_patch(&pages);
        self.keep_unaffected_images(&pages);
        self.failed.retain(|page, _| !pages.contains(page));
        true
    }
    fn keep_unaffected_images(&mut self, changed: &std::ops::Range<usize>) {
        for (&(_, _, page), cached) in &mut self.images {
            if cached.epoch.checked_add(1) == Some(self.epoch) && !changed.contains(&page) {
                cached.epoch = self.epoch;
            }
        }
    }
    fn needs_raster(&self, page: usize) -> bool {
        self.image(page)
            .is_none_or(|cached| cached.epoch != self.epoch)
    }
    fn image(&self, page: usize) -> Option<&CachedPage> {
        let (zoom, dpi) = self.scale_key?;
        self.images.get(&(zoom, dpi, page))
    }
    pub(super) fn measure_paint(
        &mut self,
        page: usize,
        caret_page: Option<usize>,
        scroll: f32,
        zoom: u16,
    ) {
        if self.needs_raster(page) {
            return;
        }
        if Some(page) == caret_page {
            perf::sample("edit_to_paint", self.input_paint.take(), page);
        }
        if self.range(scroll, zoom).contains(&page) {
            perf::sample("open_to_paint", self.open_paint.take(), page);
            perf::sample("scroll_to_paint", self.scroll_paint.take(), page);
        }
    }
}

impl JoyWord {
    pub(super) fn is_dirty(&self) -> bool {
        self.canvas
            .reader
            .as_ref()
            .is_some_and(|r| r.is_dirty() || r.is_composing())
            || self.markdown.as_ref().is_some_and(|d| d.changed)
    }
    pub(super) fn document_path(&self) -> Option<&std::path::Path> {
        self.canvas
            .reader
            .as_ref()
            .and_then(|r| r.source_path())
            .or(self.canvas.pending_path.as_deref())
    }
    pub(super) fn is_untouched_blank(&self) -> bool {
        if self.canvas.loading
            || self.saving
            || self.confirm_discard
            || self.replace_confirm.is_some()
            || self.markdown.is_some()
        {
            return false;
        }
        match &self.canvas.reader {
            None => true,
            Some(r) => {
                r.source_path().is_none()
                    && !r.is_dirty()
                    && !r.is_composing()
                    && r.summary.name == "Untitled"
                    && r.summary.fingerprint == "blank"
                    && !r.can_undo()
                    && !r.can_redo()
            }
        }
    }
    pub(super) fn tab_title(&self) -> String {
        if let Some(reader) = &self.canvas.reader {
            if reader.summary.name != "Untitled" {
                return reader.summary.name.clone();
            }
        } else if let Some(path) = &self.canvas.pending_path
            && let Some(name) = path.file_name()
        {
            return name.to_string_lossy().into_owned();
        } else if self.canvas.loading {
            return self.shell.tr("正在打开…", "Opening…").to_owned();
        } else if self.file_page {
            return "JoyWord".to_owned();
        }
        format!(
            "{} {}",
            self.shell.tr("未命名", "Untitled"),
            self.shell.document_number
        )
    }
    pub(super) fn sync_shared_preferences(
        &mut self,
        theme: Option<joyoffice_ui::ThemePreset>,
        locale: Option<joyoffice_ui::UiLocale>,
        document_tabs: Option<bool>,
    ) {
        let number = self.shell.document_number;
        let zoom = self.shell.zoom;
        let notice = self.shell.notice.clone();
        let mut refreshed = Shell::default();
        refreshed.document_number = number;
        refreshed.zoom = zoom;
        refreshed.notice = notice;
        if let Some(theme) = theme {
            refreshed.theme = theme;
            refreshed.dark = theme.is_dark();
        }
        if let Some(locale) = locale {
            refreshed.locale = locale;
        }
        if let Some(enabled) = document_tabs {
            refreshed.document_tabs = enabled;
        }
        self.shell = refreshed;
    }
    pub(super) fn open_in_tab(&mut self, source: OpenSource, cx: &mut Context<Self>) {
        self.open_unchecked(source, cx);
    }
    pub(super) fn document_title(&self) -> String {
        let title = match &self.canvas.reader {
            Some(reader) if reader.summary.name != "Untitled" => {
                format!("{} — JoyWord", reader.summary.name)
            }
            None if self.file_page => "JoyWord".to_owned(),
            _ => self.shell.title(),
        };
        if self.canvas.reader.as_ref().is_some_and(|r| r.is_dirty())
            || self.markdown.as_ref().is_some_and(|d| d.changed)
        {
            format!("* {title}")
        } else {
            title
        }
    }
    pub(super) fn clear_images(&mut self, cx: &mut Context<Self>) {
        for (_, cached) in std::mem::take(&mut self.canvas.images) {
            cx.drop_image(cached.image, None);
        }
        self.canvas.failed.clear();
    }
    pub(super) fn begin_open(&mut self, source: OpenSource, cx: &mut Context<Self>) {
        if self.tabbed {
            if self.confirm_discard || self.saving || self.markdown.is_some() {
                return;
            }
            cx.emit(crate::tabs::TabRequest::Open(source));
            return;
        }
        self.begin_document_change(DocumentChange::Open(source), cx);
    }
    pub(super) fn begin_document_change(&mut self, change: DocumentChange, cx: &mut Context<Self>) {
        if self.confirm_discard || self.saving || self.markdown.is_some() {
            return;
        }
        if self
            .canvas
            .reader
            .as_ref()
            .is_some_and(|r| r.is_dirty() || r.is_composing())
        {
            self.pending_document = Some(change);
            self.confirm_discard = true;
            self.replace_confirm = None;
            self.shell.notice = None;
            cx.notify();
            return;
        }
        self.apply_document_change(change, cx);
    }
    pub(super) fn apply_document_change(&mut self, change: DocumentChange, cx: &mut Context<Self>) {
        match change {
            DocumentChange::Open(source) => self.open_unchecked(source, cx),
            DocumentChange::Close => {
                self.cancel_open(cx);
                self.advanced.checked_export = Default::default();
                if let Some(mut reader) = self.canvas.reader.take() {
                    reader.finish_recovery(true);
                }
                self.canvas.invalidate_scene();
                self.clear_images(cx);
                self.input = None;
                self.page_bounds.clear();
                self.viewport_bounds = None;
                self.shell.notice = None;
                self.file_page = true;
                self.select_file_section(FileSection::Home, cx);
            }
        }
    }
    fn open_unchecked(&mut self, source: OpenSource, cx: &mut Context<Self>) {
        let started = perf::start();
        let Some(ticket) = self.canvas.load_gate.renew(()) else {
            self.shell.notice = Some("Open generation exhausted".into());
            return;
        };
        self.advanced.checked_export = Default::default();
        self.canvas.cancel.store(true, Ordering::Release);
        let cancel = Arc::new(AtomicBool::new(false));
        self.canvas.cancel = cancel.clone();
        self.canvas.loading = true;
        self.canvas.pending_path = match &source {
            OpenSource::File(path) => Some(path.clone()),
            _ => None,
        };
        self.shell.notice = None;
        let from_legacy = matches!(&source, OpenSource::LegacyRecovery(_));
        let new_page = self.shell.new_page_preset();
        let work = cx.background_executor().spawn(async move {
            // Platform executor threads can have a smaller stack than the nested DOCX
            // importer and layout require, particularly in debug builds.
            std::thread::Builder::new()
                .name("joyword-desktop-open".into())
                .stack_size(8 * 1024 * 1024)
                .spawn(move || match source {
                    OpenSource::File(path) => Reader::open(&path, &cancel),
                    OpenSource::LegacyRecovery(path) => Reader::recover_legacy(&path, &cancel),
                    OpenSource::Blank => Reader::blank_with_preset(new_page, &cancel),
                    OpenSource::Template { name, bytes } => {
                        Reader::from_bytes(&name, bytes, &cancel)
                    }
                })
                .map_err(|error| format!("Cannot start desktop document open: {error}"))?
                .join()
                .map_err(|_| "Desktop document open worker failed".to_string())?
        });
        self.canvas.load_task = Some(cx.spawn(async move |view, cx| {
            let result = work.await;
            let _ = view.update(cx, |this, cx| {
                if !this.canvas.load_gate.accepts(&ticket, &()) {
                    return;
                }
                this.canvas.loading = false;
                this.canvas.pending_path = None;
                perf::sample("open_worker", started, 0);
                match result {
                    Ok(mut reader) => {
                        if from_legacy {
                            this.legacy_recovery = None;
                            if this.tabbed {
                                cx.emit(crate::tabs::TabRequest::LegacyRecoveryUsed);
                            }
                        }
                        this.shell.apply_session_preferences(&mut reader);
                        if let Some(old) = this.canvas.reader.as_mut() {
                            old.finish_recovery(!old.is_dirty());
                        }
                        if let Err(e) = reader
                            .enable_desktop_recovery_with_interval(this.shell.recovery_interval())
                        {
                            this.shell.notice = Some(e);
                        } else if let Some(notice) = reader.recovery_notice {
                            this.shell.notice = Some(notice.into());
                        }
                        if let Some(path) = reader.source_path() {
                            match this.shell.remember_document(path) {
                                Ok(()) if this.tabbed => {
                                    cx.emit(crate::tabs::TabRequest::PreferencesChanged);
                                }
                                Ok(()) => {}
                                Err(error) if this.shell.notice.is_none() => {
                                    this.shell.notice = Some(error);
                                }
                                Err(_) => {}
                            }
                        }
                        let Some(epoch) = this.canvas.epoch.checked_add(1) else {
                            this.shell.notice = Some("Document generation exhausted".into());
                            cx.notify();
                            return;
                        };
                        this.canvas.epoch = epoch;
                        this.clear_images(cx);
                        let document = reader.engine().document_id();
                        this.canvas.reader = Some(reader);
                        this.canvas.invalidate_scene();
                        this.canvas.open_paint = started;
                        this.canvas.input_paint = None;
                        this.install_input(document, cx);
                        this.canvas.scale_key = None;
                        this.file_page = false;
                        this.scroll.set_offset(point(px(0.0), px(0.0)));
                    }
                    Err(error) => this.shell.notice = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
    pub(super) fn cancel_open(&mut self, cx: &mut Context<Self>) {
        self.canvas.cancel.store(true, Ordering::Release);
        let _ = self.canvas.load_gate.renew(());
        self.canvas.load_task = None;
        self.canvas.loading = false;
        self.canvas.pending_path = None;
        cx.notify();
    }
    pub(super) fn pick_open(&mut self, cx: &mut Context<Self>) {
        // Same GPUI native dialog entry and receiver handling as the existing JoyWord.
        let tabbed = self.tabbed;
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: tabbed,
            prompt: None,
        });
        self.canvas.dialog_task = Some(cx.spawn(async move |view, cx| match receiver.await {
            Ok(Ok(Some(mut paths))) => {
                if tabbed {
                    if !paths.is_empty() {
                        let _ = view.update(cx, |this, cx| {
                            if this.confirm_discard || this.saving || this.markdown.is_some() {
                                return;
                            }
                            cx.emit(crate::tabs::TabRequest::OpenFiles(paths));
                        });
                    }
                } else if let Some(path) = paths.pop() {
                    let _ = view.update(cx, |this, cx| this.begin_open(OpenSource::File(path), cx));
                }
            }
            Ok(Ok(None)) => {}
            _ => {
                let _ = view.update(cx, |this, cx| {
                    this.shell.notice = Some(
                        "File dialog failed; a DOCX or .jwr path can also be passed on startup."
                            .into(),
                    );
                    cx.notify();
                });
            }
        }));
    }
    pub(super) fn page_step(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(reader) = self.canvas.preview.as_ref().or(self.canvas.reader.as_ref()) else {
            return;
        };
        let current = self
            .canvas
            .range(
                (-f32::from(self.scroll.offset().y)).max(0.0),
                self.shell.zoom,
            )
            .start;
        let next = current
            .saturating_add_signed(step)
            .min(reader.summary.pages.len().saturating_sub(1));
        self.scroll
            .set_offset(point(px(0.0), px(-self.canvas.top(next, self.shell.zoom))));
        cx.notify();
    }
    pub(super) fn prepare_canvas(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.canvas.dpi = window.scale_factor();
        self.canvas.a11y_active = window.is_a11y_active();
        let dpi = (self.canvas.dpi * 1000.0).round() as u32;
        let scale_key = (self.shell.zoom, dpi);
        if self.canvas.scale_key != Some(scale_key) {
            if let Some((old_zoom, _)) = self.canvas.scale_key
                && old_zoom != scale_key.0
            {
                let offset = self.scroll.offset();
                let scroll = self.canvas.index.zoomed_scroll(
                    self.canvas.factor(old_zoom),
                    self.canvas.factor(scale_key.0),
                    (-f32::from(offset.y)).max(0.0),
                    self.canvas.viewport,
                );
                self.scroll.set_offset(point(offset.x, px(-scroll)));
            }
            self.canvas.failed.clear();
            self.canvas.scale_key = Some(scale_key);
        }
        let Some(reader) = self.canvas.preview.as_ref().or(self.canvas.reader.as_ref()) else {
            return;
        };
        if self.canvas.index.is_empty() {
            self.canvas.index = PageIndex::new(&reader.summary.pages);
        }
        let visible = self.canvas.range(
            (-f32::from(self.scroll.offset().y)).max(0.0),
            self.shell.zoom,
        );
        let first = visible.start.saturating_sub(2);
        let end = visible.end.saturating_add(2);
        self.page_bounds
            .retain(|page, _| (first..end).contains(page));
        let mut candidates: Vec<_> = visible.clone().collect();
        for delta in 1..=2 {
            if let Some(page) = visible.start.checked_sub(delta) {
                candidates.push(page)
            }
            let page = visible.end + delta - 1;
            if page < reader.summary.pages.len() {
                candidates.push(page)
            }
        }
        let scale = self.canvas.factor(self.shell.zoom) * self.canvas.dpi;
        let mut used = 0_u64;
        let mut wanted = Vec::new();
        for page in candidates {
            let size = &reader.summary.pages[page];
            let pixels =
                ((size.width * size.height * scale * scale).ceil() as u64).min(MAX_PAGE_PIXELS);
            if used + pixels > MAX_CACHE_PIXELS {
                continue;
            }
            used += pixels;
            wanted.push(page);
        }
        self.canvas.access = self.canvas.access.saturating_add(1);
        for page in &wanted {
            if let Some(entry) = self.canvas.images.get_mut(&(scale_key.0, dpi, *page)) {
                entry.last_used = self.canvas.access;
            }
        }
        self.canvas.wanted = wanted;
        if let Some((key, cancel)) = &self.canvas.active_raster {
            if key.epoch != self.canvas.epoch
                || (key.zoom, key.dpi) != scale_key
                || !self.canvas.wanted.contains(&key.page)
                || (!visible.contains(&key.page)
                    && visible.clone().any(|p| {
                        self.canvas.needs_raster(p) && !self.canvas.failed.contains_key(&p)
                    }))
            {
                cancel.store(true, Ordering::Relaxed);
            }
            return;
        }
        let Some(page) =
            self.canvas.wanted.iter().copied().find(|page| {
                self.canvas.needs_raster(*page) && !self.canvas.failed.contains_key(page)
            })
        else {
            return;
        };
        let key = RasterKey {
            epoch: self.canvas.epoch,
            zoom: self.shell.zoom,
            dpi,
            page,
        };
        let Some(ticket) = self.canvas.raster_gate.renew(key.clone()) else {
            return;
        };
        let scene = self
            .canvas
            .scene
            .get_or_insert_with(|| reader.scene())
            .clone();
        let previous = self
            .canvas
            .image(page)
            .filter(|cached| cached.epoch.checked_add(1) == Some(self.canvas.epoch))
            .and(self.canvas.previous_scene.as_ref())
            .cloned();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.canvas.active_raster = Some((key, cancelled.clone()));
        let worker_cancel = cancelled.clone();
        let work = cx.background_executor().spawn(async move {
            let started = perf::start();
            if !worker_cancel.load(Ordering::Relaxed)
                && previous.is_some_and(|old| scene.same_page_paint(&old, page))
            {
                perf::sample("raster_reused", started, page);
                return Ok(None);
            }
            let mut raster = scene.raster_cancellable(page, scale, &worker_cancel)?;
            perf::sample("raster_worker", started, page);
            if worker_cancel.load(Ordering::Relaxed) {
                return Err("Page rendering cancelled".into());
            }
            // GPUI's image path consumes premultiplied BGRA; layout stays in document points.
            for pixel in raster.pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2)
            }
            let buffer = image::RgbaImage::from_raw(raster.width, raster.height, raster.pixels)
                .ok_or("Invalid raster buffer")?;
            Ok::<_, String>(Some((
                Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])),
                u64::from(raster.width) * u64::from(raster.height),
            )))
        });
        self.canvas.raster_task = Some(cx.spawn(async move |view, cx| {
            let result = work.await;
            let _ = view.update(cx, |this, cx| {
                this.canvas.raster_task = None;
                this.canvas.active_raster = None;
                let current = RasterKey {
                    epoch: this.canvas.epoch,
                    zoom: this.shell.zoom,
                    dpi: (this.canvas.dpi * 1000.0).round() as u32,
                    page,
                };
                if !cancelled.load(Ordering::Relaxed)
                    && this.canvas.wanted.contains(&page)
                    && this.canvas.raster_gate.accepts(&ticket, &current)
                {
                    match result {
                        Ok(None) => {
                            if let Some(cached) =
                                this.canvas
                                    .images
                                    .get_mut(&(current.zoom, current.dpi, page))
                                && cached.epoch.checked_add(1) == Some(current.epoch)
                            {
                                cached.epoch = current.epoch;
                                cached.last_used = this.canvas.access;
                            }
                        }
                        Ok(Some((image, pixels))) => {
                            let cache_key = (current.zoom, current.dpi, page);
                            let replaced_pixels = this
                                .canvas
                                .images
                                .get(&cache_key)
                                .map_or(0, |cached| cached.pixels);
                            let mut resident: u64 = this
                                .canvas
                                .images
                                .values()
                                .map(|entry| entry.pixels)
                                .sum::<u64>()
                                - replaced_pixels;
                            while resident + pixels > MAX_CACHE_PIXELS {
                                let oldest = this
                                    .canvas
                                    .images
                                    .iter()
                                    .filter(|((zoom, dpi, page), _)| {
                                        (*zoom, *dpi) != (current.zoom, current.dpi)
                                            || !this.canvas.wanted.contains(page)
                                    })
                                    .min_by_key(|(_, entry)| entry.last_used)
                                    .map(|(&page, _)| page);
                                let Some(old) =
                                    oldest.and_then(|page| this.canvas.images.remove(&page))
                                else {
                                    break;
                                };
                                resident -= old.pixels;
                                cx.drop_image(old.image, None);
                            }
                            if resident + pixels <= MAX_CACHE_PIXELS {
                                perf::sample("raster_installed", perf::start(), page);
                                if let Some(old) = this.canvas.images.insert(
                                    cache_key,
                                    CachedPage {
                                        image,
                                        pixels,
                                        last_used: this.canvas.access,
                                        epoch: current.epoch,
                                    },
                                ) {
                                    cx.drop_image(old.image, None);
                                }
                            } else {
                                this.canvas
                                    .failed
                                    .insert(page, "Page cache budget reached".into());
                            }
                        }
                        Err(error) => {
                            this.canvas.failed.insert(page, error);
                        }
                    }
                }
                cx.notify();
            });
        }));
    }
    pub(super) fn current_page(&self) -> usize {
        self.canvas
            .range(
                (-f32::from(self.scroll.offset().y)).max(0.0),
                self.shell.zoom,
            )
            .start
    }

    pub(super) fn document_status(&self) -> String {
        if self.canvas.loading {
            return self.shell.tr("正在打开文档…", "Opening document…").into();
        }
        if let Some(draft) = &self.markdown {
            if self.inline_markdown() {
                return self.inline_status(draft);
            }
            let pages = self
                .canvas
                .preview
                .as_ref()
                .or(self.canvas.reader.as_ref())
                .map_or(0, |r| r.summary.pages.len());
            return format!(
                "{}  {} / {}",
                if draft.busy() {
                    self.shell.tr("正在预览…", "Updating…")
                } else {
                    self.shell.tr("预览", "Preview")
                },
                self.current_page() + 1,
                pages
            );
        }
        match &self.canvas.reader {
            Some(reader) => {
                let current = self.current_page() + 1;
                format!(
                    "{} {current} / {} · {} · {}",
                    self.shell.tr("页", "Page"),
                    reader.summary.pages.len(),
                    if reader.is_composing() {
                        self.shell.tr("输入法组合中", "Composing")
                    } else if reader.engine().view.read_mode {
                        self.shell.tr("阅读视图（只读）", "Read Mode (read-only)")
                    } else if reader.is_markdown() {
                        self.shell
                            .tr("Markdown · 可视化编辑", "Markdown · Visual editing")
                    } else {
                        self.shell.tr("可编辑", "Editable")
                    },
                    reader.summary.name
                )
            }
            None => self
                .shell
                .tr(
                    "请选择文档（DOCX、RTF、ODT、HTML 等）",
                    "Choose a document (DOCX, RTF, ODT, HTML…)",
                )
                .into(),
        }
    }
    pub(super) fn document_workspace(&self, cx: &mut Context<Self>) -> gpui::Div {
        let p = self.palette();
        let mut area = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .bg(rgb(p.canvas))
            .child(
                div()
                    .flex()
                    .h(px(34.0))
                    .flex_shrink_0()
                    .px_4()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_color(rgb(p.muted))
                            .text_size(px(12.0))
                            .child(self.document_status()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .when(
                                self.markdown.is_none()
                                    && !self.canvas.loading
                                    && self.canvas.reader.as_ref().is_some_and(|r| r.is_markdown()),
                                |row| {
                                    row.child(self.button(
                                        "edit-markdown",
                                        self.shell.tr("编辑源码", "Edit source"),
                                        "markdown.edit",
                                        cx,
                                    ))
                                },
                            )
                            .when(self.canvas.loading, |row| {
                                row.child(self.button(
                                    "cancel-open",
                                    self.shell.tr("取消打开", "Cancel open"),
                                    "file.cancel_open",
                                    cx,
                                ))
                            })
                            .child(self.button(
                                "previous-page",
                                self.shell.tr("上一页", "Previous"),
                                "view.previous_page",
                                cx,
                            ))
                            .child(self.button(
                                "next-page",
                                self.shell.tr("下一页", "Next"),
                                "view.next_page",
                                cx,
                            )),
                    ),
            );
        let Some(reader) = self.canvas.preview.as_ref().or(self.canvas.reader.as_ref()) else {
            return area.child(div().p_8().text_color(rgb(p.muted)).child(self.shell.tr(
                "使用「打开」选择真实 DOCX 文档。",
                "Use Open to choose a DOCX document.",
            )));
        };
        let range = self.canvas.range(
            (-f32::from(self.scroll.offset().y)).max(0.0),
            self.shell.zoom,
        );
        let shown = range.start.saturating_sub(2)..(range.end + 2).min(reader.summary.pages.len());
        let scale = self.canvas.factor(self.shell.zoom);
        let total_height = self.canvas.top(reader.summary.pages.len(), self.shell.zoom);
        let before = self.canvas.top(shown.start, self.shell.zoom);
        let after = (total_height - self.canvas.top(shown.end, self.shell.zoom)).max(0.0);
        let width = self.canvas.index.width(scale);
        let pages = div()
            .flex()
            .flex_col()
            .items_center()
            .min_w(px(width + 64.0))
            .child(div().h(px(before)).flex_shrink_0())
            .children(shown.map(|index| {
                let size = &reader.summary.pages[index];
                let content = match self.canvas.image(index) {
                    Some(page) => page_raster(page.image.clone()).into_any_element(),
                    None => div()
                        .p_6()
                        .text_color(rgb(p.muted))
                        .child(self.canvas.failed.get(&index).cloned().unwrap_or_else(|| {
                            self.shell.tr("页面载入中…", "Loading page…").into()
                        }))
                        .into_any_element(),
                };
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .flex_shrink_0()
                    .pb_6()
                    .child(
                        div()
                            .h(px(18.0))
                            .text_size(px(11.0))
                            .text_color(rgb(p.muted))
                            .when(reader.engine().view.ruler, |el| {
                                el.child(self.page_ruler(index))
                            })
                            .when(!reader.engine().view.ruler, |el| {
                                el.child(format!("{} {}", self.shell.tr("第", "Page"), index + 1))
                            }),
                    )
                    .child(
                        div()
                            .w(px(size.width * scale))
                            .h(px(size.height * scale))
                            .flex_shrink_0()
                            .bg(rgb(0xffffff))
                            .shadow_md()
                            .relative()
                            .child(content)
                            .when(reader.engine().view.gridlines, |el| {
                                el.child(self.page_grid(index))
                            })
                            .when(self.markdown.is_none() || self.inline_markdown(), |el| {
                                el.child(self.page_input(index, cx))
                            })
                            .children(self.markdown_object_editor(index, scale, cx)),
                    )
            }))
            .child(div().h(px(after + 24.0)).flex_shrink_0());
        area = area.child(
            self.accessible_text(
                div()
                    .id("document-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .on_scroll(cx.listener(|v, _, w, cx| {
                        v.finish_scrolled_markdown(w, cx);
                        v.canvas.scroll_paint = perf::start();
                        cx.notify();
                    }))
                    .child(pages)
                    .relative()
                    .when(self.markdown.is_none(), |el| {
                        el.child(self.input_registration(cx))
                    }),
                cx,
            ),
        );
        area
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_raster_keeps_one_texel_per_device_pixel_at_fractional_dpi() {
        let page = Bounds {
            origin: point(px(21.3), px(-17.3)),
            size: size(px(793.7), px(1122.5)),
        };
        let dpi = 1.25;
        let raster = size(DevicePixels(993), DevicePixels(1404));
        assert_eq!(
            native_raster_bounds(page, raster, dpi),
            Some(Bounds {
                origin: point(px(27.0 / dpi), px(-22.0 / dpi)),
                size: size(px(993.0 / dpi), px(1404.0 / dpi)),
            }),
        );
        assert!(
            native_raster_bounds(page, size(DevicePixels(883), DevicePixels(1249)), dpi).is_none()
        );
    }

    #[test]
    fn stale_page_remains_available_until_the_current_epoch_is_rendered() {
        let mut canvas = DocumentCanvas::default();
        canvas.scale_key = Some((100, 1000));
        canvas.epoch = 1;
        let rendered = Arc::new(RenderImage::new(vec![image::Frame::new(
            image::RgbaImage::new(1, 1),
        )]));
        canvas.images.insert(
            (100, 1000, 0),
            CachedPage {
                image: rendered,
                pixels: 1,
                last_used: 0,
                epoch: 1,
            },
        );
        assert!(!canvas.needs_raster(0));
        canvas.epoch = 2;
        assert!(canvas.needs_raster(0));
        assert!(canvas.image(0).is_some());
        canvas.keep_unaffected_images(&(0..1));
        // Page zero was not repainted before the next edit changed a different page.
        canvas.epoch = 3;
        canvas.keep_unaffected_images(&(1..2));
        assert!(canvas.needs_raster(0));
        if let Some(cached) = canvas.images.get_mut(&(100, 1000, 0)) {
            cached.epoch = 3;
        }
        canvas.epoch = 4;
        canvas.keep_unaffected_images(&(1..2));
        assert!(!canvas.needs_raster(0));
    }
}
