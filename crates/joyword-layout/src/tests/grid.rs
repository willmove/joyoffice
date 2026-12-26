//! Document grid (`w:docGrid`): line pitch and character pitch (#391). Assertions are relations
//! to the pitch, never font metrics (fonts differ between machines; CJK glyphs may be missing).

#[allow(unused_imports)]
use crate::*;
use joyword_model::props::LineSpacing;
use joyword_model::section::{DocGrid, DocGridType};

fn lay(doc: &Document) -> DocLayout {
    layout(doc, &mut LayoutCache::new(), &LayoutOptions::default())
}

fn with_grid(text: &str, kind: DocGridType, char_space: i32) -> Document {
    let mut d = Document::from_text(text);
    for b in d.body.iter_mut() {
        if let Block::Para(p) = std::sync::Arc::make_mut(b) {
            p.props.space_before = Some(0.0);
            p.props.space_after = Some(0.0);
            p.props.line_spacing = Some(LineSpacing::Multiple(1.0));
        }
    }
    d.last_section.doc_grid = Some(DocGrid {
        kind,
        line_pitch: 18.0,
        char_space,
    });
    d
}

/// (first-page lines, every line height) of a layout.
fn lines(l: &DocLayout) -> (usize, Vec<f32>) {
    let mut first = 0;
    let mut hs = Vec::new();
    for (pi, p) in l.pages.iter().enumerate() {
        for it in &p.items {
            if let Placed::Lines { para, l0, l1, .. } = it {
                if pi == 0 {
                    first += l1 - l0;
                }
                hs.extend(para.lines[*l0..*l1].iter().map(|line| line.height));
            }
        }
    }
    (first, hs)
}

#[test]
fn line_grid_snaps_line_heights_and_fixes_lines_per_page() {
    let text = vec!["Grid line"; 80].join("\n");
    let d = with_grid(&text, DocGridType::Lines, 0);
    let (first, hs) = lines(&lay(&d));
    for h in &hs {
        let cells = h / 18.0;
        assert!(
            (cells - cells.round()).abs() < 1e-3 && cells >= 1.0,
            "line height {h} is not a multiple of the pitch"
        );
    }
    // Text at the default size fits one pitch: 648 pt of text height holds 36 lines.
    let h = hs[0];
    assert_eq!(first, (648.0 / h + 1e-3).floor() as usize, "heights {h}");
    // Turning the paragraphs' snapToGrid off leaves their natural line heights.
    let mut off = d.clone();
    for b in off.body.iter_mut() {
        if let Block::Para(p) = std::sync::Arc::make_mut(b) {
            p.props.snap_to_grid = Some(false);
        }
    }
    let plain = with_grid(&text, DocGridType::Default, 0);
    assert_eq!(lines(&lay(&off)).1[0], lines(&lay(&plain)).1[0]);
}

#[test]
fn character_grid_places_east_asian_text_on_the_pitch() {
    let text = "日本語の文書abc";
    // The default font size plus 2.5 pt: a pitch unlike any font's advance.
    let lines = joyword_model::SectionProps {
        doc_grid: Some(DocGrid {
            kind: DocGridType::Lines,
            ..Default::default()
        }),
        ..Default::default()
    };
    let size = para::Grid::of(&Document::from_text(""), &lines).font_size;
    let cs = DocGrid::char_space_for(size + 2.5, size);
    let mut d = with_grid(text, DocGridType::LinesAndChars, cs);
    // Isolate character spacing from the automatic gap where the scripts meet.
    d.para_mut(StoryRef::Body, &Path::top(0))
        .unwrap()
        .props
        .auto_space_de = Some(false);
    let pitch = d.last_section.grid_char_pitch(size).unwrap();
    assert!((pitch - (size + 2.5)).abs() < 0.01);
    let l = lay(&d);
    let plain = lay(&with_grid(text, DocGridType::Lines, cs));
    let first = |l: &DocLayout| {
        l.pages[0]
            .items
            .iter()
            .find_map(|it| {
                if let Placed::Lines { para, .. } = it {
                    Some(para.clone())
                } else {
                    None
                }
            })
            .unwrap()
    };
    let (g, p) = (first(&l), first(&plain));
    let line = &g.lines[0];
    let latin = text.find('a').unwrap();
    for (k, c) in g.clusters.iter().enumerate() {
        let x = line.xs[k] - line.xs[0];
        if c.start < latin {
            // Ideographs and kana sit on the pitch, one cell each.
            assert!(
                (x - pitch * k as f32).abs() < 0.01,
                "cluster {k} at {x}, pitch {pitch}"
            );
            assert!((c.adv - pitch).abs() < 0.01);
        } else {
            // Latin text keeps its own advance, plus the document's extra spacing.
            assert!(
                (c.adv - p.clusters[k].adv - 2.5).abs() < 0.01,
                "latin cluster {k}"
            );
        }
    }
}

