//! Markdown has syntax (comments, link definitions, math spelling, etc.) which has no
//! equivalent in the page model. Keep that source with its checkpoint, never inside
//! a DOCX part or the clipboard. Clones share blocks and media with the live document.
use super::{Arc, Document, Selection, Session, StoryRef};
use joyword_formats::markdown::{self, SourceIndex, SourceMap, export};
use std::sync::Mutex;

pub(crate) struct MarkdownOrigin {
    source: String,
    baseline: Document,
    index: SourceIndex,
    // Shared with undo snapshots. Key by content, never just a revision number:
    // two branches of the same history can have different edits.
    visual: Mutex<Option<Arc<Visual>>>,
}

struct Visual {
    doc: Document,
    source: String,
    objects: SourceMap,
    review: bool,
}

impl Session {
    pub(crate) fn in_markdown_code(&self) -> bool {
        self.in_markdown_body()
            && self.doc.para_at(&self.sel.focus).is_some_and(|p| {
                p.props
                    .style
                    .as_deref()
                    .is_some_and(|s| s == "Code" || s.starts_with("CodeLang-"))
            })
    }

    pub(super) fn refresh_markdown_code(&mut self, id: &str) {
        if !self.in_markdown_body()
            || !matches!(
                id,
                "text.insert"
                    | "text.newParagraph"
                    | "text.backspace"
                    | "text.delete"
                    | "edit.paste"
                    | "edit.pasteText"
                    | "edit.cut"
            )
        {
            return;
        }
        let at = &self.sel.focus;
        let last = at.path.last();
        let first = if id == "text.newParagraph" {
            last.saturating_sub(1)
        } else {
            last
        };
        for i in first..=last {
            let path = at.path.with_last(i);
            if let Some(runs) = self.doc.para(at.story, &path).and_then(markdown::code_runs)
                && let Ok(p) = self.doc.para_mut(at.story, &path)
            {
                p.runs = runs;
                p.touch();
            }
        }
    }

    pub(crate) fn in_markdown_body(&self) -> bool {
        self.markdown.is_some()
            && self.sel.focus.story == StoryRef::Body
            && self.path.as_ref().is_none_or(|p| {
                p.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
                })
            })
    }

    /// Attach the exact source captured by the host during Markdown import.
    pub fn remember_markdown(&mut self, bytes: &[u8]) {
        self.remember_mapped_markdown(bytes, Default::default());
    }

    pub fn remember_mapped_markdown(
        &mut self,
        bytes: &[u8],
        spans: joyword_formats::markdown::SourceMap,
    ) {
        self.remember_indexed_markdown(
            bytes,
            SourceIndex {
                objects: spans,
                ..Default::default()
            },
        );
    }

    pub fn remember_indexed_markdown(&mut self, bytes: &[u8], index: SourceIndex) {
        let source = std::str::from_utf8(bytes)
            .ok()
            .filter(|s| !s.contains('\0'))
            .map_or_else(|| joyword_formats::txt::decode(bytes), str::to_owned);
        self.markdown = Some(Arc::new(MarkdownOrigin {
            source,
            baseline: self.doc.clone(),
            index,
            visual: Default::default(),
        }));
    }

    /// The page and its native editing/IME/undo code remain authoritative.
    /// Only synchronize at the boundary to Markdown, never on each keystroke.
    fn visual_markdown(&self, origin: &MarkdownOrigin) -> Arc<Visual> {
        if let Ok(cache) = origin.visual.lock()
            && let Some(v) = cache.as_ref()
            && v.doc.same_content(&self.doc)
        {
            return v.clone();
        }
        let candidate =
            markdown::visual_source(&origin.source, &origin.baseline, &self.doc, &origin.index);
        let mut objects = SourceMap::new();
        let mut review = true;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(text) = &candidate
            && text.len() <= 64 * 1024 * 1024
            && !text.contains('\0')
        {
            let (loaded, index) =
                crate::io::open_markdown_indexed(text.as_bytes(), self.path.as_deref());
            if markdown::matches_visual(&origin.baseline, &self.doc, &loaded) {
                objects = index.objects;
                review = false;
            }
        }
        let source = candidate.unwrap_or_else(|| {
            let before = export(&origin.baseline);
            let after = export(&self.doc);
            patch_lines(&origin.source, &before, &after)
                .unwrap_or_else(|| with_line_endings(&origin.source, &after))
        });
        let current = Arc::new(Visual {
            doc: self.doc.clone(),
            source,
            objects,
            review,
        });
        if let Ok(mut cache) = origin.visual.lock() {
            *cache = Some(current.clone());
        }
        current
    }

    pub fn markdown_range(&self, pos: &joyword_model::Pos) -> Option<std::ops::Range<usize>> {
        let origin = self.markdown.as_ref()?;
        if self.doc.same_content(&origin.baseline) {
            return origin.index.objects.get(pos).cloned();
        }
        self.visual_markdown(origin).objects.get(pos).cloned()
    }

    pub fn markdown_requires_review(&self) -> bool {
        self.markdown
            .as_ref()
            .is_some_and(|m| !self.doc.same_content(&m.baseline) && self.visual_markdown(m).review)
    }

    pub fn markdown_text(&self) -> Option<(String, bool)> {
        let origin = self.markdown.as_ref()?;
        if self.doc.same_content(&origin.baseline) {
            return Some((origin.source.clone(), false));
        }
        let v = self.visual_markdown(origin);
        Some((v.source.clone(), v.review))
    }

    /// Accept one already imported, paginated source revision as a single undo step.
    pub fn apply_markdown(&mut self, preview: &Session) -> Result<(), String> {
        let source = preview.markdown.as_ref().ok_or("Missing Markdown source")?;
        if self.markdown.is_none()
            || !preview.doc.same_content(&source.baseline)
            || self.view.read_mode
            || self.doc.settings.protection.is_some()
            || self.doc.settings.track_changes
        {
            return Err(
                "当前状态不能应用 Markdown 源码 / Cannot apply Markdown in this mode".into(),
            );
        }
        self.checkpoint("Edit Markdown");
        self.markdown = Some(source.clone());
        self.doc = preview.doc.clone();
        self.sel = Selection::caret(self.doc.clamp(&self.sel.focus));
        if self.sel.focus.story != StoryRef::Body {
            self.sel = Selection::caret(self.doc.start_of(StoryRef::Body));
        }
        self.column = None;
        self.column_mode = false;
        self.widened = None;
        self.also_selected.clear();
        self.pending = None;
        self.pending_move = None;
        self.typing = None;
        self.math = None;
        self.autocap = None;
        self.join_next = false;
        self.clear_ime_joins();
        self.goal_x = None;
        self.page_hint = 0;
        self.find.results.clear();
        self.edit_marks.clear();
        self.hf_return = None;
        self.new_header_parts.clear();
        self.view.outline.collapsed.clear();
        self.note_body_replaced();
        self.touch();
        Ok(())
    }
}

