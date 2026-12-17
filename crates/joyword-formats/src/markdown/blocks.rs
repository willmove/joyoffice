use super::inlines::parse_inlines_with;
use super::mermaid;
use super::{
    Align, Arc, Cell, Document, FBlock, FTable, Fmt, HashMap, Inline, Kind, ListInfo, Para, model,
};
use super::{BlockKind, ImageLoader, SourceBlock};
use joyword_model::{
    Rgb,
    props::{Border, BorderStyle, Borders},
};
use std::ops::Range;

/// Nesting limit for block containers (quotes, list items) and inline links.
pub(super) const MAX_NEST: usize = 32;

// ---------------------------------------------------------------------------------------------
// Import

/// Parse Markdown text into a document.
pub fn import(text: &str) -> Document {
    import_with_images(text, &|_| None)
}

/// Parse Markdown text, resolving relative image destinations with `load_image`.
pub fn import_with_images(text: &str, load_image: ImageLoader<'_>) -> Document {
    model::begin_import();
    model::to_doc(&parse_with_images(text, load_image))
}

/// [`import`] onto `page`: Markdown gives no page size (#1381).
pub fn import_on(text: &str, page: &joyword_model::SectionProps) -> Document {
    import_on_with_images(text, &|_| None, page)
}

/// [`import_with_images`] onto `page`.
pub fn import_on_with_images(
    text: &str,
    load_image: ImageLoader<'_>,
    page: &joyword_model::SectionProps,
) -> Document {
    model::begin_import();
    model::to_doc_in(&parse_with_images(text, load_image), page.clone())
}

/// Link reference definitions: the normalised label to its destination.
/// A destination is shared by every reference to it, not copied into each (#3713).
pub type Refs = HashMap<String, Arc<str>>;

/// A label as CommonMark compares them: case-folded, and any run of white space one space
/// (§4.7, "matches"). `[FOO bar]` and `[foo   BAR]` are the same label.
pub(super) fn ref_label(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// A link reference definition on its own line: `[label]: destination "optional title"`. The
/// destination may be wrapped in `<...>`. Returns the label and the destination.
///
/// CommonMark allows the title on the following line and the label to span lines; a definition
/// written across lines is left as text here, which is what it was before these were read at all.
fn link_definition(line: &str) -> Option<(String, String)> {
    let t = line.trim_start();
    // Up to three spaces of indentation; four makes it indented code.
    if line.len() - t.len() > 3 || !t.starts_with('[') {
        return None;
    }
    let bytes = t.as_bytes();
    // The label ends at the first unescaped `]`, and cannot be empty or hold an unescaped `[`.
    let mut i = 1;
    let mut close = None;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => return None,
            b']' => {
                close = Some(i);
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let close = close?;
    let label = ref_label(t.get(1..close)?);
    // Footnote definitions were collected before ordinary link definitions.
    if label.starts_with('^') {
        return None;
    }
    if label.is_empty() || t.as_bytes().get(close + 1) != Some(&b':') {
        return None;
    }
    let rest = t.get(close + 2..)?.trim_start();
    if rest.is_empty() {
        return None;
    }
    // The destination: `<...>`, else up to the next space. What follows may only be a title.
    let (dest, after) = match rest.strip_prefix('<') {
        Some(inner) => {
            let end = inner.find('>')?;
            (inner.get(..end)?.to_string(), inner.get(end + 1..)?)
        }
        None => {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            (rest.get(..end)?.to_string(), rest.get(end..)?)
        }
    };
    if dest.is_empty() {
        return None;
    }
    let title = after.trim();
    let titled = title.is_empty()
        || (title.len() >= 2
            && matches!(
                (title.chars().next()?, title.chars().last()?),
                ('"', '"') | ('\'', '\'') | ('(', ')')
            ));
    titled.then_some((label, dest))
}

/// Take the link reference definitions out of `lines`, leaving the rest. Lines inside a fenced
/// code block are left alone: a definition there is code, not a definition. Fences open and
/// close by the same rules [`parse_blocks`] applies, or a line it reads as code would be read
/// here as a definition and deleted.
///
/// A definition has to start a block: CommonMark §4.7 forbids one from interrupting a paragraph,
/// and a line like `[Warning]: unstable` in the middle of one is the author's text. This pass
/// sees lines without the block structure around them, so it takes a definition only after a
/// blank line, at the start of the document, after a heading or thematic break, or after another
/// definition. A definition anywhere else stays in the document and reads as text, which is what
/// it did before definitions were understood at all; deleting a line that was part of a
/// paragraph would lose it silently.
fn take_definitions(lines: &mut Vec<String>, origins: &mut Vec<Range<usize>>) -> Refs {
    let mut at = 0;
    let mut refs = Refs::new();
    let mut open: Option<(char, usize)> = None;
    // The start of the document begins a block.
    let mut starts_block = true;
    let mut comment = false;
    lines.retain(|line| {
        let index = at;
        at += 1;
        let t = line.trim_start_matches([' ', '\t']);
        if comment || (open.is_none() && indent(line) < 4 && t.starts_with("<!--")) {
            comment = !t.contains("-->");
            starts_block = !comment;
            return true;
        }
        // Four spaces of indentation is code, not a fence (`parse_blocks`), on both sides.
        let marker = (indent(line) < 4).then(|| fence(t)).flatten();
        match open {
            Some((c, n)) => {
                // A closing fence holds nothing but its own run of fence characters.
                if marker.is_some_and(|(fc, fl)| fc == c && fl >= n)
                    && t.trim_start_matches(c).trim().is_empty()
                {
                    open = None;
                    starts_block = true;
                }
                return true;
            }
            None => {
                if let Some(f) = marker {
                    open = Some(f);
                    return true;
                }
            }
        }
        if starts_block && let Some((label, dest)) = link_definition(line) {
            // The first definition of a label wins, as CommonMark says, and definitions may
            // follow one another.
            refs.entry(label).or_insert(dest.into());
            if let Some(row) = origins.get_mut(index) {
                *row = usize::MAX..usize::MAX;
            }
            return false;
        }
        starts_block = is_blank(line) || atx_heading(t).is_some() || thematic_break(t);
        true
    });
    origins.retain(|r| r.start != usize::MAX);
    refs
}

struct Footnote {
    label: String,
    body: Vec<String>,
}

pub(super) fn note_id(label: &str) -> String {
    let id: String = label
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || matches!(ch, '-' | '_') {
                ch
            } else {
                '-'
            }
        })
        .take(128)
        .collect();
    if id.is_empty() { "note".into() } else { id }
}

