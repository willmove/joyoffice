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
    pub(super) sticky: bool,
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
) {
    if let Ok(touched) = formatting::paragraphs(body, range.clone()) {
        for paragraph in body
            .paragraphs
            .iter_mut()
            .take(touched.end)
            .skip(touched.start)
        {
            formatting::paint_para(&mut paragraph.props, para);
        }
    }
    // The painter sets absolute values, so the inherited style is irrelevant here.
    let _ = formatting::format_resolved(
        body,
        Some(range),
        |_, _, props| props.clone(),
        |target, _| formatting::paint_run(target, run),
    );
}

impl Viewer {
    /// Arm from the current selection, or disarm when already armed. A double-click arms a
    /// sticky painter that stays armed after each application until Esc or another click.
    pub(super) fn toggle_format_painter(&mut self, sticky: bool, cx: &mut Context<Self>) {
        if self.painter.as_ref().is_some_and(|p| !sticky || p.sticky) {
            self.painter = None;
            cx.notify();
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
        let inline_range = self
            .inline
            .as_ref()
            .filter(|i| !i.draft.selection.is_empty())
            .map(|i| i.draft.selection.clone());
        let run = painter.run.clone();
        let para = painter.para.clone();
        let before = self
            .editor
            .as_ref()
            .map(|e| (e.session.revision(), e.session.model_snapshot()));
        self.format_bodies(
            |body| match &inline_range {
                Some(range) => paint_range(body, range.clone(), &run, &para),
                None => paint_body(body, &run, &para),
            },
            w,
            cx,
        );
        let changed = self
            .editor
            .as_ref()
            .is_some_and(|e| Some((e.session.revision(), e.session.model_snapshot())) != before);
        if painter.sticky && changed {
            self.painter = Some(painter);
        } else if !changed {
            self.message = self.t("msg.format_painter_unchanged").into();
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
