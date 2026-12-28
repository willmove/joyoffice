use super::{Session, StoryRef, json, run, text};
use joyword_model::{Document, Path, Pos};
use serde_json::Value;

const ORIGINAL: &str = "甲方同意原条款。";

fn position(block: usize, off: usize) -> Pos {
    Pos {
        story: StoryRef::Body,
        path: Path::top(block),
        off,
    }
}

fn reopen(s: &Session) -> Session {
    let bytes = crate::io::save_bytes("review.docx", &s.doc).unwrap();
    Session::new(crate::io::open_bytes("review.docx", &bytes).unwrap())
}

fn inserted(s: &mut Session, id: &str) {
    let changes = run(s, "review.changes", json!({}));
    assert!(
        changes
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["kind"] == "insert"),
        "{id}: {changes}"
    );
}

fn exercise(id: &str, args: Value, replace: bool) {
    for restricted in [false, true] {
        let mut s = Session::new(Document::from_text(ORIGINAL));
        if restricted {
            run(&mut s, "review.restrict", json!({"mode":"trackedChanges"}));
        } else {
            run(&mut s, "review.trackChanges", json!({"value":true}));
        }
        s.sel.anchor = position(0, "甲方同意".len());
        s.sel.focus = if replace {
            position(0, "甲方同意原条款".len())
        } else {
            s.sel.anchor.clone()
        };
        run(&mut s, id, args.clone());
        inserted(&mut s, id);
        if restricted {
            assert!(s.run("review.rejectAll", &json!({})).is_err());
            let mut protected = reopen(&s);
            inserted(&mut protected, id);
            assert!(protected.run("review.rejectAll", &json!({})).is_err());
            assert!(
                protected
                    .run("review.trackChanges", &json!({"value":false}))
                    .is_err()
            );
            run(&mut s, "review.restrict", json!({"stop":true}));
        }
        let mut accepted = reopen(&s);
        inserted(&mut accepted, id);
        run(&mut accepted, "review.acceptAll", json!({}));
        if matches!(id, "references.footnote" | "references.endnote") {
            assert_eq!(text(&accepted), ORIGINAL, "the note is a separate story");
            assert_eq!(
                run(&mut accepted, "references.notes", json!({}))
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        } else {
            assert_ne!(text(&accepted), ORIGINAL, "{id}");
        }
        if replace {
            assert!(!text(&accepted).contains("原条款"), "{id}");
        }
        assert_eq!(run(&mut accepted, "review.changes", json!({})), json!([]));
        let reopened = reopen(&s);
        for mut test in [s, reopened] {
            run(&mut test, "review.rejectAll", json!({}));
            assert_eq!(text(&test), ORIGINAL, "{id}");
            assert_eq!(test.doc.body.len(), 1, "{id}");
            assert_eq!(test.sel.focus.story, StoryRef::Body);
            assert!(!test.doc.parts.values().any(|p| matches!(
                p.kind,
                joyword_model::PartKind::Footnote | joyword_model::PartKind::Endnote
            )));
            assert_eq!(run(&mut test, "review.changes", json!({})), json!([]));
            run(&mut test, "edit.undo", json!({}));
            inserted(&mut test, id);
            run(&mut test, "edit.redo", json!({}));
            assert_eq!(text(&test), ORIGINAL, "{id}");
        }
    }
}

#[test]
fn equation() {
    exercise(
        "insert.equation",
        json!({"linear":"x+2","edit":false}),
        true,
    );
}

fn native_equation(inner: &str, display: bool) -> Session {
    let math = format!("<m:oMath>{inner}</m:oMath>");
    let math = if display {
        format!("<m:oMathPara>{math}</m:oMathPara>")
    } else {
        math
    };
    let bytes = super::docx_with_styles(
        &format!(
            r#"<w:p xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:r><w:t>甲方同意</w:t></w:r>{math}<w:del w:id="3" w:author="甲" w:date="2026-12-26T12:00:00Z"><w:r><w:delText>原条款</w:delText></w:r></w:del><w:r><w:t>。</w:t></w:r></w:p>"#
        ),
        "",
    );
    Session::new(crate::io::open_bytes("equation.docx", &bytes).unwrap())
}

fn document_xml(s: &Session) -> String {
    use std::io::Read;
    let bytes = crate::io::save_bytes("equation.docx", &s.doc).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn check_equation(s: Session) {
    let mut pending = reopen(&s);
    inserted(&mut pending, "native equation");
    assert_eq!(document_xml(&pending).matches("<w:ins ").count(), 1);
    for mut test in [s, pending] {
        run(&mut test, "review.rejectAll", json!({}));
        assert_eq!(text(&test), ORIGINAL);
        assert!(!document_xml(&test).contains("<m:oMath"));
        run(&mut test, "edit.undo", json!({}));
        run(&mut test, "review.acceptAll", json!({}));
        assert_eq!(text(&test), "甲方同意x+2。");
        let xml = document_xml(&test);
        assert!(xml.contains("<m:oMath"));
        assert!(!xml.contains("<w:ins "));
        assert_eq!(text(&reopen(&test)), text(&test));
    }
}

const MATH_X: &str = r#"<m:r><w:ins w:id="0" w:author="甲" w:date="2026-12-26T12:00:00Z"><w:rPr><w:rFonts w:ascii="Cambria Math"/></w:rPr><m:t>x</m:t></w:ins></m:r>"#;
const MATH_PLUS: &str = r#"<m:r><w:ins w:id="1" w:author="甲" w:date="2026-12-26T12:00:00Z"><m:t>+2</m:t></w:ins></m:r>"#;
const WHOLE_MATH: &str = r#"<w:ins w:id="0" w:author="甲" w:date="2026-12-26T12:00:00Z"><m:r><m:rPr/><w:rPr><w:rFonts w:ascii="Cambria Math"/></w:rPr><m:t>x+2</m:t></m:r></w:ins>"#;

#[test]
fn native_equation_insertions_are_one_reviewable_object() {
    for inner in [format!("{MATH_X}{MATH_PLUS}"), WHOLE_MATH.to_owned()] {
        for display in [false, true] {
            check_equation(native_equation(&inner, display));
        }
    }
}

#[test]
fn opaque_equation_revisions_show_final_text_without_becoming_reviewable() {
    let mixed = format!("{MATH_X}{}", MATH_PLUS.replace('甲', "乙"));
    let partial = format!("{MATH_X}<m:r><m:t>+2</m:t></m:r>");
    let y = MATH_X.replace(">x<", ">y<").replace("id=\"0\"", "id=\"2\"");
    let fraction = format!(
        r#"<m:f><m:num>{MATH_X}{MATH_PLUS}</m:num><m:den><m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e>{y}</m:e></m:rad></m:den></m:f>"#
    );
    for (inner, expected) in [(mixed, "x+2"), (partial, "x+2"), (fraction, "(x+2)/(√y)")] {
        for display in [false, true] {
            let mut s = native_equation(&inner, display);
            let xml = document_xml(&s);
            let (_, rest) = xml.split_once("<m:oMath>").unwrap();
            let (omml, _) = rest.split_once("</m:oMath>").unwrap();
            assert_eq!(
                run(&mut s, "review.changes", json!({}))
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            for (action, suffix) in [("review.acceptAll", "。"), ("review.rejectAll", "原条款。")]
            {
                let mut test = reopen(&s);
                run(&mut test, action, json!({}));
                assert_eq!(text(&test), format!("甲方同意{expected}{suffix}"));
                assert!(document_xml(&test).contains(omml));
                assert_eq!(text(&reopen(&test)), text(&test));
            }
        }
    }
}

#[test]
fn partial_unrecognised_and_mixed_equation_revisions_remain_opaque() {
    let word = format!("{MATH_X}{MATH_PLUS}");
    for inner in [
        format!("{MATH_X}<m:r><m:t>+2</m:t></m:r>"),
        format!("{WHOLE_MATH}<m:r><m:t>+2</m:t></m:r>"),
        word.replacen("甲", "乙", 1),
        word.replacen("12:00", "12:01", 1),
        word.replace("<m:t>", "<m:unknown/><m:t>"),
        word.replace("</w:ins>", "</w:ins><m:t>未修订</m:t>"),
        format!("{MATH_X}{}", MATH_PLUS.replace("w:ins", "w:del")),
        WHOLE_MATH.replace("<m:rPr/>", "<m:unknown/>"),
        WHOLE_MATH.replace("w:date", "w:unsupported"),
    ] {
        let mut s = native_equation(&inner, false);
        let original = document_xml(&s);
        let original = original
            .split("<m:oMath>")
            .nth(1)
            .unwrap()
            .split("</m:oMath>")
            .next()
            .unwrap();
        run(&mut s, "review.rejectAll", json!({}));
        assert!(document_xml(&s).contains(original));
        assert!(document_xml(&s).contains("<w:ins "));
    }
}

#[test]
fn table() {
    exercise("insert.table", json!({"rows":2,"cols":2}), true);
}

#[test]
fn caption() {
    exercise(
        "references.caption",
        json!({"label":"图","text":"效果"}),
        false,
    );
}

#[test]
fn field() {
    exercise("insert.field", json!({"instr":"PAGE","result":"1"}), true);
}

#[test]
fn link() {
    exercise(
        "insert.link",
        json!({"url":"https://example.org","text":"资料"}),
        false,
    );
}

#[test]
fn footnote() {
    exercise("references.footnote", json!({"text":"脚注"}), false);
}

#[test]
fn endnote() {
    exercise("references.endnote", json!({"text":"尾注"}), false);
}

#[test]
fn reject_one_at_insertion_caret() {
    for (id, args) in [
        ("references.footnote", json!({"text":"注释","mark":"※"})),
        ("references.endnote", json!({"text":"尾注"})),
        ("references.caption", json!({"label":"图","text":"示例"})),
        ("insert.table", json!({"rows":2,"cols":2})),
    ] {
        for off in [0, "甲方".len(), ORIGINAL.len()] {
            let mut s = Session::new(Document::from_text(ORIGINAL));
            s.sel = crate::Selection::caret(position(0, off));
            run(&mut s, "review.trackChanges", json!({"value":true}));
            run(&mut s, id, args.clone());
            run(&mut s, "review.reject", json!({}));
            assert_eq!(text(&s), ORIGINAL, "{id} @{off}");
            assert_eq!(run(&mut s, "references.notes", json!({})), json!([]));
            assert_eq!(run(&mut s, "review.changes", json!({})), json!([]));
        }
    }
}

#[test]
fn existing_note_and_caption_number_are_preserved() {
    let mut s = Session::new(Document::from_text(ORIGINAL));
    run(&mut s, "references.footnote", json!({"text":"保留"}));
    s.sel = crate::Selection::caret(position(0, 0));
    run(
        &mut s,
        "references.caption",
        json!({"label":"图","text":"保留"}),
    );
    let baseline = text(&s);
    run(&mut s, "review.trackChanges", json!({"value":true}));
    s.sel = crate::Selection::caret(position(0, 0));
    run(
        &mut s,
        "references.caption",
        json!({"label":"图","text":"插入"}),
    );
    assert!(text(&s).contains("图 2: 保留"));
    s.sel = crate::Selection::caret(position(0, 0));
    run(&mut s, "references.endnote", json!({"text":"删除"}));
    let mut s = reopen(&s);
    run(&mut s, "review.rejectAll", json!({}));
    assert_eq!(text(&s), baseline);
    let notes = run(&mut s, "references.notes", json!({}));
    assert_eq!(notes.as_array().unwrap().len(), 1);
    assert!(notes[0]["text"].as_str().unwrap().contains("保留"));
}

#[test]
fn selected_link_can_restore_the_original_address() {
    let mut s = Session::new(Document::from_text(ORIGINAL));
    s.sel.anchor = position(0, 0);
    s.sel.focus = position(0, "甲方".len());
    run(
        &mut s,
        "insert.link",
        json!({"url":"https://example.org/old"}),
    );
    run(&mut s, "review.restrict", json!({"mode":"trackedChanges"}));
    run(
        &mut s,
        "insert.link",
        json!({"url":"https://example.org/new"}),
    );
    run(&mut s, "review.restrict", json!({"stop":true}));
    for (op, url) in [
        ("review.rejectAll", "https://example.org/old"),
        ("review.acceptAll", "https://example.org/new"),
    ] {
        let mut test = reopen(&s);
        run(&mut test, op, json!({}));
        assert_eq!(text(&test), ORIGINAL);
        let props = test.doc.para_at(&position(0, 0)).unwrap().props_at(0);
        assert_eq!(props.link.as_deref(), Some(url));
    }
}

#[test]
fn tracked_links_keep_the_entire_target_after_reopening() {
    for target in ["#section_2", "https://example.org/合同?x=1&y=2#条款"] {
        let mut s = Session::new(Document::from_text(""));
        run(&mut s, "review.trackChanges", json!({"value":true}));
        run(
            &mut s,
            "insert.link",
            json!({"url":target, "text":"阅读条款"}),
        );
        let mut accepted = reopen(&s);
        run(&mut accepted, "review.acceptAll", json!({}));
        let p = accepted.doc.para_at(&position(0, 0)).unwrap();
        assert_eq!(p.props_at(0).link.as_deref(), Some(target));
        assert_eq!(text(&accepted), "阅读条款");
        let mut rejected = reopen(&s);
        run(&mut rejected, "review.rejectAll", json!({}));
        assert_eq!(text(&rejected), "");
        assert_eq!(run(&mut rejected, "review.changes", json!({})), json!([]));
    }
}

#[test]
fn tracked_link_rejects_complex_selection_before_modifying_it() {
    let mut s = Session::new(Document::from_text("上段\n下段"));
    s.sel.anchor = position(0, 0);
    s.sel.focus = position(1, "下段".len());
    run(&mut s, "review.restrict", json!({"mode":"trackedChanges"}));
    let before = s.doc.clone();
    assert!(
        s.run("insert.link", &json!({"url":"https://example.org"}))
            .is_err()
    );
    assert_eq!(s.doc, before);
}

#[test]
fn inserted_table_in_an_empty_paragraph_is_reviewable_after_reopening() {
    let mut s = super::s();
    run(&mut s, "review.trackChanges", json!({"value":true}));
    run(&mut s, "insert.table", json!({"rows":2,"cols":2}));
    run(&mut s, "text.insert", json!({"text":"单元格"}));
    let mut s = reopen(&s);
    run(&mut s, "review.rejectAll", json!({}));
    assert_eq!(s.doc.body.len(), 1);
    assert_eq!(text(&s), "");
    assert!(s.doc.body[0].as_para().is_some());
}

#[test]
fn toc_skips_deleted_tc_fields_and_joins_split_headings() {
    let mut s = Session::new(Document::from_text("主题\n说明\n正文"));
    run(&mut s, "para.heading1", json!({}));
    s.sel = crate::Selection::caret(position(1, "说明".len()));
    run(&mut s, "insert.field", json!({"instr":"TC \"隐藏条目\""}));
    let field_end = s.sel.focus.clone();
    run(&mut s, "review.trackChanges", json!({"value":true}));
    s.sel.anchor = position(1, "说明".len());
    s.sel.focus = field_end;
    run(&mut s, "text.delete", json!({}));
    s.sel.anchor = position(0, "主题".len());
    s.sel.focus = position(1, 0);
    run(&mut s, "text.delete", json!({}));
    run(&mut s, "review.trackChanges", json!({"value":false}));
    let targets = run(&mut s, "link.targets", json!({}));
    assert_eq!(targets["headings"][0]["text"], "主题说明");
    run(&mut s, "caret.docEnd", json!({}));
    run(
        &mut s,
        "references.toc",
        json!({"tcFields":true,"pageNumbers":false}),
    );
    let entries: Vec<_> = s
        .doc
        .body
        .iter()
        .filter_map(|b| b.as_para())
        .filter(|p| p.props.style.as_deref() == Some("TOC1"))
        .map(|p| p.plain_text())
        .collect();
    assert_eq!(entries, ["主题说明"]);
}

#[test]
fn toc_and_link_targets_use_final_headings() {
    let mut s = Session::new(Document::from_text("旧标题\n撤销章\n末章\n正文"));
    let num = s.doc.numbering.add_list(joyword_model::ListKind::Numbered);
    for i in 0..3 {
        let p = s.doc.para_mut(StoryRef::Body, &Path::top(i)).unwrap();
        p.props.style = Some("Heading1".into());
        p.props.numbering = Some(joyword_model::props::NumRef { num, level: 0 });
    }
    run(&mut s, "review.trackChanges", json!({"value":true}));
    s.sel.anchor = position(0, 0);
    s.sel.focus = position(0, "旧标题".len());
    run(&mut s, "text.insert", json!({"text":"新标题"}));
    s.sel.anchor = position(1, 0);
    s.sel.focus = position(2, 0);
    run(&mut s, "text.delete", json!({}));
    run(&mut s, "review.trackChanges", json!({"value":false}));
    let targets = run(&mut s, "link.targets", json!({}));
    let headings: Vec<_> = targets["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap())
        .collect();
    assert_eq!(headings, ["1.\t新标题", "2.\t末章"]);
    run(&mut s, "caret.docEnd", json!({}));
    run(&mut s, "references.toc", json!({"pageNumbers":false}));
    for mut t in [reopen(&s), s] {
        run(&mut t, "references.updateToc", json!({}));
        let entries: Vec<_> = t
            .doc
            .body
            .iter()
            .filter_map(|b| b.as_para())
            .filter(|p| p.props.style.as_deref() == Some("TOC1"))
            .map(|p| p.plain_text())
            .collect();
        assert_eq!(entries, ["1.\t新标题", "2.\t末章"]);
        assert!(text(&t).contains("旧标题"), "review history preserved");
    }
}
