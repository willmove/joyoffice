//! Structural parts of tracked insertions that cannot be resolved as text runs.

use super::{BTreeSet, CmdError, InlineObject, PartKind, Pos, Session, StoryRef};
use joyword_model::{Block, Blocks, Document, Table};

/// Immediately after note insertion the caret is in its story. The revision is
/// on the reference in the body, unless the note's text has its own change.
pub(super) fn note_anchor(s: &Session) -> Option<Pos> {
    let StoryRef::Part(id) = s.sel.focus.story else {
        return None;
    };
    if !s.sel.is_collapsed()
        || !matches!(
            s.doc.parts.get(&id)?.kind,
            PartKind::Footnote | PartKind::Endnote
        )
    {
        return None;
    }
    let p = s.doc.para_at(&s.sel.focus)?;
    if p.runs
        .iter()
        .any(|r| r.props.ins.is_some() || r.props.del.is_some() || r.props.fmt_change.is_some())
        || p.mark.ins.is_some()
        || p.mark.del.is_some()
        || p.props.fmt_change.is_some()
    {
        return None;
    }
    for path in s.doc.para_paths(StoryRef::Body) {
        let Some(p) = s.doc.para(StoryRef::Body, &path) else {
            continue;
        };
        for (off, obj) in p.objects_with_offsets() {
            if matches!(obj, InlineObject::NoteRef { id: target, .. } if *target == id)
                && p.props_at(off + joyword_model::para::OBJ.len_utf8())
                    .ins
                    .is_some()
            {
                return Some(Pos {
                    story: StoryRef::Body,
                    path,
                    off,
                });
            }
        }
    }
    None
}

/// External references only: a note's marker in its own story is not a reference to keep.
pub(super) fn referenced_notes(doc: &Document) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    if !doc
        .parts
        .values()
        .any(|p| matches!(p.kind, PartKind::Footnote | PartKind::Endnote))
    {
        return ids;
    }
    for story in
        std::iter::once(StoryRef::Body).chain(doc.parts.keys().copied().map(StoryRef::Part))
    {
        for path in doc.para_paths(story) {
            let Some(p) = doc.para(story, &path) else {
                continue;
            };
            for obj in &p.objects {
                if let InlineObject::NoteRef { id, .. } = obj
                    && story != StoryRef::Part(*id)
                {
                    ids.insert(*id);
                }
            }
        }
    }
    ids
}

/// Discard only notes whose last reference this resolution removed. Leave imported
/// orphan stories and notes still used by another reference intact.
pub(super) fn remove_detached_notes(doc: &mut Document, before: BTreeSet<u32>) {
    if before.is_empty() {
        return;
    }
    let kept = referenced_notes(doc);
    for id in before.difference(&kept) {
        if doc
            .parts
            .get(id)
            .is_some_and(|p| matches!(p.kind, PartKind::Footnote | PartKind::Endnote))
        {
            doc.parts.remove(id);
        }
    }
}

/// Resolve row insertions before paragraph marks. Once the table is gone a split
/// paragraph on its two sides can be rejoined by the normal paragraph resolver.
pub(super) fn resolve_rows(blocks: &mut Blocks, accept: bool, depth: usize) {
    if depth >= joyword_model::table::MAX_TABLE_DEPTH {
        return;
    }
    let before = blocks.len();
    blocks.retain_mut(|b| {
        let Some(t) = b.as_table() else { return true };
        if !accept && !t.rows.is_empty() && t.rows.iter().all(|r| r.props.ins.is_some()) {
            return false;
        }
        let Block::Table(t) = std::sync::Arc::make_mut(b) else {
            return true;
        };
        for i in (0..t.rows.len()).rev() {
            if t.rows[i].props.ins.take().is_some() && !accept {
                t.delete_row(i);
                continue;
            }
            for cell in &mut t.rows[i].cells {
                resolve_rows(&mut cell.blocks, accept, depth + 1);
            }
        }
        true
    });
    if blocks.len() != before && blocks.is_empty() {
        blocks.push(joyword_model::para_block(joyword_model::Paragraph::new()));
    }
}

/// Rows inserted together as a new table are one entry in the reviewing pane.
pub(super) fn whole_table(t: &Table) -> Option<u32> {
    let rev = t.rows.first()?.props.ins?;
    t.rows
        .iter()
        .all(|r| r.props.ins == Some(rev))
        .then_some(rev)
}

pub(super) fn resolve_at_cell(s: &mut Session, at: &Pos, accept: bool) -> Result<bool, CmdError> {
    let Some((tp, row, _)) = at.path.cell() else {
        return Ok(false);
    };
    let Some(t) = s.doc.table(at.story, &tp) else {
        return Ok(false);
    };
    if t.rows.get(row).is_none_or(|r| r.props.ins.is_none()) {
        return Ok(false);
    }
    if let Some(rev) = whole_table(t) {
        if accept {
            for r in &mut s.doc.table_mut(at.story, &tp)?.rows {
                r.props.ins = None;
            }
        } else {
            s.doc.remove_block(at.story, &tp)?;
        }
        if let Some(i) = tp.last().checked_sub(1) {
            let prev = tp.with_last(i);
            if s.doc
                .para(at.story, &prev)
                .is_some_and(|p| p.mark.ins == Some(rev))
            {
                if !accept {
                    crate::cmd::join_next_para(s, at.story, &prev)?;
                } else {
                    let p = s.doc.para_mut(at.story, &prev)?;
                    p.mark.ins = None;
                    p.touch();
                }
            }
        }
    } else {
        let t = s.doc.table_mut(at.story, &tp)?;
        if accept {
            t.rows[row].props.ins = None;
        } else {
            t.delete_row(row);
        }
    }
    s.clamp_selection();
    Ok(true)
}
