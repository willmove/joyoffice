//! Native input/clipboard adapter adapted from JoyOffice apps/joydeck/src/canvas_text.rs.
//! Layout, caret, hit and selection use the shared DeckCraft renderer, not a second shaper.
use super::*;
use joydeck_engine::{
    Command, TableAction, TextTarget,
    clipboard::{self, PreparedText, TextFragment},
    text::{self, Draft},
    transfer::{self, Transfer},
};
use joydeck_model::{Presentation, ShapeKind, edit as ed, resolve, text::RunKind};
use joydeck_text::{Affinity, Pos};
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[path = "inline_text/geometry.rs"]
mod geometry;
#[path = "inline_text/key_route.rs"]
mod key_route;
use geometry::{Geometry, Motion, reveal_offset};

#[path = "inline_text/clipboard.rs"]
mod text_clipboard;
use text_clipboard::{ClipboardToken, canvas_text, internal_text};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ObjectClipboard {
    document: Option<ClipboardToken>,
    transfer: Transfer,
}

pub(super) struct Inline {
    pub(super) target: TextTarget,
    pub(super) draft: Draft,
    native_commit: Option<NativeCommit>,
    placed: Option<joydeck_render::PlacedText>,
    affinity: Affinity,
    pointer_selecting: bool,
    desired_inline_x: Option<f64>,
    last_caret: Option<(joydeck_geom::Rect, Bounds<Pixels>, f32, u64)>,
}

struct NativeCommit {
    before_commit: Draft,
    _task: Task<()>,
}
impl Inline {
    fn reflow(&mut self, model: &joydeck_model::Presentation, page: usize) {
        let (id, cell) = match self.target {
            TextTarget::Shape { shape } => (shape, None),
            TextTarget::Cell { shape, row, col } => (shape, Some((row, col))),
            TextTarget::Notes => return,
        };
        self.placed = joydeck_render::editable_text(model, page, id, cell);
        self.desired_inline_x = None;
    }

    fn geometry(&self, canvas: Bounds<Pixels>, scale: f32) -> Option<Geometry> {
        Geometry::new(self.placed.as_ref()?.transform, canvas, scale)
    }

    fn caret_rect(&self, pos: Pos, affinity: Affinity, scale: f32) -> Option<joydeck_geom::Rect> {
        let (x, top, bottom) = self.placed.as_ref()?.layout.caret_drawn(pos, affinity)?;
        // One logical pixel thick at every zoom, including a rotated or vertical caret.
        Some(joydeck_geom::Rect::new(
            x,
            top,
            x + 1. / f64::from(scale),
            bottom,
        ))
    }

    fn navigate(
        &mut self,
        key: &str,
        value: &str,
        extend: bool,
        canvas: Bounds<Pixels>,
        scale: f32,
    ) -> Option<usize> {
        let p = self.placed.as_ref()?;
        let layout = &p.layout;
        let pos = layout_pos(layout, value, self.draft.cursor(), self.affinity);
        let motion = match key {
            "left" => Some((-1., 0.)),
            "right" => Some((1., 0.)),
            "up" => Some((0., -1.)),
            "down" => Some((0., 1.)),
            _ => None,
        }
        .and_then(|(x, y)| self.geometry(canvas, scale).map(|g| g.arrow(x, y)));
        let (next, affinity) = match motion {
            Some(Motion::Along { forward }) => {
                self.desired_inline_x = None;
                if !extend && !self.draft.selection.is_empty() {
                    let a = layout_pos(
                        layout,
                        value,
                        self.draft.selection.start,
                        Affinity::Downstream,
                    );
                    let b = layout_pos(layout, value, self.draft.selection.end, Affinity::Upstream);
                    let a_line = layout.line_index(a, Affinity::Downstream);
                    let b_line = layout.line_index(b, Affinity::Upstream);
                    let reversed = a_line == b_line
                        && layout
                            .caret_drawn(a, Affinity::Downstream)
                            .zip(layout.caret_drawn(b, Affinity::Upstream))
                            .is_some_and(|(start, end)| start.0 > end.0);
                    if forward != reversed {
                        (b, Affinity::Upstream)
                    } else {
                        (a, Affinity::Downstream)
                    }
                } else {
                    let (candidate, affinity) = layout.move_caret(
                        pos,
                        self.affinity,
                        forward,
                        joydeck_text::MoveMode::Visual,
                    );
                    layout.across_field(pos, candidate, affinity)
                }
            }
            Some(Motion::Across { down }) => {
                let x = layout.caret_drawn(pos, self.affinity)?.0;
                let x = *self.desired_inline_x.get_or_insert(x);
                layout.cross_line(pos, self.affinity, down, x)
            }
            None => {
                self.desired_inline_x = None;
                match key {
                    "home" => (
                        layout.line_bounds_affine(pos, self.affinity).0,
                        Affinity::Downstream,
                    ),
                    "end" => layout.line_end_caret(pos, self.affinity),
                    _ => return None,
                }
            }
        };
        self.affinity = affinity;
        let source = layout.source_position(next, affinity);
        Some(text::byte_pos(value, (source.para, source.ch)))
    }
}

fn layout_pos(
    layout: &joydeck_text::TextLayout,
    value: &str,
    at: usize,
    affinity: Affinity,
) -> Pos {
    let (para, ch) = text::pos(value, at);
    layout.rendered_position(Pos { para, ch }, affinity)
}

