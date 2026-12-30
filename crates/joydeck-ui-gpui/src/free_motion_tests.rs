use super::{Command, RibbonTab, Viewer};
use crate::viewer::document_session::SharedDocument;
use gpui_kit::{
    self as gpui, AppContext, Modifiers, MouseButton, TestAppContext, base::Root, point, px, size,
    test::TestWindowExt as _,
};

#[gpui::test]
fn free_motion_canvas_is_one_cancellable_edit(cx: &mut TestAppContext) {
    assert_eq!(exercise(cx), Ok(()));
}

fn exercise(cx: &mut TestAppContext) -> Result<(), String> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::apply_theme(joyoffice_ui::ThemePreset::ClassicDark, None, cx);
        joyoffice_ui::apply_locale(joyoffice_ui::UiLocale::ZhCn, cx);
        crate::viewer::bind(cx);
        cx.set_reduce_motion(true);
    });
    let mut editor = joydeck_shell::editor::Editor::new(std::env::temp_dir())?;
    editor.session.execute(Command::InsertRect {
        x: 80.,
        y: 80.,
        width: 110.,
        height: 60.,
    })?;
    let revision = editor.session.revision();
    let selection = editor.session.selection().clone();
    let mut viewer = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            let mut view = Viewer::new(true, window, cx);
            let document = SharedDocument::create(editor, None, cx);
            view.attach_document(document, Some(selection), false, cx);
            view.install_notes(window, cx);
            view.sync_editor(window, cx);
            view.ribbon = RibbonTab::Animations;
            view
        });
        viewer = Some(view.clone());
        Root::new(view, window, cx)
    });
    let view = viewer.ok_or("viewer missing")?;
    cx.simulate_resize(size(px(1510.), px(860.)));
    let click = |cx: &mut gpui::VisualTestContext, id: &'static str| {
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
        });
        cx.run_until_parked();
    };
    let bounds = |cx: &mut gpui::VisualTestContext| {
        cx.update(|w, cx| {
            w.render_frame(cx);
            view.read(cx).canvas_bounds
        })
    };
    let input = Modifiers::default();
    let left = MouseButton::Left;
    click(cx, "customPath");
    let b = bounds(cx);
    let at = |x: f32, y: f32| b.origin + point(b.size.width * x, b.size.height * y);
    cx.simulate_click(at(0.38, 0.34), input);
    cx.update(|w, cx| {
        assert_eq!(
            view.read(cx).motion_draft.as_ref().map(|d| d.points.len()),
            Some(2)
        );
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert!(v.motion_draft.is_none());
        assert_eq!(
            v.editor
                .as_ref()
                .ok_or("editor missing")?
                .session
                .revision(),
            revision
        );
        assert!(
            v.current_slide()
                .ok_or("slide missing")?
                .animations
                .is_empty()
        );
        Ok::<_, String>(())
    })?;
    click(cx, "customPath");
    cx.simulate_click(at(0.35, 0.42), input);
    cx.simulate_click(at(0.4, 0.65), input);
    cx.update(|w, cx| w.press("backspace", cx));
    cx.simulate_mouse_down(at(0.42, 0.52), left, input);
    cx.simulate_mouse_move(at(0.55, 0.47), left, input);
    cx.simulate_mouse_up(at(0.74, 0.38), left, input);
    cx.update(|w, cx| {
        let v = view.read(cx);
        let d = v.motion_draft.as_ref().ok_or("draft missing")?;
        assert_eq!(d.points.len(), 5);
        assert!((d.points[1][0] + d.origin[0] - 0.35).abs() < 0.001);
        assert!((d.points[3][1] + d.origin[1] - 0.47).abs() < 0.001);
        w.press("enter", cx);
        Ok::<_, String>(())
    })?;
    cx.run_until_parked();
    let first = cx.update(|w, cx| {
        w.render_frame(cx);
        let v = view.read(cx);
        assert!(v.motion_draft.is_none());
        assert_eq!(
            v.editor
                .as_ref()
                .ok_or("editor missing")?
                .session
                .revision(),
            revision + 1
        );
        let path = v.current_slide().ok_or("slide missing")?.animations[0]
            .path
            .clone()
            .ok_or("path missing")?;
        w.click(("motion-redraw", 0usize), cx);
        Ok::<_, String>(path)
    })?;
    cx.run_until_parked();
    let b = bounds(cx);
    cx.simulate_click(
        b.origin + point(b.size.width * 0.6, b.size.height * 0.6),
        input,
    );
    click(cx, "motion-finish");
    cx.update(|w, cx| {
        view.update(cx, |v, cx| {
            assert_eq!(
                v.current_slide().ok_or("slide missing")?.animations.len(),
                1
            );
            let path = v.current_slide().ok_or("slide missing")?.animations[0]
                .path
                .clone()
                .ok_or("path missing")?;
            assert_ne!(path, first);
            v.dispatch(Command::Undo, w, cx);
            assert_eq!(
                v.current_slide().ok_or("slide missing")?.animations[0]
                    .path
                    .as_ref(),
                Some(&first)
            );
            v.dispatch(Command::Redo, w, cx);
            assert_eq!(
                v.current_slide().ok_or("slide missing")?.animations[0]
                    .path
                    .as_ref(),
                Some(&path)
            );
            Ok::<_, String>(())
        })
    })?;
    // Changing ribbon tabs discards a partially drawn path. A double click then commits
    // one new path and must not leave the second click to start an object transform.
    click(cx, "customPath");
    cx.simulate_click(b.center(), input);
    click(cx, "tab-home");
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert!(v.motion_draft.is_none());
        assert_eq!(
            v.current_slide().ok_or("slide missing")?.animations.len(),
            1
        );
        Ok::<_, String>(())
    })?;
    click(cx, "tab-animations");
    click(cx, "customPath");
    let end = bounds(cx).center();
    cx.simulate_click(end, input);
    cx.simulate_event(gpui::MouseDownEvent {
        position: end,
        modifiers: input,
        button: left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(end, left, input);
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert!(v.motion_draft.is_none());
        assert!(v.drag.is_none());
        let slide = v.current_slide().ok_or("slide missing")?;
        assert_eq!(slide.animations.len(), 2);
        assert_eq!(
            slide.animations[1]
                .path
                .as_ref()
                .ok_or("path missing")?
                .matches(" L ")
                .count(),
            1
        );
        Ok::<_, String>(())
    })?;
    Ok(())
}
