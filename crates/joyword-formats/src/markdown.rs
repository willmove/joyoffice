//! Markdown: CommonMark constructs, GitHub extensions, LaTeX math and Mermaid diagrams.
//!
//! Import covers headings, paragraphs and breaks, quotes, lists and task lists, fenced/indented
//! code with language-aware highlighting, thematic breaks, GFM tables, YAML front matter,
//! footnotes, formatted spans, links and autolinks. `$…$`, `$$…$$`, `\(...\)` and `\[...\]`
//! use editable equation objects or source-backed, outlined math. Fenced Mermaid blocks are laid out and rasterized locally;
//! no script or network content runs. Images come from `data:` URIs or the caller's bounded loader.
//!
//! Export preserves equation math, code languages, task state, metadata, Mermaid source and the
//! original image destination when one was imported. Pictures without a destination use an
//! `![alt](media-name)` placeholder.

use std::collections::HashMap;
use std::sync::Arc;

use joyword_model::{Align, Document};

use crate::html::decode_entity;
use crate::model::{self, Cell, FBlock, FTable, Fmt, Inline, Kind, ListInfo, Para, make_img};

mod blocks;
mod export;
mod graphics;
mod highlight;
pub use highlight::code_runs;
mod inlines;
mod math;
mod mermaid;
mod source;
mod visual;
pub use blocks::{import_indexed, import_mapped};
pub use source::{BlockKind, SourceBlock, SourceIndex, SourceMap};
pub use visual::{matches_visual, visual_source};

pub use blocks::{
    Refs, import, import_on, import_on_with_images, import_with_images, parse, parse_with_images,
};
pub(crate) use export::escape;
pub use export::export;
#[cfg(test)]
use export::{escape_line_start, inlines_md, table_md, write_blocks};
pub use inlines::parse_inlines;

pub type ImageLoader<'a> = &'a dyn Fn(&str) -> Option<Arc<Vec<u8>>>;

#[cfg(test)]
mod tests;
