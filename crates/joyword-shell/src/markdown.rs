//! Source edits are drafts. Only an explicitly applied, current preview enters history.
use crate::reader::{MAX_INPUT_BYTES, Reader};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone)]
pub struct MarkdownEdit {
    document: u64,
    revision: u64,
    path: Option<PathBuf>,
    bom: bool,
    endings: Arc<[bool]>,
    fragment: Option<Arc<Fragment>>,
    render: Arc<Mutex<()>>,
}

struct Fragment {
    source: String,
    range: std::ops::Range<usize>,
    first_line: usize,
    last_line: usize,
}

#[derive(Debug, Clone)]
pub struct MarkdownHit {
    pub position: crate::editing::DocPos,
    pub page: usize,
    pub rect: crate::editing::PageRect,
    pub diagram: bool,
    pub display: bool,
}

impl MarkdownEdit {
    pub fn preview(&self, value: &str, cancel: &AtomicBool) -> Result<Reader, String> {
        if value.len() as u64 > MAX_INPUT_BYTES || value.contains('\0') {
            return Err("Markdown 源码过大或含空字符 / Invalid or oversized Markdown".into());
        }
        // A cancelled layout may still be completing when the next draft arrives.
        // Keep at most one import and its raster budget alive per editing session.
        let _guard = self.render.lock().map_err(|_| "Markdown preview failed")?;
        if cancel.load(Ordering::Acquire) {
            return Err("Markdown preview cancelled".into());
        }
        // The code editor works in LF. Restore existing per-line endings, including
        // a final CRLF in a mostly-LF file. New lines inherit the first ending.
        let mut combined;
        let mut shift = None;
        let value = if let Some(f) = &self.fragment {
            if f.source.len() - f.range.len() + value.len() > MAX_INPUT_BYTES as usize {
                return Err("Markdown source is too large".into());
            }
            combined = f.source.clone();
            combined.replace_range(f.range.clone(), value);
            let new_end = f.first_line + value.matches('\n').count();
            shift = Some((new_end, f.last_line, f.first_line));
            combined.as_str()
        } else {
            value
        };
        let mut text = String::with_capacity(value.len());
        for (i, line) in value.split_inclusive('\n').enumerate() {
            if let Some(body) = line.strip_suffix('\n') {
                text.push_str(body.strip_suffix('\r').unwrap_or(body));
                let row = match shift {
                    // The newline after the object belongs to the untouched suffix.
                    Some((end, old, _)) if i >= end => old + (i - end),
                    Some((_, old, first)) => i.min(old.saturating_sub(1).max(first)),
                    None => i,
                };
                if self.endings.get(row).or_else(|| self.endings.first()) == Some(&true) {
                    text.push('\r');
                }
                text.push('\n');
            } else {
                text.push_str(line);
            }
        }
        if self.bom {
            text.insert(0, '\u{feff}');
        }
        Reader::load_bytes("preview.md", text.as_bytes(), self.path.as_deref(), cancel)
    }
}

impl Reader {
    pub fn is_markdown(&self) -> bool {
        matches!(
            crate::advanced::extension(Path::new(&self.summary.name)).as_str(),
            "md" | "markdown"
        )
    }

    /// Source edits and new copies are UTF-8. Never silently transcode a
    /// legacy or damaged file in place, even when only the BOM would change.
    pub fn markdown_needs_utf8_copy(&self) -> bool {
        self.is_markdown()
            && self.source_stamp().is_some_and(|stamp| {
                let bytes = stamp.bytes();
                bytes.contains(&0) || std::str::from_utf8(bytes).is_err()
            })
    }

    pub fn markdown_requires_review(&self) -> bool {
        self.is_markdown() && self.session.markdown_requires_review()
    }

    pub(crate) fn markdown_text(&self) -> Result<(String, bool), String> {
        self.session
            .markdown_text()
            .ok_or_else(|| "Missing Markdown source".into())
    }

    pub fn edit_markdown(&self) -> Result<(MarkdownEdit, String, bool), String> {
        if !self.is_markdown()
            || self.is_composing()
            || self.session.view.read_mode
            || self.session.doc.settings.protection.is_some()
            || self.session.doc.settings.track_changes
        {
            return Err("请先结束输入、阅读模式或修订，再编辑源码。 / Finish composition, Read Mode or tracking first.".into());
        }
        let (text, review) = self.markdown_text()?;
        let edit = MarkdownEdit {
            document: self.session.document_id(),
            render: Default::default(),
            revision: self.session.rev(),
            path: self.source_path().map(Path::to_owned),
            fragment: None,
            bom: text.starts_with('\u{feff}'),
            endings: text
                .split_inclusive('\n')
                .filter(|l| l.ends_with('\n'))
                .map(|l| l.ends_with("\r\n"))
                .collect(),
        };
        Ok((
            edit,
            text.strip_prefix('\u{feff}')
                .unwrap_or(&text)
                .replace("\r\n", "\n"),
            review,
        ))
    }

