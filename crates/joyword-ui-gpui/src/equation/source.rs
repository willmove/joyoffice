//! LaTeX is a draft until Apply. A fresh render replaces the previous preview.
use super::*;
use gpui::component::{
    WindowExt,
    input::{InputEvent, Textarea, TextareaState},
};
use gpui::{Corners, EntityInputHandler, Focusable, ObjectFit, RenderImage, Task, canvas};
use joyword_shell::equation::preview_latex;
use std::{sync::Arc, time::Duration};

#[derive(Default)]
struct Preview {
    task: Option<Task<()>>,
    image: Option<Arc<RenderImage>>,
    error: Option<String>,
}

impl Preview {
    fn request(&mut self, source: String, display: bool, cx: &mut Context<Self>) {
        if let Some(old) = self.image.take() {
            cx.drop_image(old, None);
        }
        self.error = None;
        self.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(130))
                .await;
            let result = cx
                .background_executor()
                .spawn(async move {
                    let mut raster = preview_latex(&source, display)?;
                    for px in raster.pixels.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                    }
                    let buffer =
                        image::RgbaImage::from_raw(raster.width, raster.height, raster.pixels)
                            .ok_or("Invalid preview buffer")?;
                    Ok::<_, String>(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
                })
                .await;
            let _ = this.update(cx, |preview, cx| {
                match result {
                    Ok(image) => preview.image = Some(image),
                    Err(e) => preview.error = Some(e),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut panel = div()
            .w_full()
            .h(px(128.))
            .bg(rgb(0xffffff))
            .rounded_md()
            .border_1()
            .border_color(rgb(0xd2dbea))
            .p_2()
            .flex()
            .items_center()
            .justify_center();
        if let Some(image) = self.image.clone() {
            panel = panel.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), w, _| {
                        let dest = ObjectFit::Contain.get_bounds(bounds, image.size(0));
                        let _ = w.paint_image(bounds, dest, Corners::default(), image, 0, false);
                    },
                )
                .size_full(),
            );
        } else if let Some(error) = &self.error {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgb(0xb42318))
                    .child(error.clone()),
            );
        } else {
            panel = panel.child(div().text_color(rgb(0x567192)).child("…"));
        }
        panel
    }
}

impl JoyWord {
    pub(crate) fn latex_dialog(&mut self, edit: bool, w: &mut Window, cx: &mut Context<Self>) {
        let cmd = if edit {
            "equation.set"
        } else {
            "insert.equation"
        };
        if !self.format_ready(cmd) {
            return;
        }
        let Some(reader) = self.canvas.reader.as_mut() else {
            return;
        };
        let (initial, display) = if edit {
            let Ok(info) = reader.execute("equation.get", &json!({})) else {
                return;
            };
            (
                info["latex"].as_str().unwrap_or_default().to_owned(),
                info["display"].as_bool().unwrap_or(false),
            )
        } else {
            let pos = &reader.engine().sel.focus;
            let standalone = reader
                .engine()
                .doc
                .para_at(pos)
                .is_some_and(|p| p.text.trim().is_empty());
            (String::from(r"\frac{a}{b}"), standalone)
        };
        let target = self.ribbon_target();
        let tr = |zh, en| self.shell.tr(zh, en);
        let title = if edit {
            tr("编辑 LaTeX 公式", "Edit LaTeX Equation")
        } else {
            tr("插入 LaTeX 公式", "Insert LaTeX Equation")
        };
        let hint = tr(
            "输入公式内容，无需 $ 分隔符。修改源码会重建公式，部分格式可能改变。",
            "Omit $ delimiters. Changing the source rebuilds the equation and may change formatting.",
        );
        let apply = tr("应用", "Apply");
        let cancel = tr("取消", "Cancel");
        let label = tr("实时预览", "Live preview");
        let input = cx.new(|cx| {
            let mut s = TextareaState::new(w, cx).auto_grow(3, 6);
            s.set_value(initial, w, cx);
            s
        });
        let focus = input.focus_handle(cx);
        let error = cx.new(|_| String::new());
        let preview = cx.new(|cx| {
            let error = error.clone();
            let mut state = Preview::default();
            cx.on_release(|v: &mut Preview, cx| {
                if let Some(old) = v.image.take() {
                    cx.drop_image(old, None);
                }
            })
            .detach();
            cx.subscribe(
                &input,
                move |v: &mut Preview, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        if !error.read(cx).is_empty() {
                            error.update(cx, |msg, cx| {
                                msg.clear();
                                cx.notify();
                            });
                        }
                        v.request(input.read(cx).value().to_string(), display, cx);
                    }
                },
            )
            .detach();
            state.request(input.read(cx).value().to_string(), display, cx);
            state
        });
        let owner = cx.weak_entity();
        w.open_dialog(cx, move |dialog, w, cx| {
            let (owner, close, cancel_owner) = (owner.clone(), owner.clone(), owner.clone());
            let target = target.clone();
            let field = input.clone();
            let message = error.clone();
            let submit = Button::new("math-apply-source")
                .primary()
                .label(apply)
                .on_click(move |_, w, cx| {
                    if field.update(cx, |s, cx| s.marked_text_range(w, cx).is_some()) {
                        return;
                    }
                    let source = field.read(cx).value().to_string();
                    let _ = owner.update(cx, |v, cx| {
                        let mut result = Err("文档或选区已变化，请重新打开 / Reopen the editor after a selection change".to_string());
                        if target == v.ribbon_target() && v.format_ready(cmd) {
                            v.apply_input(w, cx, |r| {
                                result = r.apply_latex(edit, &source);
                                result.clone()
                            });
                        }
                        match result {
                            Ok(()) => {
                                w.close_dialog(cx);
                                w.focus(&v.focus, cx);
                            }
                            Err(e) => message.update(cx, |msg, cx| {
                                *msg = e;
                                cx.notify();
                            }),
                        }
                    });
                });
            let dismiss = Button::new("math-cancel")
                .ghost()
                .label(cancel)
                .on_click(move |_, w, cx| {
                    w.close_dialog(cx);
                    let _ = cancel_owner.update(cx, |v, cx| w.focus(&v.focus, cx));
                });
            let body = div()
                .id("math-source-body")
                .max_h(px((f32::from(w.viewport_size().height) - 182.).max(120.)))
                .overflow_y_scroll()
                .flex().flex_col().gap_2().text_sm()
                .child(hint)
                .child(Textarea::new(&input).h(px(104.)).aria_label(title))
                .child(label)
                .child(preview.clone())
                .child(div().text_color(rgb(0xc42b1c)).child(error.read(cx).clone()));
            dialog.title(title)
                .width(px((f32::from(w.viewport_size().width) - 48.).min(620.)))
                .child(body)
                .on_close(move |_, w, cx| {
                    let _ = close.update(cx, |v, cx| w.focus(&v.focus, cx));
                })
                .child(div().flex().justify_end().gap_2()
                    .child(dismiss)
                    .child(div().debug_selector(|| "math-apply".into()).child(submit)))
        });
        focus.focus(w, cx);
    }
}
