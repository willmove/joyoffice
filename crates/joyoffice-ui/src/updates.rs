//! One update operation per desktop process. Installation never quits an editor.
use crate::{Brand, current_locale};
use gpui_kit::{
    component::{
        Disableable, Selectable, Sizable, WindowExt, button::Button, notification::Notification,
    },
    prelude::*,
    *,
};
use joyoffice_update::{CURRENT, Policy, Product, Update};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

enum Status {
    Idle,
    Checking,
    Current,
    Available(Box<Update>),
    Installing,
    Installed(String),
    Failed(String),
}

struct Updates {
    product: Product,
    config: Option<PathBuf>,
    policy: Policy,
    status: Status,
    quitting: Arc<Mutex<bool>>,
}
impl Global for Updates {}

pub fn start_updates(brand: Brand, config: Option<PathBuf>, cx: &mut App) {
    let product = match brand {
        Brand::Word => Product::Word,
        Brand::Deck => Product::Deck,
        Brand::Sheet => Product::Sheet,
    };
    let policy = config.as_deref().map_or(Policy::Manual, Policy::load);
    let quitting = Arc::new(Mutex::new(false));
    cx.set_global(Updates {
        product,
        config,
        policy,
        status: Status::Idle,
        quitting: quitting.clone(),
    });
    // A normal quit can interrupt a download, but must never interrupt the
    // file swap or leave a native installer without its temporary package.
    cx.on_app_quit(move |_| {
        if let Ok(mut flag) = quitting.lock() {
            *flag = true;
        }
        std::future::ready(())
    })
    .detach();
    if !cfg!(debug_assertions) && policy != Policy::Manual {
        check(true, cx);
    }
}

fn tr(cx: &App, zh: &'static str, en: &'static str) -> &'static str {
    if current_locale(cx).is_zh_cn() {
        zh
    } else {
        en
    }
}

fn set_status(status: Status, cx: &mut App) {
    cx.global_mut::<Updates>().status = status;
    cx.refresh_windows();
}

fn notify(note: Notification, cx: &mut App) {
    if let Some(handle) = cx
        .active_window()
        .or_else(|| cx.windows().into_iter().next())
    {
        let _ = handle.update(cx, |_, w, cx| w.push_notification(note, cx));
    }
}

fn check(startup: bool, cx: &mut App) {
    let state = cx.global::<Updates>();
    if matches!(
        state.status,
        Status::Installing | Status::Checking | Status::Installed(_)
    ) {
        return;
    }
    let product = state.product;
    set_status(Status::Checking, cx);
    cx.spawn(async move |cx| {
        let result = cx
            .background_executor()
            .spawn(async move { joyoffice_update::check(product) })
            .await;
        cx.update(|cx| match result {
            Ok(Some(update)) => {
                let version = update.version().to_owned();
                set_status(Status::Available(Box::new(update)), cx);
                if startup {
                    match cx.global::<Updates>().policy {
                        Policy::Automatic => install(cx),
                        Policy::Notify => {
                            let title = format!("{} {version}", product.title());
                            let message = tr(
                                cx,
                                "有新版本，点击查看并更新",
                                "Update available. Click to review.",
                            );
                            notify(
                                Notification::new()
                                    .title(title)
                                    .message(message)
                                    .autohide(false)
                                    .on_click(|_, window, cx| confirm(window, cx)),
                                cx,
                            );
                        }
                        Policy::Manual => {}
                    }
                }
            }
            Ok(None) => set_status(Status::Current, cx),
            Err(error) => set_status(Status::Failed(error.to_string()), cx),
        });
    })
    .detach();
}

fn confirm(window: &mut Window, cx: &mut App) {
    let state = cx.global::<Updates>();
    let Status::Available(update) = &state.status else {
        return;
    };
    let title = format!("{} {CURRENT} → {}", state.product.title(), update.version());
    let body = tr(
        cx,
        "将从 GitHub 下载、校验并安装更新。请保持应用打开，完成后保存文档并重新打开应用。系统可能要求授权。",
        "Download, verify and install from GitHub. Keep the app open, then save your work and reopen it. System approval may be required.",
    );
    let ok = tr(cx, "下载并安装", "Download and install");
    let cancel = tr(cx, "稍后", "Later");
    window.open_alert_dialog(cx, move |dialog, _, _| {
        dialog
            .confirm()
            .centered()
            .title(title.clone())
            .description(body)
            .ok_text(ok)
            .cancel_text(cancel)
            .on_ok(|_, _, cx| {
                install(cx);
                true
            })
    });
}

