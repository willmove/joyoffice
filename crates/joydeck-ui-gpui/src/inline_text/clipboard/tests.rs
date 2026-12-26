#![allow(clippy::unwrap_used, reason = "Test assertions")]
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
    body.paragraphs[0].props.bullet = Some(joydeck_model::text::Bullet::Picture { media: image });
    assert!(copy("选区", body.clone(), &model, None).is_err());
    let metadata = serde_json::to_string(&TextFragment::external(body)).unwrap();
    let item = ClipboardItem::new_string_with_metadata("选区".into(), metadata);
    assert!(
        canvas_text(Some(&item), false, &model, None)
            .unwrap()
            .is_err()
    );
}
