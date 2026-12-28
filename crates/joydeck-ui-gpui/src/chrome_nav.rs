//! Slide navigation, placeholder affordances and the persistent speaker notes pane.
use super::notes_resize::{NOTES_HANDLE_HEIGHT, NotesDrag, textarea_height};
use super::*;
use gpui_kit::component::{button::ButtonVariants, input::InputEvent};
use joydeck_engine::{Command, TextTarget};

const DEFAULT_EXTENSION: &str = "pptx";

// Placeholder buttons are drawn after the scene and consume clicks across their
// entire frame. Let the canvas's normal back-to-front hit test handle an empty
// placeholder that sits behind a chart, including its still-exposed area.
fn visible_prompts<'a>(
    ctx: &joydeck_model::resolve::Ctx<'_>,
    shapes: &'a [joydeck_model::Shape],
    selected: &[joydeck_model::ShapeId],
) -> Vec<(&'a joydeck_model::Shape, joydeck_model::Xfrm)> {
    use joydeck_model::{ShapeKind, resolve};
    let mut charts = Vec::new();
    let mut prompts = Vec::new();
    for shape in shapes.iter().rev().filter(|s| !s.hidden) {
        if matches!(shape.kind, ShapeKind::Chart(_)) {
            charts.push(resolve::xfrm(ctx, shape).bounds());
        } else if shape.ph.is_some()
            && shape.text.as_ref().is_some_and(|t| t.text().is_empty())
            && !selected.contains(&shape.id)
        {
            let frame = resolve::xfrm(ctx, shape);
            let bounds = frame.rect();
            if !charts
                .iter()
                .any(|chart| bounds.intersect(*chart).area() > 0.0)
            {
                prompts.push((shape, frame));
            }
        }
    }
    prompts.reverse();
    prompts
}

fn save_as_name_for(source: Option<&std::path::Path>, locale: joyoffice_ui::UiLocale) -> String {
    let name = source
        .and_then(std::path::Path::file_stem)
        .map(|stem| {
            let stem = stem.to_string_lossy();
            crate::l10n::tf(locale, "app.save_copy_suffix", &[("stem", &stem)])
        })
        .unwrap_or_else(|| crate::l10n::t(locale, "app.default_save_stem").into());
    if cfg!(target_os = "macos") {
        // AppKit can keep an extension from the suggestion outside the editable stem.
        // Apply the default extension after the panel returns.
        name.replace('.', "．")
    } else {
        format!("{name}.{DEFAULT_EXTENSION}")
    }
}

