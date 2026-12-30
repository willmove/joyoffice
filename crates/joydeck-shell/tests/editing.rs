#![allow(clippy::unwrap_used, clippy::expect_used, reason = "Test assertions")]
use joydeck_engine::Command;
use joydeck_shell::{Cancellation, Document, editor::Editor, storage::Recovery};
use std::sync::Arc;
use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
    path::PathBuf,
};
const PPTX: &[u8] = include_bytes!("../../../tests/fixtures/joydeck/independent.pptx");
fn work() -> PathBuf {
    joydeck_shell::platform::private_directory("r2-tests").unwrap()
}
fn editor(root: &std::path::Path) -> Editor {
    let source = root.join("原稿 test.pptx");
    std::fs::write(&source, PPTX).unwrap();
    Editor::open(&source, root.join("recovery")).unwrap()
}
fn parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut parts = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut b = vec![];
        f.read_to_end(&mut b).unwrap();
        parts.insert(name, b);
    }
    parts
}
fn zip(parts: BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    for (n, b) in parts {
        z.start_file(n, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(&b).unwrap();
    }
    z.finish().unwrap().into_inner()
}
#[test]
fn inserted_charts_survive_native_and_public_round_trips_and_remain_editable() {
    use joydeck_engine::ContentAction;
    use joydeck_model::{ShapeKind, chart::ChartType};
    let root = work();
    let mut editor = Editor::new(root.join("chart-recovery")).unwrap();
    let mut inserted = Vec::new();
    for kind in [ChartType::Column, ChartType::Line, ChartType::Pie] {
        let names = if kind == ChartType::Pie {
            vec!["收入".to_owned()]
        } else {
            vec!["收入".to_owned(), "成本".into(), "利润".into()]
        };
        for action in [
            ContentAction::InsertChart {
                chart_type: kind,
                title: None,
                series_names: names.clone(),
            },
            ContentAction::ChartTitle {
                title: "季度 <目标> & 实际".into(),
            },
            ContentAction::ChartStyle { style: 42 },
            ContentAction::ChartValue {
                series: 0,
                index: 2,
                value: 88.5,
            },
        ] {
            assert!(editor.session.execute(Command::Content { action }).unwrap());
        }
        inserted.push((editor.session.selection().shapes[0], kind, names));
    }
    for extension in ["joydeck", "pptx"] {
        let source = root.join(format!("图表.{extension}"));
        editor.save_job(source.clone()).unwrap().run().unwrap();
        let mut reopened = Editor::open(&source, root.join("reopened")).unwrap();
        for (id, kind, names) in &inserted {
            let shape = reopened.session.model().slides[0].shape(*id).unwrap();
            let ShapeKind::Chart(chart) = &shape.kind else {
                unreachable!()
            };
            assert_eq!(chart.kind, *kind);
            assert_eq!(chart.style, 42);
            assert_eq!(chart.title.as_deref(), Some("季度 <目标> & 实际"));
            assert_eq!(
                chart.series.iter().map(|s| &s.name).collect::<Vec<_>>(),
                names.iter().collect::<Vec<_>>()
            );
            assert_eq!(chart.series[0].values[2], Some(88.5));
        }
        let first = inserted[0].0;
        reopened.session.select(0, vec![first]).unwrap();
        assert!(
            reopened
                .session
                .execute(Command::Content {
                    action: ContentAction::ChartStyle { style: 3 }
                })
                .unwrap()
        );
        reopened
            .session
            .execute(Command::Content {
                action: ContentAction::ChartData {
                    categories: ["春", "夏", "秋", "冬"].map(String::from).to_vec(),
                    series_names: ["销售", "支出", "毛利"].map(String::from).to_vec(),
                    rows: vec![
                        vec![90., 60., 30.],
                        vec![85., 65., 20.],
                        vec![99.25, 80., 19.25],
                        vec![80., 50., 30.],
                    ],
                },
            })
            .unwrap();
        let updated = reopened.session.snapshot();
        assert!(reopened.session.execute(Command::Undo).unwrap());
        let ShapeKind::Chart(previous) = &reopened.session.model().slides[0]
            .shape(first)
            .unwrap()
            .kind
        else {
            unreachable!()
        };
        assert_eq!(previous.categories[2], "Q3");
        assert_eq!(previous.series[0].name, "收入");
        assert_eq!(previous.series[0].values[2], Some(88.5));
        assert!(reopened.session.execute(Command::Redo).unwrap());
        assert!(Arc::ptr_eq(
            &updated.model,
            &reopened.session.snapshot().model
        ));
        let final_path = root.join(format!("edited-{extension}.pptx"));
        reopened
            .save_job(final_path.clone())
            .unwrap()
            .run()
            .unwrap();
        let output = Document::open(&final_path, &Cancellation::default()).unwrap();
        for (id, _, _) in &inserted {
            let shape = output.presentation.slides[0].shape(*id).unwrap();
            let ShapeKind::Chart(chart) = &shape.kind else {
                unreachable!()
            };
            assert_eq!(
                chart.series[0].values[2],
                Some(if *id == first { 99.25 } else { 88.5 })
            );
            assert_eq!(
                chart.series[0].name,
                if *id == first { "销售" } else { "收入" }
            );
            assert_eq!(chart.categories[2], if *id == first { "秋" } else { "Q3" });
            assert_eq!(chart.style, if *id == first { 3 } else { 42 });
        }
    }
}
#[test]
fn modern_styles_are_copy_on_write_and_unknown_parts_are_read_only()
-> Result<(), Box<dyn std::error::Error>> {
    use joydeck_engine::ContentAction;
    use joydeck_model::{ShapeKind, chart::ChartType};
    let root = work();
    let mut initial = Editor::new(root.join("recovery"))?;
    let edit = |action| Command::Content { action };
    let design = |style, color| edit(ContentAction::ModernChartStyle { style, color });
    initial.session.execute(edit(ContentAction::InsertChart {
        chart_type: ChartType::Column,
        title: Some("Sales".into()),
        series_names: vec!["North".into(), "South".into(), "West".into()],
    }))?;
    let id = initial.session.selection().shapes[0];
    let input = root.join("original.pptx");
    initial.save_job(input.clone())?.run()?;
    let mut first = Editor::open(&input, root.join("first"))?;
    first.session.select(0, vec![id])?;
    assert!(first.session.execute(design(201, 13))?);
    let styled = root.join("styled.pptx");
    first.save_job(styled.clone())?.run()?;
    let original = parts(&std::fs::read(&input)?);
    let fresh = parts(&std::fs::read(&styled)?);
    for (path, bytes) in &original {
        if path.starts_with("ppt/charts/") || path.ends_with(".xlsx") {
            assert_eq!(fresh[path], *bytes);
        }
    }
    let mut second = Editor::open(&styled, root.join("second"))?;
    second.session.select(0, vec![id])?;
    let current = second.session.snapshot();
    let ShapeKind::Chart(before) = &current.model.slides[0].shape(id).ok_or("frame")?.kind else {
        return Err("chart missing".into());
    };
    let workbook = before
        .kept
        .parts
        .iter()
        .find(|p| p.name.ends_with(".xlsx"))
        .ok_or("workbook")?;
    let old = before.design.modern().ok_or("modern style")?;
    assert_eq!((old.style, old.color), (201, 13));
    assert!(second.session.execute(design(202, 11))?);
    for extension in ["joydeck", "pptx"] {
        let output = root.join(format!("edited.{extension}"));
        second.save_job(output.clone())?.run()?;
        let mut third = Editor::open(&output, root.join(extension))?;
        let snapshot = third.session.snapshot();
        let ShapeKind::Chart(chart) = &snapshot.model.slides[0].shape(id).ok_or("frame")?.kind
        else {
            return Err("chart missing".into());
        };
        let new = chart.design.modern().ok_or("reopened style")?;
        assert_eq!((new.style, new.color), (202, 11));
        assert_eq!(chart.series, before.series);
        assert!(chart.kept.parts.iter().any(|p| p.bytes == workbook.bytes));
        third.session.select(0, vec![id])?;
        assert!(
            third
                .session
                .execute(edit(ContentAction::ChartStyle { style: 42 }))?
        );
        let classic = root.join(format!("classic-{extension}.pptx"));
        third.save_job(classic.clone())?.run()?;
        let doc = Document::open(&classic, &Cancellation::default())?;
        let ShapeKind::Chart(back) = &doc.presentation.slides[0].shape(id).ok_or("frame")?.kind
        else {
            return Err("chart missing".into());
        };
        assert_eq!(back.style, 42);
        assert!(!back.has_style_parts());
        assert_eq!(back.series, before.series);
        assert!(back.kept.parts.iter().any(|p| p.bytes == workbook.bytes));
    }
    let mut custom = fresh;
    let source = before
        .kept
        .parts
        .iter()
        .find(|p| p.content_type.ends_with("chartstyle+xml"))
        .ok_or("style part")?;
    let data = custom.get_mut(&source.name).ok_or("style bytes")?;
    *data = std::str::from_utf8(data)?
        .replace("</cs:chartStyle>", "<cs:extLst/></cs:chartStyle>")
        .into_bytes();
    let unknown = root.join("unknown.pptx");
    std::fs::write(&unknown, zip(custom.clone()))?;
    let mut protected = Editor::open(&unknown, root.join("protected"))?;
    protected.session.select(0, vec![id])?;
    assert!(protected.session.execute(design(202, 11)).is_err());
    assert!(
        protected
            .session
            .execute(edit(ContentAction::ChartStyle { style: 42 }))
            .is_err()
    );
    let copy = root.join("unknown-copy.pptx");
    protected.save_job(copy.clone())?.run()?;
    let preserved = parts(&std::fs::read(copy)?);
    assert_eq!(preserved[&source.name], custom[&source.name]);
    Ok(())
}

#[test]
fn style_only_preserves_imported_workbook_and_unrelated_markup() {
    use joydeck_engine::ContentAction;
    use joydeck_model::ShapeKind;
    let root = work();
    let mut original = parts(include_bytes!(
        "../../../tests/fixtures/joydeck/r4-r5/independent-complex.pptx"
    ));
    let chart_path = "ppt/charts/chart1.xml";
    let extra = r#"<c:extLst><c:ext uri="urn:future"><x:kept xmlns:x="urn:other" answer="42"/></c:ext></c:extLst>"#;
    let raw = String::from_utf8(original[chart_path].clone())
        .unwrap()
        .replace("</c:chartSpace>", &format!("{extra}</c:chartSpace>"));
    original.insert(chart_path.into(), raw.as_bytes().to_vec());
    let input = root.join("input.pptx");
    std::fs::write(&input, zip(original.clone())).unwrap();
    let mut editor = Editor::open(&input, root.join("recovery")).unwrap();
    let source = editor.session.snapshot();
    let (id, before) = source.model.slides[1]
        .shapes
        .iter()
        .find_map(|shape| match &shape.kind {
            ShapeKind::Chart(chart) => Some((shape.id, chart)),
            _ => None,
        })
        .unwrap();
    editor.session.select(1, vec![id]).unwrap();
    assert!(
        editor
            .session
            .execute(Command::Content {
                action: ContentAction::ChartStyle { style: 42 },
            })
            .unwrap()
    );
    let dest = root.join("style.pptx");
    editor.save_job(dest.clone()).unwrap().run().unwrap();
    let after = parts(&std::fs::read(&dest).unwrap());
    for (name, bytes) in &original {
        if name.starts_with("ppt/embeddings/") || name.starts_with("ppt/charts/") {
            assert_eq!(after[name], *bytes);
        }
    }
    assert_eq!(
        after.keys().filter(|path| path.ends_with(".xlsx")).count(),
        1
    );
    let reopened = Document::open(&dest, &Cancellation::default()).unwrap();
    let ShapeKind::Chart(chart) = &reopened.presentation.slides[1].shape(id).unwrap().kind else {
        unreachable!()
    };
    assert_eq!(chart.style, 42);
    assert_eq!(chart.series, before.series);
    assert_eq!(chart.categories, before.categories);
    assert_eq!(chart.kept, before.kept);
    let written = chart.raw.as_deref().unwrap();
    assert!(written.contains(r#"<c14:style val="142"/>"#));
    assert!(written.contains(r#"<c:style val="42"/>"#));
    assert!(written.contains(extra));
}
#[test]
fn imported_chart_labels_keep_shared_strings_and_reject_stale_workbooks() {
    use joydeck_engine::ContentAction;
    use joydeck_model::ShapeKind;
    let source = include_bytes!("../../../tests/fixtures/joydeck/r4-r5/independent-complex.pptx");
    let root = work();
    let original = parts(source);
    let (name, data) = original
        .iter()
        .find(|(name, _)| name.ends_with(".xlsx"))
        .unwrap();
    let table = "xl/sharedStrings.xml";
    let sheet = "xl/worksheets/sheet1.xml";
    let cells = parts(data);
    for issue in ["ok", "stale", "formula", "duplicate", "alias", "bad-index"] {
        let mut package = original.clone();
        if issue == "alias" {
            let path = "ppt/charts/chart1.xml";
            let chart = String::from_utf8(original[path].clone())
                .unwrap()
                .replace("$C$1", "$B$1")
                .replace(">Actual<", ">Plan<");
            package.insert(path.into(), chart.into_bytes());
        } else if issue != "ok" {
            let mut workbook = cells.clone();
            if issue == "bad-index" {
                // B1 will append "计划" at index 6. A3 must refer to an
                // original entry even if the appended text matches its cache.
                let path = "ppt/charts/chart1.xml";
                let chart = String::from_utf8(original[path].clone())
                    .unwrap()
                    .replace(">Beta<", ">计划<");
                package.insert(path.into(), chart.into_bytes());
            }
            let (part, from, to) = match issue {
                "stale" => (table, "Beta", "Oops"),
                "bad-index" => (sheet, "<v>1</v>", "<v>6</v>"),
                "duplicate" => (
                    sheet,
                    r#"<c r="B1""#,
                    r#"<c r="B1" t="s"><v>4</v></c><c r="B1""#,
                ),
                _ => (sheet, "<v>18</v>", "<f>9+9</f><v>18</v>"),
            };
            let edited = String::from_utf8(cells[part].clone())
                .unwrap()
                .replace(from, to);
            assert_ne!(edited.as_bytes(), cells[part]);
            workbook.insert(part.into(), edited.into_bytes());
            package.insert(name.clone(), zip(workbook));
        }
        let input = root.join(format!("{issue}.pptx"));
        let bytes = zip(package);
        std::fs::write(&input, &bytes).unwrap();
        let mut editor = Editor::open(&input, root.join(issue)).unwrap();
        let id = editor.session.model().slides[1]
            .shapes
            .iter()
            .find(|s| matches!(s.kind, ShapeKind::Chart(_)))
            .unwrap()
            .id;
        editor.session.select(1, vec![id]).unwrap();
        editor
            .session
            .execute(Command::Content {
                action: ContentAction::ChartData {
                    categories: ["Alpha", "乙", "Gamma", "Delta"].map(String::from).to_vec(),
                    series_names: vec![
                        "计划".into(),
                        if issue == "alias" { "Plan" } else { "Actual" }.into(),
                    ],
                    rows: vec![vec![10., 12.], vec![19., 16.], vec![14., 0.], vec![24., 1.]],
                },
            })
            .unwrap();
        let output = root.join(format!("{issue}-out.pptx"));
        let result = editor.save_job(output.clone()).unwrap().run();
        assert_eq!(std::fs::read(&input).unwrap(), bytes);
        if issue != "ok" {
            assert!(result.is_err() && !output.exists());
            assert!(editor.session.dirty());
            continue;
        }
        result.unwrap();
        let edited = parts(&std::fs::read(output).unwrap());
        assert_eq!(edited[name], *data);
        let (_, new) = edited
            .iter()
            .find(|(n, _)| n.ends_with(".xlsx") && *n != name)
            .unwrap();
        let workbook = parts(new);
        let strings = std::str::from_utf8(&workbook[table]).unwrap();
        for value in ["Beta", "乙", "Plan", "计划"] {
            assert!(strings.contains(value));
        }
        assert_eq!(workbook["xl/styles.xml"], cells["xl/styles.xml"]);
    }
}
#[test]
fn review_round_trip_keeps_each_copy_bound_and_declines_stale_preserving_save() {
    use joydeck_engine::ReviewAction;
    let root = work();
    let mut e = Editor::new(root.join("review-recovery")).unwrap();
    e.session
        .execute(Command::InsertRect {
            x: 40.,
            y: 30.,
            width: 100.,
            height: 50.,
        })
        .unwrap();
    let shape = e.session.selection().shapes[0];
    let reply = Command::Review {
        action: ReviewAction::Reply {
            index: 0,
            author: "测试".into(),
            text: "复查".into(),
        },
    };
    e.session
        .execute(Command::Review {
            action: ReviewAction::Add {
                id: None,
                shape: Some(shape),
                author: "研发".into(),
                text: "对象批注".into(),
            },
        })
        .unwrap();
    e.session.execute(reply.clone()).unwrap();
    e.session.execute(Command::DuplicateSlide).unwrap();
    let first = root.join("review.pptx");
    e.save_job(first.clone()).unwrap().run().unwrap();
    let mut reopened = Editor::open(&first, root.join("review-reopened")).unwrap();
    let slides = &reopened.session.model().slides;
    for slide in slides {
        assert_eq!(slide.comments.len(), 1);
        assert_eq!(slide.comments[0].shape, slide.shapes.last().map(|s| s.id));
        assert_eq!(slide.comments[0].replies.len(), 1);
        assert_eq!(slide.comments[0].replies[0].text, "复查");
    }
    assert_ne!(slides[0].comments[0].shape, slides[1].comments[0].shape);
    reopened.session.select(0, vec![shape]).unwrap();
    reopened
        .session
        .execute(Command::Transform {
            dx: 7.,
            dy: 5.,
            dw: 0.,
            dh: 0.,
            rotation: 20.,
        })
        .unwrap();
    let moved = root.join("moved.pptx");
    reopened.save_job(moved.clone()).unwrap().run().unwrap();
    let name = "ppt/comments/modernComment1.xml";
    assert_eq!(
        parts(&std::fs::read(&first).unwrap())[name],
        parts(&std::fs::read(moved).unwrap())[name]
    );
    reopened.session.execute(Command::Delete).unwrap();
    assert!(reopened.session.execute(reply.clone()).is_err());
    reopened.session.select(1, vec![]).unwrap();
    reopened.session.execute(reply).unwrap();
    let stale = root.join("stale.pptx");
    let err = reopened
        .save_job(stale.clone())
        .unwrap()
        .run()
        .err()
        .unwrap();
    assert!(err.contains(".joydeck"));
    assert!(!stale.exists());
    let native = root.join("review.joydeck");
    reopened.save_job(native.clone()).unwrap().run().unwrap();
    let restored = Document::open(&native, &Default::default()).unwrap();
    assert!(restored.presentation.slides[0].comments.is_empty());
    assert_eq!(restored.presentation.slides[1].comments[0].replies.len(), 2);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn prepared_open_uses_the_parsed_file_fingerprint_without_publishing_recent() {
    let root = work();
    let recovery = root.join("recovery");
    let path = root.join("document.pptx");
    std::fs::write(&path, PPTX).unwrap();
    let cancel = Cancellation::default();
    cancel.cancel();
    assert_eq!(
        Editor::prepare_open(&path, recovery.clone(), &cancel)
            .err()
            .as_deref(),
        Some("operation cancelled")
    );
    let e = Editor::prepare_open(&path, recovery.clone(), &Cancellation::default()).unwrap();
    assert_eq!(
        e.fingerprint,
        Some(joydeck_shell::storage::fingerprint(&path).unwrap())
    );
    assert!(
        joydeck_shell::storage::recent_files(&recovery)
            .unwrap()
            .is_empty()
    );
    Editor::open(&path, recovery.clone()).unwrap();
    assert_eq!(
        joydeck_shell::storage::recent_files(&recovery).unwrap(),
        vec![path.canonicalize().unwrap()]
    );
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn text_transform_save_reopen_and_untouched_parts_preserved() {
    let root = work();
    let mut e = editor(&root);
    let old = e.session.snapshot();
    e.session
        .select(0, vec![joydeck_model::ShapeId(2)])
        .unwrap();
    e.session
        .execute(Command::ReplaceText {
            text: "JoyDeck R2 中文 😀\n".into(),
        })
        .unwrap();
    e.session
        .execute(Command::Transform {
            dx: 12.,
            dy: 6.,
            dw: 0.,
            dh: 0.,
            rotation: 15.,
        })
        .unwrap();
    let path = root.join("已编辑.pptx");
    let saved = e.save_job(path.clone()).unwrap().run().unwrap();
    e.apply_saved(saved);
    assert!(!e.session.dirty());
    let read = Document::open(&path, &Cancellation::default()).unwrap();
    assert_eq!(
        read.presentation.slides[0].shapes[0]
            .text
            .as_ref()
            .unwrap()
            .text(),
        "JoyDeck R2 中文 😀\n"
    );
    assert_eq!(read.presentation.slides[0].shapes[0].xfrm.unwrap().rot, 15.);
    let before = parts(PPTX);
    let after = parts(&std::fs::read(path).unwrap());
    for (name, bytes) in before {
        if name != "ppt/slides/slide1.xml" {
            assert_eq!(after[&name], bytes, "untouched {name}");
        }
    }
    assert_eq!(std::fs::read(root.join("原稿 test.pptx")).unwrap(), PPTX);
    assert_eq!(
        old.model.slides[0].shapes[0].text.as_ref().unwrap().text(),
        "Independent PPTX / 独立样本"
    );
}
#[test]
fn failed_transactions_do_not_mutate_history_ids_or_model() {
    let root = work();
    let mut e = editor(&root);
    e.session
        .select(0, vec![joydeck_model::ShapeId(2)])
        .unwrap();
    let before = e.session.snapshot();
    for command in [
        Command::Transform {
            dx: f64::NAN,
            dy: 0.,
            dw: 0.,
            dh: 0.,
            rotation: 0.,
        },
        Command::Transform {
            dx: 0.,
            dy: 0.,
            dw: -9999.,
            dh: 0.,
            rotation: 0.,
        },
        Command::InsertText {
            x: 0.,
            y: 0.,
            text: "x".repeat(65537),
        },
    ] {
        assert!(e.session.execute(command).is_err());
        assert_eq!(e.session.model(), before.model.as_ref());
        assert!(!e.session.can_undo());
        assert!(!e.session.dirty());
        assert_eq!(e.session.revision(), 0);
    }
}
#[test]
fn undo_redo_branches_dirty_and_selection_restore() {
    let root = work();
    let mut e = editor(&root);
    let original = e.session.snapshot();
    e.session
        .execute(Command::InsertRect {
            x: 10.,
            y: 20.,
            width: 50.,
            height: 60.,
        })
        .unwrap();
    let inserted = e.session.selection().shapes[0];
    assert!(e.session.dirty());
    e.session.execute(Command::Undo).unwrap();
    assert_eq!(e.session.model(), original.model.as_ref());
    assert!(!e.session.dirty());
    e.session.execute(Command::Redo).unwrap();
    assert_eq!(e.session.selection().shapes, vec![inserted]);
    e.session.execute(Command::Undo).unwrap();
    e.session
        .execute(Command::InsertText {
            x: 0.,
            y: 0.,
            text: "branch".into(),
        })
        .unwrap();
    assert!(!e.session.can_redo());
}
#[test]
fn save_captures_revision_and_later_edits_stay_dirty() {
    let root = work();
    let mut e = editor(&root);
    e.session
        .execute(Command::InsertRect {
            x: 10.,
            y: 20.,
            width: 50.,
            height: 60.,
        })
        .unwrap();
    let job = e.save_job(root.join("snapshot.joydeck")).unwrap();
    e.session
        .execute(Command::Transform {
            dx: 24.,
            dy: 0.,
            dw: 0.,
            dh: 0.,
            rotation: 0.,
        })
        .unwrap();
    e.apply_saved(job.run().unwrap());
    assert!(e.session.dirty());
    let read = Document::open(&root.join("snapshot.joydeck"), &Cancellation::default()).unwrap();
    assert_eq!(
        read.presentation.slides[0]
            .shapes
            .last()
            .unwrap()
            .xfrm
            .unwrap()
            .x,
        10.
    );
    e.session.execute(Command::Undo).unwrap();
    assert!(!e.session.dirty());
    e.session.execute(Command::Redo).unwrap();
    assert!(e.session.dirty());
}
#[test]
fn external_changes_and_existing_save_as_targets_are_not_overwritten() {
    use joydeck_shell::storage::SaveError;
    let root = work();
    let e = editor(&root);
    let path = e.source.clone().unwrap();
    let job = e.save_job(path.clone()).unwrap();
    std::fs::write(&path, b"external change").unwrap();
    assert!(matches!(job.run_checked(), Err(SaveError::Conflict(_))));
    assert_eq!(std::fs::read(&path).unwrap(), b"external change");
    let dest = root.join("existing.pptx");
    std::fs::write(&dest, b"retain me").unwrap();
    assert!(matches!(
        e.save_job(dest.clone()).unwrap().run_checked(),
        Err(SaveError::Other(_))
    ));
    assert_eq!(std::fs::read(dest).unwrap(), b"retain me");
}
#[test]
fn concurrent_saves_from_one_fingerprint_publish_only_one_result() {
    use joydeck_shell::storage::{fingerprint, save};
    use std::sync::Barrier;

    let root = work();
    let path = root.join("shared.joydeck");
    let original = vec![0; 2 * 1024 * 1024];
    std::fs::write(&path, &original).unwrap();
    let expected = fingerprint(&path).unwrap();
    let writes = [vec![1; original.len()], vec![2; original.len()]];
    let ready = Barrier::new(writes.len());
    let results = std::thread::scope(|scope| {
        let jobs = writes.each_ref().map(|bytes| {
            let expected = expected.clone();
            let path = &path;
            let ready = &ready;
            scope.spawn(move || {
                ready.wait();
                save(path, bytes, Some(expected))
            })
        });
        jobs.map(|job| job.join().unwrap())
    });
    let [success] = results
        .iter()
        .enumerate()
        .filter_map(|(index, result)| result.is_ok().then_some(index))
        .collect::<Vec<_>>()[..]
    else {
        panic!("expected exactly one published save, got {results:?}");
    };
    assert_eq!(std::fs::read(&path).unwrap(), writes[success]);
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_destination_retains_original_and_session_dirty() {
    let root = work();
    let mut e = editor(&root);
    e.session
        .execute(Command::InsertRect {
            x: 10.,
            y: 10.,
            width: 50.,
            height: 50.,
        })
        .unwrap();
    let bad = root.join("not-a-directory");
    std::fs::write(&bad, b"file").unwrap();
    assert!(e.save_job(bad.join("x.pptx")).unwrap().run().is_err());
    assert!(e.session.dirty());
    assert_eq!(std::fs::read(e.source.as_ref().unwrap()).unwrap(), PPTX);
}
#[test]
fn native_v2_round_trip_restores_source_binding_and_rejects_legacy_reader() {
    let root = work();
    let mut e = editor(&root);
    e.session
        .execute(Command::InsertRect {
            x: 10.,
            y: 10.,
            width: 50.,
            height: 50.,
        })
        .unwrap();
    let path = root.join("project.joydeck");
    e.save_job(path.clone()).unwrap().run().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(joydeck_format::load(&bytes).is_err());
    let mut loaded = Editor::open(&path, root.join("other-recovery")).unwrap();
    assert_eq!(loaded.base.original.as_ref(), PPTX);
    loaded.session.execute(Command::Undo).unwrap();
    assert!(!loaded.session.can_undo());
    loaded
        .save_job(root.join("roundtrip.pptx"))
        .unwrap()
        .run()
        .unwrap();
    assert_eq!(
        Document::open(&root.join("roundtrip.pptx"), &Cancellation::default())
            .unwrap()
            .presentation
            .slides[0]
            .shapes
            .len(),
        5
    );
    let mut p = parts(&bytes);
    let mut manifest: serde_json::Value = serde_json::from_slice(&p["manifest.json"]).unwrap();
    manifest["required_features"]
        .as_array_mut()
        .unwrap()
        .push("future-editing-v99".into());
    p.insert(
        "manifest.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    assert!(joydeck_shell::native::load(&zip(p), &Cancellation::default()).is_err());
}
#[test]
fn simple_slide_structure_and_picture_copy_round_trip_in_public_pptx() {
    let root = work();
    let mut e = editor(&root);
    e.session.select(1, vec![]).unwrap();
    e.session.execute(Command::DuplicateSlide).unwrap();
    e.session.execute(Command::NewSlide).unwrap();
    e.session
        .execute(Command::InsertText {
            x: 80.,
            y: 80.,
            text: "new slide".into(),
        })
        .unwrap();
    e.session.select(0, vec![]).unwrap();
    e.session.execute(Command::DeleteSlide).unwrap();
    let path = root.join("slides.pptx");
    e.save_job(path.clone()).unwrap().run().unwrap();
    let read = Document::open(&path, &Cancellation::default()).unwrap();
    assert_eq!(read.presentation.slides.len(), 4);
    assert_eq!(read.presentation.media.len(), 1);
    assert_eq!(
        read.presentation.slides[2].shapes[0]
            .text
            .as_ref()
            .unwrap()
            .text(),
        "new slide"
    );
    assert_eq!(
        read.presentation.slides[1].notes.text(),
        "Original independent speaker notes / 备注 2"
    );
}
#[test]
fn preserving_save_reuses_the_existing_pasted_picture_part() {
    let root = work();
    let source = editor(&root);
    let page = 1;
    let image = source.session.model().slides[page]
        .shapes
        .iter()
        .find(|s| matches!(s.kind, joydeck_model::ShapeKind::Picture { .. }))
        .unwrap();
    let transfer =
        joydeck_engine::transfer::capture(source.session.model(), page, &[image.id]).unwrap();
    let mut destination = editor(&work());
    destination.session.select(0, vec![]).unwrap();
    destination
        .session
        .execute(Command::PasteObjects {
            transfer: Box::new(transfer),
        })
        .unwrap();
    let output = root.join("pasted-picture.pptx");
    destination.save_job(output.clone()).unwrap().run().unwrap();

    let media = |bytes| {
        parts(bytes)
            .into_iter()
            .filter(|(path, _)| path.starts_with("ppt/media/"))
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(media(&std::fs::read(&output).unwrap()), media(PPTX));
    let reopened = Document::open(&output, &Cancellation::default()).unwrap();
    assert_eq!(reopened.presentation.media.len(), 1);
    assert_eq!(reopened.presentation.slides[0].shapes.len(), 5);
}

#[test]
fn recovery_leases_corruption_and_restore_without_overwriting_source() {
    let root = work();
    let recovery_root = root.join("recovery");
    let observer = Recovery::new(recovery_root.clone());
    {
        let mut e = editor(&root);
        e.session
            .select(0, vec![joydeck_model::ShapeId(2)])
            .unwrap();
        e.session
            .execute(Command::ReplaceText {
                text: "recover this".into(),
            })
            .unwrap();
        e.checkpoint_job().checkpoint().unwrap();
        assert!(observer.list().unwrap()[0].active);
    }
    let rows = observer.list().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].active);
    assert!(rows[0].problem.is_none());
    let recovered = Editor::restore(recovery_root.clone(), &rows[0].record).unwrap();
    assert!(recovered.session.dirty());
    assert!(recovered.source.is_none());
    assert_eq!(
        recovered.session.model().slides[0].shapes[0]
            .text
            .as_ref()
            .unwrap()
            .text(),
        "recover this"
    );
    let bad = Recovery::new(recovery_root.clone());
    bad.write(5, &b"broken".to_vec(), None, None).unwrap();
    drop(bad);
    let rows = observer.list().unwrap();
    assert!(rows.iter().any(|r| r.problem.is_some()));
    assert!(rows.iter().any(|r| r.problem.is_none()));
    assert_eq!(std::fs::read(root.join("原稿 test.pptx")).unwrap(), PPTX);
}
#[test]
fn recovery_clean_blocks_stale_checkpoints() {
    let root = work();
    let mut e = editor(&root);
    e.session
        .execute(Command::InsertRect {
            x: 1.,
            y: 1.,
            width: 20.,
            height: 20.,
        })
        .unwrap();
    let old = e.checkpoint_job();
    e.recovery.clean(99).unwrap();
    old.checkpoint().unwrap();
    assert!(e.recovery.list().unwrap().is_empty());
}
#[test]
fn incomplete_model_is_inspectable_but_cannot_be_resaved_as_an_editable_project() {
    let root = work();
    let bytes = editor(&root)
        .save_job(root.join("original.joydeck"))
        .unwrap()
        .native_bytes()
        .unwrap();
    let mut outer = parts(&bytes);
    let model = parts(&outer["model.deckcraft"]);
    let media = model
        .keys()
        .find(|name| name.starts_with("media/"))
        .unwrap();
    for missing in [true, false] {
        let mut broken = model.clone();
        if missing {
            broken.remove(media);
        } else {
            broken.insert(media.clone(), Vec::new());
        }
        let inner = zip(broken);
        let inspected = Document::from_bytes(
            "damaged.deckcraft".into(),
            inner.clone(),
            &Cancellation::default(),
        )
        .unwrap();
        assert!(inspected.info.read_only);
        assert!(
            inspected
                .info
                .warnings
                .iter()
                .any(|warning| warning.contains(media))
        );
        assert!(Editor::from_document(inspected, root.join("incomplete")).is_err());
        outer.insert("model.deckcraft".into(), inner);
        let path = root.join("damaged.joydeck");
        let damaged = zip(outer.clone());
        std::fs::write(&path, &damaged).unwrap();
        assert!(Editor::open(&path, root.join("damaged")).is_err());
        assert_eq!(std::fs::read(path).unwrap(), damaged);
    }
}

#[test]
fn unknown_native_parts_survive_resave() {
    let root = work();
    let e = editor(&root);
    let bytes = e
        .save_job(root.join("x.joydeck"))
        .unwrap()
        .native_bytes()
        .unwrap();
    let mut p = parts(&bytes);
    let mut manifest: serde_json::Value = serde_json::from_slice(&p["manifest.json"]).unwrap();
    manifest["vendor_optional"] = serde_json::json!({"keep":true});
    p.insert(
        "manifest.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    p.insert(
        "vendor/unknown.bin".into(),
        b"keep original unknown payload".to_vec(),
    );
    let decorated = zip(p);
    let loaded = joydeck_shell::native::load(&decorated, &Cancellation::default()).unwrap();
    let state =
        joydeck_engine::Session::new(loaded.model, loaded.manifest.origins, true).snapshot();
    let encoded = joydeck_shell::native::encode(
        &state,
        &loaded.source,
        &loaded.manifest.source_format,
        Some(&decorated),
    )
    .unwrap();
    assert_eq!(
        parts(&encoded)["vendor/unknown.bin"],
        b"keep original unknown payload"
    );
    let entries = parts(&encoded);
    let manifest: serde_json::Value = serde_json::from_slice(&entries["manifest.json"]).unwrap();
    assert_eq!(manifest["vendor_optional"]["keep"], true);
    assert!(entries.contains_key("retained-original-model.deckcraft"));
}

#[test]
fn history_budget_keeps_only_latest_128_gestures() {
    let root = work();
    let mut e = editor(&root);
    e.session
        .select(0, vec![joydeck_model::ShapeId(2)])
        .unwrap();
    for _ in 0..200 {
        e.session
            .execute(Command::Transform {
                dx: 1.,
                dy: 0.,
                dw: 0.,
                dh: 0.,
                rotation: 0.,
            })
            .unwrap();
    }
    let mut undone = 0;
    while e.session.execute(Command::Undo).unwrap() {
        undone += 1;
    }
    assert_eq!(undone, 128);
    assert!(e.session.dirty());
}
#[test]
fn id_exhaustion_and_locked_objects_fail_atomically() {
    let p = joydeck_model::Presentation {
        next_id: u32::MAX,
        ..Default::default()
    };
    let bindings = joydeck_engine::original_bindings(&p);
    let mut session = joydeck_engine::Session::new(p, bindings, true);
    let old = session.snapshot();
    assert!(
        session
            .execute(Command::InsertRect {
                x: 1.,
                y: 1.,
                width: 40.,
                height: 40.
            })
            .is_err()
    );
    assert_eq!(session.model(), old.model.as_ref());
    assert!(!session.can_undo());
    let root = work();
    let mut e = editor(&root);
    let mut p = e.session.model().clone();
    Arc::make_mut(&mut p.slides[0]).shapes[0].locked = true;
    let bindings = joydeck_engine::original_bindings(&p);
    e.session = joydeck_engine::Session::new(p, bindings, true);
    e.session
        .select(0, vec![joydeck_model::ShapeId(2)])
        .unwrap();
    assert!(e.session.execute(Command::Delete).is_err());
    assert!(!e.session.dirty());
}
#[test]
fn published_save_is_reported_as_success_even_if_recovery_cleanup_fails() {
    let root = work();
    let mut e = editor(&root);
    let bad = root.join("not-a-recovery-directory");
    std::fs::write(&bad, b"keep").unwrap();
    e.recovery = Recovery::new(bad);
    let path = root.join("published.pptx");
    let saved = e.save_job(path.clone()).unwrap().run().unwrap();
    assert!(saved.warning.is_some());
    e.apply_saved(saved);
    assert!(!e.session.dirty());
    assert!(Document::open(&path, &Cancellation::default()).is_ok());
}

#[cfg(windows)]
#[test]
fn windows_atomic_replace_failure_preserves_existing_file_and_dirty_state() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = work();
    let mut e = editor(&root);
    let source = e.source.clone().unwrap();
    e.session
        .execute(Command::InsertRect {
            x: 10.,
            y: 10.,
            width: 40.,
            height: 40.,
        })
        .unwrap();
    let _held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(&source)
        .unwrap();
    assert!(e.save_job(source.clone()).unwrap().run().is_err());
    assert_eq!(std::fs::read(source).unwrap(), PPTX);
    assert!(e.session.dirty());
}

fn deck_edit(e: &mut Editor, action: joydeck_engine::ContentAction) {
    e.session.execute(Command::Content { action }).unwrap();
}
fn add_object(e: &mut Editor, x: f64) -> joydeck_model::ShapeId {
    e.session
        .execute(Command::InsertRect {
            x,
            y: 12.,
            width: 100.,
            height: 70.,
        })
        .unwrap();
    e.session.selection().shapes[0]
}
#[test]
fn transition_sound_preserves_relationships_history_and_all_slides() {
    use joydeck_engine::ContentAction::*;
    let root = work();
    let mut e = editor(&root);
    let wav = include_bytes!("../../../tests/fixtures/joydeck/media/original-tone.wav");
    let revision = e.session.revision();
    for action in [
        TransitionSoundLoop { enabled: true },
        TransitionSound {
            name: "../file.wav".into(),
            wav: wav.to_vec(),
            loop_play: false,
        },
        TransitionSound {
            name: "tone.wav".into(),
            wav: wav[..32].to_vec(),
            loop_play: false,
        },
    ] {
        assert!(e.session.execute(Command::Content { action }).is_err());
        assert_eq!(e.session.revision(), revision);
    }
    deck_edit(
        &mut e,
        TransitionSound {
            name: "提示音.wav".into(),
            wav: wav.to_vec(),
            loop_play: false,
        },
    );
    deck_edit(&mut e, TransitionSoundLoop { enabled: true });
    deck_edit(
        &mut e,
        SlideTransition {
            effect: "fade".into(),
            option: String::new(),
            duration_ms: 700,
            advance_on_click: true,
            advance_after_ms: None,
        },
    );
    deck_edit(&mut e, ApplyTransitionAll);
    let path = root.join("all.pptx");
    let mut copy = save_and_open(&mut e, &path);
    let pkg = parts(&std::fs::read(&path).unwrap());
    assert_eq!(pkg.values().filter(|b| b.as_slice() == wav).count(), 1);
    let model = copy.session.model();
    assert!(model.slides.len() > 1);
    for s in &model.slides {
        let tr = s.transition.as_ref().unwrap();
        assert_eq!(tr.kind, "fade");
        assert!(tr.sound_loop && !tr.stop_sound);
        let item = model.media(tr.sound.unwrap()).unwrap();
        assert!(item.link.is_none());
        assert_eq!(&**item.data, wav);
    }
    deck_edit(
        &mut copy,
        ClearTransitionSound {
            stop_previous: true,
        },
    );
    copy.session.execute(Command::Undo).unwrap();
    assert!(
        copy.session.model().slides[0]
            .transition
            .as_ref()
            .unwrap()
            .sound_loop
    );
    copy.session.execute(Command::Redo).unwrap();
    let mut closed = save_and_open(&mut copy, &root.join("stop.pptx"));
    let stop = closed.session.model().slides[0]
        .transition
        .as_ref()
        .unwrap();
    assert!(stop.stop_sound && !stop.sound_loop && stop.sound.is_none());
    deck_edit(
        &mut closed,
        ClearTransitionSound {
            stop_previous: false,
        },
    );
    let mut native = save_and_open(&mut closed, &root.join("clear.joydeck"));
    let back = save_and_open(&mut native, &root.join("clear.pptx"));
    let first = back.session.model().slides[0].transition.as_ref().unwrap();
    assert!(!first.stop_sound && first.sound.is_none());
    assert_eq!(first.kind, "fade");
    assert!(
        back.session.model().slides[1]
            .transition
            .as_ref()
            .unwrap()
            .sound_loop
    );
    std::fs::remove_dir_all(root).unwrap();
}

fn save_and_open(e: &mut Editor, path: &std::path::Path) -> Editor {
    let saved = e.save_job(path.to_owned()).unwrap().run().unwrap();
    e.apply_saved(saved);
    Editor::prepare_open(
        path,
        path.with_extension("recovery"),
        &Cancellation::default(),
    )
    .unwrap()
}

#[test]
fn master_layout_edits_inherit_across_pages_and_preserve_overrides() {
    use joydeck_engine::ContentAction::*;
    let root = work();
    let path = root.join("母版.pptx");
    let mut e = Editor::new(root.join("recovery")).unwrap();
    e.session.execute(Command::NewSlide).unwrap();
    deck_edit(&mut e, Background { rgb: 0xabcdef });
    save_and_open(&mut e, &path);
    let mut pkg = parts(&std::fs::read(&path).unwrap());
    for (key, xml) in &mut pkg {
        if key.starts_with("ppt/slideLayouts/slideLayout") && key.ends_with(".xml") {
            *xml = String::from_utf8(xml.clone())
                .unwrap()
                .replace(
                    "<p:cSld",
                    r#"<p:cSld xmlns:vendor="urn:vendor" vendor:keep="yes""#,
                )
                .into_bytes();
        }
    }
    std::fs::write(&path, zip(pkg)).unwrap();
    e = Editor::prepare_open(&path, root.join("recovery"), &Cancellation::default()).unwrap();
    deck_edit(
        &mut e,
        MasterLayout {
            master_name: "品牌".into(),
            layout_name: "正文".into(),
            show_master_shapes: false,
        },
    );
    deck_edit(&mut e, MasterBackground { rgb: 0x102030 });
    deck_edit(
        &mut e,
        LayoutBackground {
            rgb: Some(0x456789),
        },
    );
    e.session.execute(Command::Undo).unwrap();
    assert!(
        e.session
            .model()
            .master_for(&e.session.model().slides[0])
            .unwrap()
            .1
            .unwrap()
            .background
            .is_none()
    );
    e.session.execute(Command::Redo).unwrap();
    let mut e = save_and_open(&mut e, &path);
    let p = e.session.model();
    for slide in &p.slides {
        let (m, l) = p.master_for(slide).unwrap();
        let l = l.unwrap();
        assert_eq!((&*m.name, &*l.name), ("品牌", "正文"));
        assert!(!l.show_master_shapes);
        assert!(l.background.is_some() && m.background.is_some());
        assert_ne!(l.background, m.background);
    }
    assert!(p.slides[0].background.is_none());
    assert!(p.slides[1].background.is_some());
    assert!(
        parts(&std::fs::read(&path).unwrap())
            .values()
            .any(|xml| String::from_utf8_lossy(xml).contains("vendor:keep")
                && String::from_utf8_lossy(xml).contains("正文"))
    );
    e.session.select(1, vec![]).unwrap();
    deck_edit(&mut e, InheritBackground);
    deck_edit(&mut e, LayoutBackground { rgb: None });
    let e = save_and_open(&mut e, &path);
    let p = e.session.model();
    assert!(p.slides[1].background.is_none());
    assert!(
        p.master_for(&p.slides[1])
            .unwrap()
            .1
            .unwrap()
            .background
            .is_none()
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn animation_paragraphs_survive_reopen_and_rebuild_after_text_edits() {
    use joydeck_engine::{ContentAction::*, TextTarget};
    use joydeck_model::{TextBody, anim::TextBuild};
    let root = work();
    for ext in ["pptx", "joydeck"] {
        let path = root.join(format!("逐段.{ext}"));
        let mut e = Editor::new(root.join(format!("recovery-{ext}"))).unwrap();
        let id = e.session.model().slides[0].shapes[0].id;
        let text = |shape, value| Command::SetText {
            target: TextTarget::Shape { shape },
            body: Box::new(TextBody::from_text(value)),
        };
        e.session.execute(text(id, "计划\n实施\n复盘")).unwrap();
        e.session.select(0, vec![id]).unwrap();
        deck_edit(
            &mut e,
            AddAnimation {
                effect: "fade".into(),
            },
        );
        let toggle = |enabled| AnimationByParagraph { index: 0, enabled };
        deck_edit(&mut e, toggle(true));
        e.session.execute(Command::Undo).unwrap();
        assert_eq!(
            e.session.model().slides[0].animations[0].text_build,
            TextBuild::AsOne
        );
        e.session.execute(Command::Redo).unwrap();
        let mut e = save_and_open(&mut e, &path);
        for count in [3, 4] {
            let s = &e.session.model().slides[0];
            let shape = s.shapes[0].id;
            assert_eq!(s.animations.len(), 1);
            assert_eq!(s.animations[0].text_build, TextBuild::ByParagraph);
            let t = joydeck_anim::Timeline::new(s, 960., 540.);
            assert_eq!(t.steps(), count);
            assert!(t.state(shape, Some(0), 1, 0.).visible);
            assert!(!t.state(shape, Some(1), 1, 0.).visible);
            if count == 3 {
                e.session
                    .execute(text(shape, "计划\n实施\n复盘\n反馈"))
                    .unwrap();
                e = save_and_open(&mut e, &path);
            }
        }
        deck_edit(&mut e, toggle(false));
        let e = save_and_open(&mut e, &path);
        assert_eq!(
            e.session.model().slides[0].animations[0].text_build,
            TextBuild::AsOne
        );
    }
}

#[path = "editing/free_path.rs"]
mod free_path;

#[test]
fn animation_motion_directions_preserve_native_ids_geometry_and_timeline() {
    use joydeck_engine::ContentAction::*;
    use joydeck_model::motion::PRESETS;
    let root = work();
    for ext in ["pptx", "joydeck"] {
        let path = root.join(format!("路径.{ext}"));
        let mut e = Editor::new(root.join(format!("recovery-{ext}"))).unwrap();
        for (index, &(effect, direction, _)) in PRESETS.iter().enumerate() {
            add_object(&mut e, 50. + 12. * index as f64);
            deck_edit(
                &mut e,
                AddAnimation {
                    effect: effect.into(),
                },
            );
            let rev = e.session.revision();
            for invalid in [
                MotionDirection {
                    index,
                    direction: "diagonal".into(),
                },
                AnimationByParagraph {
                    index,
                    enabled: true,
                },
            ] {
                assert!(
                    e.session
                        .execute(Command::Content { action: invalid })
                        .is_err()
                );
            }
            assert_eq!(rev, e.session.revision());
            if direction != "right" {
                deck_edit(
                    &mut e,
                    MotionDirection {
                        index,
                        direction: direction.into(),
                    },
                );
                e.session.execute(Command::Undo).unwrap();
                assert_eq!(
                    e.session.model().slides[0].animations[index].option,
                    "right"
                );
                e.session.execute(Command::Redo).unwrap();
            }
        }
        let saved = save_and_open(&mut e, &path);
        let s = &saved.session.model().slides[0];
        assert_eq!(s.animations.len(), 12);
        let t = joydeck_anim::Timeline::new(s, 960., 540.);
        assert_eq!(t.steps(), 12);
        let expected_ends = [
            (240., 0.),
            (0., 135.),
            (-240., 0.),
            (0., -135.),
            (0., 135.),
            (240., 0.),
            (0., 135.),
            (240., 0.),
            (240., 135.),
            (240., 135.),
            (240., -135.),
            (240., -135.),
        ];
        for (index, a) in s.animations.iter().enumerate() {
            let (effect, direction, preset) = PRESETS[index];
            assert_eq!((a.effect.as_str(), a.option.as_str()), (effect, direction));
            assert_eq!((a.preset_id, a.preset_subtype), (Some(preset), Some(0)));
            assert_eq!(a.path, e.session.model().slides[0].animations[index].path);
            let mid = t.state(a.shape, None, index, 1.);
            let end = t.state(a.shape, None, index + 1, 0.);
            let (x, y) = expected_ends[index];
            assert!(
                (end.offset_x - x).abs() < 1e-6 && (end.offset_y - y).abs() < 1e-6,
                "{preset}: {end:?}"
            );
            assert!(mid.offset_x.hypot(mid.offset_y) > 1.);
            if effect == "arcs" {
                assert!(mid.offset_x.abs() > 1. && mid.offset_y.abs() > 1.);
            }
        }
    }
}

#[test]
fn animation_authoring_round_trips_order_timing_and_triggers() {
    use joydeck_engine::ContentAction::*;
    use joydeck_model::anim::AnimStart;
    let root = work();
    for ext in ["pptx", "joydeck"] {
        let path = root.join(format!("动画.{ext}"));
        let mut e = Editor::new(root.join("recovery")).unwrap();
        add_object(&mut e, 15.);
        add_object(&mut e, 185.);
        let mut e = save_and_open(&mut e, &path);
        let objects = &e.session.model().slides[0].shapes;
        let trigger = objects[objects.len() - 2].id;
        let target = objects[objects.len() - 1].id;
        e.session.select(0, vec![target]).unwrap();
        for effect in [
            "fade",
            "fly",
            "spin",
            "growShrink",
            "fadeOut",
            "blinds",
            "flyOut",
            "appear",
            "disappear",
        ] {
            deck_edit(
                &mut e,
                AddAnimation {
                    effect: effect.into(),
                },
            );
        }
        deck_edit(&mut e, MoveAnimation { index: 1, to: 0 });
        deck_edit(
            &mut e,
            AnimationTiming {
                index: 1,
                start: AnimStart::AfterPrevious,
                duration_ms: 1250,
                delay_ms: 275,
                trigger: None,
            },
        );
        deck_edit(
            &mut e,
            AnimationTiming {
                index: 2,
                start: AnimStart::OnClick,
                duration_ms: 800,
                delay_ms: 100,
                trigger: Some(trigger),
            },
        );
        let revision = e.session.revision();
        for action in [
            AddAnimation {
                effect: "not-real".into(),
            },
            MoveAnimation { index: 0, to: 8 },
            RemoveAnimation { index: 99 },
            AnimationTiming {
                index: 0,
                start: AnimStart::OnClick,
                duration_ms: 0,
                delay_ms: 0,
                trigger: None,
            },
            AnimationTiming {
                index: 0,
                start: AnimStart::OnClick,
                duration_ms: 500,
                delay_ms: 0,
                trigger: Some(joydeck_model::ShapeId(u32::MAX)),
            },
        ] {
            assert!(e.session.execute(Command::Content { action }).is_err());
        }
        assert_eq!(revision, e.session.revision());
        let mut e = save_and_open(&mut e, &path);
        let s = &e.session.model().slides[0];
        assert_eq!(s.animations.len(), 9);
        assert_eq!(s.animations[0].effect, "fly");
        assert_eq!(s.animations[1].start, AnimStart::AfterPrevious);
        assert_eq!(
            (s.animations[1].duration_ms, s.animations[1].delay_ms),
            (1250, 275)
        );
        assert_eq!(
            s.animations[8].trigger,
            Some(s.shapes[s.shapes.len() - 2].id)
        );
        assert_eq!(s.animations[8].shape, s.shapes[s.shapes.len() - 1].id);
        deck_edit(&mut e, RemoveAnimation { index: 1 });
        e.session.execute(Command::Undo).unwrap();
        assert_eq!(e.session.model().slides[0].animations.len(), 9);
        e.session.execute(Command::Redo).unwrap();
        deck_edit(
            &mut e,
            AnimationTiming {
                index: 0,
                start: AnimStart::WithPrevious,
                duration_ms: 700,
                delay_ms: 20,
                trigger: None,
            },
        );
        let mut e = save_and_open(&mut e, &path);
        assert_eq!(
            e.session.model().slides[0].animations[0].start,
            AnimStart::WithPrevious
        );
        for _ in 0..8 {
            deck_edit(&mut e, RemoveAnimation { index: 0 });
        }
        let e = save_and_open(&mut e, &path);
        assert!(e.session.model().slides[0].animations.is_empty());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn animation_edit_refuses_to_flatten_unknown_source_timing() {
    use joydeck_engine::ContentAction::*;
    let root = work();
    let path = root.join("foreign.pptx");
    let mut e = Editor::new(root.join("recovery")).unwrap();
    add_object(&mut e, 15.);
    deck_edit(
        &mut e,
        AddAnimation {
            effect: "fade".into(),
        },
    );
    save_and_open(&mut e, &path);
    let mut pkg = parts(&std::fs::read(&path).unwrap());
    let xml = pkg.get_mut("ppt/slides/slide1.xml").unwrap();
    *xml = String::from_utf8(xml.clone())
        .unwrap()
        .replace(
            "</p:timing>",
            r#"<p:extLst><p:ext uri="vendor"/></p:extLst></p:timing>"#,
        )
        .into_bytes();
    let source = zip(pkg);
    std::fs::write(&path, &source).unwrap();
    let mut e =
        Editor::prepare_open(&path, root.join("recovery"), &Cancellation::default()).unwrap();
    deck_edit(&mut e, RemoveAnimation { index: 0 });
    assert!(e.save_job(path.clone()).unwrap().run().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), source);
    assert!(e.session.dirty());
    let copy = save_and_open(&mut e, &root.join("copy.joydeck"));
    assert!(copy.session.model().slides[0].animations.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn saved_animation_preview_waits_for_the_right_object_click() {
    use joydeck_engine::ContentAction::*;
    use joydeck_model::anim::AnimStart;
    let root = work();
    let mut e = Editor::new(root.join("recovery")).unwrap();
    let trigger = add_object(&mut e, 15.);
    add_object(&mut e, 185.);
    deck_edit(
        &mut e,
        AddAnimation {
            effect: "fade".into(),
        },
    );
    deck_edit(
        &mut e,
        AnimationTiming {
            index: 0,
            start: AnimStart::OnClick,
            duration_ms: 800,
            delay_ms: 100,
            trigger: Some(trigger),
        },
    );
    let e = save_and_open(&mut e, &root.join("play.pptx"));
    let mut player =
        joydeck_shell::show::Player::new(Arc::new(e.session.model().clone()), Some(0), None)
            .unwrap();
    assert!(!player.state.trigger_playing());
    player.click(45., 35.).unwrap();
    assert!(player.state.trigger_playing());
    player.advance(0.45).unwrap();
    assert!(player.state.trigger_playing());
    player.advance(0.6).unwrap();
    assert!(!player.state.trigger_playing());
    assert_eq!(player.state.slide, 0);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn placeholder_geometry_updates_inherited_slides_but_leaves_local_overrides() {
    use joydeck_engine::ContentAction::*;
    use joydeck_model::resolve;
    let root = work();
    let path = root.join("placeholders.pptx");
    let mut e = Editor::new(root.join("recovery")).unwrap();
    e.session.execute(Command::DuplicateSlide).unwrap();
    e.session.execute(Command::DuplicateSlide).unwrap();
    let mut e = save_and_open(&mut e, &path);
    let x = |e: &Editor, page: usize| {
        let p = e.session.model();
        let slide = &p.slides[page];
        let ctx = resolve::Ctx::for_slide(p, slide).unwrap();
        resolve::xfrm(&ctx, &slide.shapes[0]).x
    };
    let shift = |e: &mut Editor, page: usize, dx: f64| {
        let id = e.session.model().slides[page].shapes[0].id;
        e.session.select(page, vec![id]).unwrap();
        e.session
            .execute(Command::Transform {
                dx,
                dy: 8.,
                dw: 6.,
                dh: 5.,
                rotation: 0.,
            })
            .unwrap();
    };
    let start = x(&e, 0);
    shift(&mut e, 2, 52.);
    shift(&mut e, 0, 20.);
    deck_edit(&mut e, ApplyPlaceholderGeometry { to_master: false });
    assert_eq!(x(&e, 1), start + 20.);
    e.session.execute(Command::Undo).unwrap();
    assert_eq!(x(&e, 1), start);
    e.session.execute(Command::Redo).unwrap();
    let mut e = save_and_open(&mut e, &path);
    assert!((x(&e, 1) - start - 20.).abs() < 0.001);
    assert!((x(&e, 2) - start - 52.).abs() < 0.001);
    shift(&mut e, 0, 12.);
    deck_edit(&mut e, ApplyPlaceholderGeometry { to_master: true });
    let mut e = save_and_open(&mut e, &path);
    assert!((x(&e, 1) - start - 32.).abs() < 0.001);
    assert!((x(&e, 2) - start - 52.).abs() < 0.001);
    let s = &e.session.model().slides[0];
    let ctx = resolve::Ctx::for_slide(e.session.model(), s).unwrap();
    let (layout, master) = resolve::parents(&ctx, &s.shapes[0]);
    assert!(layout.unwrap().xfrm.is_none());
    assert!(master.unwrap().xfrm.is_some());
    let id = e.session.model().slides[2].shapes[0].id;
    e.session.select(2, vec![id]).unwrap();
    deck_edit(&mut e, ResetPlaceholderGeometry);
    let e = save_and_open(&mut e, &path);
    assert_eq!(x(&e, 2), x(&e, 1));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn slide_reset_clears_every_moved_placeholder_and_leaves_other_objects() {
    use joydeck_engine::ContentAction::*;
    use joydeck_model::resolve;
    let root = work();
    let path = root.join("slide-reset.pptx");
    let mut e = Editor::new(root.join("recovery")).unwrap();
    let placeholders = |e: &Editor| -> Vec<(joydeck_model::ShapeId, f64)> {
        let p = e.session.model();
        let slide = &p.slides[0];
        let ctx = resolve::Ctx::for_slide(p, slide).unwrap();
        slide
            .shapes
            .iter()
            .filter(|s| s.ph.is_some())
            .map(|s| (s.id, resolve::xfrm(&ctx, s).x))
            .collect()
    };
    let x = |e: &Editor, id: joydeck_model::ShapeId| {
        let p = e.session.model();
        let slide = &p.slides[0];
        let ctx = resolve::Ctx::for_slide(p, slide).unwrap();
        resolve::xfrm(&ctx, slide.shape(id).unwrap()).x
    };
    let inherited = placeholders(&e);
    assert!(!inherited.is_empty());
    for (index, &(id, _)) in inherited.iter().enumerate() {
        e.session.select(0, vec![id]).unwrap();
        e.session
            .execute(Command::Transform {
                dx: 20. + index as f64 * 10.,
                dy: 8.,
                dw: 0.,
                dh: 0.,
                rotation: 0.,
            })
            .unwrap();
    }
    let rect = add_object(&mut e, 100.);
    for (index, &(id, base)) in inherited.iter().enumerate() {
        assert!((x(&e, id) - base - 20. - index as f64 * 10.).abs() < 0.001);
    }
    // The slide-level reset needs no selection and ignores the inserted rectangle.
    e.session.select(0, vec![]).unwrap();
    assert!(
        e.session
            .validate(Command::Content {
                action: ResetSlidePlaceholders
            })
            .unwrap()
    );
    deck_edit(&mut e, ResetSlidePlaceholders);
    for &(id, base) in &inherited {
        assert!((x(&e, id) - base).abs() < 0.001);
    }
    assert!((x(&e, rect) - 100.).abs() < 0.001);
    let cleared = e.session.model_snapshot();
    assert_eq!(
        e.session
            .execute(Command::Content {
                action: ResetSlidePlaceholders
            })
            .unwrap_err(),
        "no moved placeholders on this slide"
    );
    assert!(Arc::ptr_eq(&cleared, &e.session.model_snapshot()));
    e.session.execute(Command::Undo).unwrap();
    for (index, &(id, base)) in inherited.iter().enumerate() {
        assert!((x(&e, id) - base - 20. - index as f64 * 10.).abs() < 0.001);
    }
    e.session.execute(Command::Redo).unwrap();
    for &(id, base) in &inherited {
        assert!((x(&e, id) - base).abs() < 0.001);
    }
    let e = save_and_open(&mut e, &path);
    for &(id, base) in &inherited {
        assert!((x(&e, id) - base).abs() < 0.001);
    }
    assert!((x(&e, rect) - 100.).abs() < 0.001);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn painted_unicode_selection_survives_undo_and_both_save_formats() {
    use joydeck_engine::{
        TextEdit, TextTarget, formatting,
        text::{Case, Draft},
    };
    use joydeck_model::{RunProps, TextBody};
    let root = work();
    for ext in ["pptx", "joydeck"] {
        let path = root.join(format!("painted.{ext}"));
        let mut editor = Editor::new(root.join(format!("recovery-{ext}"))).unwrap();
        let title = editor.session.model().slides[0].shapes[0].id;
        let target = TextTarget::Shape { shape: title };
        let original = TextBody::from_text("AİKZ");
        editor
            .session
            .execute(Command::SetText {
                target: target.clone(),
                body: Box::new(original.clone()),
            })
            .unwrap();
        let mut draft = Draft::new(original.clone());
        draft.selection = 1.."AİK".len();
        draft.change_case(Case::Lower).unwrap();
        let props = RunProps {
            bold: Some(true),
            size: Some(25.),
            ..Default::default()
        };
        formatting::format_resolved(
            &mut draft.body,
            Some(draft.selection),
            |_, _, r| r.clone(),
            |r, _| formatting::paint_run(r, &props),
        )
        .unwrap();
        let cmd = Command::SetTexts {
            edits: vec![TextEdit {
                target: target.clone(),
                body: draft.body,
            }],
        };
        assert!(editor.session.execute(cmd.clone()).unwrap());
        assert!(!editor.session.execute(cmd).unwrap());
        editor.session.execute(Command::Undo).unwrap();
        assert_eq!(
            joydeck_engine::text_body(editor.session.model(), 0, &target).unwrap(),
            original
        );
        editor.session.execute(Command::Redo).unwrap();
        let reopened = save_and_open(&mut editor, &path);
        let body = reopened.session.model().slides[0].shapes[0]
            .text
            .as_ref()
            .unwrap();
        assert_eq!(body.text(), "Ai\u{307}kZ");
        let runs = &body.paragraphs[0].runs;
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[1].text, "i\u{307}k");
        assert_eq!(runs[1].props.bold, Some(true));
        assert_eq!(runs[1].props.size, Some(25.));
        assert_ne!(runs[0].props.bold, Some(true));
        assert_ne!(runs[2].props.bold, Some(true));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn painted_bullet_follow_text_roundtrips_and_undoes() {
    use joydeck_engine::{TextTarget, formatting};
    use joydeck_model::{
        ColorRef, Rgba, TextBody,
        text::{Bullet, ParaProps},
    };
    let root = work();
    for ext in ["pptx", "joydeck"] {
        let path = root.join(format!("bullet-follow.{ext}"));
        let mut editor = Editor::new(root.join(format!("recovery-{ext}"))).unwrap();
        let title = editor.session.model().slides[0].shapes[0].id;
        let target = TextTarget::Shape { shape: title };
        let mut body = TextBody::from_text("item");
        body.paragraphs[0].props = ParaProps {
            bullet: Some(Bullet::Char { char: "•".into() }),
            bullet_font: Some("Arial".into()),
            bullet_color: Some(ColorRef::rgb(Rgba::rgb(255, 0, 0))),
            bullet_size: Some(1.5),
            ..Default::default()
        };
        editor
            .session
            .execute(Command::SetText {
                target: target.clone(),
                body: Box::new(body.clone()),
            })
            .unwrap();
        let source = ParaProps {
            bullet_font_follow_text: Some(true),
            bullet_color_follow_text: Some(true),
            bullet_size_follow_text: Some(true),
            ..Default::default()
        };
        formatting::paint_para(&mut body.paragraphs[0].props, &source);
        editor
            .session
            .execute(Command::SetText {
                target: target.clone(),
                body: Box::new(body),
            })
            .unwrap();
        editor.session.execute(Command::Undo).unwrap();
        let old = joydeck_engine::text_body(editor.session.model(), 0, &target).unwrap();
        assert_eq!(
            old.paragraphs[0].props.bullet_font.as_deref(),
            Some("Arial")
        );
        editor.session.execute(Command::Redo).unwrap();
        let reopened = save_and_open(&mut editor, &path);
        let body = joydeck_engine::text_body(reopened.session.model(), 0, &target).unwrap();
        let para = &body.paragraphs[0].props;
        assert_eq!(para.bullet_font, None);
        assert_eq!(para.bullet_color, None);
        assert_eq!(para.bullet_size, None);
        assert_eq!(para.bullet_font_follow_text, Some(true));
        assert_eq!(para.bullet_color_follow_text, Some(true));
        assert_eq!(para.bullet_size_follow_text, Some(true));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_model_refuses_substituted_payload_or_missing_embedded_media() {
    let root = work();
    let e = editor(&root);
    let original = e
        .save_job(root.join("sample.joydeck"))
        .unwrap()
        .native_bytes()
        .unwrap();
    let mut package = parts(&original);
    let mut model = parts(&package["model.deckcraft"]);
    let media = model
        .keys()
        .find(|name| name.starts_with("media/"))
        .unwrap()
        .clone();
    model.remove(&media);
    let incomplete = zip(model);
    let cancel = Cancellation::default();
    let public =
        Document::from_bytes("standalone.deckcraft".into(), incomplete.clone(), &cancel).unwrap();
    assert!(
        public
            .info
            .warnings
            .iter()
            .any(|warning| warning.contains(&media))
    );
    for (payload, reason) in [
        (incomplete, "incomplete native model"),
        (PPTX.to_vec(), "expected DeckCraft model"),
    ] {
        package.insert("model.deckcraft".into(), payload);
        let damaged = zip(package.clone());
        let path = root.join("damaged.joydeck");
        std::fs::write(&path, &damaged).unwrap();
        let Err(message) = Editor::open(&path, root.join("damaged-recovery")) else {
            panic!("unexpected editable session for {reason}");
        };
        assert!(message.contains(reason), "{message}");
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
    }
}

#[test]
fn damaged_v2_packages_are_refused_before_a_save_can_be_started() {
    let root = work();
    let e = editor(&root);
    let original = e
        .save_job(root.join("original.joydeck"))
        .unwrap()
        .native_bytes()
        .unwrap();
    let package = parts(&original);
    let path = root.join("invalid.joydeck");
    let reject = |entries, expected: &str| {
        let damaged = zip(entries);
        std::fs::write(&path, &damaged).unwrap();
        let Err(message) = Editor::open(&path, root.join("recovery-invalid")) else {
            panic!("expected open to fail with {expected}");
        };
        assert!(message.contains(expected), "{message}");
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
    };
    for (field, value, reason) in [
        (
            "version",
            serde_json::json!(3),
            "unsupported JoyDeck version",
        ),
        (
            "required_features",
            serde_json::json!(["unknown-v99"]),
            "required capability",
        ),
        (
            "source_format",
            serde_json::json!("deckcraft"),
            "source format/binding mismatch",
        ),
    ] {
        let mut changed = package.clone();
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&changed["manifest.json"]).unwrap();
        manifest[field] = value;
        changed.insert(
            "manifest.json".into(),
            serde_json::to_vec(&manifest).unwrap(),
        );
        reject(changed, reason);
    }
    for (name, reason) in [
        ("model.deckcraft", "missing model payload"),
        ("source.package", "missing source package"),
    ] {
        let mut changed = package.clone();
        changed.remove(name);
        reject(changed, reason);
    }
    for (name, contents, reason) in [
        ("source.package", original, "recursive native sources"),
        ("model.deckcraft", b"not a zip".to_vec(), "invalid package"),
        ("manifest.json", vec![b' '; (1 << 20) + 1], "Budget(Ratio"),
        (
            "manifest.json",
            // Non-repetitive bytes reach the manifest limit before JSON parsing.
            (0_u32..=262_144).flat_map(u32::to_le_bytes).collect(),
            "manifest exceeds",
        ),
    ] {
        let mut changed = package.clone();
        changed.insert(name.into(), contents);
        reject(changed, reason);
    }
}