    /// Only the rendered glyph box / drawing is a target. Ordinary pictures,
    /// surrounding text and all non-Markdown documents keep their Word gestures.
    pub fn markdown_hit(&self, page: usize, x: f32, y: f32) -> Option<MarkdownHit> {
        use joyword_engine::doc::StoryRef;
        if !self.is_markdown()
            || self.is_composing()
            || self.session.view.read_mode
            || self.session.doc.settings.protection.is_some()
            || self.session.doc.settings.track_changes
        {
            return None;
        }
        let g = self.geometry();
        let position = if let Some((pos, _)) = g.equation_hit(page, x, y, StoryRef::Body) {
            pos
        } else {
            g.object_at(page, x, y, 0.)?.pos()
        };
        self.markdown_object(position, page)
            .filter(|h| h.page == page)
    }

    /// Re-resolve a click after an earlier object has changed the page layout.
    pub fn markdown_object(
        &self,
        position: crate::editing::DocPos,
        page_hint: usize,
    ) -> Option<MarkdownHit> {
        use joyword_engine::doc::InlineObject;
        let g = self.geometry();
        let obj = self
            .session
            .doc
            .para_at(&position)?
            .object_at(position.off)?;
        let (diagram, display, page, rect) = match obj {
            InlineObject::Equation { display, .. } => {
                let b = g.equation_box(&position, page_hint)?;
                let rect = crate::editing::PageRect::new(
                    b.x,
                    b.base - b.math.ascent,
                    b.math.width,
                    b.math.ascent + b.math.descent,
                );
                (false, *display, b.page, rect)
            }
            InlineObject::Image { alt, .. } => {
                let diagram = alt.starts_with("joyoffice:mermaid\n");
                if !diagram && !alt.starts_with("joyoffice:latex:") {
                    return None;
                }
                let image = g.object(&position, page_hint)?;
                (
                    diagram,
                    diagram || alt.starts_with("joyoffice:latex:display"),
                    image.page,
                    image.bounds(),
                )
            }
            _ => return None,
        };
        Some(MarkdownHit {
            position,
            page,
            rect,
            diagram,
            display,
        })
    }

    pub fn edit_markdown_object(&self, hit: &MarkdownHit) -> Option<(MarkdownEdit, String)> {
        let range = self.session.markdown_range(&hit.position)?;
        let (mut edit, source, review) = self.edit_markdown().ok()?;
        if review {
            return None;
        }
        let value = source.get(range.clone())?.to_owned();
        let first_line = source[..range.start].matches('\n').count();
        edit.fragment = Some(Arc::new(Fragment {
            source,
            range,
            first_line,
            last_line: first_line + value.matches('\n').count(),
        }));
        Some((edit, value))
    }

