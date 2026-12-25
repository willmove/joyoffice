//! GPUI desktop shell for JoySheet.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
extern crate gpui_kit as gpui;
mod accessibility;
mod advanced;
mod automation;
mod cf_icons;
mod chart_dash;
mod charts;
mod complex_format;
mod control;
mod daily;
mod desktop;
mod dialogs;
mod excel_controls;
mod excel_galleries;
mod excel_managers;
mod excel_workflows;
mod font_picker;
mod formula_feedback;
mod grid;
mod grid_tools;
mod ink;
mod input;
mod object_preview;
mod object_tools;
mod object_ui;
mod objects;
mod outline_text;
mod palette;
mod paper_view;
mod password;
mod performance;
mod printing;
mod recovery;
mod ribbon;
mod ribbon_catalog;
mod ribbon_defaults;
mod ribbon_gallery;
mod ribbon_icons;
mod ribbon_menus;
mod ribbon_widgets;
mod settings;
mod tabs;
mod tracing;
mod validation;
mod window_tools;
mod windows_quality;
mod workflow;

use gpui_kit::*;
use joysheet_app::EngineClient;
actions!(joysheet, [NewWorkbook, OpenWorkbook, SaveWorkbook, SaveAsWorkbook, CloseWorkbook, UndoWorkbook, RedoWorkbook, ShowCommands]);
pub struct SharedPreferences(pub joysheet_platform::Preferences);
impl Global for SharedPreferences {}
pub struct OpenRequests(pub std::sync::Mutex<std::sync::mpsc::Receiver<Vec<String>>>);
impl Global for OpenRequests {}
#[derive(Action, Clone, PartialEq, Eq, serde::Deserialize)]
#[action(no_json)]
pub struct WorksheetKey {
    pub key: String,
    pub shift: bool,
    pub command: bool,
}
fn install_worksheet_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("space", WorksheetKey { key: "space".into(), shift: false, command: false }, Some("JoysheetCheckbox"))]);
    let grid = [
        ("shift-space", "space", true, false),
        ("left", "left", false, false),
        ("right", "right", false, false),
        ("up", "up", false, false),
        ("down", "down", false, false),
        ("shift-left", "left", true, false),
        ("shift-right", "right", true, false),
        ("shift-up", "up", true, false),
        ("shift-down", "down", true, false),
        ("pageup", "pageup", false, false),
        ("pagedown", "pagedown", false, false),
        ("home", "home", false, false),
        ("end", "end", false, false),
        ("ctrl-home", "home", false, true),
        ("ctrl-end", "end", false, true),
        ("ctrl-left", "left", false, true),
        ("ctrl-right", "right", false, true),
        ("ctrl-up", "up", false, true),
        ("ctrl-down", "down", false, true),
        ("ctrl-shift-left", "left", true, true),
        ("ctrl-shift-right", "right", true, true),
        ("ctrl-shift-up", "up", true, true),
        ("ctrl-shift-down", "down", true, true),
        ("backspace", "backspace", false, false),
        ("delete", "delete", false, false),
        ("f2", "f2", false, false),
    ];
    for (chord, key, shift, command) in grid {
        cx.bind_keys([KeyBinding::new(chord, WorksheetKey { key: key.into(), shift, command }, Some("JoysheetGrid"))]);
    }
    for context in ["JoysheetGrid", "JoysheetEditor"] {
        for (chord, key, shift) in [
            ("tab", "tab", false),
            ("shift-tab", "tab", true),
            ("enter", "enter", false),
            ("shift-enter", "enter", true),
            ("escape", "escape", false),
        ] {
            cx.bind_keys([KeyBinding::new(chord, WorksheetKey { key: key.into(), shift, command: false }, Some(context))]);
        }
    }
}

#[derive(Clone, Default)]
pub struct LaunchOptions {
    pub sample: Option<String>,
    pub paths: Vec<String>,
    pub control: Option<u16>,
    pub diagnostics: bool,
}

