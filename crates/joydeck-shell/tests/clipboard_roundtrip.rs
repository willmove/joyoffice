#![allow(clippy::unwrap_used, clippy::panic, reason = "Test assertions")]
use joydeck_engine::{Command, clipboard::TextFragment};
use joydeck_model::{
    Presentation, TextBody,
    text::{Action, Bullet, Hyperlink},
};
use joydeck_shell::{Document, editor::Editor, platform};

const IMAGE: &[u8] = include_bytes!("../../../tests/fixtures/joydeck/r4-r5/shapes.png");

#[test]
fn same_numeric_slide_id_in_two_pptx_files_never_retargets_the_link() {
    let root = platform::private_directory("clipboard-two-pptx").unwrap();
    let load = |name: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/joydeck/evidence/R3-CLIPBOARD-LINKS")
            .join(name);
        Document::open(&path, &Default::default()).unwrap()
    };
    let source = load("scoped-source.pptx");
    let destination = load("scoped-destination.pptx");
    assert_eq!(
        source.presentation.slides[1].id,
        destination.presentation.slides[1].id
    );
    let mut editor = Editor::from_document(destination, root.join("recovery")).unwrap();
    let text = source.presentation.slides[0].shapes[0]
        .text
        .as_ref()
        .unwrap();
    let fragment = joydeck_model::edit::slice(text, (0, 0), (0, text.paragraphs[0].char_len()));
    let copy = TextFragment::capture(fragment, &source.presentation, Some([1; 16])).unwrap();
    let prepared = copy.prepare(editor.session.model(), Some([2; 16])).unwrap();
    assert!(prepared.adjusted);
    let command = prepared.on_canvas(editor.session.model()).unwrap();
    editor.session.execute(command).unwrap();
    let output = root.join("copied.joydeck");
    editor.save_job(output.clone()).unwrap().run().unwrap();
    let reopened = Document::open(&output, &Default::default()).unwrap();
    let shapes = &reopened.presentation.slides[0].shapes;
    assert_eq!(shapes.len(), 3);
    let body = shapes.last().unwrap().text.as_ref().unwrap();
    assert_eq!(body.text(), "Linked source Web");
    let runs = &body.paragraphs[0].runs;
    assert_eq!(runs[0].props.bold, Some(true));
    assert!(runs[0].props.link.is_none() && runs[0].props.hover.is_none());
    assert!(
        matches!(&runs[1].props.link.as_ref().unwrap().action, Action::Url { url } if url == "https://example.org/clipboard")
    );
    assert!(text.paragraphs[0].runs[0].props.hover.is_some());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn cross_document_text_box_preserves_cjk_formatting_and_picture_bullet_on_disk() {
    let root = platform::private_directory("clipboard-rich-text").unwrap();
    let mut editor = Editor::new(root.join("recovery")).unwrap();
    let mut source = Presentation::default();
    let image = source
        .add_media("shapes.png", "image/png", IMAGE.to_vec())
        .unwrap();
    let mut body = TextBody::from_text("跨文稿核对 😀");
    let para = &mut body.paragraphs[0];
    para.props.bullet = Some(Bullet::Picture { media: image });
    let props = &mut para.runs[0].props;
    props.font_ea = Some("宋体".into());
    props.bold = Some(true);
    props.italic = Some(true);
    props.link = Some(Hyperlink {
        action: Action::Url {
            url: "https://example.org/review".into(),
        },
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: Some(source.slides[0].id),
    });
    let fragment = TextFragment::capture(body.clone(), &source, Some([1; 16])).unwrap();
    let wire = serde_json::to_string(&fragment).unwrap();
    assert!(wire.len() < TextFragment::MAX_METADATA);
    let copy: TextFragment = serde_json::from_str(&wire).unwrap();
    let prepared = copy.prepare(editor.session.model(), Some([2; 16])).unwrap();
    assert!(prepared.adjusted);
    let command = prepared.on_canvas(editor.session.model()).unwrap();
    let original = editor.session.snapshot();
    editor.session.execute(command).unwrap();
    editor.session.execute(Command::Undo).unwrap();
    assert_eq!(editor.session.model(), original.model.as_ref());
    editor.session.execute(Command::Redo).unwrap();
    for file in ["跨文稿.joydeck", "跨文稿.pptx"] {
        let path = root.join(file);
        editor.save_job(path.clone()).unwrap().run().unwrap();
        let output = Document::open(&path, &Default::default()).unwrap();
        let pasted = output.presentation.slides[0]
            .shapes
            .last()
            .unwrap()
            .text
            .as_ref()
            .unwrap();
        assert_eq!(pasted.text(), body.text());
        let para = &pasted.paragraphs[0];
        let Some(Bullet::Picture { media }) = para.props.bullet else {
            panic!("missing bullet")
        };
        assert_eq!(
            output.presentation.media(media).unwrap().data.as_slice(),
            IMAGE
        );
        let props = &para.runs[0].props;
        assert_eq!(props.bold, Some(true));
        assert_eq!(props.italic, Some(true));
        assert_eq!(props.font_ea.as_deref(), Some("宋体"));
        let link = props.link.as_ref().unwrap();
        assert!(matches!(&link.action, Action::Url { url } if url == "https://example.org/review"));
        assert!(link.zoom_return.is_none());
    }
    std::fs::remove_dir_all(root).unwrap();
}
