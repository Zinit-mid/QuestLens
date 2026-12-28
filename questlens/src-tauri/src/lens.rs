use base64::Engine;
use questlens_core::capture::Frame;
use questlens_core::valid;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicU16, Ordering},
        mpsc::sync_channel,
        Arc, Mutex,
    },
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

fn preset(app: &AppHandle, file: &str) -> std::path::PathBuf {
    config(app).with_file_name(file)
}

fn region(app: &AppHandle, file: &str, fallback: [f64; 4]) -> [f64; 4] {
    std::fs::read(preset(app, file))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .filter(|r| questlens_core::crop(*r, 1920, 1080).is_ok())
        .unwrap_or(fallback)
}

fn clean_window_title(raw: &str) -> String {
    let t = raw.trim();
    if t.len() < 2 || t.len() > 100 {
        return String::new();
    }
    let lower = t.to_ascii_lowercase();
    if [
        "questlens",
        "program manager",
        "task switching",
        "windows input experience",
        "search",
        "start",
        "steam",
        "settings",
        "cài đặt",
        "powershell",
        "command prompt",
        "windows terminal",
    ]
    .iter()
    .any(|skip| lower == *skip || lower.starts_with("questlens"))
    {
        return String::new();
    }
    t.to_string()
}

pub fn detect_game() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return String::new();
        }
        clean_window_title(&String::from_utf16_lossy(&buf[..n as usize]))
    }
}

pub struct Lens {
    tx: std::sync::mpsc::SyncSender<Action>,
    masks: Arc<[AtomicU16; 4]>,
    issues: Arc<Mutex<Vec<String>>>,
    preview: Mutex<Value>,
    frame: Mutex<Option<Frame>>,
    last_game: Mutex<String>,
}

enum Action {
    Quick,
    Select,
    Toggle,
    Translate,
    Crop([f64; 4]),
    Close,
}

fn action(i: usize) -> Action {
    match i {
        0 => Action::Quick,
        1 => Action::Select,
        2 => Action::Toggle,
        _ => Action::Translate,
    }
}

fn config(app: &AppHandle) -> std::path::PathBuf {
    app.path().app_config_dir().unwrap().join("buttons.json")
}

fn parse_masks(bytes: &[u8]) -> Option<[u16; 4]> {
    if let Ok(m4) = serde_json::from_slice::<[u16; 4]>(bytes) {
        return valid(m4).then_some(m4);
    }
    if let Ok([a, b, c]) = serde_json::from_slice::<[u16; 3]>(bytes) {
        let m4 = [a, b, c, 0];
        return valid(m4).then_some(m4);
    }
    None
}

pub fn trigger(app: &AppHandle, kind: &str) -> Result<(), String> {
    let a = match kind {
        "quick" => Action::Quick,
        "translate" => Action::Translate,
        "select" => Action::Select,
        "toggle" => Action::Toggle,
        _ => return Err("Lệnh không hợp lệ".into()),
    };
    app.state::<Lens>()
        .tx
        .try_send(a)
        .map_err(|_| "Đang xử lý".to_string())
}

pub fn setup(app: &AppHandle) {
    let (tx, rx) = sync_channel(2);
    let saved = std::fs::read(config(app))
        .ok()
        .and_then(|v| parse_masks(&v))
        .unwrap_or([112, 0, 176, 0]);
    let masks = Arc::new(saved.map(AtomicU16::new));
    let issues = Arc::new(Mutex::new(Vec::new()));
    app.manage(Lens {
        tx: tx.clone(),
        masks: masks.clone(),
        issues: issues.clone(),
        frame: Mutex::new(None),
        preview: Mutex::new(Value::Null),
        last_game: Mutex::new(String::new()),
    });
    let mut held = [false; 4];
    let pad_tx = tx.clone();
    app.manage(tay_cam_viet::Controller::start(move |down| {
        for i in 0..4 {
            if questlens_core::edge(down, masks[i].load(Ordering::Relaxed), &mut held[i]) {
                let _ = pad_tx.try_send(action(i));
            }
        }
    }));
    thread::spawn(move || unsafe {
        for (i, key) in b"QSHT".iter().enumerate() {
            if RegisterHotKey(
                std::ptr::null_mut(),
                i as i32 + 1,
                MOD_ALT | MOD_NOREPEAT,
                *key as u32,
            ) == 0
            {
                issues
                    .lock()
                    .unwrap()
                    .push(format!("Alt + {} đang bị chiếm", *key as char));
            }
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY && (1..=4).contains(&msg.wParam) {
                let _ = tx.try_send(action(msg.wParam - 1));
            }
        }
    });
    let app = app.clone();
    thread::spawn(move || {
        while let Ok(cmd) = rx.recv() {
            if let Err(e) = run(&app, cmd) {
                let _ = app.emit("lens-error", e.to_string());
            }
        }
    });
}

