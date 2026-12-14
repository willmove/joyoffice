//! Presentation of the desktop save prompt. The caller binds its own actions and focus.
use crate::{Palette, UiLocale};
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Role, SharedString, Stateful, Window, component::WindowExt,
    div, prelude::*, px, rgb, rgba,
};

pub fn save_conflict_status(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::ZhCn => "保存冲突，请另存为新文件。",
        UiLocale::En => "Save conflict. Save your changes to a new file.",
    }
}

/// A failed original-file check must never offer an overwrite action.
/// Each editor revalidates the document identity before starting its own picker.
pub fn open_save_conflict_dialog(
    window: &mut Window,
    cx: &mut App,
    locale: UiLocale,
    save_as: impl Fn(&mut Window, &mut App) + Clone + 'static,
) {
    let (title, body, save, cancel) = match locale {
        UiLocale::ZhCn => (
            "保存冲突",
            "原文件可能已被其他程序修改、移动或删除。你的更改尚未保存，请另存为新文件。",
            "另存为…",
            "取消",
        ),
        UiLocale::En => (
            "Save conflict",
            "Another app may have changed, moved, or deleted the original file. Your changes are unsaved. Save them to a new file.",
            "Save As…",
            "Cancel",
        ),
    };
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let save_as = save_as.clone();
        dialog
            .confirm()
            .centered()
            .title(title)
            .description(
                div()
                    .id("save-conflict-message")
                    .debug_selector(|| "save-conflict-message".into())
                    .role(gpui_kit::accesskit::Role::Label)
                    .aria_label(format!("{title}. {body}"))
                    .whitespace_normal()
                    .child(body),
            )
            .ok_text(save)
            .cancel_text(cancel)
            .on_ok(move |_, window, cx| {
                save_as(window, cx);
                true
            })
    });
}

pub fn save_changes_backdrop() -> Div {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .bg(rgba(0x0e1e1855))
        .flex()
        .items_center()
        .justify_center()
}

/// Actions appear in keyboard order: cancel, alternate (discard or save a copy), save.
pub fn save_changes_panel(
    palette: Palette,
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
    status: Option<AnyElement>,
    actions: [AnyElement; 3],
) -> Stateful<Div> {
    let title = title.into();
    div()
        .id("save-changes-dialog")
        .debug_selector(|| "save-changes-dialog".into())
        .role(Role::Dialog)
        .aria_label(title.clone())
        .relative()
        .w(px(450.))
        .max_w_full()
        .m_4()
        .p_6()
        .rounded_xl()
        .bg(rgb(palette.surface))
        .shadow_xl()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().whitespace_normal().child(message.into()))
        .children(status)
        .child(div().flex().justify_end().gap_2().children(actions))
}