fn take_footnotes(lines: &mut Vec<String>, origins: &mut Vec<Range<usize>>) -> Vec<Footnote> {
    let mut notes = Vec::new();
    let mut kept = Vec::with_capacity(lines.len());
    let mut open: Option<(char, usize)> = None;
    let mut at = 0usize;
    while let Some(line) = lines.get(at) {
        let trimmed = line.trim_start_matches([' ', '\t']);
        let marker = (indent(line) < 4).then(|| fence(trimmed)).flatten();
        if let Some((character, length)) = open {
            if marker.is_some_and(|(c, n)| c == character && n >= length)
                && trimmed.trim_start_matches(character).trim().is_empty()
            {
                open = None;
            }
            kept.push(line.clone());
            at += 1;
            continue;
        }
        if let Some(marker) = marker {
            open = Some(marker);
            kept.push(line.clone());
            at += 1;
            continue;
        }
        let definition = if indent(line) <= 3 && trimmed.starts_with("[^") {
            trimmed.find("]:").and_then(|end| {
                let label = trimmed.get(2..end)?.trim();
                (!label.is_empty()).then(|| {
                    (
                        label.to_string(),
                        trimmed.get(end + 2..).unwrap_or("").trim().to_string(),
                    )
                })
            })
        } else {
            None
        };
        if let Some((label, first)) = definition
            && notes.len() < 1024
        {
            let start = at;
            let mut body = vec![first];
            at += 1;
            while let Some(next) = lines.get(at) {
                if is_blank(next) {
                    let continues = lines.get(at + 1).is_some_and(|line| indent(line) >= 2);
                    if !continues {
                        break;
                    }
                    body.push(String::new());
                    at += 1;
                } else if indent(next) >= 2 && body.len() < 1024 {
                    body.push(strip_indent(next, 4).trim_start().to_string());
                    at += 1;
                } else {
                    break;
                }
            }
            if let Some(rows) = origins.get_mut(start..at) {
                rows.fill(usize::MAX..usize::MAX);
            }
            notes.push(Footnote { label, body });
            continue;
        }
        kept.push(line.clone());
        at += 1;
    }
    origins.retain(|r| r.start != usize::MAX);
    *lines = kept;
    notes
}

/// Parse Markdown text into the flow model.
pub fn parse(text: &str) -> model::Flow {
    parse_with_images(text, &|_| None)
}

/// [`parse`] with a loader for images stored beside the Markdown file.
pub fn parse_with_images(text: &str, load_image: ImageLoader<'_>) -> model::Flow {
    parse_traced(text, load_image, false).0
}

/// Import alongside a transient source index for the desktop page editor.
pub fn import_mapped(
    text: &str,
    load_image: ImageLoader<'_>,
    page: &joyword_model::SectionProps,
) -> (Document, super::SourceMap) {
    let (doc, index) = import_indexed(text, load_image, page);
    (doc, index.objects)
}

pub fn import_indexed(
    text: &str,
    load_image: ImageLoader<'_>,
    page: &joyword_model::SectionProps,
) -> (Document, super::SourceIndex) {
    model::begin_import();
    let normalized;
    let text = if text.contains("\r\n") {
        normalized = text.replace("\r\n", "\n");
        &normalized
    } else {
        text
    };
    let (flow, trace) = parse_traced(text, load_image, true);
    let doc = model::to_doc_in(&flow, page.clone());
    let map = trace.bind(&doc);
    (doc, map)
}

fn parse_traced(
    text: &str,
    load_image: ImageLoader<'_>,
    mapped: bool,
) -> (model::Flow, super::source::Trace) {
    let original = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let (meta, text) = take_front_matter(original);
    let mut origins = Vec::new();
    if mapped {
        let mut at = original.len() - text.len();
        for line in text.split('\n').take(1_000_000) {
            origins.push(at..at + line.len());
            at += line.len() + 1;
        }
    }
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|l| expand_tabs(l.trim_end_matches('\r')))
        .collect();
    let footnotes = take_footnotes(&mut lines, &mut origins);
    let mut refs = take_definitions(&mut lines, &mut origins);
    if !footnotes.is_empty() {
        lines.push(String::new());
        lines.push("---".into());
        lines.push(String::new());
    }
    for note in footnotes {
        let id = note_id(&note.label);
        refs.entry(ref_label(&format!("^{}", note.label)))
            .or_insert_with(|| Arc::from(format!("#fn-{id}")));
        lines.push(format!(
            "<a id=\"fn-{id}\"></a> **{}.** {} [↩](#fnref-{id})",
            note.label,
            note.body.join(" ")
        ));
        lines.push(String::new());
    }
    let mut ctx = BlockContext {
        refs: &refs,
        load_image,
        original,
        origins,
        first: 0,
        graphics: super::graphics::Budget::default(),
    };
    ctx.graphics.trace.enabled = mapped;
    let mut blocks = parse_blocks(&lines, 0, 0, &mut ctx);
    // Front matter fills document properties; a first-level heading remains visible body text.
    let empty = blocks.is_empty();
    if empty {
        blocks.push(FBlock::Para(Para::default()));
    }
    // Empty documents and the synthetic caret paragraph after a final table
    // both need a zero-width insertion point after any hidden metadata.
    if empty || matches!(blocks.last(), Some(FBlock::Table(_))) {
        let end = original.len();
        ctx.graphics
            .trace
            .push(Some(SourceBlock::new(end..end, BlockKind::Paragraph, end)));
    }
    (model::Flow { blocks, meta }, ctx.graphics.trace)
}