#[tauri::command]
pub fn lens(
    app: AppHandle,
    state: tauri::State<'_, Lens>,
    cmd: String,
    region: Option<[f64; 4]>,
    buttons: Option<Vec<u16>>,
) -> Result<Value, String> {
    match cmd.as_str() {
        "preview" => return Ok(state.preview.lock().unwrap_or_else(|e| e.into_inner()).clone()),
        "active_game" => {
            let detected = detect_game();
            let value = if !detected.is_empty() {
                *state.last_game.lock().unwrap_or_else(|e| e.into_inner()) = detected.clone();
                detected
            } else {
                state.last_game.lock().unwrap_or_else(|e| e.into_inner()).clone()
            };
            return Ok(json!(value));
        }
        "background" => {
            let guard = state.frame.lock().unwrap_or_else(|e| e.into_inner());
            let png = guard.as_ref().ok_or("Không có ảnh")?.background()?;
            return Ok(json!({"image":base64::engine::general_purpose::STANDARD.encode(png)}));
        }
        "pin" | "pin_subtitle" => {
            let r = region.ok_or("Thiếu vùng chọn")?;
            questlens_core::crop(r, 1920, 1080)?;
            let file = if cmd == "pin_subtitle" {
                "subtitle-region.json"
            } else {
                "region.json"
            };
            let p = preset(&app, file);
            std::fs::create_dir_all(p.parent().unwrap())
                .and_then(|_| std::fs::write(p, json!(r).to_string()))
                .map_err(|e| e.to_string())?;
            return Ok(Value::Null);
        }
        "reset_region" | "reset_subtitle_region" => {
            let file = if cmd == "reset_subtitle_region" {
                "subtitle-region.json"
            } else {
                "region.json"
            };
            let p = preset(&app, file);
            if p.exists() {
                std::fs::remove_file(p).map_err(|e| e.to_string())?
            }
            return Ok(Value::Null);
        }
        "settings" => {
            return Ok(
                json!({"buttons":state.masks.each_ref().map(|m|m.load(Ordering::Relaxed)),"issues":*state.issues.lock().unwrap_or_else(|e| e.into_inner())}),
            )
        }
        "save" => {
            let raw = buttons.ok_or("Thiếu tổ hợp nút")?;
            let b: [u16; 4] = match raw.as_slice() {
                [a, b, c] => [*a, *b, *c, 0],
                [a, b, c, d] => [*a, *b, *c, *d],
                _ => return Err("Số lượng tổ hợp nút không hợp lệ".into()),
            };
            if !valid(b) {
                return Err(
                    "Mỗi lệnh cần ít nhất hai nút. Không dùng tổ hợp trùng hoặc bao gồm tổ hợp khác."
                        .into(),
                );
            }
            let p = config(&app);
            std::fs::create_dir_all(p.parent().unwrap())
                .and_then(|_| std::fs::write(p, json!(b).to_string()))
                .map_err(|e| e.to_string())?;
            for (slot, val) in state.masks.iter().zip(b) {
                slot.store(val, Ordering::Relaxed)
            }
            return Ok(Value::Null);
        }
        _ => (),
    }
    let a = match cmd.as_str() {
        "quick" => Action::Quick,
        "select" => Action::Select,
        "toggle" => Action::Toggle,
        "translate" => Action::Translate,
        "close" => Action::Close,
        "crop" => Action::Crop(region.ok_or("Thiếu vùng chọn")?),
        _ => return Err("Lệnh không hợp lệ".into()),
    };
    state.tx.try_send(a).map_err(|_| "Đang xử lý".to_string())?;
    Ok(Value::Null)
}

pub fn save_region(app: &AppHandle, subtitle: bool, r: [f64; 4]) -> Result<(), String> {
    questlens_core::crop(r, 1920, 1080)?;
    let file = if subtitle {
        "subtitle-region.json"
    } else {
        "region.json"
    };
    let p = preset(app, file);
    std::fs::create_dir_all(p.parent().unwrap())
        .and_then(|_| std::fs::write(p, json!(r).to_string()))
        .map_err(|e| e.to_string())
}

