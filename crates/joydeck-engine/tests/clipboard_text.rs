#![allow(clippy::unwrap_used, clippy::panic, reason = "Test assertions")]
use joydeck_engine::{
    Command, Session, TextTarget, clipboard::TextFragment, original_bindings, text_resources,
};
use joydeck_model::{
    Fill, MediaId, Presentation, ShapeKind, TextBody,
    style::PictureFill,
    text::{Action, Bullet, Hyperlink},
};

const SOURCE: Option<[u8; 16]> = Some([1; 16]);
const OTHER: Option<[u8; 16]> = Some([2; 16]);

fn links(model: &Presentation) -> TextBody {
    let link = |action| Hyperlink {
        action,
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: Some(model.slides[0].id),
    };
    let mut body = TextBody::from_text("核对金额 ①😀");
    let props = &mut body.paragraphs[0].runs[0].props;
    props.bold = Some(true);
    props.font_ea = Some("宋体".into());
    props.link = Some(link(Action::Url {
        url: "https://example.org/report".into(),
    }));
    props.hover = Some(link(Action::Slide {
        slide: model.slides[0].id,
    }));
    body
}

fn with_image(model: &mut Presentation) -> (TextBody, MediaId) {
    let image = model
        .add_media("source.png", "image/png", vec![4, 5, 6])
        .unwrap();
    let mut body = links(model);
    body.paragraphs[0].props.bullet = Some(Bullet::Picture { media: image });
    body.paragraphs[0].runs[0].props.fill = Some(Fill::Picture(PictureFill {
        media: image,
        ..Default::default()
    }));
    (body, image)
}

fn wire(body: TextBody, model: &Presentation) -> TextFragment {
    let metadata =
        serde_json::to_vec(&TextFragment::capture(body, model, SOURCE).unwrap()).unwrap();
    serde_json::from_slice(&metadata).unwrap()
}

#[test]
fn rich_canvas_paste_scopes_links_by_session_even_when_slide_ids_collide() {
    let source = Presentation::default();
    let destination = Presentation::default();
    assert_eq!(source.slides[0].id, destination.slides[0].id);
    for token in [SOURCE, OTHER, None] {
        let model = if token == SOURCE {
            &source
        } else {
            &destination
        };
        let mut session = Session::new(model.clone(), original_bindings(model), true);
        let fragment = wire(links(&source), &source).prepare(model, token).unwrap();
        assert_eq!(fragment.adjusted, token != SOURCE);
        session.execute(fragment.on_canvas(model).unwrap()).unwrap();
        let result = session.model().slides[0].shapes.last().unwrap();
        assert!(result.text_box);
        let pasted = result.text.as_ref().unwrap();
        assert_eq!(pasted.text(), "核对金额 ①😀");
        let props = &pasted.paragraphs[0].runs[0].props;
        assert_eq!(props.bold, Some(true));
        assert_eq!(props.font_ea.as_deref(), Some("宋体"));
        assert_eq!(props.hover.is_some(), token == SOURCE);
        let web = props.link.as_ref().unwrap();
        assert!(matches!(&web.action, Action::Url { url } if url == "https://example.org/report"));
        assert_eq!(web.zoom_return.is_some(), token == SOURCE);
        let after = session.model().clone();
        session.execute(Command::Undo).unwrap();
        assert_eq!(session.model(), model);
        session.execute(Command::Redo).unwrap();
        assert_eq!(session.model(), &after);
    }
}

