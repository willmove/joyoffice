//! Formatting helpers and effective style summaries for half-open text selections.
use crate::text;
use joydeck_model::{Paragraph, RunProps, TextBody, text::ParaProps};
use std::{collections::BTreeSet, ops::Range};

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub run: RunProps,
    pub para: ParaProps,
    pub mixed: BTreeSet<&'static str>,
    runs: usize,
    paragraphs: usize,
}
impl Summary {
    pub fn is_empty(&self) -> bool {
        self.runs == 0
    }
    pub fn add(&mut self, other: Self) {
        if other.is_empty() {
            return;
        }
        self.add_run(other.run);
        self.add_para(other.para);
        self.mixed.extend(other.mixed);
    }
    fn add_run(&mut self, value: RunProps) {
        if self.runs == 0 {
            self.run = value;
        } else {
            macro_rules! common {
                ($($field:ident),*) => {$({
                    if self.run.$field != value.$field {
                        self.run.$field = None;
                        self.mixed.insert(stringify!($field));
                    }
                })*};
            }
            common!(
                font, font_ea, size, bold, italic, underline, fill, strike, baseline, spacing
            );
        }
        self.runs += 1;
    }
    fn add_para(&mut self, value: ParaProps) {
        if self.paragraphs == 0 {
            self.para = value;
        } else {
            macro_rules! common {
                ($($field:ident),*) => {$({
                    if self.para.$field != value.$field {
                        self.para.$field = None;
                        self.mixed.insert(stringify!($field));
                    }
                })*};
            }
            common!(
                align,
                margin_left,
                margin_right,
                indent,
                line_spacing,
                space_before,
                space_after,
                bullet,
                rtl
            );
        }
        self.paragraphs += 1;
    }
}

/// Paragraphs touched by a half-open selection. An end at the next paragraph's
/// start does not format that paragraph. A caret always addresses one paragraph.
pub fn paragraphs(body: &TextBody, range: Range<usize>) -> Result<Range<usize>, String> {
    let value = body.text();
    if range.start > range.end
        || range.end > value.len()
        || !value.is_char_boundary(range.start)
        || !value.is_char_boundary(range.end)
    {
        return Err("invalid text selection".into());
    }
    let a = text::pos(&value, range.start);
    let b = text::pos(&value, range.end);
    let end = if !range.is_empty() && b.1 == 0 && b.0 > a.0 {
        b.0
    } else {
        b.0 + 1
    };
    Ok(a.0..end.min(body.paragraphs.len()))
}

/// Change selected explicit runs using their individual inherited style. This
/// keeps relative operations (for example grow/shrink) relative in mixed text.
pub fn format_resolved(
    body: &mut TextBody,
    range: Option<Range<usize>>,
    resolve: impl Fn(usize, &Paragraph, &RunProps) -> RunProps,
    change: impl Fn(&mut RunProps, &RunProps),
) -> Result<(), String> {
    if body.paragraphs.is_empty() {
        body.paragraphs.push(Paragraph::default());
    }
    let value = body.text();
    let range = range.unwrap_or(0..value.len());
    let touched = paragraphs(body, range.clone())?;
    let a = text::pos(&value, range.start);
    let b = text::pos(&value, range.end);
    for pi in touched {
        let original = body.paragraphs[pi].clone();
        let from = if pi == a.0 { a.1 } else { 0 };
        let to = if pi == b.0 { b.1 } else { original.char_len() };
        joydeck_model::edit::format_paragraph(&mut body.paragraphs[pi], from..to, |r| {
            let effective = resolve(pi, &original, r);
            change(r, &effective);
        });
    }
    Ok(())
}

/// The resolver closures use the same inherited paragraph and run properties as
/// the renderer. `None` summarizes the whole body; a caret uses its typing style.
pub fn summarize(
    body: &TextBody,
    range: Option<Range<usize>>,
    resolve_run: impl Fn(&Paragraph, &RunProps) -> RunProps,
    resolve_para: impl Fn(&Paragraph) -> ParaProps,
) -> Result<Summary, String> {
    let value = body.text();
    let range = range.unwrap_or(0..value.len());
    let touched = paragraphs(body, range.clone())?;
    let a = text::pos(&value, range.start);
    let b = text::pos(&value, range.end);
    let mut out = Summary::default();
    if range.is_empty() {
        if let Some(p) = body.paragraphs.get(a.0) {
            out.add_run(resolve_run(p, &joydeck_model::edit::props_at(body, a)));
            out.add_para(resolve_para(p));
        }
        return Ok(out);
    }
    for pi in touched {
        let Some(p) = body.paragraphs.get(pi) else {
            continue;
        };
        out.add_para(resolve_para(p));
        if p.runs.is_empty() {
            out.add_run(resolve_run(p, &p.end_props));
        }
        let from = if pi == a.0 { a.1 } else { 0 };
        let to = if pi == b.0 { b.1 } else { p.char_len() };
        let mut start = 0;
        for r in &p.runs {
            let end = start + r.char_len();
            if start < to && end > from {
                out.add_run(resolve_run(p, &r.props));
            }
            start = end;
        }
    }
    Ok(out)
}

