//! Native math input and geometry for the desktop host.
use crate::reader::{Reader, guarded};
use joyword_engine::{
    Session,
    doc::{Document, Pos, math_edit::MathPos, math_latex::validate_latex},
};
use joyword_geom::Rect;
use joyword_layout::hit::Caret;
use serde_json::json;

pub use joyword_engine::{
    MathEdit,
    math_gallery::{STRUCTURES, SYMBOL_SETS},
};

pub struct EquationFocus {
    pub frame: Rect,
    pub argument: Option<Rect>,
    pub caret: Caret,
}

impl Reader {
    pub fn edit_equation_at(&mut self, at: Pos, pos: MathPos) -> Result<(), String> {
        if self.session.view.read_mode {
            return Err("请先退出阅读视图 / Leave Read Mode to edit".into());
        }
        if self.session.math.as_ref().is_some_and(|m| m.at == at) {
            // Repositioning within a formula leaves the document selection intact.
            self.cancel_composition();
            self.session.close_typing();
            return self.edit_command("equation.edit", &json!({"pos":pos}));
        }
        self.select_positions(at.clone(), at)?;
        if let Some(reason) = self.formatting_disabled("equation.set") {
            return Err(reason.into());
        }
        self.edit_command("equation.edit", &json!({"pos":pos}))
    }

    /// The layout's math coordinates use an upward-positive baseline.
    pub fn equation_focus(&self) -> Option<EquationFocus> {
        let m = self.session.math.as_ref()?;
        let b = self.layout.equation_box(&m.at, self.session.page_hint)?;
        let slot = b.math.slot(&m.pos.path, m.pos.off)?;
        let argument = (!m.pos.path.is_empty())
            .then(|| b.math.arg_extent(&m.pos.path))
            .flatten()
            .map(|(l, r, a, d)| Rect::new(b.x + l - 1., b.base - a, (r - l).max(4.) + 2., a + d));
        Some(EquationFocus {
            frame: Rect::new(
                b.x - 2.,
                b.base - b.math.ascent - 2.,
                b.math.width + 4.,
                b.math.ascent + b.math.descent + 4.,
            ),
            argument,
            caret: Caret {
                page: b.page,
                x: b.x + slot.x,
                top: b.base - slot.y - slot.a,
                height: slot.a + slot.d,
                width: 0.,
            },
        })
    }

    pub fn input_caret(&self, pos: &Pos) -> Option<Caret> {
        if let Some(m) = &self.session.math
            && &m.at == pos
        {
            return self.equation_focus().map(|focus| focus.caret);
        }
        self.layout.caret(pos)
    }

    pub fn apply_latex(&mut self, edit: bool, source: &str) -> Result<(), String> {
        if self.is_composing() {
            return Err("Finish input first".into());
        }
        if edit {
            if self.session.math.is_none() {
                return Err("Equation no longer active".into());
            }
            // Applying an untouched projection must not discard the original Office Math.
            if self.execute("equation.get", &json!({}))?["latex"].as_str() == Some(source) {
                return Ok(());
            }
        }
        validate_latex(source)?;
        self.edit_command(
            if edit {
                "equation.set"
            } else {
                "insert.equation"
            },
            &json!({"latex":source}),
        )
    }
}