fn sized_grid(text: &str, kind: DocGridType, extra: i32, size: f32) -> Document {
    let mut d = with_grid(text, kind, extra);
    d.styles.get_mut("Normal").unwrap().chr.size = Some(10.5);
    let p = d.para_mut(StoryRef::Body, &Path::top(0)).unwrap();
    p.format(0, p.len(), &|c| c.size = Some(size)).unwrap();
    d
}

fn first(d: &Document) -> Arc<ParaLayout> {
    lay(d).pages[0]
        .items
        .iter()
        .find_map(|item| match item {
            Placed::Lines { para, .. } => Some(para.clone()),
            _ => None,
        })
        .unwrap()
}

/// First-line counts measured with Word and WPS at 468 pt, Normal 10.5 pt.
/// grid=linesAndChars uses the run's own size, while snapToChars uses whole cells.
#[test]
fn chinese_grid_matches_office_line_breaks_at_half_point_sizes() {
    use DocGridType::{LinesAndChars, SnapToChars};
    for (kind, extra, counts, widths) in [
        (
            LinesAndChars,
            0,
            [44, 33, 31, 29, 28, 21],
            [10.5, 14., 14.5, 15.5, 16., 22.],
        ),
        (
            LinesAndChars,
            4096,
            [40, 30, 29, 27, 27, 20],
            [11.5, 15., 15.5, 16.5, 17., 23.],
        ),
        (
            LinesAndChars,
            -2048,
            [46, 34, 32, 30, 29, 21],
            [10., 13.5, 14., 15., 15.5, 21.5],
        ),
        (
            SnapToChars,
            0,
            [44, 22, 22, 22, 22, 14],
            [10.5, 21., 21., 21., 21., 31.5],
        ),
        (
            SnapToChars,
            4096,
            [40, 20, 20, 20, 20, 20],
            [11.5, 23., 23., 23., 23., 23.],
        ),
        (
            SnapToChars,
            -2048,
            [23, 23, 23, 23, 23, 15],
            [20., 20., 20., 20., 20., 30.],
        ),
    ] {
        for (i, size) in [10.5, 14., 14.5, 15.5, 16., 22.].into_iter().enumerate() {
            let d = sized_grid(&"国".repeat(60), kind, extra, size);
            let para = first(&d);
            let line = &para.lines[0];
            assert_eq!(line.c1, counts[i], "{kind:?}, {extra}, {size}");
            assert!((para.clusters[0].adv - widths[i]).abs() < 0.01);
            for pair in line.xs.windows(2) {
                assert!((pair[1] - pair[0] - widths[i]).abs() < 0.01);
            }
        }
    }
}

#[test]
fn snap_to_chars_centres_a_word_without_stretching_its_letters() {
    let text = "IIIIIIIIII";
    let plain = first(&sized_grid(text, DocGridType::Lines, 0, 14.5));
    for (extra, pitch) in [(0, 10.5), (4096, 11.5)] {
        let snapped = first(&sized_grid(text, DocGridType::SnapToChars, extra, 14.5));
        let natural: f32 = plain.clusters.iter().map(|c| c.adv).sum();
        let width = (natural / pitch - 0.001).ceil() * pitch;
        let pad = (width - natural) / 2.0;
        for i in 0..plain.clusters.len() {
            let origin = |p: &ParaLayout| p.lines[0].xs[i] + p.glyphs[p.clusters[i].g0 as usize].dx;
            assert!((origin(&snapped) - origin(&plain) - pad).abs() < 0.01);
        }
        assert!((snapped.lines[0].xs.last().unwrap() - width).abs() < 0.01);
    }
}

