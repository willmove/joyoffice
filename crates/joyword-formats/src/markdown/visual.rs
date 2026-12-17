//! Serialize native page edits only at a Markdown boundary (save, source
//! inspection, or editing an embedded object). Editing itself remains in the
//! Word session. The result is tentative until a fresh import agrees with it.
use super::{BlockKind, Document, FBlock, Kind, SourceBlock, SourceIndex, export, model};
use joyword_model::{Block, CharProps, InlineObject, Paragraph, Path, Pos, StoryRef};
use std::{collections::HashMap, ops::Range, sync::Arc};

struct Writer<'a> {
    raw: &'a str,
    before: &'a Document,
    after: &'a Document,
    index: &'a SourceIndex,
    flow: &'a [FBlock],
    edits: Vec<(Range<usize>, String)>,
}

// Extra blank lines in ordinary Markdown collapse on import. An explicit
// blank paragraph on the page needs its own visible line break.
fn blank(block: &FBlock) -> bool {
    matches!(block, FBlock::Para(p) if p.kind == Kind::Normal && p.list.is_none() && p.inlines.is_empty())
}

fn render(blocks: &[FBlock]) -> String {
    let mut lines = Vec::new();
    let mut start = 0;
    for (i, b) in blocks.iter().enumerate() {
        if blank(b) {
            export::write_blocks(&blocks[start..i], &mut lines);
            if !(i + 1 == blocks.len() && i > 0 && matches!(blocks[i - 1], FBlock::Table(_))) {
                lines.push("<br>".into());
                lines.push(String::new());
            }
            start = i + 1;
        }
    }
    export::write_blocks(&blocks[start..], &mut lines);
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

fn is_code(b: &FBlock) -> bool {
    matches!(b, FBlock::Para(p) if p.kind == Kind::Code && p.list.is_none())
}

impl Writer<'_> {
    fn range(&self, i: usize) -> Option<Range<usize>> {
        let path = Path::top(i);
        self.index
            .blocks
            .get(&path)
            .map(|b| b.range.clone())
            .or_else(|| self.index.tables.get(&path).cloned())
    }

    fn inline_body(
        &self,
        path: &Path,
        a: &Paragraph,
        b: &Paragraph,
        p: &model::Para,
        cell: bool,
    ) -> String {
        let sources = a.objects_with_offsets().filter_map(|(off, obj)| {
            if !matches!(obj, InlineObject::Equation {..})
                && !matches!(obj, InlineObject::Image{alt,..} if alt.starts_with("joyoffice:latex:")) {
                return None;
            }
            let pos = Pos::new(StoryRef::Body, path.clone(), off);
            Some(self.index.objects.get(&pos).and_then(|r| self.raw.get(r.clone())))
        });
        if a.objects == b.objects {
            export::inlines_with_sources(&p.inlines, cell, sources)
        } else {
            export::inlines_with_sources(&p.inlines, cell, std::iter::empty())
        }
    }

    fn paragraph(&self, old: usize, new: usize, span: &SourceBlock) -> Option<String> {
        let FBlock::Para(p) = &self.flow[new] else {
            return None;
        };
        if blank(&self.flow[new]) && self.after.body.len() > 1 {
            return Some("<br>".into());
        }
        let a = self.before.body[old].as_para()?;
        let b = self.after.body[new].as_para()?;
        let (kind, list) = model::para_kind(self.before, a);
        if (p.kind, p.list) != (kind, list) || kind == Kind::Code {
            return None;
        }
        let raw = self.raw.get(span.range.clone())?;
        let at = span.content.checked_sub(span.range.start)?;
        let prefix = raw.get(..at)?;
        let body = self.inline_body(&Path::top(old), a, b, p, false);
        // Keep reference links, HTML and hand-written emphasis when typing at
        // an edge of an otherwise unchanged paragraph. Re-import checks affinity.
        let [old_p] = &model::flow_paras(self.before, a)[..] else {
            return None;
        };
        let prev = self.inline_body(&Path::top(old), a, a, old_p, false);
        if span.kind == BlockKind::Paragraph
            && !prev.is_empty()
            && !raw.is_empty()
            && !raw.ends_with(char::is_whitespace)
            && !body.contains('\n')
        {
            if let Some(tail) = body.strip_prefix(&prev) {
                return Some(format!("{raw}{tail}"));
            }
            if let Some(head) = body.strip_suffix(&prev) {
                return Some(export::escape_lines(format!("{head}{raw}")));
            }
        }
        match span.kind {
            BlockKind::Heading(_) if !body.contains('\n') => {
                // Retain ATX closing marks or the underline of a setext heading.
                raw.get(at..)?
                    .strip_prefix(&prev)
                    .map(|suffix| format!("{prefix}{body}{suffix}"))
            }
            BlockKind::Paragraph => Some(format!("{prefix}{}", export::escape_lines(body))),
            BlockKind::Quote if !body.contains('\n') => Some(format!("{prefix}{body}")),
            BlockKind::List if !body.contains('\n') && !prefix.is_empty() => {
                if let Some(rest) = body.strip_prefix("☐ ").or_else(|| body.strip_prefix("☑ "))
                {
                    let marker = prefix.trim_end();
                    if ["[ ]", "[x]", "[X]"].iter().any(|s| marker.ends_with(s)) {
                        let mut pre = prefix.to_string();
                        if !a.text.starts_with(body.chars().next()?) {
                            pre.replace_range(
                                marker.len() - 2..marker.len() - 1,
                                if body.starts_with('☑') { "x" } else { " " },
                            );
                        }
                        return Some(format!("{pre}{rest}"));
                    }
                }
                if a.text.starts_with(['☐', '☑']) {
                    return None;
                }
                Some(format!("{prefix}{}", export::escape_lines(body)))
            }
            _ => None,
        }
    }

    fn table(&mut self, old: usize, new: usize) -> Option<()> {
        let a = self.before.body[old].as_table()?;
        let b = self.after.body[new].as_table()?;
        let FBlock::Table(t) = &self.flow[new] else {
            return None;
        };
        if a.rows.len() != b.rows.len() || a.grid != b.grid || t.rows.len() != b.rows.len() {
            return None;
        }
        for (r, (ar, br)) in a.rows.iter().zip(&b.rows).enumerate() {
            if ar.cells.len() != br.cells.len() {
                return None;
            }
            for (c, (ac, bc)) in ar.cells.iter().zip(&br.cells).enumerate() {
                if ac == bc {
                    continue;
                }
                let path = Path(vec![old as u32, r as u32, c as u32, 0]);
                let span = self.index.blocks.get(&path)?;
                let cell = t.rows.get(r)?.get(c)?;
                let body = match (&ac.blocks[..], &bc.blocks[..], &cell.blocks[..]) {
                    ([x], [y], [FBlock::Para(p)]) => self
                        .inline_body(&path, x.as_para()?, y.as_para()?, p, true)
                        .replace("\\\n", "<br>")
                        .replace('\n', " "),
                    _ => export::cell_md(cell),
                };
                self.edits.push((span.range.clone(), body));
            }
        }
        Some(())
    }

    fn code(&self, old: &Range<usize>, new: &Range<usize>, raw: &str) -> Option<String> {
        if !self.flow[new.clone()].iter().all(is_code) || new.is_empty() {
            return None;
        }
        let span = self.index.blocks.get(&Path::top(old.start))?;
        if !matches!(span.kind, BlockKind::Code | BlockKind::Mermaid)
            || self.range(old.end - 1)? != span.range
        {
            return None;
        }
        let mut lines = raw.split('\n');
        let header = lines.next()?;
        let marker = header.trim_start().chars().next()?;
        let count = header
            .trim_start()
            .chars()
            .take_while(|c| *c == marker)
            .count();
        let body = new
            .clone()
            .map(|j| Some(self.after.body[j].as_para()?.text.as_str()))
            .collect::<Option<Vec<_>>>()?;
        if matches!(marker, '`' | '~') && count >= 3 {
            let closing = lines.next_back()?;
            let fence = marker.to_string().repeat(count);
            if !closing.trim_start().starts_with(&fence)
                || body.iter().any(|s| s.trim_start().starts_with(&fence))
            {
                return None;
            }
            let indent = &header[..header.len() - header.trim_start().len()];
            let mut out = header.to_owned();
            for line in body {
                out.push('\n');
                out.push_str(indent);
                out.push_str(line);
            }
            out.push('\n');
            out.push_str(closing);
            Some(out)
        } else if header.starts_with("    ") {
            Some(format!("    {}", body.join("\n    ")))
        } else {
            None
        }
    }

    fn replace(&mut self, old: Range<usize>, new: Range<usize>) -> Option<()> {
        if old.is_empty() {
            if new.is_empty() {
                return Some(());
            }
            let text = render(&self.flow[new.clone()]);
            let list = |b: &FBlock| matches!(b,FBlock::Para(p) if p.list.is_some());
            if old.start < self.before.body.len() && self.range(old.start).is_some() {
                let at = self.range(old.start)?.start;
                let sep =
                    if list(&self.flow[new.end - 1]) && self.flow.get(new.end).is_some_and(list) {
                        "\n"
                    } else {
                        "\n\n"
                    };
                self.edits.push((at..at, format!("{text}{sep}")));
            } else {
                let at = self.range(old.start.checked_sub(1)?)?.end;
                let sep = if list(&self.flow[new.start])
                    && new.start > 0
                    && list(&self.flow[new.start - 1])
                {
                    "\n"
                } else {
                    "\n\n"
                };
                self.edits.push((at..at, format!("{sep}{text}")));
            }
            return Some(());
        }
        let mut range = self.range(old.start)?;
        for i in old.start + 1..old.end {
            let next = self.range(i)?;
            if next == range {
                continue;
            }
            if !self.raw.get(range.end..next.start)?.trim().is_empty() {
                return None;
            }
            range.end = next.end;
        }
        let raw = self.raw.get(range.clone())?;
        let mut text = self.code(&old, &new, raw);
        if old.len() == 1 && new.len() == 1 {
            let (i, j) = (old.start, new.start);
            if self.before.body[i] == self.after.body[j] {
                return Some(());
            }
            if self.before.body[i].as_table().is_some() {
                let n = self.edits.len();
                if self.table(i, j).is_some() {
                    return Some(());
                }
                self.edits.truncate(n);
            } else if text.is_none() {
                text = self.paragraph(i, j, self.index.blocks.get(&Path::top(i))?);
            }
        }
        let mut text = text.unwrap_or_else(|| render(&self.flow[new]));
        if range.is_empty()
            && range.start > 0
            && !text.is_empty()
            && !self.raw[..range.start].ends_with('\n')
        {
            text.insert(0, '\n');
        }
        self.edits.push((range, text));
        Some(())
    }

    // Shared immutable blocks are exact anchors even when identical paragraphs
    // repeat or rows have been inserted. Never split a code fence at a line.
    fn plan(&mut self) -> Option<()> {
        let old = &self.before.body;
        let new = &self.after.body;
        let positions: HashMap<_, _> = old
            .iter()
            .enumerate()
            .map(|(i, b)| (Arc::as_ptr(b), i))
            .collect();
        let (mut start, mut dest) = (0, 0);
        for (j, b) in new.iter().enumerate() {
            let Some(&i) = positions.get(&Arc::as_ptr(b)) else {
                continue;
            };
            if i < start || j < dest {
                continue;
            }
            let mut len = 1;
            if is_code(&self.flow[j]) {
                // An unchanged fence is also an anchor for edits on either side.
                let Some(span) = self.range(i) else { continue };
                if i > 0 && self.range(i - 1).as_ref() == Some(&span) {
                    continue;
                }
                while i + len < old.len() && self.range(i + len).as_ref() == Some(&span) {
                    len += 1;
                }
                if new.get(j..j + len) != Some(&old[i..i + len])
                    || (j > 0 && is_code(&self.flow[j - 1]))
                    || self.flow.get(j + len).is_some_and(is_code)
                {
                    continue;
                }
            }
            self.hunk(start..i, dest..j)?;
            start = i + len;
            dest = j + len;
        }
        self.hunk(start..old.len(), dest..new.len())
    }

    fn hunk(&mut self, mut old: Range<usize>, mut new: Range<usize>) -> Option<()> {
        if old.len() == new.len() {
            while !old.is_empty() {
                let i = old.start;
                let j = new.start;
                let mut n = 1;
                if let Some(b) = self.index.blocks.get(&Path::top(i)) {
                    while i + n < old.end && self.range(i + n).as_ref() == Some(&b.range) {
                        n += 1;
                    }
                }
                let a = &self.before.body[i..i + n];
                let b = &self.after.body[j..j + n];
                if a != b {
                    self.replace(i..i + n, j..j + n)?;
                }
                old.start += n;
                new.start += n;
            }
            return Some(());
        }
        self.replace(old, new)
    }
}

