//! ClipboardItem conversion only. Reading and writing the OS clipboard stays
//! in the event handler, after validation and before deleting a cut range.
use super::{ClipboardItem, Command, Presentation, TextFragment};
use joydeck_model::TextBody;

pub(super) type ClipboardToken = [u8; 16];

pub(super) fn copy(
    plain: &str,
    body: TextBody,
    model: &Presentation,
    document: Option<ClipboardToken>,
) -> Result<ClipboardItem, String> {
    let fragment = TextFragment::capture(body, model, document)?;
    let metadata = serde_json::to_string(&fragment).map_err(|error| error.to_string())?;
    if metadata.len() > TextFragment::MAX_METADATA {
        return Err("富文字超过剪贴板上限，请缩小选区或复制整个对象".into());
    }
    Ok(ClipboardItem::new_string_with_metadata(
        plain.into(),
        metadata,
    ))
}

pub(super) fn internal_text(item: Option<&ClipboardItem>) -> Option<TextFragment> {
    item.and_then(ClipboardItem::metadata)
        .filter(|m| m.len() <= TextFragment::MAX_METADATA)
        .and_then(|m| serde_json::from_str::<TextFragment>(m).ok())
        .filter(TextFragment::supported)
}

pub(super) fn canvas_text(
    item: Option<&ClipboardItem>,
    in_table: bool,
    model: &Presentation,
    local: Option<ClipboardToken>,
) -> Option<Result<(Command, bool), String>> {
    if in_table {
        return None; // A cell selection outside inline editing accepts TSV.
    }
    internal_text(item).map(|fragment| {
        let prepared = fragment.prepare(model, local)?;
        let adjusted = prepared.adjusted;
        Ok((prepared.on_canvas(model)?, adjusted))
    })
}

#[cfg(test)]
#[path = "clipboard/tests.rs"]
mod tests;
