use gpui_kit::{
    self as gpui, AppContext, Entity, TestAppContext, WindowOptions, component::input::InputState,
    test::TestWindowExt as _,
};
use std::{cell::Cell, rc::Rc};

#[gpui::test]
fn window_is_published_once_with_a_live_root(cx: &mut TestAppContext) {
    let calls = Rc::new(Cell::new(0));
    let ready = Rc::clone(&calls);
    cx.update(|cx| {
        gpui_kit::init(cx);
        joyoffice_ui::open_window(
            WindowOptions::default(),
            cx,
            |_, cx| cx.new(|_| gpui::Empty),
            move |result, cx| {
                let (handle, content) = result.expect("Kit window");
                assert!(
                    handle
                        .update(cx, |_, _, cx| {
                            let _ = content.read(cx);
                        })
                        .is_ok()
                );
                ready.set(ready.get() + 1);
            },
        );
    });
    cx.run_until_parked();
    assert_eq!(calls.get(), 1);
}

struct Search(Entity<InputState>);

impl gpui::Render for Search {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        joyoffice_ui::search_input(&self.0, "query", "Search")
    }
}

#[gpui::test]
fn clearing_search_restores_focus_and_updates_the_accessible_value(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        joyoffice_ui::apply_locale(joyoffice_ui::UiLocale::En, cx);
    });
    let (_, cx) = cx.add_window_view(|w, cx| {
        let input = cx.new(|cx| InputState::new(w, cx).default_value("中文"));
        let search = cx.new(|_| Search(input));
        gpui::base::Root::new(search, w, cx)
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("query").value(), Some("中文"));
        assert_eq!(w.find("clean").label(), Some("Clear"));
        w.click("clean", cx);
        w.render_frame(cx);
        let query = w.find("query");
        assert_eq!(query.focused(), Some(true));
        assert_eq!(query.value().unwrap_or_default(), "");
        assert!(w.try_find("clean").is_none());
    });
}
