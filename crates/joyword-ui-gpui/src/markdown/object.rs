//! Focused Markdown object editing. Keep the page and the original reader
//! unchanged while typing. Only the current draft may replace the import.
use super::*;
use gpui::{
    MouseDownEvent,
    component::input::{Enter, Escape, MoveDown, MoveLeft, MoveRight, MoveUp, Position},
};

impl JoyWord {
    pub(crate) fn inline_markdown(&self) -> bool {
        self.markdown.as_ref().is_some_and(|d| d.object.is_some())
    }

    pub(crate) fn open_markdown_object(
        &mut self,
        hit: MarkdownHit,
        right: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dragging = false;
        self.gesture = None;
        if self.markdown.is_some() {
            return;
        }
        let Some(reader) = &mut self.canvas.reader else {
            return;
        };
        let Some((edit, value)) = reader.edit_markdown_object(&hit) else {
            // A rich edit or an unmappable source needs the existing full review.
            self.start_markdown(w, cx);
            return;
        };
        // On keyboard completion leave the document caret after this object.
        let mut after = hit.position.clone();
        after.off += '\u{fffc}'.len_utf8();
        let _ = reader.select_positions(after.clone(), after);
        let caret = initial_cursor(&value, right);
        self.begin_markdown_draft(edit, value, false, Some(hit), w, cx);
        if let Some(d) = &self.markdown {
            d.editor
                .update(cx, |s, cx| s.set_cursor_position(caret, w, cx));
        }
    }

    pub(crate) fn save_markdown_object(
        &mut self,
        save_as: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_markdown(Submit::Save(save_as), w, cx);
    }
    pub(crate) fn close_markdown_object(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.submit_markdown(Submit::Close, w, cx);
    }

    pub(crate) fn inline_status(&self, draft: &Draft) -> String {
        if draft.pending.is_some() {
            return self.shell.tr("正在更新排版…", "Updating layout…").into();
        }
        let kind = if draft.object.as_ref().is_some_and(|h| h.diagram) {
            "Mermaid"
        } else {
            "LaTeX"
        };
        let tip = platform_shortcut(self.shell.tr(
            "点击别处或 Ctrl+Enter 完成 · Esc 取消",
            "Click outside or Ctrl+Enter to finish · Esc to cancel",
        ));
        format!("{kind}   ·   {tip}")
    }

    pub(crate) fn finish_scrolled_markdown(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(hit) = self.markdown.as_ref().and_then(|d| d.object.as_ref()) else {
            return;
        };
        let y =
            self.canvas.top(hit.page, self.shell.zoom) + 18. + f32::from(self.scroll.offset().y);
        let scale = self.canvas.factor(self.shell.zoom);
        if y + (hit.rect.y + hit.rect.h) * scale < 0.
            || y + hit.rect.y * scale > self.canvas.viewport
        {
            self.submit_markdown(Submit::Done, w, cx);
        }
    }

    fn outside_markdown(&mut self, event: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.inline_markdown() {
            return;
        }
        let point = event.position;
        if self
            .viewport_bounds
            .is_some_and(|area| area.contains(&point))
            && let Some((&page, _)) = self.page_bounds.iter().find(|(_, b)| b.contains(&point))
        {
            // Capture the target before reflow. An expanded diagram can later
            // cover the point where the user clicked the next paragraph.
            cx.stop_propagation();
            let action = self
                .on_page(page, point)
                .and_then(|(x, y)| {
                    let hit = self.canvas.reader.as_ref()?.markdown_hit(page, x, y)?;
                    if self.markdown.as_ref()?.object.as_ref()?.position == hit.position {
                        return Some(Submit::Done);
                    }
                    let right = x > hit.rect.x + hit.rect.w * 0.5;
                    Some(Submit::Switch(hit, right))
                })
                .or_else(|| self.hit_position(point).map(Submit::Caret));
            self.submit_markdown(action.unwrap_or(Submit::Done), w, cx);
        } else {
            self.submit_markdown(Submit::Done, w, cx);
            if self.inline_markdown() {
                cx.stop_propagation();
            }
        }
    }