/// Render a cropped native equation in isolation. No preview command is ever
/// dispatched to the open document, including during cancellation or undo.
pub fn preview_latex(source: &str, display: bool) -> Result<joyword_render::Rendered, String> {
    guarded(|| {
        validate_latex(source)?;
        let mut session = Session::new(Document::new());
        session
            .run(
                "insert.equation",
                &json!({"latex":source,"display":display}),
            )
            .map_err(|e| e.to_string())?;
        let layout = session.layout();
        let at = &session.math.as_ref().ok_or("No equation")?.at;
        let b = layout
            .equation_box(at, 0)
            .ok_or("无法预览公式 / Preview unavailable")?;
        let page = layout.pages.get(b.page).ok_or("Missing preview page")?;
        let area = Rect::new(
            b.x - 5.,
            b.base - b.math.ascent - 5.,
            b.math.width + 10.,
            b.math.ascent + b.math.descent + 10.,
        );
        let scale = (1440.0 / area.w).min(400.0 / area.h).min(4.);
        if !scale.is_finite() || scale <= 0. {
            return Err("Invalid preview bounds".into());
        }
        let mut options = joyword_render::RenderOptions::default();
        options.display.placeholders = true;
        Ok(joyword_render::render_area(
            &session.doc,
            page,
            area,
            scale,
            &options,
        ))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "test fixtures")]
mod tests {
    use super::*;
    use joyword_engine::doc::StoryRef;
    use std::sync::atomic::AtomicBool;

    fn blank() -> Reader {
        Reader::blank(&AtomicBool::new(false)).unwrap()
    }
    fn source(r: &mut Reader) -> String {
        r.execute("equation.get", &json!({})).unwrap()["latex"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn reopen(r: &Reader) -> Reader {
        let bytes = joyword_docx::write(&r.engine().doc).unwrap();
        Reader::from_bytes("native.docx", &bytes, &AtomicBool::new(false)).unwrap()
    }

    #[test]
    fn equation_hit_edit_and_source_round_trip() {
        let mut original = blank();
        original.apply_latex(false, r"\frac{a}{b}").unwrap();
        let mut r = reopen(&original);
        let b = r.geometry().equation_box(&Pos::body(0, 0), 0).unwrap();
        let den = b.math.slot(&[(0, 1)], 1).unwrap();
        let (at, pos) = r
            .geometry()
            .equation_hit(0, b.x + den.x, b.base - den.y, StoryRef::Body)
            .unwrap();
        assert_eq!(pos, MathPos::new(vec![(0, 1)], 1));
        r.edit_equation_at(at, pos).unwrap();
        let focus = r.equation_focus().unwrap();
        assert!(focus.argument.is_some());
        assert!(focus.caret.top > focus.frame.y);
        assert!(!r.is_dirty());
        let before = r.engine().rev();
        let unchanged = source(&mut r);
        r.apply_latex(true, &unchanged).unwrap();
        assert_eq!(before, r.engine().rev());
        r.replace_text(Some(0..0), "+1").unwrap();
        assert_eq!(source(&mut r), r"\frac{a}{b+1}");
        let mut back = reopen(&r);
        back.edit_command("equation.edit", &json!({})).unwrap();
        assert_eq!(source(&mut back), r"\frac{a}{b+1}");
        let before = back.engine().undo_depth();
        back.apply_latex(true, r"\sqrt{x^2+1}").unwrap();
        assert_eq!(back.engine().undo_depth(), before + 1);
        let mut sqrt = reopen(&back);
        assert!(source(&mut sqrt).contains(r"\sqrt"));
        back.edit_command("edit.undo", &json!({})).unwrap();
        assert_eq!(source(&mut back), r"\frac{a}{b+1}");
        back.edit_command("edit.redo", &json!({})).unwrap();
        assert!(source(&mut back).contains(r"\sqrt"));
    }

    #[test]
    fn equation_native_save_job_keeps_a_reeditable_matrix() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("matrix.docx");
        let save_as = dir.path().join("updated.docx");
        let mut r = blank();
        r.apply_latex(false, r"\begin{pmatrix}a&b\\c&d\end{pmatrix}")
            .unwrap();
        r.save_job(first.clone(), true).unwrap().run().unwrap();
        let cancel = AtomicBool::new(false);
        let mut r = Reader::open(&first, &cancel).unwrap();
        r.edit_command("equation.edit", &json!({})).unwrap();
        let original = source(&mut r);
        assert!(original.contains("matrix"));
        let changed = original.replace("a&b", "a&z");
        assert_ne!(changed, original);
        r.apply_latex(true, &changed).unwrap();
        r.save_job(save_as.clone(), true).unwrap().run().unwrap();
        let mut checked = Reader::open(&save_as, &cancel).unwrap();
        checked.edit_command("equation.edit", &json!({})).unwrap();
        assert_eq!(source(&mut checked), changed);
    }

    #[test]
    fn equation_composition_restores_inner_caret_and_preserves_body() {
        let mut r = blank();
        r.replace_text(None, "正文").unwrap();
        r.edit_command("equation.insertStructure", &json!({"id":"frac.stacked"}))
            .unwrap();
        let before = r.engine().math.clone();
        let depth = r.engine().undo_depth();
        assert!(r.replace_text(Some(0..1), "x").is_err());
        assert!(r.native_positions(0..0).is_err());
        r.mark_text(None, "ni", None).unwrap();
        r.mark_text(Some(0..2), "你", Some(0..1)).unwrap();
        assert_eq!(r.marked_range(), Some(0..1));
        assert_eq!(r.input_context().unwrap().text, "你");
        assert!(r.cancel_composition());
        assert_eq!(r.engine().math, before);
        assert_eq!(r.engine().undo_depth(), depth);
        r.mark_text(None, "x", None).unwrap();
        r.replace_text(Some(0..1), "甲").unwrap();
        r.edit_command("equation.move", &json!({"dir":"next"}))
            .unwrap();
        r.replace_text(None, "乙").unwrap();
        assert_eq!(source(&mut r), r"\frac{甲}{乙}");
        assert_eq!(
            r.engine().doc.para_at(&Pos::body(0, 0)).unwrap().text,
            "正文\u{fffc}"
        );
        r.edit_command("equation.exit", &json!({})).unwrap();
        r.replace_text(None, "尾").unwrap();
        assert_eq!(
            r.engine().doc.para_at(&Pos::body(0, 0)).unwrap().text,
            "正文\u{fffc}尾"
        );
    }

    #[test]
    fn equation_preview_and_failed_source_are_non_destructive() {
        let mut r = blank();
        r.apply_latex(false, "x").unwrap();
        let rev = r.engine().rev();
        for src in [
            r"\frac{a}{",
            r"\frac{1}",
            r"\begin{matrix}x\end{cases}",
            r"\unknown{x}",
            r"\sqrt[3",
            "x^",
        ] {
            assert!(r.apply_latex(true, src).is_err(), "{src}");
            assert!(preview_latex(src, false).is_err());
        }
        assert!(r.apply_latex(true, &"x".repeat(4097)).is_err());
        for src in [
            r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
            r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
            r"\int_{0}^{1}x\,dx",
        ] {
            let image = preview_latex(src, true).unwrap();
            assert!(image.width > 1 && image.height > 1);
            assert!(image.pixels.chunks_exact(4).any(|p| p[0] < 180 && p[3] > 0));
        }
        r.session.view.read_mode = true;
        assert!(r.apply_latex(true, "z").is_err());
        assert!(r.replace_text(None, "z").is_err());
        assert_eq!(rev, r.engine().rev());
        assert_eq!(source(&mut r), "x");
    }
}
