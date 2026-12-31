//! The desktop app: a window, an icon next to the clock, updates, and the library server from `core`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::{Value, json};
use skill_hunter_core::{Ctx, Res, aitools, backup, server, store};
use std::{path::PathBuf, time::Duration};
use tauri::{
    AppHandle, Manager, RunEvent, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::PageLoadEvent,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_updater::UpdaterExt;

const QUIET: &str = "--quiet"; // started by Windows: only the icon, no window

struct Desktop { app: AppHandle }

impl server::Desk for Desktop {
    fn in_app(&self) -> bool { true }

    fn pick_folder(&self) -> Option<String> {
        rfd::FileDialog::new().set_title("Choose the folder that holds your skills").pick_folder().map(|p| p.to_string_lossy().into_owned())
    }

    fn autostart(&self, set: Option<bool>) -> Option<bool> {
        let auto = self.app.autolaunch();
        match set { Some(true) => auto.enable().ok()?, Some(false) => if auto.is_enabled().ok()? { auto.disable().ok()? }, None => {} }
        auto.is_enabled().ok()
    }

    fn window(&self, page: &str) -> bool { open(&self.app, page).is_ok() }

    fn update(&self, install: bool) -> Res<Value> {
        let say = |e: tauri_plugin_updater::Error| format!("The update did not work: {e}");
        tauri::async_runtime::block_on(async {
            let Some(new) = self.app.updater().map_err(say)?.check().await.map_err(say)? else { return Ok(json!({})) };
            if install {
                new.download_and_install(|_, _| {}, || {}).await.map_err(say)?;
                self.app.restart();
            }
            Ok(json!({"version": new.version, "notes": new.body}))
        })
    }
}

struct Address { port: u16, theme: Theme }

fn build(app: &AppHandle, label: &str, page: &str, size: (f64, f64), show: bool) -> tauri::Result<WebviewWindow> {
    let at = app.state::<Address>();
    let port = at.port;
    let url = format!("http://127.0.0.1:{port}/{page}").parse().expect("a local address");
    WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title("Skill Hunter").inner_size(size.0, size.1).min_inner_size(420.0, 520.0).center()
        .theme(Some(at.theme)).visible(show)
        .disable_drag_drop_handler() // the page itself takes dropped files
        .on_navigation(move |to| to.host_str() == Some("127.0.0.1") && to.port() == Some(port))
        .on_page_load(|w, p| if let (PageLoadEvent::Finished, "main") = (p.event(), w.label()) { hand_over(&w, std::env::args().collect()); })
        .build()
}

/// A category in a window of its own.
fn open(app: &AppHandle, page: &str) -> tauri::Result<()> {
    let label = format!("page-{}", page.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>());
    if let Some(w) = app.get_webview_window(&label) { w.unminimize()?; return w.set_focus(); }
    build(app, &label, &format!("?only{page}"), (940.0, 860.0), true).map(|_| ())
}

fn show(app: &AppHandle) {
    match app.get_webview_window("main") {
        Some(w) => { let _ = w.show(); let _ = w.unminimize(); let _ = w.set_focus(); }
        None => { let _ = build(app, "main", "", (1360.0, 860.0), true); }
    }
}

/// A pack file that was double-clicked: the page shows what is inside.
fn hand_over(w: &WebviewWindow, args: Vec<String>) {
    if let Some(file) = args.into_iter().skip(1).find(|a| a.to_lowercase().ends_with(".skillpack") && PathBuf::from(a).is_file()) {
        let _ = w.eval(format!("window.openedFile={};window.takeOpened?.()", json!(file)));
    }
}

fn main() {
    let ctx = Ctx::from_env();
    let quiet = std::env::args().any(|a| a == QUIET);
    let connector = std::env::current_exe().map(|p| p.with_file_name(if cfg!(windows) { "skill-hunter-connector.exe" } else { "skill-hunter-connector" })).unwrap_or_default();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            show(app);
            if let Some(w) = app.get_webview_window("main") { hand_over(&w, args); }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().args([QUIET]).build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let run = server::start(server::App { ctx: ctx.clone(), connector: connector.clone(), desk: Box::new(Desktop { app: handle.clone() }) }, server::PORT)?;
            let light = store::read_json(&ctx.lib.join("state.json"), json!({}))["theme"] == "light";
            app.manage(Address { port: run.port, theme: if light { Theme::Light } else { Theme::Dark } });
            app.manage(run);

            let menu = Menu::with_items(app, &[
                &MenuItem::with_id(app, "open", "Open Skill Hunter", true, None::<&str>)?,
                &MenuItem::with_id(app, "browser", "Open in the browser", true, None::<&str>)?,
                &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
            ])?;
            TrayIconBuilder::new().icon(app.default_window_icon().cloned().ok_or("The icon is missing")?).tooltip("Skill Hunter").menu(&menu).show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "open" => show(app),
                    "browser" => { let _ = server::open_link(&format!("http://localhost:{}/", app.state::<Address>().port)); }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { show(tray.app_handle()); })
                .build(app)?;

            if !quiet { build(&handle, "main", "", (1360.0, 860.0), true)?; }
            let (a, b) = (ctx.clone(), ctx.clone());
            std::thread::spawn(move || aitools::repair(&a, &connector));
            std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(5)); backup::watch(b) });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Skill Hunter could not start");

    app.run(|app, e| match e {
        // Closing the window keeps the app next to the clock. Quit is in that icon's menu.
        RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. } if label == "main" => {
            api.prevent_close();
            if let Some(w) = app.get_webview_window("main") { let _ = w.hide(); }
        }
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        _ => {}
    });
}