impl Viewer {
    pub(super) fn edit_notes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            return;
        }
        self.end_inline(cx);
        self.notes_visible = true;
        self.sync_notes(w, cx);
        self.notes_input.update(cx, |s, cx| s.focus(w, cx));
        cx.notify();
    }
    pub(super) fn composing(&self) -> bool {
        self.inline
            .as_ref()
            .is_some_and(|i| i.draft.marked.is_some() || i.native_commit.is_some())
    }
    pub(super) fn end_inline(&mut self, cx: &mut Context<Self>) {
        if self.inline.take().is_some() {
            if let Some(e) = &self.editor {
                match e.display(cx) {
                    Ok(d) => self.deck = Some(Arc::new(d)),
                    Err(e) => self.message = e,
                }
            }
            if self.message == self.t("inline.editing") || self.message.starts_with("原位输入")
            {
                self.message = self.t("msg.ready").into();
            }
            self.render_generation += 1;
            self.image = None;
            self.pending = None;
            cx.notify();
        }
    }
    pub(super) fn cancel_inline(&mut self, cx: &mut Context<Self>) {
        if !self.cancel_composition(cx) {
            self.end_inline(cx);
        }
    }
    fn cancel_composition(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.composing() {
            return false;
        }
        if let Some(i) = &mut self.inline {
            if let Some(commit) = i.native_commit.take() {
                i.draft = commit.before_commit;
            }
            i.draft.cancel();
        }
        self.preview_inline(cx);
        true
    }
    pub(super) fn cancel_composition_on_pointer(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.cancel_composition(cx) {
            w.notify_text_input_changed(&self.focus);
        }
    }
    pub(super) fn begin_inline(&mut self, _: &ClickEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.begin_selected_text(w, cx);
    }
    pub(super) fn begin_selected_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.end_inline(cx);
        let result = (|| {
            let e = self
                .editor
                .as_ref()
                .ok_or_else(|| self.t("inline.err_open_doc").to_owned())?;
            let id = *e
                .session
                .selection()
                .shapes
                .first()
                .ok_or_else(|| self.t("inline.err_select_text").to_owned())?;
            let s = e.session.model().slides[self.page]
                .shape(id)
                .ok_or_else(|| self.t("inline.err_missing_shape").to_owned())?;
            let ctx =
                resolve::Ctx::for_slide(e.session.model(), &e.session.model().slides[self.page])
                    .ok_or_else(|| self.t("inline.err_missing_layout").to_owned())?;
            if resolve::body(&ctx, s).warp.is_some() {
                return Err(self.t("inline.err_wordart").into());
            }
            let target = if matches!(s.kind, ShapeKind::Table(_)) {
                let (_, r, c) = self
                    .cell
                    .filter(|(shape, _, _)| *shape == id)
                    .unwrap_or((id, 0, 0));
                TextTarget::Cell {
                    shape: id,
                    row: r,
                    col: c,
                }
            } else {
                TextTarget::Shape { shape: id }
            };
            let mut body = joydeck_engine::text_body(e.session.model(), self.page, &target)?;
            if body.paragraphs.is_empty() {
                body.paragraphs.push(joydeck_model::Paragraph::default());
            }
            text::validate(&body)?;
            if body.body.warp.is_some() {
                return Err(self.t("inline.err_wordart").into());
            }
            if body.paragraphs.iter().flat_map(|p| &p.runs).any(|r| {
                matches!(r.kind, RunKind::Math { .. })
                    || (matches!(r.kind, RunKind::Field { .. })
                        && (r.text.is_empty() || r.text.contains(['\n', '\r', '\u{b}'])))
            }) {
                return Err(self.t("inline.err_formula_or_field").into());
            }
            Ok((target, body))
        })();
        match result {
            Ok((target, body)) => {
                self.cell = match &target {
                    TextTarget::Cell { shape, row, col } => Some((*shape, *row, *col)),
                    _ => None,
                };
                self.inline = Some(Box::new(Inline {
                    target,
                    draft: Draft::new(body),
                    native_commit: None,
                    placed: None,
                    affinity: Affinity::Downstream,
                    pointer_selecting: false,
                    desired_inline_x: None,
                    last_caret: None,
                }));
                self.drag = None;
                self.preview_inline(cx);
                self.message = self.t("inline.editing").into();
                self.focus.focus(w, cx);
            }
            Err(e) => self.message = e,
        }
        cx.notify();
    }
    pub(super) fn preview_inline(&mut self, cx: &mut Context<Self>) {
        let Some(i) = &mut self.inline else { return };
        let Some(e) = &self.editor else { return };
        let mut model = e.session.model().clone();
        if let Err(e) =
            joydeck_engine::set_draft_body(&mut model, self.page, &i.target, i.draft.body.clone())
        {
            self.message = e;
            return;
        }
        i.reflow(&model, self.page);
        match Deck::from_model(
            self.deck
                .as_ref()
                .map(|d| d.info.name.clone())
                .unwrap_or_default(),
            model,
        ) {
            Ok(d) => self.deck = Some(Arc::new(d)),
            Err(e) => self.message = e,
        }
        self.paint_cancel.store(true, Ordering::Relaxed);
        self.render_generation += 1;
        self.pending = None;
        self.thumbs_cancel.store(true, Ordering::Relaxed);
        self.thumbs_cancel = Arc::new(AtomicBool::new(false));
        self.thumb_busy = false;
        self.thumbs_task = None;
        cx.notify();
    }

    pub(super) fn refresh_inline_layout(&mut self) {
        let (Some(i), Some(deck)) = (&mut self.inline, &self.deck) else {
            return;
        };
        i.reflow(&deck.presentation, self.page);
    }
    pub(super) fn publish_inline(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            self.preview_inline(cx);
            return;
        }
        let Some(i) = self.inline.take() else { return };
        let previous_image = self.image.clone();
        self.dispatch(
            Command::SetText {
                target: i.target.clone(),
                body: Box::new(i.draft.body.clone()),
            },
            w,
            cx,
        );
        self.image = previous_image;
        self.inline = Some(i);
        self.preview_inline(cx);
    }
    fn finish_native_commit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.inline.as_mut().filter(|i| i.native_commit.is_some()) else {
            return;
        };
        if !w.is_window_active() || !self.focus.is_focused(w) {
            self.end_inline(cx);
            return;
        }
        i.native_commit.take();
        self.publish_inline(w, cx);
        w.notify_text_input_changed(&self.focus);
    }
    fn stage_native_commit(&mut self, draft: Draft, w: &Window, cx: &Context<Self>) {
        // AppKit and GPUI's Linux backends can finish a mark before delivering the
        // mouse down that ended it. Let that event cancel before publishing to history.
        let Some(i) = &mut self.inline else { return };
        let before_commit = std::mem::replace(&mut i.draft, draft);
        i.affinity = Affinity::Downstream;
        i.desired_inline_x = None;
        let task = cx.spawn_in(w, async move |view, cx| {
            cx.update(|w, cx| {
                view.update(cx, |s, cx| s.finish_native_commit(w, cx)).ok();
            })
            .ok();
        });
        i.native_commit = Some(NativeCommit {
            before_commit,
            _task: task,
        });
    }
    fn input_replace(
        &mut self,
        r: Option<Range<usize>>,
        value: &str,
        mark: bool,
        selection: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(i) = &mut self.inline else { return };
        match i.draft.replace(r, value, mark, selection) {
            Ok(()) => {
                i.affinity = Affinity::Downstream;
                i.desired_inline_x = None;
                eprintln!(
                    "R3 input={} utf16={} marked={}",
                    if mark { "preedit" } else { "commit" },
                    value.encode_utf16().count(),
                    self.composing()
                );
                if mark {
                    self.preview_inline(cx)
                } else {
                    self.publish_inline(w, cx)
                }
            }
            Err(e) => {
                self.message = e;
                cx.notify();
            }
        }
        w.notify_text_input_changed(&self.focus);
    }
    fn clipboard_document(
        &self,
        source: Option<ClipboardToken>,
        cx: &App,
    ) -> Option<&Presentation> {
        let editor = self.editor.as_ref()?;
        let local = editor.document.read(cx).clipboard_token?;
        (source == Some(local)).then_some(editor.session.model())
    }

    fn show_paste_scope_result(
        &mut self,
        adjusted: bool,
        before: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        if adjusted && self.editor.as_ref().map(|e| e.session.revision()) != before {
            self.message = self.t("inline.pasted_stripped_links").into();
            cx.notify();
        }
    }

    fn paste_text(&mut self, item: Option<ClipboardItem>, w: &mut Window, cx: &mut Context<Self>) {
        let rich = internal_text(item.as_ref()).or_else(|| {
            crate::native_clipboard::rich_text(cx.compositor_name(), false)
                .map(TextFragment::external)
        });
        if let Some(fragment) = rich {
            if fragment.body.is_empty() {
                self.message = self.t("inline.clipboard_no_text").into();
                cx.notify();
                return;
            }
            let Some(editor) = &self.editor else { return };
            let before = Some(editor.session.revision());
            let local = editor.document.read(cx).clipboard_token;
            let result = fragment
                .prepare(editor.session.model(), local)
                .and_then(|prepared| {
                    let adjusted = prepared.adjusted;
                    if !prepared.images.is_empty() {
                        self.paste_inline_images(prepared, w, cx)?;
                        return Ok(adjusted);
                    }
                    let body = prepared.body;
                    let i = self.inline.as_mut().ok_or("not editing text")?;
                    let value = i.draft.body.text();
                    if value.len().saturating_sub(i.draft.selection.len()) + body.text().len()
                        > 65536
                    {
                        return Err("paste exceeds 64 KiB".into());
                    }
                    let mut draft = i.draft.body.clone();
                    let a = text::pos(&value, i.draft.selection.start);
                    let b = text::pos(&value, i.draft.selection.end);
                    ed::delete(&mut draft, a, b);
                    let caret = ed::insert_body(&mut draft, a, &body);
                    text::validate(&draft)?;
                    let at = text::byte_pos(&draft.text(), caret);
                    i.draft.body = draft;
                    i.draft.selection = at..at;
                    i.draft.reversed = false;
                    self.publish_inline(w, cx);
                    Ok::<_, String>(adjusted)
                });
            match result {
                Ok(adjusted) => {
                    self.show_paste_scope_result(adjusted, before, cx);
                }
                Err(e) => {
                    self.message = e;
                    cx.notify();
                }
            }
        } else if let Some(value) = item.and_then(|item| item.text()) {
            self.input_replace(None, &value, false, None, w, cx);
        }
    }
    fn paste_inline_images(
        &mut self,
        prepared: PreparedText,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let editor = self.editor.as_ref().ok_or("document is closed")?;
        let active = self.inline.as_ref().ok_or("not editing text")?;
        let target = active.target.clone();
        let mut pending = joydeck_engine::text_resources::Draft::begin_at(
            editor.session.model(),
            self.page,
            target.clone(),
        )?;
        if pending.body() != &active.draft.body
            && !(pending.body().is_empty() && active.draft.body.is_empty())
        {
            return Err("text resource draft is stale".into());
        }
        let caret = pending.paste(
            active.draft.selection.clone(),
            &prepared.body,
            &prepared.images,
        )?;
        let inline = self.inline.take();
        let previous_image = self.image.clone();
        let result = self.try_dispatch(pending.finish(), w, cx);
        self.inline = inline;
        self.image = previous_image;
        result?;
        // Reload the committed body. Its media ids now belong to this document.
        let editor = self.editor.as_ref().ok_or("document is closed")?;
        let body = joydeck_engine::text_body(editor.session.model(), self.page, &target)?;
        if let Some(active) = &mut self.inline {
            active.draft = Draft::new(body);
            active.draft.move_to(caret, false);
        }
        self.preview_inline(cx);
        Ok(())
    }
    fn inline_hit(&self, p: Point<Pixels>, scale: f32) -> Option<(usize, Affinity)> {
        let i = self.inline.as_ref()?;
        let local = i.geometry(self.canvas_bounds, scale)?.local(p);
        let layout = &i.placed.as_ref()?.layout;
        let (pos, affinity) = layout.hit_affinity(local);
        let pos = layout.source_position(pos, affinity);
        let at = text::byte_pos(&i.draft.body.text(), (pos.para, pos.ch));
        Some((at, affinity))
    }

    pub(super) fn start_inline_at(
        &mut self,
        event: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin_selected_text(w, cx);
        if let Some((at, affinity)) = self.inline_hit(event.position, self.scale(w))
            && let Some(i) = &mut self.inline
        {
            i.draft.move_to(at, false);
            i.affinity = affinity;
            i.pointer_selecting = true;
            w.notify_text_selection_changed(&self.focus);
        }
    }

    pub(super) fn inline_pointer(
        &mut self,
        event: &MouseDownEvent,
        scale: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(i) = self.inline.as_ref() else {
            return false;
        };
        if i.draft.marked.is_some() {
            return true;
        }
        let in_box = i
            .geometry(self.canvas_bounds, scale)
            .zip(i.placed.as_ref())
            .is_some_and(|(g, p)| {
                let q = g.local(event.position);
                p.layout.inner.contains(q) || p.layout.bounds().contains(q)
            });
        if !in_box {
            self.end_inline(cx);
            return false;
        }
        if let Some((at, affinity)) = self.inline_hit(event.position, scale)
            && let Some(i) = &mut self.inline
        {
            i.draft.move_to(at, event.modifiers.shift);
            i.affinity = affinity;
            i.desired_inline_x = None;
            i.pointer_selecting = true;
        }
        self.focus.focus(w, cx);
        w.notify_text_selection_changed(&self.focus);
        cx.notify();
        true
    }

    /// A caret move or an unrelated ribbon mouse-up cannot consume the painter.
    pub(super) fn finish_inline_pointer(&mut self) -> bool {
        self.inline.as_mut().is_some_and(|i| {
            std::mem::take(&mut i.pointer_selecting) && !i.draft.selection.is_empty()
        })
    }

    pub(super) fn select_paint_range(
        &mut self,
        start: Point<Pixels>,
        end: Point<Pixels>,
        scale: f32,
    ) -> bool {
        let (Some((a, _)), Some((b, affinity))) =
            (self.inline_hit(start, scale), self.inline_hit(end, scale))
        else {
            return false;
        };
        let Some(i) = &mut self.inline else {
            return false;
        };
        i.draft.move_to(a, false);
        i.draft.move_to(b, true);
        i.affinity = affinity;
        !i.draft.selection.is_empty()
    }

    pub(super) fn inline_move(
        &mut self,
        event: &MouseMoveEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.inline.as_ref().is_some_and(|i| i.pointer_selecting) {
            return false;
        }
        if !event.dragging() || !w.is_window_active() || self.composing() {
            self.finish_inline_pointer();
            return false;
        }
        if let Some((at, affinity)) = self.inline_hit(event.position, self.scale(w))
            && let Some(i) = &mut self.inline
        {
            i.draft.move_to(at, true);
            i.affinity = affinity;
            w.notify_text_selection_changed(&self.focus);
            cx.notify();
        }
        true
    }

    pub(super) fn paint_inline(
        &mut self,
        bounds: Bounds<Pixels>,
        scale: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.canvas_bounds = bounds;
        let Some(i) = &mut self.inline else { return };
        let Some(p) = &i.placed else { return };
        let Some(geo) = i.geometry(bounds, scale) else {
            return;
        };
        let value = i.draft.body.text();
        let a = layout_pos(
            &p.layout,
            &value,
            i.draft.selection.start,
            Affinity::Downstream,
        );
        let b = layout_pos(&p.layout, &value, i.draft.selection.end, Affinity::Upstream);
        let caret = i.caret_rect(
            layout_pos(&p.layout, &value, i.draft.cursor(), i.affinity),
            i.affinity,
            scale,
        );
        let focused = self.focus.is_focused(w);
        if let Some(caret) = caret.filter(|_| focused) {
            let target = geo.bounds(caret);
            let viewport = self.page_scroll.bounds();
            // Keep manual scrolling independent. An actual caret/reflow, zoom or viewport change
            // requests a pan; a changed slide origin from the wheel alone does not.
            let key = (caret, viewport, scale, self.render_generation);
            if i.last_caret != Some(key) {
                i.last_caret = Some(key);
                let offset = self.page_scroll.offset();
                let next = reveal_offset(target, viewport, offset, self.page_scroll.max_offset());
                if next != offset {
                    self.page_scroll.set_offset(next);
                    w.request_animation_frame();
                }
            }
        }
        w.with_content_mask(Some(ContentMask { bounds }), |w| {
            for rect in p.layout.selection_rects(a, b) {
                geo.paint(rect, rgba(0x2299ff55), w);
            }
            if let Some(caret) = caret.filter(|_| focused) {
                geo.paint(caret, rgb(0x176fca), w);
            }
            if let Some(marked) = &i.draft.marked {
                let a = layout_pos(&p.layout, &value, marked.start, Affinity::Downstream);
                let b = layout_pos(&p.layout, &value, marked.end, Affinity::Upstream);
                for (x0, x1, y) in p.layout.composition_underlines(a, b) {
                    let rect = joydeck_geom::Rect::new(x0, y, x1, y + 1. / f64::from(scale));
                    geo.paint(rect, rgb(0x176fca), w);
                }
            }
        });
        if focused {
            w.handle_input(
                &self.focus,
                ElementInputHandler::new(bounds, cx.entity()),
                cx,
            );
        }
    }
    pub(super) fn inline_key(
        &mut self,
        event: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.focus.is_focused(w) {
            return;
        }
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let command = match key_route::route(
            event.prefer_character_input,
            mods.control,
            mods.platform,
            mods.alt,
        ) {
            key_route::KeyRoute::NativeText => return,
            key_route::KeyRoute::Command => true,
            key_route::KeyRoute::Plain => false,
        };
        // GPUI omits disabled native actions from key dispatch. Report the same reason
        // when a shortcut falls through to the canvas instead of the native action.
        if command
            && !mods.alt
            && key == "s"
            && let Some(reason) = self.save_unavailable()
        {
            self.message = reason.into();
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if let Some(larger) = format_ui::font_size_direction(command, mods.shift, key)
            && !self.composing()
        {
            self.step_font_size(larger, w, cx);
            cx.stop_propagation();
            return;
        }
        if command && matches!(key, "c" | "x" | "v") && !self.composing() {
            if key == "v" {
                self.paste_grid(w, cx);
            } else {
                self.clipboard_copy(key == "x", w, cx);
            }
            if self.inline.is_some() {
                w.notify_text_input_changed(&self.focus);
            }
            cx.stop_propagation();
            return;
        }
        if self.inline.is_none() {
            let basic = match (command, mods.shift, key) {
                (true, false, "z") => Some(BasicEdit::Undo),
                (true, true, "z") => Some(BasicEdit::Redo),
                (true, false, "y") if mods.control => Some(BasicEdit::Redo),
                (true, false, "d") => Some(BasicEdit::Duplicate),
                (true, false, "m") => Some(BasicEdit::NewSlide),
                (false, false, "delete") => Some(BasicEdit::Delete),
                _ => None,
            };
            if !mods.alt
                && let Some(edit) = basic
            {
                self.run_basic_edit(edit, w, cx);
                cx.stop_propagation();
                return;
            }
            let selected = self
                .editor
                .as_ref()
                .is_some_and(|e| !e.session.selection().shapes.is_empty());
            if selected && matches!(key, "left" | "right" | "up" | "down") {
                let step = if mods.shift { 10. } else { 1. };
                self.dispatch(
                    Command::Transform {
                        dx: if key == "left" {
                            -step
                        } else if key == "right" {
                            step
                        } else {
                            0.
                        },
                        dy: if key == "up" {
                            -step
                        } else if key == "down" {
                            step
                        } else {
                            0.
                        },
                        dw: 0.,
                        dh: 0.,
                        rotation: 0.,
                    },
                    w,
                    cx,
                );
                cx.stop_propagation();
                return;
            }
            if command && key == "a" {
                if let Some(e) = &mut self.editor {
                    let ids = e.session.model().slides[self.page]
                        .shapes
                        .iter()
                        .filter(|s| !s.hidden && !s.locked)
                        .map(|s| s.id)
                        .collect();
                    let _ = e.session.select(self.page, ids);
                }
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if key == "enter" && selected {
                self.begin_selected_text(w, cx);
                cx.stop_propagation();
                return;
            }
            return;
        }
        if self.composing() {
            if key == "escape" {
                self.cancel_inline(cx);
                cx.stop_propagation();
            }
            return;
        }
        if command && matches!(key, "s" | "z" | "y" | "q" | "o" | "n") {
            return;
        }
        if command && key == "enter" {
            self.end_inline(cx);
            cx.stop_propagation();
            return;
        }
        if key == "tab" {
            self.next_cell(mods.shift, w, cx);
            cx.stop_propagation();
            return;
        }
        if command && matches!(key, "b" | "i" | "u") {
            let props = self.run_props();
            let on = match key {
                "b" => props.bold == Some(true),
                "i" => props.italic == Some(true),
                _ => props.underline.as_deref().is_some_and(|s| s != "none"),
            };
            self.format_runs(
                |p| match key {
                    "b" => p.bold = Some(!on),
                    "i" => p.italic = Some(!on),
                    _ => p.underline = Some(if on { "none" } else { "sng" }.into()),
                },
                w,
                cx,
            );
            cx.stop_propagation();
            return;
        }
        let scale = self.scale(w);
        let Some(i) = &mut self.inline else { return };
        let value = i.draft.body.text();
        let at = i.draft.cursor();
        match key {
            "escape" if self.painter.is_some() => self.cancel_format_painter(cx),
            "escape" => self.end_inline(cx),
            "a" if command => {
                i.draft.typing_props = None;
                i.draft.selection = 0..value.len();
                i.draft.reversed = false;
                i.affinity = Affinity::Downstream;
                i.desired_inline_x = None;
                cx.notify();
            }
            "backspace" | "delete" => {
                if i.draft.selection.is_empty() {
                    i.draft.selection = if key == "backspace" {
                        text::previous(&value, at)..at
                    } else {
                        at..text::next(&value, at)
                    };
                }
                self.input_replace(None, "", false, None, w, cx);
            }
            "enter" => self.input_replace(
                None,
                if mods.shift { "\u{b}" } else { "\n" },
                false,
                None,
                w,
                cx,
            ),
            "left" | "right" | "up" | "down" | "home" | "end" => {
                let mut next = at;
                if command {
                    let (pi, ch) = text::pos(&value, at);
                    if let Some(para) = i.draft.body.paragraphs.get(pi) {
                        let line = para.text();
                        let position = if key == "left" {
                            joydeck_model::words::prev_stop(&line, ch)
                                .map(|ch| (pi, ch))
                                .or_else(|| {
                                    pi.checked_sub(1).and_then(|pi| {
                                        i.draft.body.paragraphs.get(pi).map(|p| (pi, p.char_len()))
                                    })
                                })
                        } else if key == "right" {
                            joydeck_model::words::next_stop(&line, ch)
                                .map(|ch| (pi, ch))
                                .or_else(|| {
                                    (pi + 1 < i.draft.body.paragraphs.len()).then_some((pi + 1, 0))
                                })
                        } else if key == "home" {
                            Some((0, 0))
                        } else if key == "end" {
                            i.draft
                                .body
                                .paragraphs
                                .last()
                                .map(|p| (i.draft.body.paragraphs.len() - 1, p.char_len()))
                        } else {
                            None
                        };
                        if let Some(position) = position {
                            next = text::byte_pos(&value, position);
                            i.draft.move_to(next, mods.shift);
                            i.affinity = Affinity::Downstream;
                            i.desired_inline_x = None;
                            w.notify_text_selection_changed(&self.focus);
                            cx.notify();
                            cx.stop_propagation();
                            return;
                        }
                    }
                }
                if let Some(position) =
                    i.navigate(key, &value, mods.shift, self.canvas_bounds, scale)
                {
                    next = position;
                }
                i.draft.move_to(next, mods.shift);
                w.notify_text_selection_changed(&self.focus);
                cx.notify();
            }
            _ => return,
        }
        w.notify_text_input_changed(&self.focus);
        cx.stop_propagation();
        cx.notify();
    }
    pub(super) fn next_cell(&mut self, back: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            return;
        }
        // A shape has no next cell. Insert a literal tab at the selection
        // while retaining table navigation and the existing Shift+Tab route.
        if !back
            && self
                .inline
                .as_ref()
                .is_some_and(|i| matches!(i.target, joydeck_engine::TextTarget::Shape { .. }))
        {
            self.input_replace(None, "\t", false, None, w, cx);
            return;
        }
        self.end_inline(cx);
        let Some((id, r, c)) = self.cell else { return };
        let Some(e) = &self.editor else { return };
        let Some(s) = e.session.model().slides[self.page].shape(id) else {
            return;
        };
        let ShapeKind::Table(t) = &s.kind else { return };
        let cells: Vec<_> = (0..t.n_rows())
            .flat_map(|r| (0..t.n_cols()).map(move |c| (r, c)))
            .filter(|(r, c)| t.cell(*r, *c).is_some_and(|c| !c.is_covered()))
            .collect();
        let at = cells.iter().position(|p| *p == (r, c)).unwrap_or(0);
        let next = if back {
            at.saturating_sub(1)
        } else {
            (at + 1).min(cells.len().saturating_sub(1))
        };
        if let Some((r, c)) = cells.get(next) {
            self.cell = Some((id, *r, *c));
            self.begin_selected_text(w, cx);
        }
    }
    pub(super) fn paste_grid(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let item = cx.read_from_clipboard();
        if self.inline.is_some() {
            self.paste_text(item, w, cx);
            return;
        }
        if let Some(editor) = &self.editor
            && let Some(result) = canvas_text(
                item.as_ref(),
                self.cell.is_some(),
                editor.session.model(),
                editor.document.read(cx).clipboard_token,
            )
        {
            match result {
                Ok((command, adjusted)) => {
                    let before = Some(editor.session.revision());
                    self.dispatch(command, w, cx);
                    self.show_paste_scope_result(adjusted, before, cx);
                }
                Err(error) => {
                    self.message = error;
                    cx.notify();
                }
            }
            return;
        }
        if let Some(item) = &item
            && let Some(metadata) = item.metadata().filter(|s| s.len() <= 32 * 1024 * 1024)
            && let Ok(ObjectClipboard {
                document,
                mut transfer,
            }) = serde_json::from_str(metadata).or_else(|_| {
                serde_json::from_str(metadata).map(|transfer| ObjectClipboard {
                    document: None,
                    transfer,
                })
            })
        {
            let adjusted =
                clipboard::scope_objects(&mut transfer, self.clipboard_document(document, cx));
            let before = self.editor.as_ref().map(|e| e.session.revision());
            self.dispatch(
                Command::PasteObjects {
                    transfer: Box::new(transfer),
                },
                w,
                cx,
            );
            self.show_paste_scope_result(adjusted, before, cx);
            return;
        }
        if let Some(item) = &item
            && let Some(bytes) = item.entries().iter().find_map(|e| {
                if let ClipboardEntry::Image(image) = e {
                    Some(image.bytes.clone())
                } else {
                    None
                }
            })
        {
            self.paste_image(bytes, cx);
            return;
        }
        if let Some(body) =
            crate::native_clipboard::rich_text(cx.compositor_name(), self.cell.is_some())
        {
            if body.is_empty() {
                self.message = if self.cell.is_some() {
                    self.t("inline.clipboard_hidden_table")
                } else {
                    self.t("inline.clipboard_no_text")
                }
                .into();
                cx.notify();
                return;
            }
            if self.cell.is_none() {
                self.dispatch(clipboard::text_box(body), w, cx);
                return;
            }
        }
        let Some(value) = item.and_then(|i| i.text()) else {
            self.message = self.t("inline.clipboard_empty").into();
            cx.notify();
            return;
        };
        if let Some((_, row, col)) = self.cell {
            self.dispatch(
                Command::Table {
                    action: TableAction::PasteTsv {
                        row,
                        col,
                        text: value,
                    },
                },
                w,
                cx,
            );
        } else {
            self.dispatch(
                Command::InsertText {
                    x: 80.,
                    y: 100.,
                    text: value,
                },
                w,
                cx,
            );
        }
    }
    pub(super) fn clipboard_copy(&mut self, cut: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.composing() {
            return;
        }
        let Some(e) = &self.editor else { return };
        let document = e.document.read(cx).clipboard_token;
        if let Some(i) = &self.inline {
            let text = i.draft.body.text();
            let range = i.draft.selection.clone();
            if range.is_empty() {
                return;
            }
            let a = text::pos(&text, range.start);
            let b = text::pos(&text, range.end);
            let body = ed::slice(&i.draft.body, a, b);
            let item = match text_clipboard::copy(&text[range], body, e.session.model(), document) {
                Ok(item) => item,
                Err(error) => {
                    self.message = error;
                    cx.notify();
                    return;
                }
            };
            cx.write_to_clipboard(item);
            if cut {
                self.input_replace(None, "", false, None, w, cx);
            }
            return;
        }
        if cut && let Some(reason) = self.basic_edit_unavailable(BasicEdit::Delete, cx) {
            self.message = reason.to_string();
            cx.notify();
            return;
        }
        match transfer::capture(e.session.model(), self.page, &e.session.selection().shapes)
            .and_then(|transfer| {
                serde_json::to_string(&ObjectClipboard { document, transfer })
                    .map_err(|e| e.to_string())
            })
            .and_then(|s| {
                if s.len() <= 32 * 1024 * 1024 {
                    Ok(s)
                } else {
                    Err(self.t("inline.clipboard_too_large").into())
                }
            }) {
            Ok(metadata) => {
                if cut {
                    let before = self.editor.as_ref().map(|e| e.session.revision());
                    self.run_basic_edit(BasicEdit::Delete, w, cx);
                    if self.editor.as_ref().map(|e| e.session.revision()) == before {
                        return;
                    }
                }
                cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
                    self.t("inline.object_label").into(),
                    metadata,
                ));
                self.message = if cut {
                    self.t("inline.cut_object")
                } else {
                    self.t("inline.copied_object")
                }
                .into();
            }
            Err(e) => self.message = e,
        }
        cx.notify();
    }
    pub(super) fn copy_grid(&mut self, cx: &mut Context<Self>) {
        let Some(e) = &self.editor else { return };
        let Some(id) = e.session.selection().shapes.first() else {
            return;
        };
        let Some(s) = e.session.model().slides[self.page].shape(*id) else {
            return;
        };
        let value = if let ShapeKind::Table(t) = &s.kind {
            t.rows
                .iter()
                .map(|r| {
                    r.cells
                        .iter()
                        .map(|c| {
                            if c.is_covered() {
                                String::new()
                            } else {
                                c.text.text().replace(['\t', '\n'], " ")
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\t")
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            s.text.as_ref().map(|b| b.text()).unwrap_or_default()
        };
        if value.len() > 65536 {
            self.message = self.t("inline.copy_too_large").into();
        } else {
            cx.write_to_clipboard(ClipboardItem::new_string(value));
            self.message = self.t("inline.copied_tsv").into();
        }
        cx.notify();
    }
}

impl EntityInputHandler for Viewer {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        *actual = None;
        let t = self.inline.as_ref()?.draft.body.text();
        let bytes = text::utf16_range(&t, r.clone())?;
        *actual = Some(r);
        Some(t[bytes].into())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let i = self.inline.as_ref()?;
        Some(UTF16Selection {
            range: text::to_utf16(&i.draft.body.text(), i.draft.selection.clone()),
            reversed: i.draft.reversed,
        })
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = &mut self.inline
            && i.draft.select_utf16(r).is_ok()
        {
            i.affinity = Affinity::Downstream;
            i.desired_inline_x = None;
            w.notify_text_selection_changed(&self.focus);
            cx.notify();
        }
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(
            self.inline
                .as_ref()?
                .draft
                .body
                .text()
                .encode_utf16()
                .count(),
        )
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let i = self.inline.as_ref()?;
        Some(text::to_utf16(
            &i.draft.body.text(),
            i.draft.marked.clone()?,
        ))
    }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.inline.as_ref().filter(|i| i.draft.marked.is_some()) else {
            return;
        };
        let mut draft = i.draft.clone();
        draft.settle();
        self.stage_native_commit(draft, w, cx);
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish_native_commit(w, cx);
        // Pinned GPUI maps a Windows composition reset and a Linux removal of the
        // mark to empty replacement callbacks. Ordinary editor deletes use input_replace.
        if s.is_empty()
            && ((cfg!(target_os = "windows") && r.is_none())
                || (cfg!(target_os = "linux") && r.is_some() && r == self.marked_text_range(w, cx)))
        {
            if self.cancel_composition(cx) {
                w.notify_text_input_changed(&self.focus);
            }
            return;
        }
        if let Some(i) = self.inline.as_ref().filter(|i| i.draft.marked.is_some()) {
            let mut draft = i.draft.clone();
            match draft.replace(r, s, false, None) {
                Ok(()) => self.stage_native_commit(draft, w, cx),
                Err(e) => {
                    self.message = e;
                    cx.notify();
                }
            }
            return;
        }
        self.input_replace(r, s, false, None, w, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        selected: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish_native_commit(w, cx);
        if s.is_empty() {
            if self.cancel_composition(cx) {
                w.notify_text_input_changed(&self.focus);
            }
            return;
        }
        let r = if cfg!(target_os = "macos")
            && let Some(relative) = r.as_ref()
            && let Some(i) = &self.inline
        {
            let Some(absolute) = i.draft.marked_relative_range(relative.clone()) else {
                self.message = self.t("inline.ime_range_oob").into();
                cx.notify();
                return;
            };
            Some(absolute)
        } else {
            r
        };
        self.input_replace(r, s, true, selected, w, cx);
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        canvas: Bounds<Pixels>,
        w: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let i = self.inline.as_ref()?;
        let p = i.placed.as_ref()?;
        let value = i.draft.body.text();
        let r = i
            .draft
            .editable_range(&value, text::utf16_range(&value, r)?);
        let scale = self.scale(w);
        let geo = i.geometry(canvas, scale)?;
        let start = layout_pos(&p.layout, &value, r.start, Affinity::Downstream);
        if !r.is_empty() {
            let end = layout_pos(&p.layout, &value, r.end, Affinity::Upstream);
            if let Some(line) = p
                .layout
                .line_index(start, Affinity::Downstream)
                .and_then(|line| p.layout.lines.get(line))
            {
                let to = if end.para == line.para {
                    end.ch
                } else {
                    line.end
                };
                if let Some((x0, x1)) = line.span(start.ch, to) {
                    return Some(geo.bounds(joydeck_geom::Rect::new(
                        x0,
                        line.top,
                        x1,
                        line.bottom,
                    )));
                }
            }
        }
        let affinity = if r.start == i.draft.cursor() {
            i.affinity
        } else {
            Affinity::Downstream
        };
        Some(geo.bounds(i.caret_rect(start, affinity, scale)?))
    }
    fn selection_bounds_for_range(
        &mut self,
        r: Range<usize>,
        canvas: Bounds<Pixels>,
        w: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let Some(i) = &self.inline else {
            return Vec::new();
        };
        let Some(placed) = &i.placed else {
            return Vec::new();
        };
        let Some(geo) = i.geometry(canvas, self.scale(w)) else {
            return Vec::new();
        };
        let value = i.draft.body.text();
        let Some(r) = text::utf16_range(&value, r) else {
            return Vec::new();
        };
        if r.is_empty() {
            return Vec::new();
        }
        let r = i.draft.editable_range(&value, r);
        let start = layout_pos(&placed.layout, &value, r.start, Affinity::Downstream);
        let end = layout_pos(&placed.layout, &value, r.end, Affinity::Upstream);
        placed
            .layout
            .selection_rects(start, end)
            .into_iter()
            .map(|rect| geo.bounds(rect))
            .collect()
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        w: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let i = self.inline.as_ref()?;
        let canvas = self.canvas_bounds.intersect(&self.page_scroll.bounds());
        let layout = &i.placed.as_ref()?.layout;
        let local = i.geometry(self.canvas_bounds, self.scale(w))?.local(p);
        if !canvas.contains(&p) || !layout.bounds().contains(local) {
            return None;
        }
        let (pos, affinity) = layout.hit_affinity(local);
        let pos = layout.source_position(pos, affinity);
        let value = i.draft.body.text();
        let at = text::byte_pos(&value, (pos.para, pos.ch));
        Some(text::to_utf16(&value, at..at).start)
    }
}
