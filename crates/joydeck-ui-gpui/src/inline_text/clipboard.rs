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
#[allow(clippy::unwrap_used, reason = "Test assertions")]
mod tests {
    use super::*;
    use joydeck_engine::{Session, original_bindings};

    #[test]
    fn internal_text_beats_the_plain_canvas_fallback_but_leaves_grid_paste_alone() {
        let model = Presentation::default();
        let mut body = TextBody::from_text("中文甲\t乙😀");
        body.paragraphs[0].runs[0].props.bold = Some(true);
        let item = copy(&body.text(), body.clone(), &model, Some([1; 16])).unwrap();
        assert_eq!(item.text().unwrap(), body.text());
        assert!(canvas_text(Some(&item), true, &model, Some([2; 16])).is_none());
        let (command, adjusted) = canvas_text(Some(&item), false, &model, Some([2; 16]))
            .unwrap()
            .unwrap();
        assert!(!adjusted);
        let mut session = Session::new(model.clone(), original_bindings(&model), true);
        session.execute(command).unwrap();
        let pasted = session.model().slides[0]
            .shapes
            .last()
            .unwrap()
            .text
            .as_ref()
            .unwrap();
        assert_eq!(pasted.text(), body.text());
        assert_eq!(pasted.paragraphs[0].runs[0].props.bold, Some(true));
        let plain = ClipboardItem::new_string_with_metadata(body.text(), "unrelated".into());
        assert!(canvas_text(Some(&plain), false, &model, None).is_none());
    }

    #[test]
    fn oversize_fails_before_cut_and_unresolved_images_cannot_retarget_local_media() {
        let mut model = Presentation::default();
        let image = model
            .add_media("large.png", "image/png", vec![251; 300_000])
            .unwrap();
        let mut body = TextBody::from_text("选区");
        body.paragraphs[0].props.bullet =
            Some(joydeck_model::text::Bullet::Picture { media: image });
        assert!(copy("选区", body.clone(), &model, None).is_err());
        let metadata = serde_json::to_string(&TextFragment::external(body)).unwrap();
        let item = ClipboardItem::new_string_with_metadata("选区".into(), metadata);
        assert!(
            canvas_text(Some(&item), false, &model, None)
                .unwrap()
                .is_err()
        );
    }
}
