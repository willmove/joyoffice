//! Markdown split view. The editor owns its draft and local undo stack. The right
//! pane only borrows a preview scene, never the active document's input bridge.
use super::*;
use gpui::component::input::{Editor, EditorState, InputEvent};
use gpui::{Div, Entity, EntityInputHandler};
use joyword_shell::markdown::{MarkdownEdit, MarkdownHit};
use joyword_shell::reader::Reader;
mod object;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

enum Submit {
    Apply,
    Save(bool),
    Caret(joyword_shell::editing::DocPos),
    Switch(MarkdownHit, bool),
    Close,
    Done,
}

pub(super) struct Draft {
    edit: MarkdownEdit,
    editor: Entity<EditorState>,
    _subscription: gpui::Subscription,
    initial: SharedString,
    rendered: Option<SharedString>,
    review: bool,
    pub(super) save_copy: Option<PathBuf>,
    previous_zoom: u16,
    pub(super) changed: bool,
    object: Option<MarkdownHit>,
    staged: Option<Reader>,
    discard: bool,
    pending: Option<Submit>,
    task: Option<gpui::Task<()>>,
    cancel: Arc<AtomicBool>,
}
impl Draft {
    pub(super) fn busy(&self) -> bool {
        self.task.is_some()
    }
}
impl Drop for Draft {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

impl JoyWord {
    pub(super) fn start_markdown(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.markdown.is_some()
            || self.canvas.loading
            || self.saving
            || self.replace_confirm.is_some()
        {
            return;
        }
        let Some(reader) = &self.canvas.reader else {
            return;
        };
        let (edit, value, review) = match reader.edit_markdown() {
            Ok(v) => v,
            Err(error) => {
                self.shell.notice = Some(error);
                cx.notify();
                return;
            }
        };
        self.begin_markdown_draft(edit, value, review, None, w, cx);
    }