pub fn run(options: LaunchOptions) -> Result<(), String> {
    joyoffice_ui::prepare_desktop_graphics()?;
    outline_text::start();
    let engine = EngineClient::start()?;
    let mut pending_passwords = Vec::new();
    if !options.paths.is_empty() {
        for path in options.paths {
            match engine.execute("file.open", serde_json::json!({"path": path}))?.result {
                Ok(_) => {}
                Err(error) if password::needs_password(&path, &error) => {
                    pending_passwords.push(path);
                }
                Err(error) => return Err(error),
            }
        }
        if engine.latest().windows.is_empty() {
            engine.execute("file.new", serde_json::json!({}))?.result?;
        }
    } else {
        engine
            .execute("file.new", options.sample.map(|sample| serde_json::json!({"sample":sample})).unwrap_or_else(|| serde_json::json!({})))?
            .result?;
    }
    let diagnostics = options.diagnostics;
    let log_startup = move |message: &str| {
        if diagnostics {
            eprintln!("JoySheet: {message}");
        }
    };
    log_startup("engine initialized");
    let server = options.control.map(|port| joysheet_app::control::ControlServer::start(port, engine.clone())).transpose()?;
    let recovery_service = std::sync::Arc::new(joysheet_app::recovery::RecoveryService::start(joysheet_platform::config_dir().join("recovery"))?);
    let recovery_entries = recovery_service.list()?;
    let (opens, open_requests) = std::sync::mpsc::channel();
    let application = gpui_kit::application().with_assets(gpui_kit::assets::AllAssets);
    application.on_open_urls(move |urls| {
        let _ = opens.send(urls);
    });
    let failure = std::rc::Rc::new(std::cell::Cell::new(None));
    let startup_failure = failure.clone();
    application.run(move |cx| {
        log_startup("initializing GPUI components");
        gpui_kit::init(cx);
        install_worksheet_keys(cx);
        install_text_measurements(&engine, cx);
        log_startup("opening desktop window");
        let preferences = joysheet_platform::Preferences::load();
        cx.set_global(recovery::RecoveryRuntime {
            service: recovery_service,
            entries: recovery_entries,
            drafts: Default::default(),
            pending: Default::default(),
            last: std::time::Instant::now(),
        });
        cx.set_global(SharedPreferences(preferences.clone()));
        cx.set_global(OpenRequests(std::sync::Mutex::new(open_requests)));
        cx.set_global(password::PasswordRequests(pending_passwords.into_iter().map(|path| (path, false)).collect()));
        cx.set_menus([
            Menu::new("File").items([
                MenuItem::action("New", NewWorkbook),
                MenuItem::action("Open…", OpenWorkbook),
                MenuItem::action("Save", SaveWorkbook),
                MenuItem::action("Save As…", SaveAsWorkbook),
                MenuItem::separator(),
                MenuItem::action("Close", CloseWorkbook),
            ]),
            Menu::new("Edit").items([
                MenuItem::action("Undo", UndoWorkbook),
                MenuItem::action("Redo", RedoWorkbook),
                MenuItem::action("Commands…", ShowCommands),
            ]),
        ]);
        joyoffice_ui::apply_theme(preferences.theme_preset(), joyoffice_ui::Brand::Sheet, None, cx);
        joyoffice_ui::apply_locale(preferences.ui_locale(), cx);
        joyoffice_ui::apply_document_tabs(preferences.document_tabs, cx);
        joyoffice_ui::start_updates(joyoffice_ui::Brand::Sheet, Some(joysheet_platform::config_dir()), cx);
        cx.set_global(desktop::NativeWindows::default());
        cx.set_global(desktop::NativeFocus::default());
        let queue = server.as_ref().map(|s| s.queue.clone()).unwrap_or_default();
        cx.set_global(control::ControlRuntime { _server: server, queue, diagnostics });
        let initial_ids: Vec<u64> = engine.latest().windows.iter().map(|w| w.window).collect();
        let batches: Vec<Vec<u64>> = if preferences.document_tabs { vec![initial_ids] } else { initial_ids.into_iter().map(|id| vec![id]).collect() };
        for (index, batch) in batches.into_iter().enumerate() {
            let startup_failure = startup_failure.clone();
            tabs::open_window_for(engine.clone(), batch, cx, move |opened, cx| match opened {
                Ok(()) => {
                    cx.activate(true);
                    if index == 0 {
                        log_startup("desktop window initialized");
                    }
                }
                Err(error) => {
                    if index == 0 && cx.windows().is_empty() {
                        startup_failure.set(Some(error));
                        joyoffice_ui::quit_after_startup_failure(cx);
                    } else {
                        eprintln!("JoySheet window open error: {error}");
                    }
                }
            });
        }
    });
    failure.take().map_or(Ok(()), Err)
}

fn install_text_measurements(engine: &EngineClient, cx: &App) {
    let shared = cx.text_system().clone();
    let meter = std::sync::Mutex::new((WindowTextSystem::new(shared.clone()), 0usize));
    let measure: joysheet_engine::TextWidth = std::sync::Arc::new(move |text, font, _exact| {
        let mut meter = meter.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if meter.1 >= 4096 {
            meter.0 = WindowTextSystem::new(shared.clone());
            meter.1 = 0;
        }
        let font_size = font.size * 4. / 3.;
        let font = Font {
            family: font.name.clone().into(),
            weight: if font.bold { FontWeight::BOLD } else { FontWeight::NORMAL },
            style: if font.italic { FontStyle::Italic } else { FontStyle::Normal },
            ..Default::default()
        };
        let mut width = 0f32;
        for line in text.lines().take(1024) {
            let run = TextRun { len: line.len(), font: font.clone(), ..Default::default() };
            width = width.max(f32::from(meter.0.shape_line(line.to_string().into(), px(font_size), &[run], None).width()));
            meter.1 += 1;
        }
        width
    });
    if let Err(error) = engine.install_text_width(measure) {
        eprintln!("JoySheet text measurement: {error}");
    }
}

#[cfg(test)]
#[path = "tests/ribbon_tests.rs"]
mod ribbon_tests;