#[test]
fn embedded_pictures_remap_once_on_canvas_and_inside_table_cells() {
    let mut source = Presentation::default();
    let (body, image) = with_image(&mut source);
    let mut target = Presentation::default();
    let existing = target
        .add_media("other.png", "image/png", vec![1, 2, 3])
        .unwrap();
    assert_eq!(existing, image);
    assert!(
        wire(body.clone(), &source)
            .prepare(&target, SOURCE)
            .is_err()
    );
    let same = wire(body.clone(), &source)
        .prepare(&source, SOURCE)
        .unwrap();
    let mut local = Session::new(source.clone(), original_bindings(&source), true);
    local.execute(same.on_canvas(&source).unwrap()).unwrap();
    assert_eq!(local.model().media.len(), 1);
    assert_eq!(*local.model().media(image).unwrap().data, [4, 5, 6]);
    let mut session = Session::new(target.clone(), original_bindings(&target), true);
    let prepared = wire(body.clone(), &source).prepare(&target, OTHER).unwrap();
    let command = prepared.on_canvas(&target).unwrap();
    session.execute(command.clone()).unwrap();
    let pasted = session.model().slides[0]
        .shapes
        .last()
        .unwrap()
        .text
        .as_ref()
        .unwrap();
    let Some(Bullet::Picture { media }) = pasted.paragraphs[0].props.bullet else {
        panic!("lost bullet")
    };
    assert_ne!(media, existing);
    assert_eq!(*session.model().media(media).unwrap().data, [4, 5, 6]);
    assert_eq!(*session.model().media(existing).unwrap().data, [1, 2, 3]);
    session.execute(command).unwrap();
    assert_eq!(session.model().media.len(), 2);
    session.execute(Command::Undo).unwrap();
    session.execute(Command::Undo).unwrap();
    assert_eq!(session.model(), &target);

    session
        .execute(Command::InsertTable {
            x: 20.,
            y: 20.,
            width: 300.,
            row_height: 50.,
            rows: 2,
            cols: 2,
        })
        .unwrap();
    let table = session.selection().shapes[0];
    let before = session.snapshot();
    let prepared = wire(body.clone(), &source)
        .prepare(session.model(), OTHER)
        .unwrap();
    let mut draft = text_resources::Draft::begin_at(
        session.model(),
        0,
        TextTarget::Cell {
            shape: table,
            row: 1,
            col: 1,
        },
    )
    .unwrap();
    let at = draft.paste(0..0, &prepared.body, &prepared.images).unwrap();
    assert_eq!(at, body.text().len());
    session.execute(draft.finish()).unwrap();
    let ShapeKind::Table(table) = &session.model().slides[0].shape(table).unwrap().kind else {
        panic!("lost table")
    };
    let props = &table.rows[1].cells[1].text.paragraphs[0].runs[0].props;
    let Some(Fill::Picture(fill)) = &props.fill else {
        panic!("lost picture fill")
    };
    assert_ne!(fill.media, existing);
    assert_eq!(*session.model().media(fill.media).unwrap().data, [4, 5, 6]);
    assert!(props.hover.is_none());
    session.execute(Command::Undo).unwrap();
    assert_eq!(session.model(), before.model.as_ref());
}

#[test]
fn old_metadata_and_malformed_image_sets_cannot_bind_to_destination_resources() {
    let mut model = Presentation::default();
    let (body, _) = with_image(&mut model);
    let mut payload = serde_json::to_value(wire(body, &model)).unwrap();
    payload.as_object_mut().unwrap().remove("document");
    for mode in 0..4 {
        let mut value = payload.clone();
        match mode {
            0 => {
                value.as_object_mut().unwrap().remove("images");
            }
            1 => value["images"][0]["content_type"] = "audio/wav".into(),
            2 => value["images"][0]["id"] = 799.into(),
            _ => value["joydeck-text"] = 9.into(),
        }
        let fragment: TextFragment = serde_json::from_value(value).unwrap();
        assert!(fragment.prepare(&model, None).is_err());
    }
    let old: TextFragment = serde_json::from_value(serde_json::json!({
        "joydeck-text": 1, "body": links(&model)
    }))
    .unwrap();
    let prepared = old.prepare(&model, None).unwrap();
    assert!(prepared.adjusted);
    assert!(prepared.body.paragraphs[0].runs[0].props.hover.is_none());
}