fn run(app: &AppHandle, cmd: Action) -> tauri::Result<()> {
    let state = app.state::<Lens>();
    let detected = detect_game();
    if !detected.is_empty() {
        *state.last_game.lock().unwrap() = detected;
    }
    let prefs = crate::ai::load_prefs(app);
    let silent_mobile = prefs["silent_mobile"].as_bool().unwrap_or(true);
    let pref_game = prefs["game"].as_str().unwrap_or("").trim().to_string();
    let game = if !pref_game.is_empty() {
        pref_game
    } else {
        state.last_game.lock().unwrap().clone()
    };

    let selector = app.get_webview_window("selector");
    let hud = app.get_webview_window("hud");
    let visible = hud
        .as_ref()
        .is_some_and(|w| w.is_visible().unwrap_or(false))
        || selector.is_some();
    if let Some(w) = selector {
        w.destroy()?
    }
    if let Some(w) = hud.as_ref() {
        w.hide()?
    }
    let old = state.frame.lock().unwrap().take();
    if matches!(cmd, Action::Close) || (visible && matches!(cmd, Action::Toggle)) {
        if let Some(w) = hud {
            w.destroy()?
        }
        return Ok(());
    }
    let capture_error = if matches!(cmd, Action::Select | Action::Quick | Action::Translate) {
        if let Some(main) = app.get_webview_window("main") {
            if main.is_visible().unwrap_or(false) {
                main.hide()?;
                thread::sleep(Duration::from_millis(160));
            }
        }
        if matches!(cmd, Action::Select) {
            match Frame::freeze() {
                Ok(f) => {
                    *state.frame.lock().unwrap() = Some(f);
                    None
                }
                Err(e) => Some(e),
            }
        } else {
            None
        }
    } else {
        None
    };
    if matches!(cmd, Action::Select) && capture_error.is_none() {
        let w = WebviewWindowBuilder::new(app, "selector", WebviewUrl::App("index.html".into()))
            .visible(false)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .build()?;
        if let Some(m) = app.primary_monitor()? {
            w.set_position(*m.position())?;
            w.set_size(*m.size())?
        }
        w.show()?;
        w.set_focus()?;
        return Ok(());
    }
    if !matches!(cmd, Action::Toggle) {
        let manual = matches!(cmd, Action::Crop(_));
        let is_translate = matches!(cmd, Action::Translate);
        let r = if let Action::Crop(r) = cmd {
            r
        } else if is_translate {
            region(app, "subtitle-region.json", [0.15, 0.72, 0.70, 0.24])
        } else {
            region(app, "region.json", [0., 0.46, 0.32, 0.54])
        };
        let bytes = if let Some(e) = capture_error {
            Err(e)
        } else if manual {
            old.ok_or_else(|| "Hãy chụp lại".to_owned())
                .and_then(|f| f.crop(r))
        } else {
            questlens_core::capture::png(r)
        };
        let value = match bytes {
            Ok(bytes) => {
                let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
                if silent_mobile {
                    crate::phone::publish_capture(
                        app,
                        encoded.clone(),
                        game.clone(),
                        manual,
                        r,
                        is_translate,
                    );
                }
                json!({
                    "image": encoded,
                    "manual": manual,
                    "region": r,
                    "game": game,
                    "auto": if is_translate { "translate" } else { "" }
                })
            }
            Err(e) => json!({"error": e, "game": game}),
        };
        *app.state::<Lens>().preview.lock().unwrap() = value;

        // Silent mobile mode: keep game screen 100% unobstructed; only show PC HUD on Alt + H.
        if silent_mobile {
            return Ok(());
        }
    }
    if let Some(w) = hud {
        w.emit("refresh", ())?;
        w.show()?
    } else {
        WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("index.html".into()))
            .inner_size(520., 520.)
            .position(30., 75.)
            .transparent(true)
            .shadow(false)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .build()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::clean_window_title;
    #[test]
    fn filters_system_windows() {
        assert_eq!(clean_window_title("QuestLens"), "");
        assert_eq!(clean_window_title("Program Manager"), "");
        assert_eq!(clean_window_title("ELDEN RING™"), "ELDEN RING™");
    }
}