fn with_line_endings(source: &str, text: &str) -> String {
    let bom = if source.starts_with('\u{feff}') {
        "\u{feff}"
    } else {
        ""
    };
    let text = if source.contains("\r\n") {
        text.replace('\n', "\r\n")
    } else {
        text.into()
    };
    format!("{bom}{text}")
}

/// Preserve surrounding raw syntax for a uniquely identifiable changed run of lines.
/// Never guess among repeated lines or silently skip changes to normalized content.
fn patch_lines(source: &str, before: &str, after: &str) -> Option<String> {
    if before == after {
        return Some(source.to_owned());
    }
    let prefix = before
        .split_inclusive('\n')
        .zip(after.split_inclusive('\n'))
        .take_while(|(a, b)| a == b)
        .map(|(l, _)| l.len())
        .sum::<usize>();
    let old = &before[prefix..];
    let new = &after[prefix..];
    let suffix = old
        .split_inclusive('\n')
        .rev()
        .zip(new.split_inclusive('\n').rev())
        .take_while(|(a, b)| a == b)
        .map(|(l, _)| l.len())
        .sum::<usize>();
    let mut start = prefix;
    let end = before.len() - suffix;
    // Anchor a pure insertion to its preceding non-blank line.
    if before[start..end].trim().is_empty() {
        start = before[..start].trim_end().rfind('\n').map_or(0, |i| i + 1);
    }
    let old_run = &before[start..end];
    let needle = old_run.strip_suffix('\n').unwrap_or(old_run);
    if needle.is_empty() {
        return None;
    }
    let mut replacement = &after[start..after.len() - suffix];
    if before[start..end].ends_with('\n') {
        replacement = replacement.strip_suffix('\n').unwrap_or(replacement);
    }
    let raw = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut matches = raw.match_indices(needle).filter(|(i, _)| {
        (*i == 0 || raw.as_bytes()[i - 1] == b'\n')
            && raw
                .as_bytes()
                .get(i + needle.len())
                .is_none_or(|c| *c == b'\n')
    });
    let (pos, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let mut text = raw;
    text.replace_range(pos..pos + needle.len(), replacement);
    Some(with_line_endings(source, &text))
}