    pub fn apply_markdown(&mut self, edit: &MarkdownEdit, preview: &Reader) -> Result<(), String> {
        if !self.is_markdown()
            || self.is_composing()
            || self.session.document_id() != edit.document
            || self.session.rev() != edit.revision
            || self.source_path() != edit.path.as_deref()
        {
            return Err("文档已更改，源码未应用。 / Document changed, draft not applied.".into());
        }
        self.session.apply_markdown(&preview.session)?;
        self.refresh();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing::SaveError;
    use serde_json::json;

    fn hits(reader: &Reader) -> Vec<MarkdownHit> {
        use joyword_engine::doc::{InlineObject, Pos, StoryRef};
        let story = StoryRef::Body;
        let doc = &reader.engine().doc;
        let mut hits = Vec::new();
        for path in doc.para_paths(story) {
            for (off, obj) in doc.para(story, &path).unwrap().objects_with_offsets() {
                let pos = Pos {
                    story,
                    path: path.clone(),
                    off,
                };
                let (page, x, y) = match obj {
                    InlineObject::Equation { .. } => {
                        let b = reader.geometry().equation_box(&pos, 0).unwrap();
                        (b.page, b.x + b.math.width * 0.5, b.base)
                    }
                    InlineObject::Image { .. } => {
                        let o = reader.geometry().object(&pos, 0).unwrap();
                        let b = o.bounds();
                        (o.page, b.x + b.w * 0.5, b.y + b.h * 0.5)
                    }
                    _ => continue,
                };
                let hit = reader.markdown_hit(page, x, y).unwrap();
                assert_eq!(hit.position, pos);
                hits.push(hit);
            }
        }
        hits
    }

    #[test]
    fn markdown_object_spans_follow_real_tokens_and_history() -> Result<(), String> {
        let original = "\u{feff}---\r\ntitle: $t$\n---\r\n[used]: /path\n\n<!-- $t$ -->\r\n# 中文 $t$\n\n`$t$`，同名 $t$ 和 [$t$][used]。\r\n续行 \\(x+1\\)。\n\n> 引用 $q$\r\n\n- item $p$\n\n| a | b |\n|---|---|\n| $x$ | $y$ |\n";
        let cancel = AtomicBool::new(false);
        let mut reader = Reader::from_bytes("test.md", original.as_bytes(), &cancel)?;
        let all = hits(&reader);
        let values = all
            .iter()
            .map(|h| reader.edit_markdown_object(h).unwrap().1)
            .collect::<Vec<_>>();
        assert_eq!(
            values,
            ["$t$", "$t$", "$t$", r"\(x+1\)", "$q$", "$p$", "$x$", "$y$"]
        );
        let (edit, _) = reader.edit_markdown_object(&all[2]).unwrap();
        let preview = edit.preview("$z^2$", &cancel)?;
        reader.apply_markdown(&edit, &preview)?;
        assert_eq!(
            reader.markdown_text()?.0,
            original.replace("[$t$]", "[$z^2$]")
        );
        assert_eq!(reader.engine().undo_depth(), 1);
        assert!(reader.apply_markdown(&edit, &preview).is_err());
        reader.edit_command("edit.undo", &json!({}))?;
        assert_eq!(reader.markdown_text()?.0, original);
        assert_eq!(
            reader.edit_markdown_object(&hits(&reader)[2]).unwrap().1,
            "$t$"
        );
        reader.edit_command("edit.redo", &json!({}))?;
        assert_eq!(
            reader.edit_markdown_object(&hits(&reader)[2]).unwrap().1,
            "$z^2$"
        );
        Ok(())
    }

    #[test]
    fn markdown_diagram_and_display_replace_only_the_original_span() -> Result<(), String> {
        let cancel = AtomicBool::new(false);
        let text = "开头\r\n\n~~~mermaid\r\nflowchart LR\r\nA --> B\r\n~~~\n\n$$\r\n\\color{blue}{21}\n$$\r\n\n```math\nx^3\n```\n\n结尾\r\n";
        let mut r = Reader::from_bytes("test.markdown", text.as_bytes(), &cancel)?;
        let all = hits(&r);
        assert_eq!(all.len(), 3);
        assert!(all[0].diagram && all[1].display && !all[1].diagram);
        assert_eq!(
            r.edit_markdown_object(&all[1]).unwrap().1,
            "$$\n\\color{blue}{21}\n$$"
        );
        assert_eq!(
            r.edit_markdown_object(&all[2]).unwrap().1,
            "```math\nx^3\n```"
        );
        let (edit, s) = r.edit_markdown_object(&all[0]).unwrap();
        assert_eq!(s, "~~~mermaid\nflowchart LR\nA --> B\n~~~");
        let preview = edit.preview(&s.replace("A --> B", "A --> C\nC --> B"), &cancel)?;
        r.apply_markdown(&edit, &preview)?;
        assert_eq!(
            r.markdown_text()?.0,
            text.replace("A --> B", "A --> C\r\nC --> B")
        );
        assert_eq!(
            r.edit_markdown_object(&hits(&r)[1]).unwrap().1,
            "$$\n\\color{blue}{21}\n$$"
        );
        assert!(r.markdown_hit(0, 0., 0.).is_none());
        Ok(())
    }

    #[test]
    fn markdown_legacy_requires_new_copy() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("utf16.md");
        let bytes: Vec<u8> = "\u{feff}# 中文"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        std::fs::write(&source, &bytes)?;
        let mut reader = Reader::open(&source, &AtomicBool::new(false))?;
        assert!(reader.markdown_needs_utf8_copy());
        assert!(reader.save_job(source.clone(), false).is_err());
        let copy = dir.path().join("utf8.md");
        reader.apply_save(reader.save_job(copy.clone(), true)?.run()?);
        assert!(!reader.markdown_needs_utf8_copy());
        assert_eq!(std::fs::read(&source)?, bytes);
        assert_eq!(std::fs::read_to_string(&copy)?, "# 中文");
        Ok(())
    }

