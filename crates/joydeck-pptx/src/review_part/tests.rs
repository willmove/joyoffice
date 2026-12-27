#![allow(clippy::unwrap_used, reason = "Test assertions")]

use super::*;
use joydeck_model::{Presentation, ShapeKind};
use std::sync::Arc;

fn example() -> Presentation {
    let mut model = Presentation::default();
    let slide = Arc::make_mut(&mut model.slides[0]);
    // Reserved id 1 has to change on write. Large ids change on import.
    slide.shapes[0].id = ShapeId(1);
    slide.shapes[1].id = ShapeId(1 << 30);
    for (i, shape) in [Some(slide.shapes[0].id), Some(slide.shapes[1].id), None]
        .into_iter()
        .enumerate()
    {
        slide.comments.push(Comment {
            text: format!("批注 {i}"),
            author: "用户".into(),
            shape,
            resolved: i == 0,
            replies: vec![Comment {
                author: "审阅".into(),
                text: "收到".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    model
}

#[test]
fn modern_comments_use_real_slide_and_shape_ids_even_when_renumbered() {
    let model = example();
    let bytes = crate::export(&model).unwrap();
    let package = Package::open(&bytes).unwrap();
    // PowerPoint imports a simultaneous flat copy as extra threads.
    assert!(package.xml("ppt/comments/comment1.xml").is_none());
    assert!(package.xml("ppt/commentAuthors.xml").is_none());
    assert!(package.xml("ppt/authors.xml").is_some());
    assert_eq!(
        package
            .rels("ppt/slides/slide1.xml")
            .all_of("comments")
            .count(),
        1
    );
    let doc = package.xml("ppt/comments/modernComment1.xml").unwrap();
    let slide = package.xml("ppt/slides/slide1.xml").unwrap();
    let shapes = slide
        .root
        .path(&["cSld", "spTree"])
        .unwrap()
        .children_named("sp");
    for (node, shape) in doc.root.children_named("cm").zip(shapes) {
        let list = node.child("deMkLst").unwrap();
        assert!(list.child("docMk").is_some());
        assert_eq!(list.child("sldMk").unwrap().u32("sldId"), Some(256));
        assert_eq!(
            list.child("spMk").unwrap().u32("id"),
            shape.path(&["nvSpPr", "cNvPr"]).unwrap().u32("id")
        );
    }
    let reopened = crate::import(&bytes).unwrap();
    let slide = &reopened.slides[0];
    assert_eq!(slide.comments.len(), 3);
    assert!(slide.comments[0].resolved);
    assert_eq!(slide.comments[0].replies[0].text, "收到");
    assert_eq!(slide.comments[0].shape, Some(slide.shapes[0].id));
    assert_eq!(slide.comments[1].shape, Some(slide.shapes[1].id));
    assert_eq!(slide.comments[2].shape, None);
}

#[test]
fn plain_slide_comments_only_emit_the_legacy_representation() {
    let mut model = Presentation::default();
    Arc::make_mut(&mut model.slides[0]).comments.push(Comment {
        author: "作者".into(),
        text: "整页批注".into(),
        x: 21.25,
        y: 13.5,
        ..Default::default()
    });
    let bytes = crate::export(&model).unwrap();
    let package = Package::open(&bytes).unwrap();
    assert!(package.xml("ppt/comments/comment1.xml").is_some());
    assert!(package.xml("ppt/commentAuthors.xml").is_some());
    assert!(package.xml("ppt/comments/modernComment1.xml").is_none());
    assert!(package.xml("ppt/authors.xml").is_none());
    let reopened = crate::import(&bytes).unwrap();
    let comments = &reopened.slides[0].comments;
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].text, "整页批注");
    assert_eq!((comments[0].x, comments[0].y), (21.25, 13.5));
}

#[test]
fn imported_monikers_require_a_matching_local_target_and_namespace() {
    let model = Presentation::default();
    let shape = model.slides[0].shapes[0].id;
    let index = anchor::index(&model.slides[0].shapes);
    let mut ids = crate::read::shapes::IdCtx::default();
    ids.map.insert(9, shape);
    let read = |slide_id: u32, tag: &str, ns: &str| {
        // As in a PowerPoint re-save, command namespaces can be declared locally.
        let source = format!(
            r#"<cmLst><cm><d:deMkLst xmlns:d="{ns}">
            <p:docMk xmlns:p="{}"/><p:sldMk xmlns:p="{}" cId="0" sldId="{slide_id}"/>
            <d:{tag} id="9"/></d:deMkLst></cm></cmLst>"#,
            anchor::POWERPOINT,
            anchor::POWERPOINT
        );
        let root = crate::parse_xml(source.as_bytes()).unwrap().root;
        let comment = root.child("cm").unwrap();
        anchor::read(
            &root,
            comment,
            comment.child("deMkLst").unwrap(),
            788,
            &ids,
            &index,
        )
    };
    assert_eq!(read(788, "spMk", anchor::DRAWING), Some(shape));
    assert_eq!(read(256, "spMk", anchor::DRAWING), None);
    assert_eq!(read(788, "graphicFrameMk", anchor::DRAWING), None);
    assert_eq!(read(788, "spMk", "urn:unrelated"), None);
}

#[test]
fn refuses_to_detach_a_dangling_anchor_or_reply() {
    let mut model = example();
    Arc::make_mut(&mut model.slides[0]).comments[0].shape = Some(ShapeId(707));
    assert!(crate::export(&model).is_err());
    let mut model = example();
    Arc::make_mut(&mut model.slides[0]).comments[0].replies[0].shape = Some(ShapeId(1 << 30));
    assert!(crate::export(&model).is_err());
    Arc::make_mut(&mut model.slides[0]).comments[0].replies[0].shape = Some(ShapeId(1));
    assert!(crate::export(&model).is_ok());
}

#[test]
fn existing_graphic_frame_transform_is_not_erased_on_export() {
    for kind in [
        ShapeKind::Table(Default::default()),
        ShapeKind::Chart(Default::default()),
    ] {
        let mut model = Presentation::default();
        let slide = Arc::make_mut(&mut model.slides[0]);
        let shape = &mut slide.shapes[0];
        shape.kind = kind;
        let frame = shape.xfrm.get_or_insert_default();
        frame.rot = 35.;
        frame.flip_h = true;
        let id = shape.id;
        slide.comments.push(Comment {
            shape: Some(id),
            author: "A".into(),
            text: "frame".into(),
            ..Default::default()
        });
        let bytes = crate::export(&model).unwrap();
        let reopened = crate::import(&bytes).unwrap();
        let frame = reopened.slides[0].shapes[0].xfrm.unwrap();
        assert_eq!(frame.rot, 35.);
        assert!(frame.flip_h);
        assert_eq!(
            reopened.slides[0].comments[0].shape,
            Some(reopened.slides[0].shapes[0].id)
        );
    }
}