    fn markdown_object_key(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.markdown else { return };
        let Some(hit) = &d.object else { return };
        if d.editor
            .update(cx, |s, cx| s.marked_text_range(w, cx).is_some())
        {
            return;
        }
        let state = d.editor.read(cx);
        let range = state.selected_range();
        match key {
            "escape" => self.finish_markdown(w, cx),
            "done" => self.submit_markdown(Submit::Done, w, cx),
            "enter" if !hit.display => self.submit_markdown(Submit::Done, w, cx),
            "left" | "right" | "up" | "down" if range.is_empty() => {
                let value = state.value();
                let exit = match key {
                    "left" => range.start == 0,
                    "right" => range.end == value.len(),
                    "up" => !value[..range.start].contains('\n'),
                    _ => !value[range.end..].contains('\n'),
                };
                if !exit {
                    return;
                }
                let mut pos = hit.position.clone();
                if matches!(key, "right" | "down") {
                    pos.off += '\u{fffc}'.len_utf8();
                }
                if let Some(r) = self.canvas.reader.as_mut() {
                    let _ = r.select_positions(pos.clone(), pos);
                }
                self.submit_markdown(Submit::Done, w, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(crate) fn markdown_object_editor(
        &self,
        page: usize,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let d = self.markdown.as_ref()?;
        let hit = d.object.as_ref().filter(|h| h.page == page)?;
        let size = self.canvas.reader.as_ref()?.summary.pages.get(page)?;
        let rect = hit.rect;
        let p = self.palette();
        let block = hit.display || d.initial.contains('\n');
        let value = d.editor.read(cx).value();
        let lines = value.lines().take(20).count().max(1) as f32;
        let single_width = (value.chars().take(54).count() as f32 * 8.5 + 58.).max(110.);
        let width = (rect.w * scale + 24.)
            .max(if block { 490. } else { single_width })
            .min((size.width * scale - 12.).max(60.));
        let height = (lines * 21. + 14.)
            .max(if block { 92. } else { 35. })
            .min((self.canvas.viewport * 0.66).clamp(76., 390.));
        let left = if block {
            (rect.x + rect.w * 0.5) * scale - width * 0.5
        } else {
            rect.x * scale - 6.
        };
        let left = left.clamp(6., (size.width * scale - width - 6.).max(6.));
        let top = rect.y * scale - 6.;
        let page_top =
            self.canvas.top(page, self.shell.zoom) + 18. + f32::from(self.scroll.offset().y);
        let visible_start = (6. - page_top).max(0.);
        let visible_end = (self.canvas.viewport - page_top - 6.).min(size.height * scale);
        let top = top.clamp(visible_start, (visible_end - height).max(visible_start));
        let label = if hit.diagram {
            self.shell.tr("Mermaid 图表源码", "Mermaid source")
        } else {
            self.shell.tr("公式源码", "LaTeX source")
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .absolute()
                        .bg(rgb(0xffffff))
                        .left(px(rect.x * scale))
                        .top(px(rect.y * scale))
                        .w(px(rect.w * scale))
                        .h(px(rect.h * scale)),
                )
                .child(
                    div()
                        .absolute()
                        .occlude()
                        .left(px(left))
                        .top(px(top))
                        .w(px(width))
                        .h(px(height))
                        .rounded_md()
                        .shadow_md()
                        .bg(rgb(p.surface))
                        .border_1()
                        .border_color(rgb(p.accent))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .key_context("JoyWordMarkdown")
                        .on_mouse_down_out(cx.listener(Self::outside_markdown))
                        .capture_action(cx.listener(|v, e: &Enter, w, cx| {
                            if !e.shift {
                                v.markdown_object_key(
                                    if e.secondary { "done" } else { "enter" },
                                    w,
                                    cx,
                                );
                            }
                        }))
                        .capture_action(cx.listener(|v, _: &Escape, w, cx| {
                            v.markdown_object_key("escape", w, cx)
                        }))
                        .capture_action(cx.listener(|v, _: &MoveLeft, w, cx| {
                            v.markdown_object_key("left", w, cx)
                        }))
                        .capture_action(cx.listener(|v, _: &MoveRight, w, cx| {
                            v.markdown_object_key("right", w, cx)
                        }))
                        .capture_action(
                            cx.listener(|v, _: &MoveUp, w, cx| v.markdown_object_key("up", w, cx)),
                        )
                        .capture_action(cx.listener(|v, _: &MoveDown, w, cx| {
                            v.markdown_object_key("down", w, cx)
                        }))
                        .child(
                            Editor::new(&d.editor)
                                .appearance(false)
                                .bordered(false)
                                .h(gpui::relative(1.))
                                .aria_label(label),
                        ),
                ),
        )
    }
}

fn initial_cursor(source: &str, right: bool) -> Position {
    if let Some((header, _)) = source.split_once('\n') {
        let marker = header.trim_start();
        if marker.starts_with("```") || marker.starts_with("~~~") || matches!(marker, "$$" | "\\[")
        {
            return Position::new(1, 0);
        }
    }
    let trim = source.trim_start();
    let skip = source.len() - trim.len();
    for (open, close) in [
        ("$$", "$$"),
        ("$`", "`$"),
        ("$", "$"),
        ("\\(", "\\)"),
        ("\\[", "\\]"),
    ] {
        if trim.starts_with(open) {
            let offset = if right {
                trim.lines()
                    .next()
                    .unwrap_or("")
                    .trim_end()
                    .strip_suffix(close)
                    .map_or(open.len(), str::len)
            } else {
                open.len()
            };
            if let Some(prefix) = source.get(..skip + offset) {
                return Position::new(0, prefix.encode_utf16().count() as u32);
            }
        }
    }
    Position::new(0, 0)
}