/// Build a candidate with non-overlapping replacements in authored source.
/// Preserve every byte outside those replacements, including mixed endings.
pub fn visual_source(
    source: &str,
    before: &Document,
    after: &Document,
    index: &SourceIndex,
) -> Option<String> {
    let flow = model::from_doc(after);
    if flow.blocks.len() != after.body.len() {
        return None;
    }
    let raw = source.strip_prefix('\u{feff}').unwrap_or(source);
    let normalized = raw.replace("\r\n", "\n");
    let mut w = Writer {
        raw: &normalized,
        before,
        after,
        index,
        flow: &flow.blocks,
        edits: Vec::new(),
    };
    w.plan()?;
    let mut result = String::with_capacity(source.len());
    if source.starts_with('\u{feff}') {
        result.push('\u{feff}');
    }
    let mut at = 0;
    let mut offset = 0;
    let first_crlf = raw.split_once('\n').is_some_and(|(s, _)| s.ends_with('\r'));
    for (range, replacement) in w.edits {
        let gap = normalized.get(at..range.start)?;
        let old = normalized.get(range.clone())?;
        let read = |slice: &str, offset: usize| {
            let count = slice.bytes().filter(|c| *c == b'\n').count();
            let mut bytes = 0;
            let mut endings = Vec::new();
            let mut iter = raw.get(offset..)?.split_inclusive('\n');
            for _ in 0..count {
                let line = iter.next()?;
                endings.push(line.ends_with("\r\n"));
                bytes += line.len();
            }
            let len = bytes + slice.rsplit('\n').next()?.len();
            Some((raw.get(offset..offset + len)?, endings))
        };
        let (untouched, _) = read(gap, offset)?;
        result.push_str(untouched);
        offset += untouched.len();
        let (prior, endings) = read(old, offset)?;
        offset += prior.len();
        for (n, line) in replacement.split_inclusive('\n').enumerate() {
            if let Some(text) = line.strip_suffix('\n') {
                result.push_str(text);
                result.push_str(if endings.get(n).copied().unwrap_or(first_crlf) {
                    "\r\n"
                } else {
                    "\n"
                });
            } else {
                result.push_str(line);
            }
        }
        at = range.end;
    }
    result.push_str(raw.get(offset..)?);
    Some(result)
}

