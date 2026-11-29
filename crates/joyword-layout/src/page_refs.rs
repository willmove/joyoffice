//! Resolve output page references from paragraphs already placed on physical pages.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use joyword_model::{Document, InlineObject, Paragraph, PartKind, Path, StoryRef};

use crate::fields::{BookmarkPages, page_reference_target};
use crate::headers::marks_key;
use crate::{DocLayout, Placed};

/// Whether output can relayout a page reference in the body, a text box or a note.
pub fn has_output_page_references(doc: &Document) -> bool {
    output_targets(doc).next().is_some()
}

fn output_targets(doc: &Document) -> impl Iterator<Item = &str> {
    paragraphs(doc, flow_stories(doc))
        .flat_map(|(_, _, p)| p.objects.iter().filter_map(reference_target))
}

fn reference_target(object: &InlineObject) -> Option<&str> {
    match object {
        InlineObject::Field {
            instr,
            locked: false,
            ..
        } => page_reference_target(instr),
        _ => None,
    }
}

fn flow_stories(doc: &Document) -> impl Iterator<Item = StoryRef> + '_ {
    std::iter::once(StoryRef::Body).chain(doc.parts.iter().filter_map(|(&id, part)| {
        matches!(
            part.kind,
            PartKind::TextBox | PartKind::Footnote | PartKind::Endnote
        )
        .then_some(StoryRef::Part(id))
    }))
}

fn paragraphs(
    doc: &Document,
    stories: impl Iterator<Item = StoryRef>,
) -> impl Iterator<Item = (StoryRef, Path, &Paragraph)> {
    stories.flat_map(move |story| {
        doc.para_paths(story).into_iter().filter_map(move |path| {
            let paragraph = doc.para(story, &path)?;
            Some((story, path, paragraph))
        })
    })
}

pub(crate) struct PageReferences {
    starts: HashMap<(StoryRef, Path), Vec<(usize, String)>>,
    missing: Arc<BTreeSet<String>>,
}

#[derive(PartialEq)]
pub(crate) struct ResolvedPageReferences {
    pub pages: Arc<BookmarkPages>,
    pub missing: Arc<BTreeSet<String>>,
    pub key: u64,
}

impl PageReferences {
    pub(crate) fn collect(doc: &Document) -> Option<Self> {
        let mut wanted: HashSet<_> = output_targets(doc).collect();
        if wanted.is_empty() {
            return None;
        }

        let mut starts = HashMap::new();
        let stories =
            std::iter::once(StoryRef::Body).chain(doc.parts.keys().copied().map(StoryRef::Part));
        for (story, path, p) in paragraphs(doc, stories) {
            if p.objects
                .iter()
                .any(|obj| matches!(obj, InlineObject::BookmarkStart { .. }))
            {
                let marks: Vec<_> = p
                    .objects_with_offsets()
                    .filter_map(|(off, object)| match object {
                        InlineObject::BookmarkStart { name } if wanted.remove(name.as_str()) => {
                            Some((off, name.clone()))
                        }
                        _ => None,
                    })
                    .collect();
                if !marks.is_empty() {
                    starts.insert((story, path), marks);
                }
                if wanted.is_empty() {
                    break;
                }
            }
        }
        Some(Self {
            starts,
            missing: Arc::new(wanted.into_iter().map(str::to_owned).collect()),
        })
    }

    pub(crate) fn resolve(&self, doc: &Document, layout: &DocLayout) -> ResolvedPageReferences {
        let sections = doc.sections();
        let mut pages = BookmarkPages::new();
        for (position, marks) in &self.starts {
            let Some(pieces) = layout.index.get(position) else {
                continue;
            };
            for &(pi, ii) in pieces {
                let page = &layout.pages[pi];
                let Placed::Lines { para, l0, l1, .. } = &page.items[ii] else {
                    continue;
                };
                let format = sections
                    .get(page.section)
                    .map(|(_, section)| section.page_num_format)
                    .unwrap_or_default();
                // Each piece visits only the marks on its own lines. TOC bookmarks can be numerous.
                let from = para.line_offset_boundary(*l0);
                let to = para.line_offset_boundary(*l1);
                let first = marks.partition_point(|(off, _)| *off < from);
                for (_, name) in marks[first..].iter().take_while(|(off, _)| *off < to) {
                    pages.entry(name.clone()).or_insert((page.number, format));
                }
            }
        }
        ResolvedPageReferences {
            key: marks_key(&pages, &self.missing),
            pages: Arc::new(pages),
            missing: Arc::clone(&self.missing),
        }
    }
}
