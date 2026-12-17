//! Exact byte ranges in the LF, BOM-free source used by both Markdown editors.
//! The parser records only objects it actually emitted, never a text search for
//! a formula in the document (identical code spans/objects are common).
use super::{Document, Inline};
use joyword_model::{InlineObject, Pos, StoryRef};
use std::{collections::HashMap, ops::Range};

pub type SourceMap = HashMap<Pos, Range<usize>>;

/// One import checkpoint. A code fence spans several Word paragraphs, but
/// every table cell has its own independently editable source interval.
#[derive(Default)]
pub struct SourceIndex {
    pub objects: SourceMap,
    pub blocks: HashMap<joyword_model::Path, SourceBlock>,
    pub tables: HashMap<joyword_model::Path, Range<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    List,
    Quote,
    Cell,
    Code,
    Mermaid,
    Math,
    Rule,
}

#[derive(Clone, Debug)]
pub struct SourceBlock {
    pub range: Range<usize>,
    pub kind: BlockKind,
    /// Offset of the visible line in the source, e.g. after a list prefix.
    pub content: usize,
}

impl SourceBlock {
    pub(super) fn new(range: Range<usize>, kind: BlockKind, content: usize) -> Self {
        Self {
            content: content.clamp(range.start, range.end),
            range,
            kind,
        }
    }
}

#[derive(Default)]
pub(super) struct Trace {
    pub enabled: bool,
    objects: Vec<Option<Range<usize>>>,
    pub blocks: Vec<Option<SourceBlock>>,
    blocks_overflow: bool,
    pub tables: HashMap<usize, Range<usize>>,
    pieces: Vec<(Range<usize>, usize)>,
    overflow: bool,
}

impl Trace {
    pub fn begin(&mut self) {
        self.pieces.clear();
    }

    /// Each segment maps part of the joined paragraph back to an authored line.
    pub fn piece(&mut self, part: Range<usize>, source: usize) {
        if self.enabled && !part.is_empty() {
            self.pieces.push((part, source));
        }
    }

    pub fn inline(&mut self, paragraph: &str, token: &str, object: &Inline) {
        if !self.enabled {
            return;
        }
        let span = paragraph.substr_range(token).and_then(|range| {
            let i = self
                .pieces
                .partition_point(|(part, _)| part.end <= range.start);
            let (part, offset) = self.pieces.get(i)?;
            if range.start < part.start || range.end > part.end {
                return None;
            }
            let at = offset + (range.start - part.start);
            Some(at..at + token.len())
        });
        self.record(span, object);
    }

    pub fn record(&mut self, range: Option<Range<usize>>, object: &Inline) {
        if !self.enabled || !matches!(object, Inline::Equation { .. } | Inline::Image(_)) {
            return;
        }
        if self.objects.len() >= 65536 {
            self.overflow = true;
            return;
        }
        self.objects.push(range);
    }

    pub fn push(&mut self, block: Option<SourceBlock>) {
        if self.enabled && !self.blocks_overflow {
            if self.blocks.len() >= 131072 {
                self.blocks_overflow = true;
                self.blocks.clear();
            } else {
                self.blocks.push(block);
            }
        }
    }

    pub fn content_start(&self) -> Option<usize> {
        self.pieces.first().map(|(_, start)| *start)
    }

    pub fn bind(mut self, doc: &Document) -> SourceIndex {
        let mut index = SourceIndex::default();
        let story = StoryRef::Body;
        if !self.blocks_overflow && !self.blocks.is_empty() {
            let paths = doc.para_paths(story);
            // Conversion limits can truncate a table. Never shift later cells.
            if paths.len() == self.blocks.len() {
                for (path, block) in paths.into_iter().zip(self.blocks.drain(..)) {
                    if let Some(block) = block {
                        if let Some((table, 0, 0)) = path.cell()
                            && let Some(range) = self.tables.remove(&block.range.start)
                        {
                            index.tables.insert(table, range);
                        }
                        index.blocks.insert(path, block);
                    }
                }
            }
        }
        index.objects = self.bind_objects(doc);
        index
    }

    fn bind_objects(self, doc: &Document) -> SourceMap {
        let mut map = SourceMap::new();
        if self.objects.is_empty() || self.overflow {
            return map;
        }
        let mut ranges = self.objects.into_iter();
        let story = StoryRef::Body;
        for path in doc.para_paths(story) {
            let Some(p) = doc.para(story, &path) else {
                continue;
            };
            for (off, obj) in p.objects_with_offsets() {
                let mapped = match obj {
                    InlineObject::Equation { .. } => true,
                    InlineObject::Image { alt, .. } => {
                        alt.starts_with(super::mermaid::SOURCE_PREFIX)
                            || alt.starts_with("joyoffice:latex:")
                    }
                    _ => false,
                };
                if !mapped {
                    continue;
                }
                // Import limits can truncate objects. Never bind a shifted index.
                let Some(range) = ranges.next() else {
                    return SourceMap::new();
                };
                if let Some(range) = range {
                    map.insert(
                        Pos {
                            story,
                            path: path.clone(),
                            off,
                        },
                        range,
                    );
                }
            }
        }
        if ranges.next().is_some() {
            return SourceMap::new();
        }
        map
    }
}
