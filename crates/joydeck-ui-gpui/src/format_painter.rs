//! The Home tab's Format Painter copies effective character and paragraph formatting from one
//! selection to the next one, and Reset returns every moved placeholder of the slide to its
//! layout geometry. Both go through the normal text and content transactions, so they undo,
//! redo, save and reopen like any other edit.
use super::*;
use joydeck_engine::{Command, ContentAction, formatting};
use joydeck_model::text::{ParaProps, RunProps, TextBody};

/// Captured source formatting. `None` fields were mixed in the source and stay unchanged
/// on the target; the sticky flag keeps the painter armed after each application.
#[derive(Clone, Debug)]
pub(super) struct FormatPainter {
    run: RunProps,
    para: ParaProps,
    sticky: bool,
}

pub(super) fn pointer_target(
    id: joydeck_model::ShapeId,
    table: bool,
    cell: Option<(joydeck_model::ShapeId, usize, usize)>,
) -> Option<joydeck_engine::TextTarget> {
    use joydeck_engine::TextTarget;
    if !table {
        return Some(TextTarget::Shape { shape: id });
    }
    cell.filter(|(shape, _, _)| *shape == id)
        .map(|(shape, row, col)| TextTarget::Cell { shape, row, col })
}

impl FormatPainter {
    fn after_apply(self, result: &Result<bool, String>) -> Option<Self> {
        (self.sticky || result.is_err()).then_some(self)
    }
}

/// Paint whole bodies (no inline selection): every paragraph and run receives the source.
fn paint_body(body: &mut TextBody, run: &RunProps, para: &ParaProps) {
    for paragraph in &mut body.paragraphs {
        formatting::paint_para(&mut paragraph.props, para);
        for r in &mut paragraph.runs {
            formatting::paint_run(&mut r.props, run);
        }
        formatting::paint_run(&mut paragraph.end_props, run);
    }
}

/// Paint only the paragraphs and runs touched by an inline text selection.
fn paint_range(
    body: &mut TextBody,
    range: std::ops::Range<usize>,
    run: &RunProps,
    para: &ParaProps,
) -> Result<(), String> {
    let touched = formatting::paragraphs(body, range.clone())?;
    for paragraph in &mut body.paragraphs[touched] {
        formatting::paint_para(&mut paragraph.props, para);
    }
    // The painter sets absolute values, so the inherited style is irrelevant here.
    formatting::format_resolved(
        body,
        Some(range),
        |_, _, props| props.clone(),
        |target, _| formatting::paint_run(target, run),
    )
}

impl Viewer {
    pub(super) fn cancel_format_painter(&mut self, cx: &mut Context<Self>) {
        self.painter = None;
        self.drag = None;
        self.finish_inline_pointer();
        self.message = self.t("msg.format_painter_cancelled").into();
        cx.notify();
    }

    /// Arm from the current selection, or disarm when already armed. A double-click arms a
    /// sticky painter that stays armed after each application until Esc or another click.
    pub(super) fn toggle_format_painter(&mut self, sticky: bool, cx: &mut Context<Self>) {
        if self.painter.as_ref().is_some_and(|p| !sticky || p.sticky) {
            self.cancel_format_painter(cx);
            return;
        }
        let state = self.formatting();
        if state.is_empty() {
            self.message = self.t("msg.format_painter_no_selection").into();
            cx.notify();
            return;
        }
        self.painter = Some(FormatPainter {
            run: state.run,
            para: state.para,
            sticky,
        });
        self.message = self
            .t(if sticky {
                "msg.format_painter_sticky"
            } else {
                "msg.format_painter_armed"
            })
            .into();
        cx.notify();
    }

    /// Apply the captured formatting to the current selection in one undoable transaction.
    /// A one-shot painter disarms itself; a sticky one stays armed.
    pub(super) fn apply_format_painter(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(painter) = self.painter.take() else {
            return;
        };
        let inline = self.inline.is_some();
        let result = self.try_format_drafts(
            |draft| {
                if inline && !draft.selection.is_empty() {
                    paint_range(
                        &mut draft.body,
                        draft.selection.clone(),
                        &painter.run,
                        &painter.para,
                    )
                } else {
                    paint_body(&mut draft.body, &painter.run, &painter.para);
                    Ok(())
                }
            },
            w,
            cx,
        );
        self.painter = painter.after_apply(&result);
        match result {
            Ok(true) => {}
            Ok(false) => self.message = self.t("msg.format_painter_unchanged").into(),
            Err(error) => self.message = error,
        }
        cx.notify();
    }

    /// Home ▸ Slides ▸ Reset: clear geometry overrides of all placeholders on this slide.
    pub(super) fn reset_slide_placeholders(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.loading || self.composing() {
            return;
        }
        self.end_inline(cx);
        self.dispatch(
            Command::Content {
                action: ContentAction::ResetSlidePlaceholders,
            },
            w,
            cx,
        );
        self.focus.focus(w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{FormatPainter, ParaProps, RunProps, TextBody, paint_range, pointer_target};
    use joydeck_engine::TextTarget;
    use joydeck_model::{ShapeId, text::Align};

    #[test]
    fn table_paint_requires_a_hit_in_the_selected_table() {
        let shape = ShapeId(5);
        let previous = ShapeId(3);
        assert_eq!(pointer_target(shape, true, None), None);
        assert_eq!(pointer_target(shape, true, Some((previous, 1, 1))), None);
        assert_eq!(
            pointer_target(shape, true, Some((shape, 0, 1))),
            Some(TextTarget::Cell {
                shape,
                row: 0,
                col: 1
            })
        );
        assert_eq!(
            pointer_target(shape, false, Some((previous, 1, 1))),
            Some(TextTarget::Shape { shape })
        );
    }

    #[test]
    fn sticky_painter_survives_no_op_and_failure_and_one_shot_retries_errors() {
        for sticky in [false, true] {
            let painter = FormatPainter {
                run: RunProps::default(),
                para: ParaProps::default(),
                sticky,
            };
            for result in [Ok(true), Ok(false)] {
                assert_eq!(painter.clone().after_apply(&result).is_some(), sticky);
            }
            let error = Err("document changed".to_owned());
            assert!(painter.after_apply(&error).is_some());
        }
    }

    #[test]
    fn painting_a_range_preserves_other_runs_and_excludes_the_next_paragraph() -> Result<(), String>
    {
        let mut body = TextBody::from_text("a中b\nnext");
        let run = RunProps {
            bold: Some(true),
            ..Default::default()
        };
        let para = ParaProps {
            align: Some(Align::Center),
            ..Default::default()
        };
        let original = body.clone();
        assert!(paint_range(&mut body, 2..4, &run, &para).is_err());
        assert_eq!(body, original);
        paint_range(&mut body, 1..6, &run, &para)?;
        assert_eq!(body.text(), original.text());
        assert_eq!(body.paragraphs[0].props.align, Some(Align::Center));
        assert_eq!(body.paragraphs[0].runs[0].text, "a");
        assert_eq!(body.paragraphs[0].runs[0].props.bold, None);
        assert_eq!(body.paragraphs[0].runs[1].props.bold, Some(true));
        assert_eq!(body.paragraphs[1], original.paragraphs[1]);
        Ok(())
    }
}