fn take_front_matter(text: &str) -> (model::Meta, &str) {
    let mut meta = model::Meta::default();
    let mut lines = text.split_inclusive('\n');
    if !lines.next().is_some_and(|line| line.trim() == "---") {
        return (meta, text);
    }
    let mut offset = text.find('\n').map_or(0, |index| index + 1);
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in lines.take(256) {
        offset = offset.saturating_add(line.len());
        let trimmed = line.trim();
        if matches!(trimmed, "---" | "...") {
            for (key, value) in fields {
                let value = value.trim();
                let list = value
                    .strip_prefix('[')
                    .and_then(|value| value.strip_suffix(']'))
                    .map(|value| {
                        value
                            .split(',')
                            .map(|item| item.trim().trim_matches(['"', '\'']))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_else(|| value.trim_matches(['"', '\'']).to_string());
                match key.to_ascii_lowercase().as_str() {
                    "title" => meta.title = list,
                    "author" | "creator" => meta.author = list,
                    "subject" | "category" => meta.subject = list,
                    "keywords" | "tags" => meta.keywords = list,
                    "description" | "summary" => meta.description = list,
                    "date" | "created" => meta.created = list,
                    _ => {}
                }
            }
            return (meta, text.get(offset..).unwrap_or(""));
        }
        if offset > (64 << 10) {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':')
            && !key.starts_with([' ', '\t', '#'])
        {
            fields.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    (model::Meta::default(), text)
}

/// Leading tabs → spaces (tab stops of 4); the rest of the line is kept.
fn expand_tabs(l: &str) -> String {
    if !l.starts_with([' ', '\t']) || !l.contains('\t') {
        return l.to_string();
    }
    let mut out = String::with_capacity(l.len() + 8);
    let mut col = 0usize;
    let mut rest = l;
    while let Some(c) = rest.chars().next() {
        match c {
            ' ' => {
                out.push(' ');
                col += 1;
            }
            '\t' => {
                let n = 4 - col % 4;
                out.push_str(&" ".repeat(n));
                col += n;
            }
            _ => break,
        }
        rest = &rest[c.len_utf8()..];
    }
    out.push_str(rest);
    out
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start_matches(' ').len()
}

fn is_blank(l: &str) -> bool {
    l.trim().is_empty()
}

/// Strip up to `n` leading spaces.
fn strip_indent(l: &str, n: usize) -> &str {
    let k = indent(l).min(n);
    l.get(k..).unwrap_or("")
}

fn atx_heading(t: &str) -> Option<(u8, &str)> {
    let n = t.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&n) {
        return None;
    }
    let rest = t.get(n..)?;
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let mut body = rest.trim();
    // Optional closing sequence.
    let trimmed = body.trim_end_matches('#');
    if trimmed.len() != body.len() && (trimmed.is_empty() || trimmed.ends_with(' ')) {
        body = trimmed.trim_end();
    }
    Some((n as u8, body))
}

pub(super) fn thematic_break(t: &str) -> bool {
    let mut ch = None;
    let mut n = 0;
    for c in t.chars() {
        match c {
            ' ' | '\t' => {}
            '*' | '-' | '_' => {
                if ch.is_some_and(|x| x != c) {
                    return false;
                }
                ch = Some(c);
                n += 1;
            }
            _ => return false,
        }
    }
    n >= 3
}

fn fence(t: &str) -> Option<(char, usize)> {
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    if c == '`' && t.get(n..).is_some_and(|info| info.contains('`')) {
        return None;
    }
    Some((c, n))
}

#[derive(Clone, Copy, PartialEq)]
struct Marker {
    ordered: bool,
    /// Bullet char or ordered delimiter.
    ch: char,
    /// Bytes of the marker itself (after the indent).
    len: usize,
    start: u32,
}

fn list_marker(t: &str) -> Option<Marker> {
    let first = t.chars().next()?;
    let (m, len) = if matches!(first, '-' | '+' | '*') {
        (
            Marker {
                ordered: false,
                ch: first,
                len: 1,
                start: 1,
            },
            1,
        )
    } else {
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        if !(1..=9).contains(&digits) {
            return None;
        }
        let d = t.get(digits..)?.chars().next()?;
        if d != '.' && d != ')' {
            return None;
        }
        let start = t.get(..digits)?.parse::<u32>().unwrap_or(1);
        (
            Marker {
                ordered: true,
                ch: d,
                len: digits + 1,
                start,
            },
            digits + 1,
        )
    };
    let rest = t.get(len..)?;
    if rest.is_empty() || rest.starts_with([' ', '\t']) {
        Some(m)
    } else {
        None
    }
}

/// Keep the slices in the original row until after locating a cell. Escaped
/// pipes and repeated/empty cell values cannot be located by searching for text.
fn split_row(l: &str) -> Vec<&str> {
    let line = l.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut cells = Vec::new();
    let mut start = 0;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if c == '|' && !escaped {
            cells.push(line[start..i].trim());
            start = i + 1;
        }
        escaped = c == '\\' && !escaped;
    }
    if start < line.len() || cells.is_empty() {
        cells.push(line[start..].trim());
    }
    cells
}

fn delimiter_row(l: &str) -> Option<Vec<Option<Align>>> {
    if !l.contains('-') {
        return None;
    }
    let cells = split_row(l);
    let mut out = Vec::new();
    for c in cells {
        let c = c.trim();
        let left = c.starts_with(':');
        let right = c.ends_with(':');
        let core = c.trim_matches(':');
        if core.is_empty() || !core.chars().all(|x| x == '-') {
            return None;
        }
        out.push(match (left, right) {
            (true, true) => Some(Align::Center),
            (false, true) => Some(Align::Right),
            (true, false) => Some(Align::Left),
            _ => None,
        });
    }
    Some(out)
}

/// Does this line start a block that interrupts a paragraph?
fn interrupts(l: &str) -> bool {
    if indent(l) >= 4 {
        return false;
    }
    let t = l.trim_start_matches([' ', '\t']);
    atx_heading(t).is_some()
        || thematic_break(t)
        || fence(t).is_some()
        || t.starts_with("$$")
        || t.starts_with("\\[")
        || t.starts_with('>')
        || t.starts_with("<!--")
        || list_marker(t).is_some_and(|m| {
            (!m.ordered || m.start == 1) && !is_blank(t.get(m.len..).unwrap_or(""))
        })
}

fn flush_para(
    end: usize,
    lines: &mut Vec<String>,
    out: &mut Vec<FBlock>,
    depth: usize,
    ctx: &mut BlockContext<'_>,
) {
    if lines.is_empty() {
        return;
    }
    let start = end - lines.len();
    let text = join_lines(lines, end, ctx);
    lines.clear();
    let inlines = parse_inlines_with(
        &text,
        &Fmt::default(),
        depth,
        ctx.refs,
        ctx.load_image,
        &mut ctx.graphics,
    );
    if inlines.is_empty() {
        return;
    }
    ctx.mark(
        start..end,
        BlockKind::Paragraph,
        ctx.graphics.trace.content_start(),
    );
    let p = Para {
        inlines,
        ..Default::default()
    };
    out.push(FBlock::Para(p));
}

/// Paragraph lines → text with `\n` for hard breaks and spaces for soft ones.
fn join_lines(lines: &[String], end: usize, ctx: &mut BlockContext<'_>) -> String {
    let mut s = String::new();
    ctx.graphics.trace.begin();
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim_start_matches([' ', '\t']);
        let last = i + 1 == lines.len();
        let hard = !last && line.ends_with('\\') && !line.ends_with("\\\\");
        let piece = if hard {
            &line[..line.len() - 1]
        } else {
            line.trim_end()
        };
        if ctx.graphics.trace.enabled {
            ctx.piece(piece, end - lines.len() + i, &mut 0, s.len());
        }
        s.push_str(piece);
        if !last {
            s.push(if hard || line.ends_with("  ") {
                '\n'
            } else {
                ' '
            });
        }
    }
    s
}

fn code_para(line: &str, language: Option<&str>) -> FBlock {
    let mut p = Para::new(Kind::Code);
    p.code_language = language
        .filter(|language| !language.is_empty())
        .map(|language| language.chars().take(40).collect());
    p.inlines = super::highlight::code_inlines(line, language);
    FBlock::Para(p)
}

fn display_math(latex: &str, budget: &mut super::graphics::Budget) -> FBlock {
    let mut p = Para {
        align: Some(Align::Center),
        ..Default::default()
    };
    p.inlines
        .push(super::math::equation(latex.trim(), true, budget));
    FBlock::Para(p)
}

fn math_block_at(lines: &[String], at: usize) -> Option<(String, usize)> {
    let line = lines.get(at)?.trim();
    // Do not let a missing terminator swallow a following code fence or paragraph.
    let env = line
        .strip_prefix("\\begin{")
        .and_then(|rest| rest.split_once('}'))
        .map(|(env, _)| env)
        .filter(|env| {
            matches!(
                env.trim_end_matches('*'),
                "equation"
                    | "align"
                    | "aligned"
                    | "gather"
                    | "multline"
                    | "displaymath"
                    | "cases"
                    | "matrix"
                    | "pmatrix"
                    | "bmatrix"
                    | "split"
                    | "alignedat"
                    | "alignat"
                    | "gathered"
                    | "array"
                    | "smallmatrix"
                    | "Bmatrix"
                    | "vmatrix"
                    | "Vmatrix"
                    | "dcases"
                    | "rcases"
            )
        });
    let end;
    let (rest, close) = if let Some(env) = env {
        end = format!("\\end{{{env}}}");
        (line, end.as_str())
    } else if let Some(rest) = line.strip_prefix("$$") {
        (rest, "$$")
    } else {
        (line.strip_prefix("\\[")?, "\\]")
    };
    let mut body = String::new();
    for (offset, raw) in std::iter::once(rest)
        .chain(lines[at + 1..].iter().map(String::as_str))
        .take(4096)
        .enumerate()
    {
        let original = raw;
        let raw = original.trim();
        if body.len().saturating_add(original.len()) > 256 << 10
            || (offset > 0
                && (raw.is_empty() || fence(raw).is_some() || atx_heading(raw).is_some()))
        {
            return None;
        }
        if offset != 0 {
            body.push('\n');
        }
        if let Some(last) = original.trim_end().strip_suffix(close) {
            body.push_str(if env.is_some() { original } else { last });
            return (!body.trim().is_empty()).then_some((body, at + offset + 1));
        }
        if raw.contains(close)
            || (offset > 0
                && (raw.starts_with("$$")
                    || raw.starts_with("\\[")
                    || raw
                        .strip_prefix("\\begin{")
                        .and_then(|s| s.split_once('}'))
                        .is_some_and(|(name, _)| Some(name) == env)))
        {
            return None;
        }
        body.push_str(original);
    }
    None
}

fn fence_language(t: &str, fence_len: usize) -> String {
    t.get(fence_len..)
        .unwrap_or("")
        .trim()
        .trim_matches(['{', '}'])
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_start_matches('.')
        .to_ascii_lowercase()
}

struct BlockContext<'a> {
    refs: &'a Refs,
    load_image: ImageLoader<'a>,
    graphics: super::graphics::Budget,
    original: &'a str,
    origins: Vec<Range<usize>>,
    first: usize,
}

