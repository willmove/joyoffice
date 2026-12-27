#![allow(clippy::unwrap_used, reason = "Test assertions")]
use joydeck_engine::{
    CellBorders, CellFormat, CellRange, Command, Session, TableAction, TextEdit, TextTarget,
    original_bindings, text::Draft,
};
use joydeck_model::{
    Presentation, ShapeId, ShapeKind, TextBody,
    text::{Anchor, TextDir},
};
fn session() -> Session {
    let p = Presentation::default();
    Session::new(p.clone(), original_bindings(&p), true)
}

#[test]
fn clipboard_links_require_document_identity_and_a_live_target() {
    use joydeck_engine::{
        clipboard,
        transfer::{Resource, Transfer},
    };
    use joydeck_model::{
        MediaId, Shape, SlideId,
        text::{Action, Hyperlink, Run},
    };

    let p = Presentation::default();
    let slide = p.slides[0].id;
    let link = |action| Hyperlink {
        action,
        tooltip: "tooltip".into(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
    };
    let mut rich = TextBody::from_text("linked");
    let paragraph = &mut rich.paragraphs[0];
    paragraph.runs[0].props.link = Some(link(Action::Slide { slide }));
    paragraph.runs[0].props.bold = Some(true);
    paragraph.end_props.hover = Some(link(Action::Slide {
        slide: SlideId(u32::MAX),
    }));
    let mut external = link(Action::Url {
        url: "https://example.org/".into(),
    });
    external.sound = Some(MediaId(u32::MAX));
    let mut run = Run::new(" web");
    run.props.link = Some(external);
    paragraph.runs.push(run);

    let mut same = rich.clone();
    assert!(clipboard::scope_text(&mut same, Some(&p)).unwrap());
    let runs = &same.paragraphs[0].runs;
    assert_eq!(runs[0].props.link, rich.paragraphs[0].runs[0].props.link);
    assert!(runs[1].props.link.as_ref().unwrap().sound.is_none());
    assert!(same.paragraphs[0].end_props.hover.is_none());

    let mut foreign = rich.clone();
    assert!(clipboard::scope_text(&mut foreign, None).unwrap());
    assert_eq!(foreign.text(), rich.text());
    let runs = &foreign.paragraphs[0].runs;
    assert!(runs[0].props.link.is_none());
    assert_eq!(runs[0].props.bold, Some(true));
    assert!(matches!(
        runs[1].props.link.as_ref().unwrap().action,
        Action::Url { .. }
    ));

    let mut click = link(Action::Slide { slide });
    click.sound = Some(MediaId(3));
    let sound = |id| Resource {
        id,
        name: "sound.wav".into(),
        content_type: "audio/wav".into(),
        data: vec![1],
    };
    let mut transfer = Transfer {
        joydeck_objects: 1,
        shapes: vec![Shape {
            click: Some(click),
            text: Some(rich),
            ..Default::default()
        }],
        media: vec![sound(MediaId(3)), sound(MediaId(u32::MAX))],
    };
    assert!(clipboard::scope_objects(&mut transfer, None));
    let shape = &transfer.shapes[0];
    assert!(shape.click.is_none());
    let runs = &shape.text.as_ref().unwrap().paragraphs[0].runs;
    assert!(runs[0].props.link.is_none());
    assert_eq!(
        runs[1].props.link.as_ref().unwrap().sound,
        Some(MediaId(u32::MAX))
    );
    assert_eq!(transfer.media.len(), 1);
    assert_eq!(transfer.media[0].id, MediaId(u32::MAX));
}

#[test]
fn slide_order_and_group_transform_preserve_references_and_undo() {
    use joydeck_engine::WorkspaceAction;
    let mut s = session();
    for _ in 0..3 {
        s.execute(Command::NewSlide).unwrap();
    }
    let ids: Vec<_> = s.model().slides.iter().map(|s| s.id).collect();
    let before = s.snapshot();
    s.execute(Command::Workspace {
        action: WorkspaceAction::ReorderSlides {
            slides: vec![ids[1], ids[2]],
            before: Some(ids[0]),
        },
    })
    .unwrap();
    assert_eq!(
        s.model().slides.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![ids[1], ids[2], ids[0], ids[3]]
    );
    s.execute(Command::Undo).unwrap();
    assert_eq!(s.model(), before.model.as_ref());
    let mut shapes = vec![];
    for x in [0., 100.] {
        s.execute(Command::InsertRect {
            x,
            y: 0.,
            width: 100.,
            height: 100.,
        })
        .unwrap();
        shapes.push(s.selection().shapes[0]);
    }
    s.select(3, shapes.clone()).unwrap();
    let before = s.snapshot();
    s.execute(Command::Workspace {
        action: WorkspaceAction::TransformSelection {
            dx: 100.,
            dy: 50.,
            scale_x: 2.,
            scale_y: 2.,
            rotation: 0.,
        },
    })
    .unwrap();
    let first = s.model().slides[3].shape(shapes[0]).unwrap().xfrm.unwrap();
    let second = s.model().slides[3].shape(shapes[1]).unwrap().xfrm.unwrap();
    assert_eq!(first.w, 200.);
    assert_eq!(second.x - first.x, 200.);
    s.execute(Command::Undo).unwrap();
    assert_eq!(s.model(), before.model.as_ref());
}

#[test]
fn multiple_text_targets_commit_once_and_failed_later_target_commits_nothing() {
    let mut s = session();
    let mut ids = vec![];
    for value in ["甲😀", "第二段"] {
        s.execute(Command::InsertText {
            x: 10.,
            y: 20.,
            text: value.into(),
        })
        .unwrap();
        ids.push(s.selection().shapes[0]);
    }
    let before = s.snapshot();
    let revision = s.revision();
    let edit = |shape, value| TextEdit {
        target: TextTarget::Shape { shape },
        body: TextBody::from_text(value),
    };
    assert!(
        s.execute(Command::SetTexts {
            edits: vec![edit(ids[0], "wrong"), edit(ShapeId(u32::MAX), "missing")]
        })
        .is_err()
    );
    assert_eq!(s.model(), before.model.as_ref());
    assert_eq!(s.revision(), revision);
    s.execute(Command::SetTexts {
        edits: vec![edit(ids[0], "新甲😀"), edit(ids[1], "新乙")],
    })
    .unwrap();
    assert_eq!(s.revision(), revision + 1);
    let after = s.snapshot();
    s.execute(Command::Undo).unwrap();
    assert_eq!(s.model(), before.model.as_ref());
    s.execute(Command::Redo).unwrap();
    assert_eq!(s.model(), after.model.as_ref());
}

#[test]
fn table_and_chart_rotation_rejects_the_whole_selection_before_mutation() {
    use joydeck_engine::WorkspaceAction;
    for kind in [
        ShapeKind::Table(Default::default()),
        ShapeKind::Chart(Default::default()),
    ] {
        let mut model = Presentation::default();
        let first = std::sync::Arc::make_mut(&mut model.slides[0]);
        first.shapes[1].kind = kind;
        let ids = [first.shapes[0].id, first.shapes[1].id];
        let mut s = Session::new(model.clone(), original_bindings(&model), true);
        let rotate = |rotation| Command::Transform {
            dx: 1.,
            dy: 0.,
            dw: 0.,
            dh: 0.,
            rotation,
        };
        for selected in [vec![ids[1]], ids.to_vec()] {
            s.select(0, selected).unwrap();
            let revision = s.revision();
            for cmd in [
                rotate(30.),
                Command::Workspace {
                    action: WorkspaceAction::TransformSelection {
                        dx: 5.,
                        dy: 10.,
                        scale_x: 2.,
                        scale_y: 2.,
                        rotation: -90.,
                    },
                },
            ] {
                assert!(s.execute(cmd).unwrap_err().contains("rotation"));
                assert_eq!(s.model(), &model);
                assert_eq!(s.revision(), revision);
            }
        }
        s.execute(rotate(360.)).unwrap();
        s.execute(Command::Undo).unwrap();
        assert_eq!(s.model(), &model);
        s.select(0, vec![ids[0]]).unwrap();
        s.execute(rotate(30.)).unwrap();
    }
}

#[test]
fn table_formats_dimensions_and_invalid_batches_are_atomic() {
    let mut s = session();
    s.execute(Command::InsertTable {
        x: 20.,
        y: 20.,
        rows: 2,
        cols: 2,
        width: 300.,
        row_height: 40.,
    })
    .unwrap();
    let before = s.snapshot();
    let id = s.selection().shapes[0];
    let revision = s.revision();
    assert!(
        s.execute(Command::Batch {
            commands: vec![
                Command::Table {
                    action: TableAction::RowHeight {
                        row: 0,
                        height: 60.
                    }
                },
                Command::Table {
                    action: TableAction::ColWidth {
                        col: 99,
                        width: 80.
                    }
                }
            ]
        })
        .is_err()
    );
    assert_eq!(s.model(), before.model.as_ref());
    assert_eq!(s.revision(), revision);
    let range = CellRange {
        row: 0,
        col: 0,
        end_row: 1,
        end_col: 1,
    };
    s.execute(Command::Batch {
        commands: vec![
            Command::Table {
                action: TableAction::Format {
                    range,
                    format: CellFormat {
                        fill_rgb: Some(0xffeedd),
                        borders: Some(CellBorders {
                            sides: [true; 4],
                            rgb: 0x123456,
                            width: 1.5,
                            remove: false,
                        }),
                        margins: Some([5.; 4]),
                        anchor: Some(Anchor::Middle),
                        vertical: Some(TextDir::Horizontal),
                        ..Default::default()
                    },
                },
            },
            Command::Table {
                action: TableAction::RowHeight {
                    row: 0,
                    height: 60.,
                },
            },
            Command::Table {
                action: TableAction::ColWidth { col: 1, width: 80. },
            },
        ],
    })
    .unwrap();
    let ShapeKind::Table(t) = &s.model().slides[0].shape(id).unwrap().kind else {
        unreachable!()
    };
    assert_eq!(t.rows[0].height, 60.);
    assert_eq!(t.cols[1], 80.);
    for c in t.rows.iter().flat_map(|r| &r.cells) {
        assert_eq!(c.anchor, Some(Anchor::Middle));
        assert_eq!(c.borders[0].as_ref().unwrap().width, Some(1.5));
    }
    assert_eq!(s.revision(), revision + 1);
    s.execute(Command::Undo).unwrap();
    assert_eq!(s.model(), before.model.as_ref());
    assert!(
        s.execute(Command::Batch {
            commands: vec![Command::Undo]
        })
        .is_err()
    );
}

#[test]
fn typing_style_survives_composition_cancel_without_changing_existing_text() {
    let mut d = Draft::new(TextBody::from_text("原😀文"));
    d.move_to(3, false);
    let before = d.body.clone();
    d.typing_props = Some(joydeck_model::RunProps {
        bold: Some(true),
        size: Some(36.),
        ..Default::default()
    });
    d.replace(None, "zhong", true, None).unwrap();
    d.cancel();
    assert_eq!(d.body, before);
    d.replace(None, "中", false, None).unwrap();
    assert_eq!(d.body.text(), "原中😀文");
    let p = joydeck_model::edit::props_at(&d.body, (0, 2));
    assert_eq!(p.size, Some(36.));
    assert_ne!(
        joydeck_model::edit::props_at(&d.body, (0, 1)).size,
        Some(36.)
    );
    d.move_to(0, false);
    assert!(d.typing_props.is_none());
}

#[test]
fn native_ranges_keep_surrogates_and_committed_graphemes_intact() -> Result<(), String> {
    use joydeck_engine::text::{to_utf16, utf16_range};

    let initial = "A😀e\u{301}👩‍💻Z";
    let mut draft = Draft::new(TextBody::from_text(initial));
    draft.select_utf16(4..5)?;
    assert_eq!(&initial[draft.selection.clone()], "e\u{301}");
    assert_eq!(to_utf16(initial, draft.selection.clone()), 3..5);
    assert_eq!(utf16_range(initial, 1..3).map(|r| &initial[r]), Some("😀"));
    assert_eq!(
        utf16_range(initial, 4..5).map(|r| &initial[r]),
        Some("\u{301}")
    );
    assert!(draft.select_utf16(2..2).is_err());
    assert!(draft.replace(Some(2..3), "", false, None).is_err());
    assert_eq!(draft.body.text(), initial);
    assert_eq!(&initial[draft.selection.clone()], "e\u{301}");

    draft.select_utf16(4..4)?;
    assert_eq!(to_utf16(initial, draft.selection.clone()), 3..3);
    draft.replace(Some(7..8), "", false, None)?;
    assert_eq!(draft.body.text(), "A😀e\u{301}Z");
    draft.replace(Some(4..5), "é", false, None)?;
    assert_eq!(draft.body.text(), "A😀éZ");
    Ok(())
}

#[test]
fn appkit_mark_ranges_are_relative_and_preserve_preedit_scalar_ranges() -> Result<(), String> {
    let mut draft = Draft::new(TextBody::from_text("A😀Z"));
    draft.select_utf16(3..3)?;
    draft.replace(None, "e\u{301}x", true, Some(1..2))?;
    let value = draft.body.text();
    assert_eq!(&value[draft.selection.clone()], "\u{301}");
    let absolute = draft.marked_relative_range(1..2).ok_or("range overflow")?;
    assert_eq!(absolute, 4..5);
    assert!(
        draft
            .marked_relative_range(usize::MAX..usize::MAX)
            .is_none()
    );
    draft.replace(Some(absolute), "\u{300}", true, None)?;
    assert_eq!(draft.body.text(), "A😀e\u{300}xZ");
    draft.replace(None, "\u{301}", false, None)?;
    assert_eq!(draft.body.text(), "A😀e\u{301}xZ");
    assert!(draft.marked.is_none());
    Ok(())
}

#[test]
fn preedit_selection_survives_newline_normalization_and_cancellation() -> Result<(), String> {
    let mut draft = Draft::new(TextBody::from_text("before"));
    draft.replace(None, "a\r\n😀", true, Some(3..5))?;
    let value = draft.body.text();
    assert_eq!(value, "a\n😀");
    assert_eq!(&value[draft.selection.clone()], "😀");
    draft.cancel();
    assert_eq!(draft.body.text(), "before");
    assert_eq!(draft.selection, 0..6);
    assert!(draft.marked.is_none());
    Ok(())
}

#[test]
fn repeated_preedit_and_reset_preserve_selection_and_committed_text() -> Result<(), String> {
    let mut draft = Draft::new(TextBody::from_text("A😀Z"));
    draft.move_to(5, false);
    draft.move_to(1, true);
    let original = draft.body.clone();
    for _ in 0..2 {
        draft.replace(None, "", true, None)?;
        assert_eq!(draft.body, original);
        assert_eq!(draft.selection, 1..5);
        assert!(draft.reversed);
        assert!(draft.marked.is_none());
    }
    for _ in 0..2 {
        draft.replace(None, "ni", true, Some(2..2))?;
        assert_eq!(draft.body.text(), "AniZ");
        assert_eq!(draft.marked, Some(1..3));
    }
    for _ in 0..2 {
        draft.replace(None, "", true, None)?;
        assert_eq!(draft.body, original);
        assert_eq!(draft.selection, 1..5);
        assert!(draft.reversed);
        assert!(draft.marked.is_none());
    }
    draft.replace(None, "ni", true, None)?;
    draft.replace(None, "你", false, None)?;
    draft.replace(None, "", true, None)?;
    assert_eq!(draft.body.text(), "A你Z");
    assert!(draft.marked.is_none());
    draft.replace(Some(1..2), "", false, None)?;
    assert_eq!(draft.body.text(), "AZ");
    Ok(())
}

mod selection_summary {
    use joydeck_engine::formatting::*;
    use joydeck_model::{Run, RunProps, TextBody, text::Align};
    use std::ops::Range;
    fn summary(body: &TextBody, range: Range<usize>) -> Summary {
        summarize(body, Some(range), |_, r| r.clone(), |p| p.props.clone()).unwrap()
    }
    #[test]
    fn mixed_unicode_runs_ignore_unselected_text_and_use_inheritance() {
        let mut b = TextBody::from_text("甲😀乙");
        b.paragraphs[0].runs = vec![
            Run::with(
                "甲😀",
                RunProps {
                    size: Some(20.),
                    ..Default::default()
                },
            ),
            Run::with(
                "乙",
                RunProps {
                    size: Some(36.),
                    bold: Some(true),
                    ..Default::default()
                },
            ),
        ];
        assert_eq!(summary(&b, 0..7).run.size, Some(20.));
        let mixed = summary(&b, 0..10);
        assert!(mixed.mixed.contains("size"));
        assert!(mixed.mixed.contains("bold"));
        assert_eq!(summary(&b, 7..7).run.size, Some(20.));
        assert!(summarize(&b, Some(1..2), |_, r| r.clone(), |p| p.props.clone()).is_err());
        b.paragraphs[0].def_props.size = Some(36.);
        b.paragraphs[0].runs[0].props.size = None;
        let inherited = summarize(
            &b,
            None,
            |p, r| {
                let mut r = r.clone();
                r.inherit(&p.def_props);
                r
            },
            |p| p.props.clone(),
        )
        .unwrap();
        assert_eq!(inherited.run.size, Some(36.));
        assert!(!inherited.mixed.contains("size"));
    }
    #[test]
    fn paragraph_end_boundary_and_multi_object_mixed_state_are_preserved() {
        let mut a = TextBody::from_text("first\nsecond");
        a.paragraphs[0].props.align = Some(Align::Center);
        a.paragraphs[1].props.align = Some(Align::Right);
        assert_eq!(paragraphs(&a, 0..6).unwrap(), 0..1);
        assert_eq!(summary(&a, 0..6).para.align, Some(Align::Center));
        let mut state = summary(&a, 0..5);
        state.add(summary(&a, 6..12));
        assert!(state.mixed.contains("align"));
        state.add(summary(&a, 0..5));
        assert!(state.mixed.contains("align"));
    }
    #[test]
    fn relative_formatting_keeps_mixed_sizes_and_the_untouched_paragraph() {
        let mut body = TextBody::from_text("ab\nlast");
        body.paragraphs[0].runs = vec![
            Run::with(
                "a",
                RunProps {
                    size: Some(20.),
                    ..Default::default()
                },
            ),
            Run::with(
                "b",
                RunProps {
                    size: Some(36.),
                    ..Default::default()
                },
            ),
        ];
        let last = body.paragraphs[1].clone();
        format_resolved(
            &mut body,
            Some(0..3),
            |_, _, r| r.clone(),
            |r, e| r.size = e.size.map(|s| s + 4.),
        )
        .unwrap();
        assert_eq!(body.paragraphs[0].runs[0].props.size, Some(24.));
        assert_eq!(body.paragraphs[0].runs[1].props.size, Some(40.));
        assert_eq!(body.paragraphs[1], last);
        assert!(
            format_resolved(&mut body, Some(999..999), |_, _, r| r.clone(), |_, _| {}).is_err()
        );
    }
}

#[test]
fn slide_copy_remaps_review_and_animation_targets_without_losing_the_timeline() {
    let mut model = joydeck_model::Presentation::default();
    let id = model.slides[0].shapes[0].id;
    let slide = std::sync::Arc::make_mut(&mut model.slides[0]);
    slide.comments.push(joydeck_model::Comment {
        id: "original-thread".into(),
        author: "author".into(),
        text: "review".into(),
        shape: Some(id),
        ..Default::default()
    });
    slide.animations.push(joydeck_model::Animation {
        shape: id,
        trigger: Some(id),
        ..Default::default()
    });
    let original = model.clone();
    let mut session = joydeck_engine::Session::new(
        model.clone(),
        joydeck_engine::original_bindings(&model),
        true,
    );
    session.execute(Command::DuplicateSlide).unwrap();
    let copy = &session.model().slides[1];
    assert_eq!(copy.animations.len(), 1);
    assert_eq!(copy.comments.len(), 1);
    assert_ne!(copy.animations[0].shape, id);
    assert_eq!(copy.animations[0].shape, copy.shapes[0].id);
    assert_eq!(copy.comments[0].shape, Some(copy.shapes[0].id));
    assert_ne!(copy.comments[0].id, "original-thread");
    session.execute(Command::Undo).unwrap();
    assert_eq!(session.model(), &original);
    session.execute(Command::NewSlide).unwrap();
    assert!(session.model().slides[1].comments.is_empty());
}

#[test]
fn link_label_is_editable_only_for_plain_single_line_ranges() -> Result<(), String> {
    let mut draft = Draft::new(TextBody::from_text("显示😀"));
    let label = joydeck_engine::text::links::plain_label(&draft.body, draft.selection.clone());
    assert_eq!(label.as_deref(), Some("显示😀"));
    draft.move_to(draft.body.text().len(), false);
    let start = draft.cursor();
    draft.insert_field("datetime1", "2026/11/06", Some("zh-CN"))?;
    assert!(joydeck_engine::text::links::plain_label(&draft.body, start..draft.cursor()).is_none());
    let multi = TextBody::from_text("first\nsecond");
    assert!(joydeck_engine::text::links::plain_label(&multi, 0..multi.text().len()).is_none());
    Ok(())
}

#[test]
fn native_field_edits_are_atomic_even_inside_a_utf16_range() -> Result<(), String> {
    let mut d = Draft::new(TextBody::from_text("A😀Z"));
    d.move_to("A😀".len(), false);
    d.insert_field("datetime1", "2026/11/05", Some("zh-CN"))?;
    assert_eq!(d.body.text(), "A😀2026/11/05Z");
    let with_field = d.body.clone();
    assert!(matches!(
        d.body.paragraphs[0].runs[1].kind,
        joydeck_model::text::RunKind::Field { .. }
    ));
    d.select_utf16(5..6)?;
    assert_eq!(&d.body.text()[d.selection.clone()], "2026/11/05");
    d.replace(None, "ni", true, None)?;
    assert_eq!(d.body.text(), "A😀niZ");
    d.cancel();
    assert_eq!(d.body, with_field);
    d.replace(Some(11..12), "", false, None)?;
    assert_eq!(d.body.text(), "A😀Z");
    Ok(())
}

#[test]
fn clear_character_format_preserves_actions_and_proofing_through_undo() {
    use joydeck_model::{
        RunProps, Shape, edit,
        text::{Action, Hyperlink, Run, RunKind},
    };
    use std::sync::Arc;
    let mut p = Presentation::default();
    let target_slide = p.slides[0].id;
    let link = |action| Hyperlink {
        action,
        tooltip: "Keep this tooltip".into(),
        highlight_click: true,
        sound: None,
        stop_sound: false,
        zoom_return: None,
    };
    let props = RunProps {
        bold: Some(true),
        size: Some(32.),
        underline: Some("dbl".into()),
        link: Some(link(Action::Url {
            url: "https://example.org/".into(),
        })),
        hover: Some(link(Action::Slide {
            slide: target_slide,
        })),
        lang: Some("zh-CN".into()),
        no_proof: Some(true),
        ..Default::default()
    };
    let expected = RunProps {
        link: props.link.clone(),
        hover: props.hover.clone(),
        lang: props.lang.clone(),
        no_proof: props.no_proof,
        ..Default::default()
    };
    let mut body = TextBody::from_text("中文😀 link");
    body.paragraphs[0].runs[0].props = props.clone();
    body.paragraphs[0].runs.push(Run {
        kind: RunKind::Field {
            field: "slidenum".into(),
        },
        ..Run::with("1", props)
    });
    let id = ShapeId(p.alloc_id().unwrap());
    Arc::make_mut(&mut p.slides[0]).shapes.push(Shape {
        id,
        text: Some(body.clone()),
        ..Default::default()
    });
    let mut s = Session::new(p.clone(), original_bindings(&p), true);
    let mut cleared = body.clone();
    edit::format_all(
        &mut cleared,
        &joydeck_engine::formatting::clear_character_format,
    );
    assert_eq!(cleared.text(), body.text());
    for (after, before) in cleared.paragraphs[0]
        .runs
        .iter()
        .zip(&body.paragraphs[0].runs)
    {
        assert_eq!(after.props, expected);
        assert_eq!(after.kind, before.kind);
    }
    assert!(
        s.execute(Command::SetTexts {
            edits: vec![TextEdit {
                target: TextTarget::Shape { shape: id },
                body: cleared.clone(),
            }]
        })
        .unwrap()
    );
    assert_eq!(s.revision(), 1);
    assert_eq!(
        s.model().slides[0].shape(id).unwrap().text.as_ref(),
        Some(&cleared)
    );
    assert!(s.execute(Command::Undo).unwrap());
    assert_eq!(s.model(), &p);
    assert!(s.execute(Command::Redo).unwrap());
    assert_eq!(
        s.model().slides[0].shape(id).unwrap().text.as_ref(),
        Some(&cleared)
    );
}

#[test]
fn change_case_rewrites_only_the_range_and_keeps_run_formatting() {
    use joydeck_engine::text::{Case, change_case};
    use joydeck_model::text::Run;

    let mut body = TextBody::from_text("hello WORLD. ");
    body.paragraphs[0].runs[0].props.bold = Some(true);
    let mut again = Run::new("again");
    again.props.italic = Some(true);
    body.paragraphs[0].runs.push(again);
    let text = body.text();
    assert_eq!(text, "hello WORLD. again");
    let world = text.find("WORLD").unwrap()..text.find("WORLD").unwrap() + 5;
    let again_range = text.find("again").unwrap()..text.len();

    // Sentence case inside a sentence lowercases; the word after the period is capitalised.
    change_case(&mut body, world.clone(), Case::Sentence).unwrap();
    assert_eq!(body.text(), "hello world. again");
    change_case(&mut body, again_range.clone(), Case::Sentence).unwrap();
    assert_eq!(body.text(), "hello world. Again");
    // Formatting stays with each run.
    assert_eq!(body.paragraphs[0].runs[0].props.bold, Some(true));
    assert_eq!(body.paragraphs[0].runs[1].props.italic, Some(true));

    let all = 0..body.text().len();
    change_case(&mut body, all.clone(), Case::Upper).unwrap();
    assert_eq!(body.text(), "HELLO WORLD. AGAIN");
    change_case(&mut body, all.clone(), Case::Title).unwrap();
    assert_eq!(body.text(), "Hello World. Again");
    change_case(&mut body, all.clone(), Case::Toggle).unwrap();
    assert_eq!(body.text(), "hELLO wORLD. aGAIN");
    change_case(&mut body, all.clone(), Case::Lower).unwrap();
    assert_eq!(body.text(), "hello world. again");

    // A range that does not fall on a character boundary is rejected and changes nothing.
    let mut cjk = TextBody::from_text("中文 Abc");
    let before = cjk.clone();
    assert_eq!(
        change_case(&mut cjk, 1..4, Case::Upper).unwrap_err(),
        "invalid text selection"
    );
    assert_eq!(cjk, before);
    let len = cjk.text().len();
    change_case(&mut cjk, 0..len, Case::Upper).unwrap();
    assert_eq!(cjk.text(), "中文 ABC");
}

#[test]
fn change_case_remaps_utf8_selection_and_caret_across_runs() {
    use joydeck_engine::text::{self, Case};
    use joydeck_model::text::{Run, RunKind};
    for (before, case, after) in [
        ("İ", Case::Lower, "i\u{307}"),
        ("ı", Case::Upper, "I"),
        ("Kx", Case::Lower, "kx"),
        ("ﬃ", Case::Upper, "FFI"),
    ] {
        let mut draft = Draft::new(TextBody::from_text(&format!("中{before}尾")));
        draft.selection = 3..3 + before.len();
        draft.reversed = true;
        draft.change_case(case).unwrap();
        let value = draft.body.text();
        assert_eq!(value, format!("中{after}尾"));
        assert_eq!(&value[draft.selection.clone()], after);
        assert_eq!(draft.cursor(), 3);
        assert_eq!(
            text::to_utf16(&value, draft.selection.clone()),
            1..1 + after.encode_utf16().count()
        );
        assert_eq!(
            text::pos(&value, draft.selection.end),
            (0, 1 + after.chars().count())
        );

        let mut caret = Draft::new(TextBody::from_text(&format!("{before}文")));
        caret.move_to(before.len(), false);
        caret.change_case(case).unwrap();
        assert_eq!(caret.selection, after.len()..after.len());
        assert_eq!(caret.body.text(), format!("{after}文"));
    }
    let mut b = TextBody::from_text("Qİ\nİ");
    let mut field = Run::new("KEEP");
    field.kind = RunKind::Field {
        field: "other".into(),
    };
    b.paragraphs[0].runs.push(field.clone());
    b.paragraphs[1].runs.push(Run::new("END"));
    let mut draft = Draft::new(b);
    draft.selection = 1..draft.body.byte_len() - 3;
    draft.change_case(Case::Lower).unwrap();
    assert_eq!(draft.body.paragraphs[0].runs[1], field);
    assert_eq!(draft.body.text(), "Qi\u{307}KEEP\ni\u{307}END");
    assert_eq!(
        &draft.body.text()[draft.selection.clone()],
        "i\u{307}KEEP\ni\u{307}"
    );
}

#[test]
fn change_case_empty_range_is_inert_and_expansion_over_budget_is_atomic() {
    use joydeck_engine::text::{Case, change_case};
    let mut b = TextBody::from_text("abcDe");
    change_case(&mut b, 1..1, Case::Upper).unwrap();
    assert_eq!(b.text(), "abcDe");
    let mut draft = Draft::new(TextBody::from_text(&"İ".repeat(22000)));
    let before = draft.clone();
    assert_eq!(
        draft.change_case(Case::Lower).unwrap_err(),
        "text body exceeds editing budget"
    );
    assert_eq!(draft.body, before.body);
    assert_eq!(draft.selection, before.selection);
}

#[test]
fn painter_skips_nonuniform_effects_and_paragraph_attributes_across_targets() {
    use joydeck_engine::formatting::{paint_para, paint_run, summarize};
    use joydeck_model::text::{Caps, ParaProps, Run, RunProps};
    let summary =
        |body: &TextBody| summarize(body, None, |_, r| r.clone(), |p| p.props.clone()).unwrap();
    let mut a = TextBody::from_text("A");
    let first = &mut a.paragraphs[0];
    first.runs[0].props.caps = Some(Caps::All);
    first.runs[0].props.bold = Some(true);
    first.runs[0].props.kern = Some(3.);
    first.props.bullet_font = Some("Arial".into());
    first.props.default_tab = Some(24.);
    let mut b = a.clone();
    let mut other = Run::new("B");
    other.props.caps = Some(Caps::None);
    other.props.bold = Some(true);
    b.paragraphs[0].runs.push(other);
    b.paragraphs[0].props.bullet_font = Some("Calibri".into());
    b.paragraphs[0].props.default_tab = None;
    let mut source = summary(&a);
    source.add(summary(&b));
    for name in ["caps", "kern", "bullet_font", "default_tab"] {
        assert!(source.mixed.contains(name));
    }
    let mut run = RunProps {
        caps: Some(Caps::Small),
        kern: Some(6.),
        ..Default::default()
    };
    let mut para = ParaProps {
        bullet_font: Some("Symbol".into()),
        default_tab: Some(8.),
        ..Default::default()
    };
    paint_run(&mut run, &source.run);
    paint_para(&mut para, &source.para);
    assert_eq!(run.caps, Some(Caps::Small));
    assert_eq!(run.kern, Some(6.));
    assert_eq!(run.bold, Some(true));
    assert_eq!(para.bullet_font.as_deref(), Some("Symbol"));
    assert_eq!(para.default_tab, Some(8.));
}

#[test]
fn slide_reset_preserves_locked_and_unresolvable_local_geometry() {
    use joydeck_engine::ContentAction::ResetSlidePlaceholders;
    use joydeck_model::{Xfrm, resolve};
    use std::sync::Arc;
    let mut p = Presentation::default();
    let local = Xfrm::new(30., 50., 82., 20.);
    let slide = Arc::make_mut(&mut p.slides[0]);
    for shape in &mut slide.shapes {
        shape.xfrm = Some(local);
    }
    slide.shapes[0].locked = true;
    let locked = slide.shapes[0].id;
    let moved = slide.shapes[1].id;
    let mut orphan = slide.shapes[1].clone();
    orphan.id = ShapeId(10001);
    orphan.ph.as_mut().unwrap().kind = joydeck_model::PhType::Header;
    let orphan_id = orphan.id;
    slide.shapes.push(orphan);
    let mut session = Session::new(p.clone(), original_bindings(&p), true);
    let reset = || Command::Content {
        action: ResetSlidePlaceholders,
    };
    assert!(session.execute(reset()).unwrap());
    let slide = &session.model().slides[0];
    assert_eq!(slide.shape(locked).unwrap().xfrm, Some(local));
    assert_eq!(slide.shape(moved).unwrap().xfrm, None);
    let ctx = resolve::Ctx::for_slide(session.model(), slide).unwrap();
    assert_eq!(resolve::xfrm(&ctx, slide.shape(orphan_id).unwrap()), local);
    let revision = session.revision();
    assert_eq!(
        session.execute(reset()).unwrap_err(),
        "missing parent placeholder geometry"
    );
    assert_eq!(session.revision(), revision);
    session.execute(Command::Undo).unwrap();
    assert_eq!(session.model(), &p);

    let master = Arc::make_mut(&mut p.masters[0]);
    for s in &mut master.shapes {
        s.xfrm = None;
    }
    for layout in &mut master.layouts {
        for s in &mut layout.shapes {
            s.xfrm = None;
        }
    }
    let mut missing = Session::new(p.clone(), original_bindings(&p), true);
    assert!(missing.execute(reset()).is_err());
    assert_eq!(missing.model(), &p);
    assert!(!missing.can_undo());
}

#[test]
fn title_case_respects_unicode_words_and_run_boundaries() {
    use joydeck_engine::text::{Case, change_case};
    use joydeck_model::text::Run;
    let mut body = TextBody::from_text("e");
    body.paragraphs[0]
        .runs
        .push(Run::new("\u{301}CLAIR DON'T 12HELLO"));
    let len = body.byte_len();
    change_case(&mut body, 0..len, Case::Title).unwrap();
    assert_eq!(body.text(), "E\u{301}clair Don't 12hello");

    // The selection starts inside a word, and an intervening field is a word boundary.
    use joydeck_model::text::RunKind;
    let mut body = TextBody::from_text("ONE");
    let mut field = Run::new("field");
    field.kind = RunKind::Field {
        field: "test".into(),
    };
    body.paragraphs[0]
        .runs
        .extend([field.clone(), Run::new("TWO")]);
    let len = body.byte_len();
    change_case(&mut body, 1..len, Case::Title).unwrap();
    assert_eq!(body.text(), "OnefieldTwo");
    assert_eq!(body.paragraphs[0].runs[1], field);
}

#[test]
fn painter_copies_bullet_follow_text_without_retaining_explicit_overrides() {
    use joydeck_engine::formatting::paint_para;
    use joydeck_model::{ColorRef, Rgba, text::ParaProps};
    let red = ColorRef::rgb(Rgba::rgb(255, 0, 0));
    let source = ParaProps {
        bullet_font_follow_text: Some(true),
        bullet_color_follow_text: Some(true),
        bullet_size_follow_text: Some(true),
        ..Default::default()
    };
    let mut target = ParaProps {
        bullet_font: Some("Arial".into()),
        bullet_color: Some(red.clone()),
        bullet_size: Some(1.5),
        ..Default::default()
    };
    paint_para(&mut target, &source);
    assert_eq!(target.bullet_font, None);
    assert_eq!(target.bullet_color, None);
    assert_eq!(target.bullet_size, None);
    assert_eq!(target.bullet_font_follow_text, Some(true));
    assert_eq!(target.bullet_color_follow_text, Some(true));
    assert_eq!(target.bullet_size_follow_text, Some(true));

    let mut target = source;
    let explicit = ParaProps {
        bullet_font: Some("Arial".into()),
        bullet_color: Some(red.clone()),
        bullet_size: Some(1.5),
        ..Default::default()
    };
    paint_para(&mut target, &explicit);
    assert_eq!(target.bullet_font.as_deref(), Some("Arial"));
    assert_eq!(target.bullet_color, Some(red));
    assert_eq!(target.bullet_size, Some(1.5));
    assert_eq!(target.bullet_font_follow_text, None);
    assert_eq!(target.bullet_color_follow_text, None);
    assert_eq!(target.bullet_size_follow_text, None);
}

#[test]
fn painter_preserves_mixed_bullet_follow_and_explicit_values() {
    use joydeck_engine::formatting::{paint_para, summarize};
    use joydeck_model::{ColorRef, Rgba};
    let mut body = TextBody::from_text("first\nsecond");
    let red = ColorRef::rgb(Rgba::rgb(255, 0, 0));
    body.paragraphs[0].props.bullet_font = Some("Arial".into());
    body.paragraphs[0].props.bullet_color = Some(red.clone());
    body.paragraphs[0].props.bullet_size = Some(1.5);
    body.paragraphs[1].props.bullet_font_follow_text = Some(true);
    body.paragraphs[1].props.bullet_color_follow_text = Some(true);
    body.paragraphs[1].props.bullet_size_follow_text = Some(true);
    let summary = summarize(&body, None, |_, run| run.clone(), |p| p.props.clone()).unwrap();
    let mut target = body.paragraphs[0].props.clone();
    let before = target.clone();
    paint_para(&mut target, &summary.para);
    assert_eq!(target, before);
}

#[test]
fn case_conversion_observes_greek_final_sigma_across_runs_and_selection() {
    use joydeck_engine::text::{Case, change_case};
    use joydeck_model::text::Run;
    let original = "ΟΣ ΟΣΤ ΟΣ\u{301}";
    let mut body = TextBody::from_text("Ο");
    body.paragraphs[0]
        .runs
        .extend([Run::new("Σ ΟΣ"), Run::new("Τ ΟΣ\u{301}")]);
    let len = body.byte_len();
    change_case(&mut body, 0..len, Case::Lower).unwrap();
    assert_eq!(body.text(), original.to_lowercase());
    for text in ["İΟΣ", "ΟΣ'Α", "ΟΣ!", "AΣ\u{301}"] {
        let mut body = TextBody::from_text(text);
        let len = body.byte_len();
        change_case(&mut body, 0..len, Case::Lower).unwrap();
        assert_eq!(body.text(), text.to_lowercase());
    }

    let mut body = TextBody::from_text("ΟΣ");
    change_case(&mut body, "Ο".len().."ΟΣ".len(), Case::Lower).unwrap();
    assert_eq!(body.text(), "Ος");
    let len = body.byte_len();
    change_case(&mut body, 0..len, Case::Toggle).unwrap();
    assert_eq!(body.text(), "οΣ");
}
