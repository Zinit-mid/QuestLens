#![allow(dead_code)]
use pad::{Profile, INPUTS, OUTPUTS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};
#[path = "../../../../src/design.rs"]
mod design;
#[path = "../../../../src/direct.rs"]
mod direct;
#[path = "../../../../src/driver_setup.rs"]
pub mod driver_setup;
#[path = "../../../../src/engine.rs"]
mod engine;
#[path = "../../../../src/generic_hid.rs"]
mod generic_hid;
#[path = "../../../../src/pad.rs"]
pub mod pad;
mod tester {
    include!("../../../../src/tester.rs");
    pub fn begin(id: usize, p: Pad) -> Session {
        Session::new(id, p)
    }
    pub fn report(t: &Session) -> serde_json::Value {
        serde_json::json!({"min":t.min,"max":t.max,"counts":t.checks.map(|c|c.presses),"released":t.checks.map(|c|c.released)})
    }
}
mod hidhide {
    include!("../../../../src/hidhide.rs");
    pub fn control(
        cmd: &str,
        key: &str,
        on: bool,
        devices: Vec<(usize, String)>,
    ) -> io::Result<serde_json::Value> {
        let found: Vec<_> = devices
            .into_iter()
            .filter_map(|(id, name)| instance(id).map(|p| (p, name)))
            .collect();
        match cmd {
            "allow" => Action::Allow.apply()?,
            "active" => Action::Active(on).apply()?,
            "inverse" => Action::Inverse(on).apply()?,
            "add" => {
                if let Some(path) = pick_exe() {
                    Action::App(nt_image(&path)?, true).apply()?
                }
            }
            "remove" if Snapshot::read()?.apps.iter().any(|x| x == key) => {
                Action::App(key.into(), false).apply()?
            }
            "device"
                if found.iter().any(|(p, _)| p == key)
                    || (!on && Snapshot::read()?.hidden.iter().any(|x| x == key)) =>
            {
                Action::Device(key.into(), on).apply()?
            }
            "read" => (),
            _ => return Err(bad()),
        }
        let s = Snapshot::read()?;
        Ok(
            serde_json::json!({"active":s.active,"inverse":s.inverse,"hidden":s.hidden,"apps":s.apps,"found":found}),
        )
    }
}
#[derive(Serialize, Deserialize)]
pub struct Settings {
    profiles: Vec<Profile>,
    index: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            profiles: vec![Profile::default()],
            index: 0,
        }
    }
}
fn settings_path() -> std::io::Result<PathBuf> {
    let dir = std::env::var_os("APPDATA").ok_or(std::io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(dir).join("TayCamViet").join("cau-hinh.json"))
}
impl Settings {
    fn load() -> Result<Self, String> {
        let path = settings_path().map_err(|e| e.to_string())?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let s: Self = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        if s.index >= s.profiles.len()
            || s.profiles
                .iter()
                .any(|p| p.dead > 40 || p.map.iter().any(|&i| i >= OUTPUTS.len()))
        {
            return Err("Dữ liệu hồ sơ không hợp lệ".into());
        }
        Ok(s)
    }
    fn save(&self) -> std::io::Result<()> {
        let path = settings_path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }
}
pub struct Controller {
    state: engine::Shared,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    settings: Mutex<Settings>,
}
impl Controller {
    pub fn start(mut hook: impl FnMut([bool; 15]) + Send + 'static) -> Self {
        let mut s = engine::State::default();
        let cfg = Settings::load().unwrap_or_else(|e| {
            s.note(e);
            Settings::default()
        });
        s.profile = cfg.profiles[cfg.index].clone();
        s.on_pad = Some(Box::new(move |p| hook(p.down)));
        let state = Arc::new(Mutex::new(s));
        let worker = Mutex::new(Some(engine::start(state.clone())));
        Self {
            state,
            worker,
            settings: Mutex::new(cfg),
        }
    }
    pub fn stop(&self) {
        self.state.lock().unwrap().quit = true;
        if let Some(w) = self.worker.lock().unwrap().take() {
            let _ = w.join();
        }
    }
    pub fn hid(&self, cmd: &str, key: &str, on: bool) -> Result<Value, String> {
        if cmd == "install" {
            return driver_setup::request()
                .map(|_| Value::Null)
                .map_err(|e| e.to_string());
        }
        let devices = self
            .state
            .lock()
            .unwrap()
            .devices
            .iter()
            .map(|(&id, v)| (id, v.0.clone()))
            .collect();
        hidhide::control(cmd, key, on, devices).map_err(|e| format!("HidHide • {e}"))
    }
    pub fn command(&self, cmd: &str, data: Value) -> Result<Value, String> {
        if cmd == "load" {
            return Ok(
                json!({"config":&*self.settings.lock().unwrap(),"inputs":INPUTS,"outputs":OUTPUTS}),
            );
        }
        if cmd == "save" {
            let cfg: Settings = serde_json::from_value(data).map_err(|e| e.to_string())?;
            if cfg.index >= cfg.profiles.len()
                || cfg.profiles.iter().any(|p| {
                    p.dead > 40
                        || p.name.trim().is_empty()
                        || p.map.iter().any(|&i| i >= OUTPUTS.len())
                })
            {
                return Err("Kiểm tra lại tên và ánh xạ nút".into());
            }
            let mut settings = self.settings.lock().unwrap();
            cfg.save().map_err(|e| e.to_string())?;
            self.state.lock().unwrap().profile = cfg.profiles[cfg.index].clone();
            *settings = cfg;
            return Ok(Value::Null);
        }
        let mut s = self.state.lock().unwrap();
        match cmd {
            "scan" => s.rescan = true,
            "select" if !s.requested => {
                let id = data
                    .as_str()
                    .and_then(|v| v.parse::<usize>().ok())
                    .filter(|i| s.devices.contains_key(i))
                    .ok_or("Thiết bị đã ngắt kết nối")?;
                s.selected = Some(id);
                s.test = None;
                s.test_device = None;
            }
            "emulate"
                if s.requested
                    || s.selected.is_some_and(|id| {
                        !engine::is_xinput(id) && s.devices.get(&id).is_some_and(|d| d.2)
                    }) =>
            {
                s.requested = !s.requested
            }
            "test" => {
                let id = s.selected.ok_or("Chưa chọn tay cầm")?;
                let p = s.devices.get(&id).ok_or("Đã mất kết nối")?.1;
                s.test_device = Some(id);
                s.test = Some(tester::begin(id, p));
            }
            "status" => (),
            _ => return Err("Thao tác chưa khả dụng".into()),
        }
        let devices: Vec<_> = s
            .devices
            .iter()
            .map(|(id, d)| json!([id.to_string(), d.0]))
            .collect();
        let pad=s.selected.and_then(|id|s.devices.get(&id)).map(|(name,p,ready)|json!({
 "ready":ready,"down":p.down,"extra":p.extra_buttons,"sticks":p.sticks,"triggers":p.triggers,
 "names":std::array::from_fn::<_,15,_>(|i|pad::input_name(name,i))
 }));
        Ok(
            json!({"devices":devices,"selected":s.selected.map(|id|id.to_string()),"pad":pad,"native":s.selected.is_some_and(engine::is_xinput),"requested":s.requested,"active":s.active,"diagnostic":s.diagnostic,"message":s.message,"log":s.log,"test":s.test.as_ref().map(tester::report),"profile":s.profile.name}),
        )
    }
}