/// Ignore run boundaries created by typing, explicit false on a removed
/// emphasis mark, and generated syntax colours. Other Word formatting must
/// survive the import or the document still needs a conversion review.
fn runs(p: &Paragraph, code: bool) -> Vec<(usize, CharProps)> {
    let mut out: Vec<(usize, CharProps)> = Vec::new();
    for r in &p.runs {
        let mut c = r.props.clone();
        // The native bold/italic commands also set the complex-script bit.
        if c.bold_cs == c.bold {
            c.bold_cs = None;
        }
        if c.italic_cs == c.italic {
            c.italic_cs = None;
        }
        c.bold = c.bold.filter(|x| *x);
        c.italic = c.italic.filter(|x| *x);
        c.strike = c.strike.filter(|x| *x);
        if code {
            c.color = None;
        }
        if let Some((n, prev)) = out.last_mut()
            && *prev == c
        {
            *n += r.len;
        } else {
            out.push((r.len, c));
        }
    }
    out
}

fn para_matches(doc: &Document, a: &Paragraph, loaded: &Document, b: &Paragraph) -> bool {
    if a.text != b.text || a.objects != b.objects || a.section != b.section {
        return false;
    }
    let kind = model::para_kind(doc, a);
    if kind != model::para_kind(loaded, b) {
        return false;
    }
    if a == b {
        return true;
    }
    let code = kind.0 == Kind::Code;
    let props = |p: &Paragraph| {
        let mut props = p.props.clone();
        // List identity is local to the import. Compare membership, level,
        // numbering kind and start through para_kind above.
        props.numbering = None;
        if matches!(props.style.as_deref(), Some("Normal" | "ListParagraph")) {
            props.style = None;
        }
        if code {
            props.space_before = None;
            props.space_after = None;
        }
        props
    };
    props(a) == props(b) && runs(a, code) == runs(b, code)
}

