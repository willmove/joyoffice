//! Public PresentationML geometry, native round trips and the shared presentation clock.
use super::*;
use joydeck_engine::ContentAction::*;
use joydeck_model::{AnimClass, motion::MAX_CUSTOM_POINTS};

fn add() -> joydeck_engine::ContentAction {
    AddMotionPath {
        points: vec![[0., 0.], [0.25, 0.], [0.25, 0.25]],
    }
}

fn redraw() -> joydeck_engine::ContentAction {
    RedrawMotionPath {
        index: 0,
        points: vec![[0., 0.], [-0.1, 0.3], [0.4, 0.27]],
    }
}

#[test]
fn free_path_rejects_unsafe_or_empty_segments_without_a_revision() {
    let root = work();
    let mut e = Editor::new(root.join("recovery")).unwrap();
    add_object(&mut e, 120.);
    let revision = e.session.revision();
    for points in [
        vec![],
        vec![[0., 0.]],
        vec![[0.1, 0.], [0.2, 0.]],
        vec![[0., 0.], [f64::NAN, 0.]],
        vec![[0., 0.], [0., f64::INFINITY]],
        vec![[0., 0.], [2.01, 0.]],
        vec![[0., 0.], [0.1, 0.], [0.1, -0.00000001]],
        (0..=MAX_CUSTOM_POINTS)
            .map(|i| [0.001 * i as f64, 0.])
            .collect(),
    ] {
        assert!(
            e.session
                .execute(Command::Content {
                    action: AddMotionPath { points }
                })
                .is_err()
        );
        assert_eq!(e.session.revision(), revision);
    }
    deck_edit(
        &mut e,
        AddAnimation {
            effect: "lines".into(),
        },
    );
    assert!(
        e.session
            .execute(Command::Content { action: redraw() })
            .is_err()
    );
    e.session.select(0, vec![]).unwrap();
    assert!(
        e.session
            .execute(Command::Content { action: add() })
            .is_err()
    );
}

#[test]
fn free_path_history_round_trip_and_show_follow_the_bend() {
    let root = work();
    for ext in ["pptx", "joydeck"] {
        let path = root.join(format!("自定义路径.{ext}"));
        let mut e = Editor::new(root.join(format!("recovery-{ext}"))).unwrap();
        let id = add_object(&mut e, 120.);
        let mut e = save_and_open(&mut e, &path);
        e.session.select(0, vec![id]).unwrap();
        deck_edit(&mut e, add());
        e.session.execute(Command::Undo).unwrap();
        assert!(e.session.model().slides[0].animations.is_empty());
        e.session.execute(Command::Redo).unwrap();
        let mut e = save_and_open(&mut e, &path);
        let slide = &e.session.model().slides[0];
        let animation = &slide.animations[0];
        assert_eq!(animation.class, AnimClass::Path);
        assert_eq!(animation.preset_id, Some(0));
        assert_eq!(animation.effect, "customPath");
        assert_eq!(
            animation.path.as_deref(),
            Some("M 0 0 L 0.25 0 L 0.25 0.25 E")
        );
        let timeline = joydeck_anim::Timeline::new(slide, 960., 540.);
        let midpoint = timeline.state(id, None, 0, 1.);
        let end = timeline.state(id, None, 1, 0.);
        assert_eq!((midpoint.offset_x, midpoint.offset_y), (240., 0.));
        assert_eq!((end.offset_x, end.offset_y), (240., 135.));
        let mut player =
            joydeck_shell::show::Player::new(Arc::new(e.session.model().clone()), Some(0), None)
                .unwrap();
        use joydeck_shell::show_render::{RasterCache, RenderTarget};
        let size = player.model.slide_size;
        let target = RenderTarget::new(size.width, size.height, 0.5).unwrap();
        #[cfg(feature = "native-transitions")]
        let mut audience = RasterCache::for_audience();
        #[cfg(not(feature = "native-transitions"))]
        let mut audience = RasterCache::default();
        let mut image = |p: &joydeck_shell::show::Player| {
            let cancel = Cancellation::default();
            let presenter = p.frame(target.scale(), &cancel).unwrap();
            let rendered = audience.render(p, target, true, &cancel).unwrap();
            assert!(presenter.pixels == rendered.pixels);
            presenter.pixels
        };
        let before = image(&player);
        player.navigate("next", None).unwrap();
        player.advance(1.).unwrap();
        let turning = image(&player);
        assert!(before != turning);
        player.advance(1.1).unwrap();
        assert!(turning != image(&player));
        deck_edit(&mut e, redraw());
        e.session.execute(Command::Undo).unwrap();
        assert_eq!(
            e.session.model().slides[0].animations[0].path.as_deref(),
            Some("M 0 0 L 0.25 0 L 0.25 0.25 E")
        );
        e.session.execute(Command::Redo).unwrap();
        let reopened = save_and_open(&mut e, &path);
        let a = &reopened.session.model().slides[0].animations[0];
        assert_eq!(a.path.as_deref(), Some("M 0 0 L -0.1 0.3 L 0.4 0.27 E"));
        assert_eq!((a.shape, a.duration_ms), (id, 2000));
    }
}