#[test]
fn disabled_grid_keeps_natural_width_and_narrow_containers_make_progress() {
    let mut d = sized_grid(&"国".repeat(60), DocGridType::LinesAndChars, 4096, 14.5);
    let p = d.para_mut(StoryRef::Body, &Path::top(0)).unwrap();
    p.props.snap_to_grid = Some(false);
    let normal = first(&sized_grid(&"国".repeat(60), DocGridType::Default, 0, 14.5));
    let off = first(&d);
    assert_eq!(off.lines[0].xs, normal.lines[0].xs);
    let mut d = sized_grid("甲方", DocGridType::SnapToChars, i32::MAX, 14.5);
    d.last_section.page_w = 145.;
    let narrow = first(&d);
    assert_eq!(narrow.lines.len(), 2);
    assert!(
        narrow
            .lines
            .iter()
            .all(|l| l.right.is_finite() && l.right > l.left)
    );
}

#[test]
fn mixed_text_uses_the_adjusted_character_width_for_the_automatic_gap() {
    let d = sized_grid("中A国1中A国1", DocGridType::LinesAndChars, 4096, 14.5);
    let p = first(&d);
    assert_eq!(p.auto_space.len(), 7);
    assert!((p.clusters[0].adv - 15.5 * 1.25).abs() < 0.01);
    for &(_, gap) in &p.auto_space {
        assert!((gap - 15.5 / 4.).abs() < 0.01);
    }
    let strict = first(&sized_grid(
        "中A国1中A国1",
        DocGridType::SnapToChars,
        4096,
        14.5,
    ));
    assert!(strict.auto_space.is_empty());
    assert_eq!(strict.clusters[0].adv, 23.);
}

#[test]
fn cjk_baselines_follow_fixed_line_height_with_and_without_a_grid() {
    for kind in [DocGridType::Default, DocGridType::LinesAndChars] {
        for size in [14.5, 16.] {
            for h in [18., 20., 24., 28.9, 34., 40.] {
                let mut d = sized_grid("国", kind, -853, size);
                let p = d.para_mut(StoryRef::Body, &Path::top(0)).unwrap();
                p.props.line_spacing = Some(LineSpacing::Exactly(h));
                let para = first(&d);
                let line = &para.lines[0];
                assert!((line.baseline - line.top - h * 0.8).abs() < 0.01);
            }
        }
    }
}

#[test]
fn official_document_grid_keeps_twenty_eight_by_twenty_two_across_pages() {
    // A4 with 28, 26, 37 and 35 mm margins, respectively. A 16 pt run
    // with -853/4096 pt spacing fits 28 cells in 442.2 pt.
    let mut d = sized_grid(&"国".repeat(1232), DocGridType::LinesAndChars, -853, 16.);
    d.styles.get_mut("Normal").unwrap().chr.size = Some(16.);
    let section = &mut d.last_section;
    section.page_w = 11906. / 20.;
    section.page_h = 16838. / 20.;
    section.margin_left = 1588. / 20.;
    section.margin_right = 1474. / 20.;
    section.margin_top = 2098. / 20.;
    section.margin_bottom = 1984. / 20.;
    section.doc_grid.as_mut().unwrap().line_pitch = 578. / 20.;
    let p = d.para_mut(StoryRef::Body, &Path::top(0)).unwrap();
    p.props.widow_control = Some(false);
    p.props.line_spacing = Some(LineSpacing::Exactly(578. / 20.));
    let l = lay(&d);
    let (first, heights) = lines(&l);
    assert_eq!(first, 22);
    assert_eq!(heights.len(), 44);
    assert_eq!(l.pages.len(), 2);
    for page in &l.pages {
        for item in &page.items {
            if let Placed::Lines { para, l0, l1, .. } = item {
                assert!(para.lines[*l0..*l1].iter().all(|l| l.c1 - l.c0 == 28));
            }
        }
    }
    let p = d.para_mut(StoryRef::Body, &Path::top(0)).unwrap();
    p.insert_text(
        p.len(),
        "国",
        &CharProps {
            size: Some(16.),
            ..Default::default()
        },
    )
    .unwrap();
    let overflow = lay(&d);
    assert_eq!(overflow.pages.len(), 3);
    assert_eq!(lines(&overflow).1.len(), 45);
    assert!(overflow.pages[2].items.iter().any(|item| matches!(item,
        Placed::Lines { para,l0,l1,.. } if l1-l0 == 1 && para.lines[*l0].c1-para.lines[*l0].c0 == 1)));
}