fn block_matches(doc: &Document, a: &Block, loaded: &Document, b: &Block) -> bool {
    match (a, b) {
        (Block::Para(a), Block::Para(b)) => para_matches(doc, a, loaded, b),
        (Block::Table(a), Block::Table(b)) => {
            if a.props != b.props
                || a.grid != b.grid
                || a.controls != b.controls
                || a.rows.len() != b.rows.len()
            {
                return false;
            }
            for (ar, br) in a.rows.iter().zip(&b.rows) {
                if ar.props != br.props
                    || ar.controls != br.controls
                    || ar.cells.len() != br.cells.len()
                {
                    return false;
                }
                for (ac, bc) in ar.cells.iter().zip(&br.cells) {
                    if ac.props != bc.props
                        || ac.controls != bc.controls
                        || ac.blocks.len() != bc.blocks.len()
                    {
                        return false;
                    }
                    for (x, y) in ac.blocks.iter().zip(&bc.blocks) {
                        let (Some(p), Some(q)) = (x.as_para(), y.as_para()) else {
                            return false;
                        };
                        if !para_matches(doc, p, loaded, q) {
                            return false;
                        }
                    }
                }
            }
            true
        }
        _ => false,
    }
}

/// Never authorize a silent conversion on the strength of the Markdown
/// export alone. A lossy exporter can produce the same string for two
/// different documents, for instance after changing a font or adding a note.
pub fn matches_visual(before: &Document, doc: &Document, loaded: &Document) -> bool {
    let mut other = doc.clone();
    other.body = before.body.clone();
    other.numbering = before.numbering.clone();
    other.same_content(before)
        && doc.body.len() == loaded.body.len()
        && doc
            .body
            .iter()
            .zip(&loaded.body)
            .all(|(a, b)| block_matches(doc, a, loaded, b))
}