impl BlockContext<'_> {
    fn rows(&self, range: Range<usize>) -> Option<Range<usize>> {
        let rows = self.origins.get(self.first..)?.get(range)?;
        // Definitions extracted by the parser are not part of an editable span.
        if rows.windows(2).any(|w| w[0].end + 1 != w[1].start) {
            return None;
        }
        Some(rows.first()?.start..rows.last()?.end)
    }

    fn mark(&mut self, rows: Range<usize>, kind: BlockKind, content: Option<usize>) {
        if !self.graphics.trace.enabled {
            return;
        }
        let span = self.rows(rows).map(|range| {
            let offset = content.unwrap_or(range.start);
            SourceBlock::new(range, kind, offset)
        });
        self.graphics.trace.push(span);
    }

    fn code(&mut self, span: Option<&Range<usize>>, row: usize, line: &str, kind: BlockKind) {
        if !self.graphics.trace.enabled {
            return;
        }
        let content = self.origins.get(self.first + row).and_then(|r| {
            let original = &self.original[r.clone()];
            original
                .strip_suffix(line)
                .map(|prefix| r.start + prefix.len())
        });
        self.graphics.trace.push(
            span.map(|range| SourceBlock::new(range.clone(), kind, content.unwrap_or(range.start))),
        );
    }

    fn block(&mut self, block: &FBlock, lines: Range<usize>) {
        if let FBlock::Para(p) = block
            && let [object] = p.inlines.as_slice()
        {
            self.graphics.trace.record(self.rows(lines), object);
        }
    }

    fn piece(&mut self, text: &str, row: usize, cursor: &mut usize, base: usize) {
        let Some(range) = self.origins.get(self.first + row) else {
            return;
        };
        let line = &self.original[range.clone()];
        // A GFM task marker is displayed as a single checkbox glyph.
        if let Some(body) = text.strip_prefix("☐ ").or_else(|| text.strip_prefix("☑ "))
            && let Some(prefix) = line.trim_end().strip_suffix(body)
            && ["[ ]", "[x]", "[X]"]
                .iter()
                .any(|m| prefix.trim_end().ends_with(*m))
        {
            self.graphics
                .trace
                .piece(base + 4..base + text.len(), range.start + prefix.len());
            return;
        }
        let Some(index) = line.get(*cursor..).and_then(|s| s.find(text)) else {
            // A transformed table cell must never shift a later duplicate
            // onto an earlier source occurrence.
            *cursor = line.len();
            return;
        };
        let start = *cursor + index;
        self.graphics
            .trace
            .piece(base..base + text.len(), range.start + start);
        *cursor = start + text.len();
    }
}