impl Viewer {
    pub(super) fn rail_width(&self, w: &Window) -> f32 {
        if f32::from(w.viewport_size().width) < 1100. {
            180.
        } else {
            236.
        }
    }
    pub(super) fn slide_rail(&self, w: &Window, count: usize, cx: &mut Context<Self>) -> Div {
        let palette = self.palette();
        let rail = self.rail_width(w);
        let width = rail - 42.;
        let height = self
            .deck
            .as_ref()
            .map_or(width * 9. / 16., |d| {
                width * d.info.height_pt as f32 / d.info.width_pt as f32
            })
            .clamp(48., 200.);
        div()
            .w(px(rail))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(rgb(palette.border))
            .child(
                uniform_list(
                    "slide-list",
                    count,
                    cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                        s.request_thumbnails(range.clone(), cx);
                        range
                            .map(|page| {
                                let title = s
                                    .deck
                                    .as_ref()
                                    .map(|d| d.info.slides[page].title.clone())
                                    .unwrap_or_default();
                                let (hidden, has_transition) = s
                                    .editor
                                    .as_ref()
                                    .and_then(|e| e.session.model().slides.get(page))
                                    .map_or((false, false), |sl| {
                                        (
                                            sl.hidden,
                                            sl.transition
                                                .as_ref()
                                                .is_some_and(|t| t.kind != "none"),
                                        )
                                    });
                                let menu_view = cx.entity().downgrade();
                                div()
                                    .id(("rail-slide", page))
                                    .on_drag(s.slide_drag(page, cx), |drag, _, _, cx| {
                                        cx.new(|_| organize_ui::SlideDragPreview(drag.slides.len()))
                                    })
                                    .on_drop(cx.listener(
                                        move |s, drag: &organize_ui::SlideDrag, w, cx| {
                                            s.drop_slides(drag, Some(page), w, cx)
                                        },
                                    ))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |s, _, w, cx| {
                                            s.select_slide_for_context(page, w, cx)
                                        }),
                                    )
                                    .h(px(height + 28.))
                                    .pt_3()
                                    .pr_2()
                                    .flex()
                                    .items_start()
                                    .child(
                                        div()
                                            .w(px(25.))
                                            .pt_1()
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .gap(px(2.))
                                            .text_size(px(11.))
                                            .text_color(rgb(if s.page == page {
                                                palette.accent
                                            } else {
                                                palette.muted
                                            }))
                                            .child(
                                                div()
                                                    .when(hidden, |d| d.line_through().opacity(0.6))
                                                    .child(format!("{}", page + 1)),
                                            )
                                            .when(has_transition, |d| {
                                                d.child(
                                                    div()
                                                        .text_size(px(9.))
                                                        .text_color(rgb(palette.accent))
                                                        .child("★"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .rounded(px(5.))
                                            .when(hidden, |d| d.opacity(0.55))
                                            .border(px(if s.page == page { 2. } else { 1. }))
                                            .border_color(rgb(if s.slide_selected(page) {
                                                palette.accent
                                            } else {
                                                palette.border
                                            }))
                                            .child(
                                                Button::new(("slide", page))
                                                    .ghost()
                                                    .p_0()
                                                    .w(px(width + 6.))
                                                    .h(px(height + 6.))
                                                    .rounded(px(5.))
                                                    .border_0()
                                                    .accessibility_label(s.tf(
                                                        "nav.slide_aria",
                                                        &[
                                                            ("num", &(page + 1).to_string()),
                                                            ("title", &title),
                                                        ],
                                                    ))
                                                    .tooltip(title)
                                                    .child(
                                                        div()
                                                            .w(px(width))
                                                            .h(px(height))
                                                            .bg(rgb(0xffffff))
                                                            .overflow_hidden()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .children(s.thumbnails.get(&page).map(
                                                                |i| {
                                                                    img(i.clone())
                                                                        .w_full()
                                                                        .h_full()
                                                                        .object_fit(
                                                                            ObjectFit::Contain,
                                                                        )
                                                                },
                                                            )),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |s, event, w, cx| {
                                                            s.select_slide(page, event, w, cx)
                                                        },
                                                    )),
                                            ),
                                    )
                                    .context_menu(move |menu, w, cx| {
                                        Viewer::build_slide_context_menu(
                                            menu_view.clone(),
                                            page,
                                            menu,
                                            w,
                                            cx,
                                        )
                                    })
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.scroll)
                .h_full(),
            )
    }
    pub(super) fn slide_sorter(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette();
        let count = self.deck.as_ref().map_or(0, |d| d.info.slides.len());
        div()
            .id("slide-sorter")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_6()
            .bg(rgb(p.canvas))
            .child(
                uniform_list(
                    "sorter-list",
                    count.div_ceil(3),
                    cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                        let start = range.start * 3;
                        let end = (range.end * 3).min(count);
                        s.request_thumbnails(start..end, cx);
                        range
                            .map(|r| {
                                let mut row = div().w_full().h(px(205.)).flex().gap_6();
                                let row_end = ((r + 1) * 3).min(count);
                                for page in r * 3..row_end {
                                    let menu_view = cx.entity().downgrade();
                                    row = row.child(
                                        div()
                                            .id(("sorter-drag", page))
                                            .on_drag(s.slide_drag(page, cx), |drag, _, _, cx| {
                                                cx.new(|_| {
                                                    organize_ui::SlideDragPreview(drag.slides.len())
                                                })
                                            })
                                            .on_drop(cx.listener(
                                                move |s, drag: &organize_ui::SlideDrag, w, cx| {
                                                    s.drop_slides(drag, Some(page), w, cx)
                                                },
                                            ))
                                            .on_mouse_down(
                                                MouseButton::Right,
                                                cx.listener(move |s, _, w, cx| {
                                                    s.select_slide_for_context(page, w, cx)
                                                }),
                                            )
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                Button::new(("sorter-slide", page))
                                                    .ghost()
                                                    .p_1()
                                                    .h(px(165.))
                                                    .w_full()
                                                    .border_2()
                                                    .border_color(rgb(if s.slide_selected(page) {
                                                        p.accent
                                                    } else {
                                                        p.border
                                                    }))
                                                    .accessibility_label(s.tf(
                                                        "nav.open_slide_aria",
                                                        &[("num", &(page + 1).to_string())],
                                                    ))
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .h_full()
                                                            .bg(rgb(0xffffff))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .children(s.thumbnails.get(&page).map(
                                                                |i| {
                                                                    img(i.clone())
                                                                        .max_w_full()
                                                                        .max_h_full()
                                                                        .object_fit(
                                                                            ObjectFit::Contain,
                                                                        )
                                                                },
                                                            )),
                                                    )
                                                    .on_click(cx.listener(
                                                        move |s, event, w, cx| {
                                                            s.select_slide(page, event, w, cx)
                                                        },
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .child(format!("{}", page + 1)),
                                            )
                                            .context_menu(move |menu, w, cx| {
                                                Viewer::build_slide_context_menu(
                                                    menu_view.clone(),
                                                    page,
                                                    menu,
                                                    w,
                                                    cx,
                                                )
                                            }),
                                    );
                                }
                                for _ in row_end..(r + 1) * 3 {
                                    row = row.child(div().flex_1().min_w_0());
                                }
                                row
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .h_full(),
            )
            .into_any_element()
    }
    pub(super) fn placeholder_overlays(
        &self,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(e) = &self.editor else { return vec![] };
        let p = e.session.model();
        let slide = &p.slides[self.page];
        let Some(ctx) = joydeck_model::resolve::Ctx::for_slide(p, slide) else {
            return vec![];
        };
        visible_prompts(&ctx, &slide.shapes, &e.session.selection().shapes)
            .into_iter()
            .map(|(s, b)| {
                let id = s.id;
                let title = s.ph.as_ref().is_some_and(|p| {
                    matches!(
                        p.kind,
                        joydeck_model::PhType::Title | joydeck_model::PhType::CtrTitle
                    )
                });
                let label = if title {
                    self.t("nav.placeholder_title")
                } else if s
                    .ph
                    .as_ref()
                    .is_some_and(|p| p.kind == joydeck_model::PhType::SubTitle)
                {
                    self.t("nav.placeholder_subtitle")
                } else {
                    self.t("nav.placeholder_body")
                };
                Button::new(("placeholder", id.0))
                    .ghost()
                    .absolute()
                    .left(px(b.x as f32 * scale))
                    .top(px(b.y as f32 * scale))
                    .w(px(b.w as f32 * scale))
                    .h(px(b.h as f32 * scale))
                    .rounded_none()
                    .border_1()
                    .border_color(rgb(0xdddddd))
                    .accessibility_label(label)
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0x5c5c5c))
                            .text_size(px(if title { 44. } else { 24. } * scale))
                            .child(label),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if let Some(e) = &mut s.editor {
                            let _ = e.session.select(s.page, vec![id]);
                        }
                        s.begin_selected_text(w, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }
    pub(super) fn notes_pane(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let height = self.notes_height;
        div()
            .h(px(height))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(p.chrome))
            .child(
                // The divider strip is the hover target for the resize cursor and the drag origin.
                div()
                    .id("notes-resize-handle")
                    .relative()
                    .h(px(NOTES_HANDLE_HEIGHT))
                    .w_full()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(rgb(p.border))
                    .cursor_row_resize()
                    .aria_label(self.t("nav.notes_resize_aria"))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, event: &MouseDownEvent, _, cx| {
                            s.begin_notes_drag(f32::from(event.position.y), cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        canvas(|_, _, _| (), {
                            let paint =
                                cx.processor(|s, bounds, w, cx| s.sync_notes_cursor(bounds, w, cx));
                            move |bounds, _, w, cx| paint(bounds, w, cx)
                        })
                        .absolute()
                        .size_full(),
                    ),
            )
            .child(
                div().flex_1().min_h_0().px_2().pt_1().child(
                    Textarea::new(&self.notes_input)
                        .appearance(false)
                        .bordered(false)
                        .h(px(textarea_height(height)))
                        .w_full()
                        .aria_label(self.t("nav.speaker_notes_aria"))
                        .accessibility_id("speaker-notes"),
                ),
            )
    }
    pub(super) fn begin_notes_drag(&mut self, pointer_y: f32, cx: &mut Context<Self>) {
        if !self.notes_visible {
            return;
        }
        self.notes_drag = Some(NotesDrag::start(pointer_y, self.notes_height));
        cx.notify();
    }
    pub(super) fn notes_pointer_move(
        &mut self,
        event: &MouseMoveEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.notes_drag else {
            return;
        };
        if !event.dragging() || !self.notes_visible || !w.is_window_active() {
            self.notes_drag = None;
            cx.notify();
            return;
        }
        cx.stop_propagation();
        let height = drag.height_at(
            f32::from(event.position.y),
            f32::from(w.viewport_size().height),
        );
        if height != self.notes_height {
            self.notes_height = height;
            cx.notify();
        }
    }
    pub(super) fn notes_pointer_up(
        &mut self,
        _: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.notes_drag.take().is_some() {
            cx.notify();
        }
    }
    pub(super) fn capture_notes_gesture(&self, w: &mut Window, cx: &mut Context<Self>) {
        // Window capture phase runs even when the pointer leaves the divider or the window.
        let move_listener = cx.listener(Self::notes_pointer_move);
        w.on_mouse_event(move |event: &MouseMoveEvent, phase, w, cx| {
            if phase == DispatchPhase::Capture {
                move_listener(event, w, cx);
            }
        });
        let up_listener = cx.listener(Self::notes_pointer_up);
        w.on_mouse_event(move |event: &MouseUpEvent, phase, w, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                up_listener(event, w, cx);
            }
        });
    }
    pub(super) fn sync_notes_cursor(
        &mut self,
        bounds: Bounds<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dragging = self.notes_drag.is_some();
        if dragging {
            w.set_window_cursor_style(CursorStyle::ResizeRow);
        }
        #[cfg(target_os = "windows")]
        super::notes_resize::windows_cursor::sync(bounds, dragging, w, cx);
        #[cfg(not(target_os = "windows"))]
        let _ = (bounds, cx);
    }
    pub(super) fn install_notes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.notes_subscription =
            Some(
                cx.subscribe_in(&self.notes_input, w, |s, _, event: &InputEvent, w, cx| {
                    if !s.notes_syncing && matches!(event, InputEvent::Change | InputEvent::Blur) {
                        s.commit_notes(w, cx);
                    }
                }),
            );
    }
    pub(super) fn sync_notes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self
            .notes_input
            .update(cx, |s, cx| s.marked_text_range(w, cx).is_some())
        {
            return;
        }
        let loaded = self
            .editor
            .as_ref()
            .and_then(|e| e.session.model().slides.get(self.page))
            .map(|slide| (self.generation, slide.id, slide.notes.text()));
        if self.notes_loaded == loaded && self.notes_input.read(cx).focus_handle(cx).is_focused(w) {
            return;
        }
        let value = loaded
            .as_ref()
            .map(|(_, _, value)| value.as_str())
            .unwrap_or_default();
        if self.notes_input.read(cx).value().as_ref() != value {
            self.notes_syncing = true;
            self.notes_input
                .update(cx, |i, cx| i.set_value(value, w, cx));
            self.notes_syncing = false;
        }
        self.notes_loaded = loaded;
    }
    pub(super) fn commit_notes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.notes_syncing
            || self
                .notes_input
                .update(cx, |s, cx| s.marked_text_range(w, cx).is_some())
        {
            return;
        }
        let Some(e) = &self.editor else { return };
        let value = self.notes_input.read(cx).value().to_string();
        let Some(slide) = e.session.model().slides.get(self.page) else {
            return;
        };
        let previous = slide.notes.text();
        if value == previous {
            return;
        }
        if self
            .notes_loaded
            .as_ref()
            .is_none_or(|(generation, page, original)| {
                *generation != self.generation || *page != slide.id || *original != previous
            })
        {
            self.sync_notes(w, cx);
            return;
        }
        let mut body = slide.notes.clone();
        let end = previous.len();
        if let Err(error) = joydeck_engine::text::replace(&mut body, 0..end, &value) {
            self.message = error;
            return;
        }
        self.dispatch(
            Command::SetText {
                target: TextTarget::Notes,
                body: Box::new(body),
            },
            w,
            cx,
        );
        self.sync_notes(w, cx);
    }
    pub(super) fn save_as(&mut self, _: &SaveAs, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(reason) = self.save_unavailable() {
            self.message = reason.into();
            cx.notify();
            return;
        }
        self.commit_notes(w, cx);
        self.end_inline(cx);
        let base = self
            .source
            .as_ref()
            .and_then(|p| p.parent())
            .unwrap_or_else(|| std::path::Path::new("."));
        let name = save_as_name_for(self.source.as_deref(), self.locale);
        let rx = joyoffice_ui::prompt_for_document_path(
            w,
            cx,
            base,
            &name,
            (self.t("app.save_pptx"), DEFAULT_EXTENSION),
            &[(self.t("app.save_joydeck"), "joydeck")],
        );
        let window = w.window_handle();
        let generation = self.generation;
        let read_request = self.read_request;
        let revision = self.editor.as_ref().map(|e| e.session.revision());
        self.save_picker_generation = Some(generation);
        self.message = self.t("save.pick_location").into();
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = rx.await;
            let _ = window.update(cx, |_, w, cx| {
                let _ = view.update(cx, |s, cx| {
                    if s.save_picker_generation != Some(generation) {
                        return;
                    }
                    s.save_picker_generation = None;
                    cx.notify();
                    if s.generation != generation || s.read_request != read_request {
                        return;
                    }
                    match result {
                        Ok(Some(path))
                            if s.editor.as_ref().map(|e| e.session.revision()) == revision =>
                        {
                            s.save_input.update(cx, |i, cx| {
                                i.set_value(path.to_string_lossy().to_string(), w, cx)
                            });
                            s.save_to(Some(path), w, cx);
                            s.backstage = false;
                            return;
                        }
                        Ok(Some(_)) => s.message = s.t("save.doc_changed_resave").into(),
                        Ok(None) => {}
                        Err(_) => s.message = s.t("save.dialog_open_failed").into(),
                    }
                    let was_closing = s.close_after_save;
                    s.close_after_save = false;
                    s.pending_replace = None;
                    if s.tabbed && was_closing {
                        cx.emit(tabs::TabRequest::CloseCancelled);
                    }
                });
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_EXTENSION, save_as_name_for, visible_prompts};
    use joyoffice_ui::UiLocale;
    use std::path::Path;

    #[test]
    fn foreground_chart_hides_only_overlapping_empty_prompts() -> Result<(), String> {
        use joydeck_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm, resolve};
        let p = Presentation::default();
        let slide = &p.slides[0];
        let ctx = resolve::Ctx::for_slide(&p, slide).ok_or("layout")?;
        let placeholder = slide
            .shapes
            .iter()
            .find(|s| s.ph.is_some())
            .ok_or("title")?
            .clone();
        let frame = resolve::xfrm(&ctx, &placeholder);
        let mut objects = vec![
            placeholder,
            Shape {
                id: ShapeId(999),
                xfrm: Some(frame),
                kind: ShapeKind::Chart(Default::default()),
                ..Shape::default()
            },
        ];
        let count = |shapes: &[Shape]| visible_prompts(&ctx, shapes, &[]).len();
        assert_eq!(count(&objects[..1]), 1);
        assert_eq!(count(&objects), 0);
        objects[1].hidden = true;
        assert_eq!(count(&objects), 1);
        objects[1].hidden = false;
        objects[1].xfrm = Some(Xfrm::new(frame.x, frame.y + frame.h + 5., 40., 20.));
        assert_eq!(count(&objects), 1);
        objects[1].xfrm = Some(frame);
        objects.swap(0, 1);
        assert_eq!(count(&objects), 1);
        assert!(visible_prompts(&ctx, &objects, &[objects[1].id]).is_empty());
        Ok(())
    }

    #[test]
    fn new_and_copy_suggestions_default_to_powerpoint() {
        assert_eq!(DEFAULT_EXTENSION, "pptx");
        for (source, locale, stem) in [
            (None, UiLocale::ZhCn, "演示文稿"),
            (None, UiLocale::En, "Presentation"),
            (
                Some(Path::new("季度总结.v2.pptx")),
                UiLocale::ZhCn,
                "季度总结.v2 - 副本",
            ),
            (
                Some(Path::new("Report.joydeck")),
                UiLocale::En,
                "Report - Copy",
            ),
        ] {
            let suggestion = save_as_name_for(source, locale);
            if cfg!(target_os = "macos") {
                assert_eq!(suggestion, stem.replace('.', "．"));
                assert!(Path::new(&suggestion).extension().is_none());
            } else {
                assert_eq!(suggestion, format!("{stem}.pptx"));
            }
        }
    }
}
