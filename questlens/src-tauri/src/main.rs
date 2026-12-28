#![windows_subsystem = "windows"]
use questlens_core::Page;
use tauri::{
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};
use tay_cam_viet::Controller;

mod steam;
mod ai;
mod lens;
mod phone;
mod system;
mod web;
use lens::lens;
use serde_json::Value;
#[tauri::command]
fn pad(
    state: tauri::State<'_, Controller>,
    cmd: String,
    data: Option<Value>,
) -> Result<Value, String> {
    state.command(&cmd, data.unwrap_or_default())
}
#[tauri::command]
async fn hid(
    app: tauri::AppHandle,
    cmd: String,
    key: Option<String>,
    on: Option<bool>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Controller>()
            .hid(&cmd, &key.unwrap_or_default(), on.unwrap_or(false))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn minimize_to_tray(window: tauri::WebviewWindow) -> tauri::Result<()> {
    window.destroy()
}

fn show(app: &tauri::AppHandle, id: &str) -> tauri::Result<()> {
    if Page::from_menu(id).is_none() {
        return Ok(());
    }
    let window = if let Some(w) = app.get_webview_window("main") {
        w.emit("navigate", id)?;
        w
    } else {
        let mut config = app.config().app.windows[0].clone();
        config.url = tauri::WebviewUrl::App(format!("index.html?tab={id}").into());
        tauri::WebviewWindowBuilder::from_config(app, &config)?.build()?
    };
    window.show()?;
    window.unminimize()?;
    window.set_focus()
}
fn main() {
    if tay_cam_viet::driver_setup::handle_command() {
        return;
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            pad,
            hid,
            lens,
            minimize_to_tray,
            ai::ai_key,
            ai::ai_prefs,
            ai::vision,
            ai::open_key_page,
            ai::open_url,
            system::read_text,
            steam::steam_check,
            steam::steam_action,
            web::web_unlock,
            system::update
        ])
        .setup(|app| {
            web::cleanup_stale_pac();
            lens::setup(app.handle());
            phone::attach(app.handle().clone());
            phone::autostart();
            steam::monitor(app.handle().clone());
            let menu = MenuBuilder::new(app)
                .text("home", "Mở QuestLens")
                .text("controller", "Tay Cầm Việt")
                .text("steam", "Steam • Kết nối")
                .text("web", "Truy cập Web")
                .text("settings", "Cài đặt")
                .separator()
                .text("exit", "Thoát QuestLens")
                .build()?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("QuestLens")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let id = event.id().as_ref();
                    if id == "exit" {
                        web::stop_on_exit();
                        app.state::<Controller>().stop();
                        app.exit(0)
                    } else if let Err(err) = show(app, id) {
                        eprintln!("{err}")
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        let _ = show(tray.app_handle(), "home");
                    }
                })
                .build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Không thể khởi động QuestLens")
        .run(|_, event| {
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit()
            }
        });
}