/// Parse block structure. `level` is the list nesting level for lists found here.
fn parse_blocks(
    lines: &[String],
    depth: usize,
    level: u8,
    ctx: &mut BlockContext<'_>,
) -> Vec<FBlock> {
    let (refs, load_image) = (ctx.refs, ctx.load_image);
    let mut out = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(line) = lines.get(i) {
        if is_blank(line) {
            flush_para(i, &mut para, &mut out, depth, ctx);
            i += 1;
            continue;
        }
        let ind = indent(line);
        if ind >= 4 {
            if !para.is_empty() {
                para.push(line.clone());
                i += 1;
                continue;
            }
            parse_indented_code(lines, &mut i, &mut out, ctx);
            continue;
        }
        let t = line.trim_start_matches([' ', '\t']);
        // A standalone break represents one empty, editable visual line.
        // Inline breaks inside prose and cells still use the inline parser.
        if para.is_empty() && t.trim_end() == "<br>" && lines.get(i + 1).is_none_or(|s| is_blank(s))
        {
            ctx.mark(i..i + 1, BlockKind::Paragraph, None);
            out.push(FBlock::Para(Para::default()));
            i += 1;
            continue;
        }
        if let Some((latex, next)) = math_block_at(lines, i) {
            flush_para(i, &mut para, &mut out, depth, ctx);
            let block = display_math(&latex, &mut ctx.graphics);
            ctx.mark(i..next, BlockKind::Math, None);
            ctx.block(&block, i..next);
            out.push(block);
            i = next;
            continue;
        }
        // Setext heading underline.
        if !para.is_empty() {
            let u = t.trim_end();
            if !u.is_empty() && (u.chars().all(|c| c == '=') || (u.chars().all(|c| c == '-'))) {
                let lvl = if u.starts_with('=') { 1 } else { 2 };
                let text = join_lines(&para, i, ctx);
                ctx.mark(
                    i - para.len()..i + 1,
                    BlockKind::Heading(lvl),
                    ctx.graphics.trace.content_start(),
                );
                para.clear();
                let mut p = Para::new(Kind::Heading(lvl));
                p.inlines = parse_inlines_with(
                    &text,
                    &Fmt::default(),
                    depth,
                    refs,
                    load_image,
                    &mut ctx.graphics,
                );
                out.push(FBlock::Para(p));
                i += 1;
                continue;
            }
        }
        if let Some((n, body)) = atx_heading(t) {
            flush_para(i, &mut para, &mut out, depth, ctx);
            let mut p = Para::new(Kind::Heading(n));
            ctx.graphics.trace.begin();
            ctx.piece(body, i, &mut 0, 0);
            ctx.mark(
                i..i + 1,
                BlockKind::Heading(n),
                ctx.graphics.trace.content_start(),
            );
            p.inlines = parse_inlines_with(
                body,
                &Fmt::default(),
                depth,
                refs,
                load_image,
                &mut ctx.graphics,
            );
            out.push(FBlock::Para(p));
            i += 1;
            continue;
        }
        if thematic_break(t) {
            flush_para(i, &mut para, &mut out, depth, ctx);
            ctx.mark(i..i + 1, BlockKind::Rule, None);
            out.push(FBlock::Para(Para::new(Kind::Rule)));
            i += 1;
            continue;
        }
        if let Some((fc, fl)) = fence(t) {
            flush_para(i, &mut para, &mut out, depth, ctx);
            let start = i;
            let language = fence_language(t, fl);
            i += 1;
            let mut code = Vec::new();
            while let Some(l) = lines.get(i) {
                i += 1;
                let lt = l.trim_start_matches([' ', '\t']);
                if indent(l) < 4
                    && fence(lt).is_some_and(|(c, n)| c == fc && n >= fl)
                    && lt.trim_start_matches(fc).trim().is_empty()
                {
                    break;
                }
                code.push(strip_indent(l, ind).to_string());
            }
            let source = code.join("\n");
            if language == "mermaid"
                && let Some(mut image) = ctx.graphics.render(&source)
            {
                image.alt = mermaid::source_alt(&source);
                let block = FBlock::Para(Para {
                    align: Some(Align::Center),
                    inlines: vec![Inline::Image(image)],
                    spacing: super::model::Spacing {
                        before: Some(6.0),
                        after: Some(6.0),
                        ..Default::default()
                    },
                    ..Default::default()
                });
                ctx.mark(start..i, BlockKind::Mermaid, None);
                ctx.block(&block, start..i);
                out.push(block);
            } else if matches!(language.as_str(), "math" | "latex") && !source.trim().is_empty() {
                let block = display_math(&source, &mut ctx.graphics);
                ctx.mark(start..i, BlockKind::Math, None);
                ctx.block(&block, start..i);
                out.push(block);
            } else {
                // Keep an empty fence clickable, including a not-yet-written diagram.
                if code.is_empty() {
                    code.push(String::new());
                }
                let kind = if language == "mermaid" {
                    BlockKind::Mermaid
                } else {
                    BlockKind::Code
                };
                // Check source continuity once, even for very large fences.
                let span = ctx.rows(start..i);
                for (index, line) in code.iter().enumerate() {
                    ctx.code(span.as_ref(), start + 1 + index, line, kind);
                    let mut block = code_para(line, Some(&language));
                    if let FBlock::Para(p) = &mut block {
                        p.spacing.before = (index == 0).then_some(6.0);
                        p.spacing.after = (index + 1 == code.len()).then_some(7.0);
                    }
                    out.push(block);
                }
            }
            continue;
        }
        if t.starts_with("<!--") {
            flush_para(i, &mut para, &mut out, depth, ctx);
            while let Some(l) = lines.get(i) {
                i += 1;
                if l.contains("-->") {
                    break;
                }
            }
            continue;
        }
        if t.starts_with('>') {
            flush_para(i, &mut para, &mut out, depth, ctx);
            parse_quote(lines, &mut i, depth, level, ctx, &mut out);
            continue;
        }
        if para.is_empty()
            && t.contains('|')
            && let Some(aligns) = lines.get(i + 1).and_then(|l| delimiter_row(l))
        {
            let head = split_row(t);
            if head.len() == aligns.len() {
                let start = i;
                let first_cell = ctx.graphics.trace.blocks.len();
                let mut table = FTable::default();
                let mut cell = |raw: Option<&str>, header: bool, a: Option<Align>, row: usize| {
                    let s = raw.unwrap_or_default();
                    ctx.graphics.trace.begin();
                    if ctx.graphics.trace.enabled {
                        let span = raw.and_then(|cell| {
                            let slice = lines[row].substr_range(cell)?;
                            let r = ctx.origins.get(ctx.first + row)?;
                            let prefix = ctx.original[r.clone()].strip_suffix(&lines[row])?;
                            let start = r.start + prefix.len() + slice.start;
                            Some(SourceBlock::new(
                                start..start + cell.len(),
                                BlockKind::Cell,
                                start,
                            ))
                        });
                        if let Some(block) = &span {
                            let mut offset = 0;
                            let mut source = block.range.start;
                            for piece in s.split(r"\|") {
                                ctx.graphics
                                    .trace
                                    .piece(offset..offset + piece.len(), source);
                                source += piece.len() + 2;
                                offset += piece.len() + 1;
                            }
                        }
                        ctx.graphics.trace.push(span);
                    }
                    let text = s.replace(r"\|", "|");
                    let p = Para {
                        align: a,
                        inlines: parse_inlines_with(
                            &text,
                            &Fmt::default(),
                            depth,
                            refs,
                            load_image,
                            &mut ctx.graphics,
                        ),
                        ..Default::default()
                    };
                    Cell {
                        blocks: vec![FBlock::Para(p)],
                        header,
                        shading: header.then_some(Rgb(0xE9, 0xF1, 0xFC)),
                        margins: Some([4., 6., 4., 6.]),
                        borders: Some(Borders::box_(Border {
                            style: BorderStyle::Single,
                            width: 0.5,
                            color: Some(Rgb(0xB7, 0xC8, 0xDD)),
                            space: 0.,
                        })),
                        ..Default::default()
                    }
                };
                table.rows.push(
                    head.iter()
                        .zip(&aligns)
                        .map(|(s, a)| cell(Some(s), true, *a, i))
                        .collect(),
                );
                i += 2;
                while let Some(l) = lines.get(i) {
                    if is_blank(l) || !l.contains('|') || interrupts(l) {
                        break;
                    }
                    let cells = split_row(l);
                    table.rows.push(
                        aligns
                            .iter()
                            .enumerate()
                            .map(|(column, a)| cell(cells.get(column).copied(), false, *a, i))
                            .collect(),
                    );
                    i += 1;
                }
                if let Some(Some(cell)) = ctx.graphics.trace.blocks.get(first_cell)
                    && let Some(range) = ctx.rows(start..i)
                {
                    ctx.graphics.trace.tables.insert(cell.range.start, range);
                }
                out.push(FBlock::Table(table));
                continue;
            }
        }
        if let Some(m) = list_marker(t)
            && (para.is_empty()
                || ((!m.ordered || m.start == 1) && !is_blank(t.get(m.len..).unwrap_or(""))))
        {
            flush_para(i, &mut para, &mut out, depth, ctx);
            i = parse_list(lines, i, depth, level, &mut out, ctx);
            continue;
        }
        para.push(line.clone());
        i += 1;
    }
    flush_para(i, &mut para, &mut out, depth, ctx);
    out
}