/// Clear visual character overrides without changing navigation or proofing semantics.
pub fn clear_character_format(props: &mut RunProps) {
    *props = RunProps {
        link: props.link.take(),
        hover: props.hover.take(),
        lang: props.lang.take(),
        no_proof: props.no_proof,
        ..Default::default()
    };
}

/// Copy the visual character formatting of a format-painter source onto a target run.
/// `None` source fields were mixed in the source selection and leave the target unchanged.
/// Links, hover actions, language and proofing flags belong to the target text and never
/// travel with the painter.
pub fn paint_run(target: &mut RunProps, source: &RunProps) {
    macro_rules! take {
        ($($field:ident),* $(,)?) => {$({
            if source.$field.is_some() {
                target.$field.clone_from(&source.$field);
            }
        })*};
    }
    take!(
        font,
        font_ea,
        font_cs,
        font_sym,
        size,
        bold,
        italic,
        underline,
        underline_color,
        strike,
        baseline,
        caps,
        spacing,
        kern,
        fill,
        outline,
        highlight,
        shadow,
        inner_shadow,
        glow,
        reflection,
        soft_edge,
    );
}

/// Copy the paragraph formatting of a format-painter source onto a target paragraph.
/// `None` source fields were mixed in the source selection and leave the target unchanged.
pub fn paint_para(target: &mut ParaProps, source: &ParaProps) {
    macro_rules! take {
        ($($field:ident),* $(,)?) => {$({
            if source.$field.is_some() {
                target.$field.clone_from(&source.$field);
            }
        })*};
    }
    take!(
        align,
        margin_left,
        margin_right,
        indent,
        line_spacing,
        space_before,
        space_after,
        bullet,
        bullet_font,
        bullet_font_follow_text,
        bullet_color,
        bullet_color_follow_text,
        bullet_size,
        bullet_size_follow_text,
        tabs,
        default_tab,
        rtl,
        font_align,
        east_asian_line_break,
        latin_line_break,
        hanging_punct,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use joydeck_model::text::{Action, Align, Bullet, Hyperlink, Spacing, Strike};

    #[test]
    fn painter_copies_visual_run_properties_and_keeps_target_semantics() {
        let mut source = RunProps {
            bold: Some(true),
            size: Some(32.),
            underline: Some("sng".into()),
            strike: Some(Strike::Single),
            ..Default::default()
        };
        let mut target = RunProps {
            italic: Some(true),
            lang: Some("zh-CN".into()),
            link: Some(Hyperlink {
                action: Action::Url {
                    url: "https://example.org/".into(),
                },
                tooltip: String::new(),
                highlight_click: false,
                sound: None,
                stop_sound: false,
                zoom_return: None,
            }),
            ..Default::default()
        };
        paint_run(&mut target, &source);
        assert_eq!(target.bold, Some(true));
        assert_eq!(target.size, Some(32.));
        assert_eq!(target.underline.as_deref(), Some("sng"));
        assert_eq!(target.strike, Some(Strike::Single));
        // Mixed (`None`) source fields and target semantics both stay untouched.
        assert_eq!(target.italic, Some(true));
        assert_eq!(target.lang.as_deref(), Some("zh-CN"));
        assert!(target.link.is_some());
        // A resolved `none` is a real value and clears the target's underline.
        source.underline = Some("none".into());
        paint_run(&mut target, &source);
        assert_eq!(target.underline.as_deref(), Some("none"));
    }

    #[test]
    fn painter_copies_paragraph_properties_and_honours_mixed_fields() {
        let source = ParaProps {
            align: Some(Align::Center),
            bullet: Some(Bullet::None),
            line_spacing: Some(Spacing::Pct(1.5)),
            ..Default::default()
        };
        let mut target = ParaProps {
            indent: Some(24.),
            bullet: Some(Bullet::Char { char: "•".into() }),
            ..Default::default()
        };
        paint_para(&mut target, &source);
        assert_eq!(target.align, Some(Align::Center));
        assert_eq!(target.bullet, Some(Bullet::None));
        assert_eq!(target.line_spacing, Some(Spacing::Pct(1.5)));
        assert_eq!(target.indent, Some(24.));
    }
}