#[test]
fn free_path_native_custom_effect_preserves_foreign_timing_on_redraw() {
    let root = work();
    let path = root.join("native.pptx");
    let mut e = Editor::new(root.join("recovery")).unwrap();
    add_object(&mut e, 120.);
    deck_edit(&mut e, add());
    save_and_open(&mut e, &path);
    let mut pkg = parts(&std::fs::read(&path).unwrap());
    let xml = pkg.get_mut("ppt/slides/slide1.xml").unwrap();
    let source = String::from_utf8(xml.clone())
        .unwrap()
        .replace(r#"presetClass="path""#, r#"presetClass="entr""#)
        .replace(
            "</p:timing>",
            r#"<p:extLst><p:ext uri="vendor"/></p:extLst></p:timing>"#,
        );
    assert!(source.contains(r#"presetClass="entr""#));
    *xml = source.as_bytes().to_vec();
    std::fs::write(&path, zip(pkg)).unwrap();
    let mut e = Editor::open(&path, root.join("fresh")).unwrap();
    assert_eq!(
        e.session.model().slides[0].animations[0].effect,
        "customPath"
    );
    deck_edit(&mut e, redraw());
    let copy = save_and_open(&mut e, &path);
    assert_eq!(
        copy.session.model().slides[0].animations[0].path.as_deref(),
        Some("M 0 0 L -0.1 0.3 L 0.4 0.27 E")
    );
    let saved = parts(&std::fs::read(&path).unwrap());
    let xml = std::str::from_utf8(&saved["ppt/slides/slide1.xml"]).unwrap();
    for marker in [
        r#"uri="vendor""#,
        r#"presetClass="entr""#,
        r#"path="M 0 0 L -0.1 0.3 L 0.4 0.27 E""#,
    ] {
        assert!(xml.contains(marker), "{marker}");
    }
    // Point metadata is indexed by vertex. A different geometry must not leave
    // stale metadata in the native document, or silently discard it.
    let mut pkg = saved;
    let xml = pkg.get_mut("ppt/slides/slide1.xml").unwrap();
    *xml = String::from_utf8(xml.clone())
        .unwrap()
        .replace(r#"ptsTypes="""#, r#"ptsTypes="AAAA""#)
        .into_bytes();
    let original = zip(pkg);
    std::fs::write(&path, &original).unwrap();
    let mut e = Editor::open(&path, root.join("safety")).unwrap();
    deck_edit(
        &mut e,
        RedrawMotionPath {
            index: 0,
            points: vec![[0., 0.], [0.25, 0.]],
        },
    );
    assert!(e.save_job(path.clone()).unwrap().run().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let copy = save_and_open(&mut e, &root.join("copy.joydeck"));
    assert_eq!(
        copy.session.model().slides[0].animations[0].path.as_deref(),
        Some("M 0 0 L 0.25 0 E")
    );
}

#[test]
fn free_path_redraw_keeps_trigger_delay_and_duration() {
    use joydeck_model::anim::AnimStart;
    let root = work();
    let mut e = Editor::new(root.join("recovery")).unwrap();
    let trigger = add_object(&mut e, 50.);
    let target = add_object(&mut e, 190.);
    deck_edit(&mut e, add());
    deck_edit(
        &mut e,
        AnimationTiming {
            index: 0,
            start: AnimStart::OnClick,
            trigger: Some(trigger),
            delay_ms: 370,
            duration_ms: 1230,
        },
    );
    deck_edit(&mut e, redraw());
    let copy = save_and_open(&mut e, &root.join("timed.pptx"));
    let effect = &copy.session.model().slides[0].animations[0];
    assert_eq!(
        (
            effect.shape,
            effect.trigger,
            effect.delay_ms,
            effect.duration_ms
        ),
        (target, Some(trigger), 370, 1230)
    );
}