fn parse_indented_code(
    lines: &[String],
    i: &mut usize,
    out: &mut Vec<FBlock>,
    ctx: &mut BlockContext<'_>,
) {
    let start = *i;
    let mut code: Vec<&str> = Vec::new();
    while let Some(line) = lines.get(*i) {
        if is_blank(line) {
            code.push("");
        } else if indent(line) >= 4 {
            code.push(strip_indent(line, 4));
        } else {
            break;
        }
        *i += 1;
    }
    while code.last().is_some_and(|line| line.is_empty()) {
        code.pop();
    }
    let span = ctx.rows(start..start + code.len());
    for (n, line) in code.iter().enumerate() {
        ctx.code(span.as_ref(), start + n, line, BlockKind::Code);
        out.push(code_para(line, None));
    }
}

fn parse_quote(
    lines: &[String],
    i: &mut usize,
    depth: usize,
    level: u8,
    ctx: &mut BlockContext<'_>,
    out: &mut Vec<FBlock>,
) {
    let mut inner = Vec::new();
    while let Some(line) = lines.get(*i) {
        let trimmed = line.trim_start_matches([' ', '\t']);
        if indent(line) < 4 && trimmed.starts_with('>') {
            let content = &trimmed[1..];
            inner.push(content.strip_prefix(' ').unwrap_or(content).to_string());
        } else if !is_blank(line)
            && !interrupts(line)
            && inner.last().is_some_and(|line| !is_blank(line))
        {
            inner.push(line.clone());
        } else {
            break;
        }
        *i += 1;
    }
    if depth >= MAX_NEST {
        ctx.mark(*i - inner.len()..*i, BlockKind::Quote, None);
        let mut p = Para::new(Kind::Quote);
        p.push_text(&inner.join(" "), &Fmt::default());
        out.push(FBlock::Para(p));
        return;
    }
    let first = ctx.first;
    ctx.first += *i - inner.len();
    let mark = ctx.graphics.trace.blocks.len();
    let nested = parse_blocks(&inner, depth + 1, level, ctx);
    if let Some(spans) = ctx.graphics.trace.blocks.get_mut(mark..) {
        for span in spans.iter_mut().flatten() {
            if span.kind == BlockKind::Paragraph {
                span.kind = BlockKind::Quote;
            }
        }
    }
    ctx.first = first;
    for mut block in nested {
        if let FBlock::Para(p) = &mut block
            && p.kind == Kind::Normal
        {
            p.kind = Kind::Quote;
            p.align.get_or_insert(Align::Left);
            p.spacing.left = Some(14.0);
            p.borders = Some(Borders {
                left: Some(Border {
                    style: BorderStyle::Single,
                    width: 2.5,
                    color: Some(Rgb(0x73, 0x96, 0xBF)),
                    space: 6.,
                }),
                ..Default::default()
            });
        }
        out.push(block);
    }
}

