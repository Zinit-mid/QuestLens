use base64::Engine;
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
pub struct Lens {
    tx: std::sync::mpsc::SyncSender<Action>,
    masks: Arc<[AtomicU16; 3]>,
    issues: Arc<Mutex<Vec<String>>>,
    preview: Mutex<Value>,
}
enum Action {
    Quick,
    Select,
    Toggle,
    Crop([f64; 4]),
    Close,
}
fn action(i: usize) -> Action {
    match i {
        0 => Action::Quick,
        1 => Action::Select,
        _ => Action::Toggle,
    }
}
fn config(app: &AppHandle) -> std::path::PathBuf {
    app.path().app_config_dir().unwrap().join("buttons.json")
}
pub fn setup(app: &AppHandle) {
    let (tx, rx) = sync_channel(2);
    let saved = std::fs::read(config(app))
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .filter(|m| valid(*m))
        .unwrap_or([112, 0, 176]);
    let masks = Arc::new(saved.map(AtomicU16::new));
    let issues = Arc::new(Mutex::new(Vec::new()));
    app.manage(Lens {
        tx: tx.clone(),
        masks: masks.clone(),
        issues: issues.clone(),
        preview: Mutex::new(Value::Null),
    });
    let mut held = [false; 3];
    let pad_tx = tx.clone();
    app.manage(tay_cam_viet::Controller::start(move |down| {
        for i in 0..3 {
            if questlens_core::edge(down, masks[i].load(Ordering::Relaxed), &mut held[i]) {
                let _ = pad_tx.try_send(action(i));
            }
        }
    }));
    thread::spawn(move || unsafe {
        for (i, key) in b"QSH".iter().enumerate() {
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
            if msg.message == WM_HOTKEY && (1..=3).contains(&msg.wParam) {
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
    buttons: Option<[u16; 3]>,
) -> Result<Value, String> {
    match cmd.as_str() {
        "preview" => return Ok(state.preview.lock().unwrap().clone()),
        "settings" => {
            return Ok(
                json!({"buttons":state.masks.each_ref().map(|m|m.load(Ordering::Relaxed)),"issues":*state.issues.lock().unwrap()}),
            )
        }
        "save" => {
            let b = buttons.filter(|m| valid(*m)).ok_or(
                "Mỗi lệnh cần ít nhất hai nút. Không dùng tổ hợp trùng hoặc bao gồm tổ hợp khác.",
            )?;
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
        "close" => Action::Close,
        "crop" => Action::Crop(region.ok_or("Thiếu vùng chọn")?),
        _ => return Err("Lệnh không hợp lệ".into()),
    };
    state.tx.try_send(a).map_err(|_| "Đang xử lý".to_string())?;
    Ok(Value::Null)
}
fn run(app: &AppHandle, cmd: Action) -> tauri::Result<()> {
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
    if matches!(cmd, Action::Close) || (visible && matches!(cmd, Action::Toggle)) {
        if let Some(w) = hud {
            w.destroy()?
        }
        return Ok(());
    }
    if matches!(cmd, Action::Select) {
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
        thread::sleep(Duration::from_millis(150));
        let r = if let Action::Crop(r) = cmd {
            r
        } else {
            [0.65, 0.10, 0.35, 0.35]
        };
        let value = match questlens_core::capture::png(r) {
            Ok(bytes) => json!({"image":base64::engine::general_purpose::STANDARD.encode(bytes)}),
            Err(e) => json!({"error":e}),
        };
        *app.state::<Lens>().preview.lock().unwrap() = value;
    }
    if let Some(w) = hud {
        w.emit("refresh", ())?;
        w.show()?
    } else {
        WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("index.html".into()))
            .inner_size(430., 350.)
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