    fn begin_markdown_draft(
        &mut self,
        edit: MarkdownEdit,
        value: String,
        review: bool,
        object: Option<MarkdownHit>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inline = object.is_some();
        let initial = SharedString::from(value);
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(w, cx)
                .language("markdown")
                .line_number(!inline || object.as_ref().is_some_and(|h| h.diagram))
                .soft_wrap(true)
                .searchable(!inline);
            state.set_value(initial.clone(), w, cx);
            state
        });
        let subscription = cx.subscribe_in(&editor, w, |v, editor, event: &InputEvent, w, cx| {
            if !v.markdown.as_ref().is_some_and(|d| d.editor == *editor) {
                return;
            }
            match event {
                InputEvent::Change => v.schedule_markdown(w, cx),
                InputEvent::Blur
                    if v.inline_markdown()
                        && v.markdown.as_ref().is_some_and(|d| d.pending.is_none()) =>
                {
                    v.submit_markdown(Submit::Done, w, cx)
                }
                _ => {}
            }
        });
        editor.update(cx, |s, cx| s.focus(w, cx));
        self.markdown = Some(Draft {
            edit,
            editor,
            initial,
            object,
            staged: None,
            review,
            save_copy: None,
            previous_zoom: self.shell.zoom,
            _subscription: subscription,
            rendered: None,
            changed: false,
            discard: false,
            pending: None,
            task: None,
            cancel: Default::default(),
        });
        self.shell.notice = None;
        self.dragging = false;
        self.gesture = None;
        self.file_page = false;
        self.reveal_input = false;
        if review {
            self.schedule_markdown(w, cx);
        }
        cx.notify();
    }

    fn schedule_markdown(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.markdown.as_mut() else {
            return;
        };
        d.cancel.store(true, Ordering::Release);
        d.cancel = Arc::default();
        let cancel = d.cancel.clone();
        let edit = d.edit.clone();
        d.discard = false;
        d.staged = None;
        d.pending = None;
        d.changed = true;
        self.shell.notice = None;
        d.task = Some(cx.spawn_in(w, async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(260))
                .await;
            let Ok(Some(text)) = view.update(cx, |v, cx| {
                let d = v.markdown.as_mut()?;
                if !Arc::ptr_eq(&d.cancel, &cancel) {
                    return None;
                }
                let value = d.editor.read(cx).value();
                d.changed = value != d.initial;
                Some(value)
            }) else {
                return;
            };
            let source = text.clone();
            let worker = cancel.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    std::thread::Builder::new()
                        .name("joyword-markdown".into())
                        .stack_size(8 * 1024 * 1024)
                        .spawn(move || edit.preview(&source, &worker))
                        .map_err(|e| e.to_string())?
                        .join()
                        .map_err(|_| "Markdown preview failed".to_owned())?
                })
                .await;
            let _ = view.update_in(cx, |v, w, cx| {
                let Some(d) = v.markdown.as_mut() else { return };
                if !Arc::ptr_eq(&d.cancel, &cancel) {
                    return;
                }
                d.task = None;
                let pending = d.pending.take();
                match result {
                    Ok(preview) => {
                        d.rendered = Some(text);
                        if d.object.is_some() {
                            d.staged = Some(preview);
                        } else {
                            v.canvas.preview = Some(preview);
                            v.refresh_markdown_canvas();
                        }
                        if let Some(action) = pending {
                            v.submit_markdown(action, w, cx);
                        }
                    }
                    Err(e) => {
                        d.rendered = None;
                        v.shell.notice = Some(e);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn refresh_markdown_canvas(&mut self) {
        self.canvas.epoch = self.canvas.epoch.saturating_add(1);
        self.canvas.invalidate_scene();
        self.canvas.failed.clear();
    }

    fn finish_markdown(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = self.markdown.take()
            && d.object.is_none()
        {
            self.shell.zoom = d.previous_zoom;
            self.canvas.preview = None;
            self.refresh_markdown_canvas();
        }
        self.format_state = None;
        self.shell.notice = None;
        w.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn cancel_markdown(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.markdown.as_mut() else {
            return;
        };
        d.pending = None;
        if !d.discard && d.editor.read(cx).value() != d.initial {
            d.discard = true;
            cx.notify();
        } else {
            self.finish_markdown(w, cx);
            self.execute("file.keep", w, cx);
        }
    }

    fn submit_markdown(&mut self, action: Submit, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.markdown.as_mut() else {
            return;
        };
        if d.editor
            .update(cx, |s, cx| s.marked_text_range(w, cx).is_some())
        {
            self.shell.notice = Some(
                self.shell
                    .tr("请先完成输入法组合。", "Finish composing text first.")
                    .into(),
            );
            cx.notify();
            return;
        }
        let value = d.editor.read(cx).value();
        if d.review || value != d.initial {
            if d.busy() {
                d.pending = Some(action);
                return;
            }
            if d.rendered.as_ref() != Some(&value) {
                self.schedule_markdown(w, cx);
                if let Some(d) = self.markdown.as_mut() {
                    d.pending = Some(action);
                }
                return;
            }
            let (Some(reader), Some(preview)) = (
                self.canvas.reader.as_mut(),
                d.staged.as_ref().or(self.canvas.preview.as_ref()),
            ) else {
                return;
            };
            if let Err(error) = reader.apply_markdown(&d.edit, preview) {
                self.shell.notice = Some(error);
                cx.notify();
                return;
            }
        }
        let copy = d.save_copy.take();
        if d.object.is_some() && value != d.initial {
            self.refresh_markdown_canvas();
        }
        self.finish_markdown(w, cx);
        match (action, copy) {
            (Submit::Save(false), Some(path)) => self.start_save(path, true, false, w, cx),
            (Submit::Save(save_as), _) => self.save_document(save_as, w, cx),
            (Submit::Apply, _) => self.execute("file.keep", w, cx),
            (Submit::Caret(pos), _) => self.apply_input(w, cx, |r| {
                let pos = r.engine().doc.clamp(&pos);
                r.select_positions(pos.clone(), pos)
            }),
            (Submit::Switch(previous, right), _) => {
                if let Some(hit) = self
                    .canvas
                    .reader
                    .as_ref()
                    .and_then(|r| r.markdown_object(previous.position, previous.page))
                    .filter(|h| {
                        h.diagram == previous.diagram && self.page_bounds.contains_key(&h.page)
                    })
                {
                    self.open_markdown_object(hit, right, w, cx);
                }
            }
            (Submit::Close, _) => self.request_close(w, cx),
            (Submit::Done, _) => {}
        }
    }

    pub(super) fn markdown_workspace(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let size = w.viewport_size();
        let width = f32::from(size.width);
        let source_width = (width * 0.43).min(760.);
        let preview_width = width - source_width;
        self.shell.zoom = ((preview_width - 68.) * 75. / 612.)
            .floor()
            .clamp(20., 150.) as u16;
        let chrome_height = 90.
            + if self.tab_bar_visible {
                joyoffice_ui::DOCUMENT_TAB_BAR_HEIGHT
            } else {
                0.
            };
        self.canvas.viewport = (f32::from(size.height) - chrome_height).max(1.);
        self.prepare_canvas(w, cx);
        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .key_context("JoyWordMarkdown")
            .on_action(cx.listener(|v, _: &SaveDocument, w, cx| {
                v.submit_markdown(Submit::Save(false), w, cx)
            }))
            .on_action(cx.listener(|v, _: &SaveAsDocument, w, cx| {
                v.submit_markdown(Submit::Save(true), w, cx)
            }))
            .when(!self.tabbed, |el| {
                el.on_action(cx.listener(|v, _: &Quit, w, cx| v.request_close(w, cx)))
            });
        let Some(d) = &self.markdown else {
            return root;
        };
        if !self.tabbed {
            let title = self.document_title();
            w.set_window_title(&if d.changed && !title.starts_with('*') {
                format!("* {title}")
            } else {
                title
            });
        }
        let p = self.palette();
        let tr = |zh, en| self.shell.tr(zh, en);
        let mut bar = div()
            .flex()
            .items_center()
            .flex_wrap()
            .px_3()
            .py_2()
            .gap_2()
            .bg(rgb(p.chrome))
            .border_b_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .text_color(rgb(p.accent))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .mr_2()
                    .child("Markdown"),
            );
        for (id, label, snippet) in [
            ("md-inline", tr("行内公式", "Inline math"), "$x^2$"),
            (
                "md-equation",
                tr("公式块", "Equation"),
                "\n\n$$\n\\frac{-b\\pm\\sqrt{b^2-4ac}}{2a}\n$$\n\n",
            ),
            (
                "md-cases",
                tr("分段函数", "Cases"),
                "\n\n$$\nf(x) = \\begin{cases}\nx^2 & x \\ge 0 \\\\\n-x & x < 0\n\\end{cases}\n$$\n\n",
            ),
            (
                "md-graph",
                tr("Mermaid 流程图", "Mermaid flowchart"),
                tr(
                    "\n\n~~~mermaid\nflowchart LR\n    A[开始] --> B{准备好了吗？}\n    B -->|是| C[完成]\n    B -->|否| D[重试]\n~~~\n\n",
                    "\n\n~~~mermaid\nflowchart LR\n    A[Start] --> B{Ready?}\n    B -->|Yes| C[Done]\n    B -->|No| D[Retry]\n~~~\n\n",
                ),
            ),
            (
                "md-sequence",
                tr("时序图", "Sequence"),
                tr(
                    "\n\n~~~mermaid\nsequenceDiagram\n    autonumber\n    用户->>服务: 提交请求\n    alt 校验通过\n        服务-->>用户: 确认\n    else 校验失败\n        服务-->>用户: 请重试\n    end\n~~~\n\n",
                    "\n\n~~~mermaid\nsequenceDiagram\n    autonumber\n    User->>Service: Send request\n    alt Valid\n        Service-->>User: Confirm\n    else Invalid\n        Service-->>User: Retry\n    end\n~~~\n\n",
                ),
            ),
            (
                "md-table",
                tr("表格", "Table"),
                "\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n",
            ),
            ("md-task", tr("任务", "Task"), "\n- [ ] "),
        ] {
            let editor = d.editor.clone();
            bar = bar.child(Button::new(id).small().label(label).on_click(cx.listener(
                move |v, _, w, cx| {
                    editor.update(cx, |s, cx| {
                        s.replace_text_in_range(None, snippet, w, cx);
                        s.focus(w, cx);
                    });
                    v.schedule_markdown(w, cx);
                },
            )));
        }
        bar = bar
            .child(div().flex_1())
            .child(
                Button::new("md-cancel")
                    .small()
                    .label(if d.discard {
                        tr("放弃源码修改", "Discard draft")
                    } else {
                        tr("取消", "Cancel")
                    })
                    .on_click(cx.listener(|v, _, w, cx| v.cancel_markdown(w, cx))),
            )
            .child(
                Button::new("md-apply")
                    .small()
                    .label(tr("应用", "Apply"))
                    .on_click(cx.listener(|v, _, w, cx| v.submit_markdown(Submit::Apply, w, cx))),
            )
            .child(
                Button::new("md-save")
                    .small()
                    .primary()
                    .label(tr("应用并保存", "Apply and save"))
                    .on_click(
                        cx.listener(|v, _, w, cx| v.submit_markdown(Submit::Save(false), w, cx)),
                    ),
            );
        root = root
            .text_size(px(13.))
            .text_color(rgb(p.text))
            .bg(rgb(p.surface))
            .child(bar);
        let message = if d.discard {
            Some(tr(
                "源码尚未应用。再次点击放弃将丢弃本次源码修改。",
                "The draft has unapplied edits. Choose Discard draft to drop them.",
            ))
        } else if let Some(error) = &self.shell.notice {
            Some(error.as_str())
        } else if d.review {
            Some(tr(
                "请核对转换后的源码。Markdown 可能丢失 Word 格式、对象或原始语法。取消可返回原稿，另存为 DOCX。",
                "Review this conversion. Markdown can lose Word formatting, objects or original syntax. Cancel to keep the draft and save as DOCX.",
            ))
        } else {
            None
        };
        if let Some(message) = message {
            root = root.child(
                div()
                    .bg(rgb(p.selected))
                    .px_4()
                    .py_2()
                    .child(message.to_string()),
            );
        }
        root.child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(source_width))
                        .h_full()
                        .flex_shrink_0()
                        .border_r_1()
                        .border_color(rgb(p.border))
                        .child(
                            div()
                                .flex()
                                .h(px(34.))
                                .px_4()
                                .items_center()
                                .text_color(rgb(p.muted))
                                .child(tr("源码", "Source"))
                                .child(div().flex_1())
                                .child(platform_shortcut(tr("Ctrl+F 查找", "Ctrl+F Find"))),
                        )
                        .child(
                            div().flex_1().min_h_0().child(
                                Editor::new(&d.editor)
                                    .appearance(false)
                                    .bordered(false)
                                    .h(gpui::relative(1.))
                                    .aria_label(tr("Markdown 源码", "Markdown source")),
                            ),
                        ),
                )
                .child(self.document_workspace(cx).min_w_0()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use joyword_shell::reader::Reader;

    #[gpui::test]
    fn markdown_body_always_uses_page_caret_even_after_switching_from_mermaid(
        cx: &mut gpui::TestAppContext,
    ) {
        use joyword_shell::editing::{BodyStory, DocPos};
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_document_keys(cx);
        });
        let mut view = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let v = cx.new(|cx| JoyWord::new(w, cx));
            view = Some(v.clone());
            gpui::base::Root::new(v, w, cx)
        });
        let view = view.unwrap();
        let original = "# Heading\n\nText **bold** $a$\n\n- [ ] item\n\n| A | B |\n|---|---|\n| C | D |\n\n```rust\nlet n = 9;\n```\n\n~~~mermaid\nflowchart LR\nA --> B\n~~~\n";
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                let reader =
                    Reader::from_bytes("test.md", original.as_bytes(), &AtomicBool::new(false))
                        .unwrap();
                v.install_input(reader.engine().document_id(), cx);
                v.canvas.reader = Some(reader);
                w.focus(&v.focus, cx);
            });
            w.draw(cx).clear(cx);
        });

        let (points, diagram) = view.read_with(cx, |v, _| {
            let r = v.canvas.reader.as_ref().unwrap();
            let paths = r.engine().doc.para_paths(BodyStory);
            let origin = v.page_bounds[&0].origin;
            let scale = v.canvas.factor(v.shell.zoom);
            let at =
                |x: f32, y: f32| gpui::point(origin.x + px(x * scale), origin.y + px(y * scale));
            let targets = [(0, 2), (1, 1), (2, 5), (6, 0), (7, 2)];
            let points = targets.map(|(i, off)| {
                let pos = DocPos::new(BodyStory, paths[i].clone(), off);
                let c = r.geometry().caret_on(&pos, 0).unwrap();
                (pos, at(c.x + 1., c.top + c.height * 0.5))
            });
            let b = r
                .geometry()
                .object(&DocPos::new(BodyStory, paths[8].clone(), 0), 0)
                .unwrap()
                .bounds();
            (points, at(b.x + b.w * 0.5, b.y + b.h * 0.5))
        });
        for (pos, point) in &points {
            cx.simulate_click(*point, Default::default());
            cx.update(|w, cx| w.draw(cx).clear(cx));
            view.read_with(cx, |v, _| {
                assert!(v.markdown.is_none());
                let r = v.canvas.reader.as_ref().unwrap();
                assert_eq!(r.engine().sel.focus.path, pos.path);
                assert!(!r.is_dirty());
            });
        }
        cx.simulate_click(points[0].1, Default::default());
        cx.simulate_keystrokes("x");
        cx.update(|w, cx| w.draw(cx).clear(cx));
        view.read_with(cx, |v, _| {
            assert!(v.markdown.is_none());
            let r = v.canvas.reader.as_ref().unwrap();
            assert_eq!(r.engine().doc.body[0].as_para().unwrap().text, "Hexading");
            assert!(!r.markdown_requires_review());
        });
        cx.simulate_click(diagram, Default::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        view.read_with(cx, |v, _| {
            assert!(v.inline_markdown());
            assert_eq!(
                v.markdown.as_ref().unwrap().initial.as_ref(),
                "~~~mermaid\nflowchart LR\nA --> B\n~~~"
            );
        });
        cx.simulate_click(points[1].1, Default::default());
        view.read_with(cx, |v, _| {
            assert!(v.markdown.is_none());
            let r = v.canvas.reader.as_ref().unwrap();
            assert_eq!(r.engine().sel.focus.path, points[1].0.path);
            assert_eq!(
                r.edit_markdown().unwrap().1,
                original.replace("Heading", "Hexading")
            );
        });
    }

    #[gpui::test]
    fn markdown_click_edit_and_leave_switches_only_the_target(cx: &mut gpui::TestAppContext) {
        use joyword_shell::editing::{BodyStory, DocPos};
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_document_keys(cx);
        });
        let mut view = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let v = cx.new(|cx| JoyWord::new(w, cx));
            view = Some(v.clone());
            gpui::base::Root::new(v, w, cx)
        });
        let view = view.unwrap();
        let original = "A $x^2$ and $x^2$.\n\n~~~mermaid\nflowchart LR\nA --> B\n~~~\n";
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                let reader =
                    Reader::from_bytes("test.md", original.as_bytes(), &AtomicBool::new(false))
                        .unwrap();
                v.install_input(reader.engine().document_id(), cx);
                v.canvas.reader = Some(reader);
                w.focus(&v.focus, cx);
            });
            w.draw(cx).clear(cx);
        });
        let (math, diagram) = view.read_with(cx, |v, _| {
            let reader = v.canvas.reader.as_ref().unwrap();
            let doc = &reader.engine().doc;
            let paths = doc.para_paths(BodyStory);
            let pos = |i: usize, k: usize| DocPos {
                story: BodyStory,
                path: paths[i].clone(),
                off: doc.para(BodyStory, &paths[i]).unwrap().object_offsets()[k],
            };
            let b = reader.geometry().equation_box(&pos(0, 1), 0).unwrap();
            let g = reader.geometry().object(&pos(1, 0), 0).unwrap().bounds();
            let origin = v.page_bounds[&0].origin;
            let scale = v.canvas.factor(v.shell.zoom);
            let at =
                |x: f32, y: f32| gpui::point(origin.x + px(x * scale), origin.y + px(y * scale));
            (
                at(b.x + b.math.width * 0.75, b.base),
                at(g.x + g.w * 0.5, g.y + g.h * 0.5),
            )
        });
        cx.simulate_click(math, Default::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            view.update(cx, |v, cx| {
                let draft = v.markdown.as_ref().unwrap();
                assert_eq!(draft.initial.as_ref(), "$x^2$");
                draft.editor.update(cx, |s, cx| {
                    assert_eq!(s.cursor(), 4);
                    s.select_all(w, cx);
                    s.replace_text_in_range(None, "$x^3$", w, cx);
                });
            });
        });
        cx.simulate_click(diagram, Default::default());
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        view.read_with(cx, |v, _| {
            let draft = v.markdown.as_ref().unwrap();
            assert_eq!(
                draft.initial.as_ref(),
                "~~~mermaid\nflowchart LR\nA --> B\n~~~"
            );
            let r = v.canvas.reader.as_ref().unwrap();
            assert_eq!(
                r.edit_markdown().unwrap().1,
                original.replace("and $x^2$", "and $x^3$")
            );
            assert_eq!(r.engine().undo_depth(), 1);
        });
        cx.simulate_keystrokes("escape");
        view.read_with(cx, |v, _| assert!(v.markdown.is_none()));
        cx.simulate_click(math, Default::default());
        cx.simulate_keystrokes("enter");
        view.read_with(cx, |v, _| {
            assert!(v.markdown.is_none());
            let session = v.canvas.reader.as_ref().unwrap().engine();
            assert_eq!(session.undo_depth(), 1);
            assert_eq!(session.sel.focus.off, "A \u{fffc} and \u{fffc}".len());
        });

        // The source editor consumes arrows within the formula. At its boundary
        // return the caret to the matching side of the object in body text.
        cx.simulate_click(math, Default::default());
        cx.simulate_keystrokes("right right");
        view.read_with(cx, |v, _| {
            assert!(v.markdown.is_none());
            assert_eq!(
                v.canvas.reader.as_ref().unwrap().engine().sel.focus.off,
                "A \u{fffc} and \u{fffc}".len()
            );
        });
    }

    #[gpui::test]
    fn markdown_review_respects_save_as_and_cancel(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(JoyWord::new);
        let path = PathBuf::from("test-copy.md");
        view.update_in(cx, |v, w, cx| {
            let mut reader =
                Reader::from_bytes("test.md", b"# Original", &AtomicBool::new(false)).unwrap();
            reader.replace_text(None, "My ").unwrap();
            assert!(!reader.markdown_requires_review());
            reader
                .edit_command("select.all", &serde_json::json!({}))
                .unwrap();
            reader
                .edit_command("format.underline", &serde_json::json!({}))
                .unwrap();
            v.install_input(reader.engine().document_id(), cx);
            v.canvas.reader = Some(reader);
            v.start_save(path.clone(), true, false, w, cx);
            let draft = v.markdown.as_ref().unwrap();
            assert!(draft.review);
            assert_eq!(draft.save_copy.as_ref(), Some(&path));
            v.cancel_markdown(w, cx);
            assert!(v.markdown.is_none());
            assert!(v.canvas.reader.as_ref().unwrap().is_dirty());
            v.request_close(w, cx);
            v.save_document(false, w, cx);
            assert!(v.markdown.as_ref().unwrap().review);
            assert!(v.close_pending);
            v.cancel_markdown(w, cx);
            assert!(!v.confirm_discard && !v.close_pending);
        });
    }

    #[gpui::test]
    fn markdown_draft_preview_apply_undo_and_cancel(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_document_keys(cx);
        });
        let (view, cx) = cx.add_window_view(JoyWord::new);
        view.update_in(cx, |v, w, cx| {
            let reader =
                Reader::from_bytes("test.md", b"# Original", &AtomicBool::new(false)).unwrap();
            v.install_input(reader.engine().document_id(), cx);
            v.canvas.reader = Some(reader);
            v.start_markdown(w, cx);
            let d = v.markdown.as_ref().unwrap();
            d.editor.update(cx, |s, cx| {
                s.select_all(w, cx);
                s.replace_text_in_range(None, "# Edit", w, cx);
                s.replace_text_in_range(None, "ed\n\n$x^2$", w, cx);
            });
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        view.update_in(cx, |v, w, cx| {
            assert_eq!(v.canvas.reader.as_ref().unwrap().body_text(), "Original");
            assert!(
                v.canvas
                    .preview
                    .as_ref()
                    .unwrap()
                    .body_text()
                    .contains("Edited")
            );
            v.submit_markdown(Submit::Apply, w, cx);
            assert!(v.markdown.is_none());
            assert!(v.canvas.preview.is_none());
            assert!(v.canvas.reader.as_ref().unwrap().is_dirty());
            v.engine_command("edit.undo", &serde_json::json!({}), w, cx);
            assert_eq!(v.canvas.reader.as_ref().unwrap().body_text(), "Original");
            v.start_markdown(w, cx);
            v.markdown
                .as_ref()
                .unwrap()
                .editor
                .update(cx, |s, cx| s.replace_text_in_range(None, "more", w, cx));
            v.request_close(w, cx);
            assert!(v.markdown.as_ref().unwrap().discard);
            v.cancel_markdown(w, cx);
            assert!(v.markdown.is_none());
            assert_eq!(v.canvas.reader.as_ref().unwrap().body_text(), "Original");
        });
    }
}