    #[test]
    fn markdown_mixed_endings_and_source_only_changes() -> Result<(), String> {
        let cancel = AtomicBool::new(false);
        let mut r = Reader::from_bytes("x.md", b"# Notes\n<!-- 1 -->\r\n", &cancel)?;
        let (edit, value, _) = r.edit_markdown()?;
        let preview = edit.preview(&value.replace('1', "2"), &cancel)?;
        r.apply_markdown(&edit, &preview)?;
        assert_eq!(
            r.export_job("md", false)?.bytes()?,
            b"# Notes\n<!-- 2 -->\r\n"
        );
        r.edit_command("edit.undo", &json!({}))?;
        assert_eq!(
            r.export_job("md", false)?.bytes()?,
            b"# Notes\n<!-- 1 -->\r\n"
        );
        Ok(())
    }

    #[test]
    fn markdown_source_is_a_versioned_edit_and_saves_verified_utf8()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("笔记.MARKDOWN");
        let cancel = AtomicBool::new(false);
        let original = "\u{feff}---\r\ncustom: [a, b]\r\n---\r\n<!--keep-->\r\n# 原稿\r\n\r\n\\(x^2\\)\r\n\r\n~~~mermaid\r\nflowchart LR\r\nA --> B\r\n~~~";
        std::fs::write(&path, original)?;
        let mut r = Reader::open(&path, &cancel)?;
        let id = r.engine().document_id();
        let (edit, text, review) = r.edit_markdown()?;
        assert!(!review);
        assert!(!text.contains(['\r', '\u{feff}']));
        let next = text
            .replace("原稿", "修改")
            .replace("x^2", "x^3")
            .replace("A --> B", "A --> C --> B");
        let preview = edit.preview(&next, &cancel)?;
        assert_eq!(preview.engine().doc.media.len(), 1);
        assert!(!r.is_dirty());
        r.apply_markdown(&edit, &preview)?;
        assert_eq!(id, r.engine().document_id());
        assert!(r.is_dirty());
        assert!(r.body_text().contains("修改"));
        assert_eq!(r.engine().undo_depth(), 1);
        assert!(r.apply_markdown(&edit, &preview).is_err());
        r.edit_command("edit.undo", &json!({}))?;
        assert_eq!(r.markdown_text()?.0, original);
        r.edit_command("edit.redo", &json!({}))?;
        assert_eq!(r.edit_markdown()?.1, next);
        #[cfg(windows)]
        assert!(r.save_job(path.clone(), false)?.run().is_err());
        let receipt = r.save_job(path.clone(), false)?.confirm_original().run()?;
        r.apply_save(receipt);
        assert!(!r.is_dirty());
        assert_eq!(
            std::fs::read_to_string(&path)?,
            format!("\u{feff}{}", next.replace('\n', "\r\n"))
        );
        let back = Reader::open(&path, &cancel)?;
        assert_eq!(back.body_text(), r.body_text());
        assert_eq!(back.edit_markdown()?.1, next);
        assert_eq!(back.engine().doc.media, r.engine().doc.media);
        let job = r.save_job(path.clone(), false)?;
        std::fs::write(&path, b"external")?;
        assert!(matches!(
            job.confirm_original().run_checked(),
            Err(SaveError::Conflict(_))
        ));
        assert_eq!(std::fs::read(&path)?, b"external");
        Ok(())
    }

    #[test]
    fn markdown_rich_edit_review_and_stale_drafts() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("copy.md");
        let cancel = AtomicBool::new(false);
        let mut reader = Reader::from_bytes(
            "demo.md",
            b"---\nother: custom\n---\n# Page\n\n<!--preserve-->\n\ntext\n",
            &cancel,
        )?;
        let (stale, _, _) = reader.edit_markdown()?;
        reader.edit_command("text.insert", &json!({"text":"New "}))?;
        let (edit, source, review) = reader.edit_markdown()?;
        assert!(review);
        assert!(
            source.contains("# New Page")
                && source.contains("other: custom")
                && source.contains("<!--preserve-->"),
            "{source}"
        );
        assert!(reader.save_job(path.clone(), true).is_err());
        let preview = edit.preview(&source, &cancel)?;
        assert!(reader.apply_markdown(&stale, &preview).is_err());
        assert!(edit.preview("bad\0input", &cancel).is_err());
        assert!(edit.preview(&source, &AtomicBool::new(true)).is_err());
        reader.apply_markdown(&edit, &preview)?;
        assert!(!reader.markdown_requires_review());
        let job = reader.save_job(path.clone(), true)?;
        reader.edit_command("text.insert", &json!({"text":"later"}))?;
        reader.apply_save(job.run()?);
        assert!(reader.is_dirty());
        assert_eq!(std::fs::read_to_string(&path)?, source);
        reader.edit_command("edit.undo", &json!({}))?;
        assert!(reader.save_job(path.clone(), true)?.run().is_err());
        assert_eq!(reader.edit_markdown()?.1, source);
        let back = Reader::blank(&cancel)?;
        assert!(back.save_job(path, true).is_err());
        Ok(())
    }
}