fn install(cx: &mut App) {
    let Status::Available(update) = &cx.global::<Updates>().status else {
        return;
    };
    let update = update.clone();
    let quitting = cx.global::<Updates>().quitting.clone();
    set_status(Status::Installing, cx);
    cx.spawn(async move |cx| {
        let version = update.version().to_owned();
        let result = cx
            .background_executor()
            .spawn(async move {
                let package = update.download()?;
                let guard = quitting
                    .lock()
                    .map_err(|_| std::io::Error::other("update interrupted"))?;
                if *guard {
                    return Err(std::io::Error::other("application closing"));
                }
                package.install()
            })
            .await;
        cx.update(|cx| {
            let message = match result {
                Ok(()) => {
                    set_status(Status::Installed(version), cx);
                    tr(
                        cx,
                        "更新已安装。请保存文档，退出并重新打开应用。",
                        "Update installed. Save your work, quit and reopen the app.",
                    )
                }
                Err(error) => {
                    set_status(Status::Failed(error.to_string()), cx);
                    tr(
                        cx,
                        "更新失败，请在选项中查看详情。",
                        "Update failed. See settings for details.",
                    )
                }
            };
            notify(Notification::new().message(message).autohide(false), cx);
        });
    })
    .detach();
}

pub fn update_section(cx: &App) -> Div {
    let Some(state) = cx.try_global::<Updates>() else {
        return div();
    };
    let title = format!("{} {CURRENT}", state.product.title());
    let mut section = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_2()
        .max_w(px(372.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title));
    let mut actions = div().flex().items_center().flex_wrap().gap_2();
    let busy = matches!(state.status, Status::Checking | Status::Installing);
    if let Status::Available(update) = &state.status {
        let link = update.notes();
        let label = format!(
            "{} {} · {} MB",
            tr(cx, "更新至", "Update to"),
            update.version(),
            update.size().div_ceil(1_000_000)
        );
        actions = actions
            .child(
                Button::new("install-update")
                    .accessibility_id("install-update")
                    .small()
                    .label(label)
                    .on_click(|_, w, cx| confirm(w, cx)),
            )
            .child(
                Button::new("update-notes")
                    .accessibility_id("update-notes")
                    .small()
                    .label(tr(cx, "发行说明", "Release notes"))
                    .on_click(move |_, _, cx| cx.open_url(&link)),
            );
    } else if !matches!(state.status, Status::Installed(_)) {
        let label = match state.status {
            Status::Checking => tr(cx, "正在检查更新…", "Checking for updates…"),
            Status::Installing => tr(
                cx,
                "正在下载、校验和安装，请勿退出…",
                "Updating. Keep the app open…",
            ),
            _ => tr(cx, "检查更新", "Check for updates"),
        };
        actions = actions.child(
            Button::new("check-updates")
                .accessibility_id("check-updates")
                .small()
                .label(label)
                .disabled(busy)
                .on_click(|_, _, cx| check(false, cx)),
        );
    }
    section = section.child(actions);
    let detail = match &state.status {
        Status::Current => Some(tr(cx, "已是最新版本", "Up to date").to_owned()),
        Status::Failed(error) => Some(format!(
            "{} · {error}",
            tr(cx, "更新不可用", "Update unavailable")
        )),
        Status::Installed(version) => Some(format!(
            "{version} · {}",
            tr(
                cx,
                "已安装，重启应用后生效",
                "Installed. Reopen the app to finish."
            )
        )),
        _ => None,
    };
    if let Some(text) = detail {
        section = section.child(div().text_sm().whitespace_normal().child(text));
    }
    if let Some(dir) = &state.config {
        let mut policies = div().flex().flex_wrap().gap_1();
        for (id, mode, label) in [
            (
                "update-manual",
                Policy::Manual,
                tr(cx, "手动检查", "Manual"),
            ),
            (
                "update-notify",
                Policy::Notify,
                tr(cx, "启动时检查", "Check at launch"),
            ),
            (
                "update-auto",
                Policy::Automatic,
                tr(cx, "自动安装", "Auto-install"),
            ),
        ] {
            let dir = dir.clone();
            policies = policies.child(
                Button::new(id)
                    .accessibility_id(id)
                    .xsmall()
                    .label(label)
                    .selected(state.policy == mode)
                    .toggled(state.policy == mode)
                    .disabled(busy)
                    .on_click(move |_, w, cx| {
                        if let Err(error) = mode.save(&dir) {
                            w.push_notification(error.to_string(), cx);
                            return;
                        }
                        cx.global_mut::<Updates>().policy = mode;
                        cx.refresh_windows();
                    }),
            );
        }
        section = section.child(policies);
        if state.policy == Policy::Automatic {
            section = section.child(div().text_xs().whitespace_normal().child(tr(
                cx,
                "启动时自动下载并安装正式版。系统可能要求授权。",
                "Stable updates install at launch. System approval may be required.",
            )));
        }
    }
    section
}