fn marker_space(ind: usize, marker_len: usize, after: &str) -> (usize, usize) {
    let mut cols = 0;
    let mut bytes = 0;
    let mut rest = after;
    while let Some(c) = rest.chars().next() {
        match c {
            ' ' => {
                cols += 1;
                bytes += 1;
                rest = &rest[1..];
                if cols >= 4 {
                    break;
                }
            }
            '\t' => {
                let col = ind + marker_len + cols;
                let n = 4 - col % 4;
                cols += n;
                bytes += 1;
                break;
            }
            _ => break,
        }
    }
    (cols, bytes)
}

/// Parse a list starting at `lines[i]`; returns the index after it.
fn parse_list(
    lines: &[String],
    mut i: usize,
    depth: usize,
    level: u8,
    out: &mut Vec<FBlock>,
    ctx: &mut BlockContext<'_>,
) -> usize {
    let Some(first) = lines
        .get(i)
        .and_then(|l| list_marker(l.trim_start_matches([' ', '\t'])))
    else {
        return i + 1;
    };
    while let Some(line) = lines.get(i) {
        let ind = indent(line);
        if ind >= 4 {
            break;
        }
        let t = line.trim_start_matches([' ', '\t']);
        let Some(m) = list_marker(t) else { break };
        if m.ordered != first.ordered || m.ch != first.ch {
            break;
        }
        let after = t.get(m.len..).unwrap_or("");
        let (spaces, skip) = if indent(after) > 4 {
            (1, 1)
        } else if after.starts_with([' ', '\t']) {
            marker_space(ind, m.len, after)
        } else {
            (0, 0)
        };
        let content_indent = if is_blank(after) {
            ind + m.len + 1
        } else {
            ind + m.len + spaces
        };
        let mut item0 = if is_blank(after) {
            String::new()
        } else {
            after.get(skip.min(after.len())..).unwrap_or("").to_string()
        };
        for (marker, shown) in [("[ ]", "☐"), ("[x]", "☑"), ("[X]", "☑")] {
            if let Some(rest) = item0.strip_prefix(marker)
                && rest.starts_with(char::is_whitespace)
            {
                item0 = format!("{shown} {}", rest.trim_start());
                break;
            }
        }
        let item_start = i;
        let mut item: Vec<String> = vec![item0];
        i += 1;
        while let Some(l) = lines.get(i) {
            if is_blank(l) {
                item.push(String::new());
            } else if indent(l) >= content_indent {
                item.push(strip_indent(l, content_indent).to_string());
            } else if item.last().is_some_and(|x| !is_blank(x))
                && !interrupts(l)
                && list_marker(l.trim_start_matches([' ', '\t'])).is_none()
            {
                // Lazy continuation of the item's paragraph.
                item.push(l.trim_start_matches([' ', '\t']).to_string());
            } else {
                break;
            }
            i += 1;
        }
        // Blank lines at the end of an item belong between items.
        while item.len() > 1 && item.last().is_some_and(String::is_empty) {
            item.pop();
        }
        let li = ListInfo {
            ordered: first.ordered,
            level: level.min(8),
            start: first.start,
        };
        let mark = ctx.graphics.trace.blocks.len();
        let inner = if depth >= MAX_NEST {
            ctx.mark(item_start..item_start + item.len(), BlockKind::List, None);
            let mut p = Para::default();
            p.push_text(&item.join(" "), &Fmt::default());
            vec![FBlock::Para(p)]
        } else {
            ctx.first += item_start;
            let nested = parse_blocks(&item, depth + 1, level.saturating_add(1).min(8), ctx);
            ctx.first -= item_start;
            nested
        };
        // Nested parsing emits one span per paragraph (including cells).
        // Keep the same order as the list builder when it joins continuations.
        let trace = &mut ctx.graphics.trace;
        let mut spans = if mark < trace.blocks.len() {
            trace.blocks.split_off(mark)
        } else {
            Vec::new()
        }
        .into_iter();
        let mut placed = false;
        if inner.is_empty() {
            ctx.mark(item_start..item_start + 1, BlockKind::List, None);
            out.push(FBlock::Para(Para {
                list: Some(li),
                ..Default::default()
            }));
            placed = true;
        }
        for b in inner {
            match b {
                FBlock::Para(mut p) if p.list.is_none() => {
                    let mut span = spans.next().flatten();
                    if let Some(block) = &mut span
                        && matches!(block.kind, BlockKind::Paragraph | BlockKind::Quote)
                    {
                        block.kind = BlockKind::List;
                    }
                    if !placed {
                        ctx.graphics.trace.push(span);
                        p.list = Some(li);
                        placed = true;
                        out.push(FBlock::Para(p));
                    } else if let Some(FBlock::Para(prev)) = out.last_mut()
                        && prev.list.is_some_and(|x| x.level == li.level)
                    {
                        if let Some(previous) = ctx.graphics.trace.blocks.last_mut() {
                            if let (Some(first), Some(next)) = (&mut *previous, span) {
                                first.range.end = next.range.end;
                            } else {
                                *previous = None;
                            }
                        }
                        // A continuation paragraph joins the item with a line break.
                        prev.push_text("\n", &Fmt::default());
                        prev.inlines.extend(p.inlines);
                    } else {
                        ctx.graphics.trace.push(span);
                        p.list = Some(li);
                        out.push(FBlock::Para(p));
                    }
                }
                FBlock::Para(p) => {
                    if !placed {
                        ctx.graphics.trace.push(None);
                        // The item starts with a nested list: give it an empty first line.
                        out.push(FBlock::Para(Para {
                            list: Some(li),
                            ..Default::default()
                        }));
                        placed = true;
                    }
                    ctx.graphics.trace.push(spans.next().flatten());
                    out.push(FBlock::Para(p));
                }
                other => {
                    if let FBlock::Table(t) = &other {
                        for _ in t.rows.iter().flatten() {
                            ctx.graphics.trace.push(spans.next().flatten());
                        }
                    }
                    placed = true;
                    out.push(other);
                }
            }
        }
        // Blank lines between items.
        while lines.get(i).is_some_and(|l| is_blank(l)) {
            let next_is_item = lines.get(i + 1).is_some_and(|l| {
                indent(l) < 4
                    && list_marker(l.trim_start_matches([' ', '\t']))
                        .is_some_and(|m| m.ordered == first.ordered && m.ch == first.ch)
            });
            if !next_is_item {
                return i;
            }
            i += 1;
        }
    }
    i
}
