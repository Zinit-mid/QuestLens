use crate::engine::Shared;
use eframe::egui;
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{self, Error, ErrorKind},
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Devices::{
        DeviceAndDriverInstallation::CM_Get_Device_Interface_PropertyW,
        Properties::{DEVPKEY_Device_InstanceId, DEVPROP_TYPE_STRING},
    },
    Storage::FileSystem::{GetFinalPathNameByHandleW, VOLUME_NAME_NT},
    System::IO::DeviceIoControl,
    UI::{
        Controls::Dialogs::*,
        Input::{GetRawInputDeviceInfoW, RIDI_DEVICENAME},
    },
};

const APPS: u32 = 2048;
const DEVICES: u32 = 2050;
const ACTIVE: u32 = 2052;
const INVERSE: u32 = 2054;
fn bad() -> Error {
    Error::new(ErrorKind::InvalidData, "Dữ liệu HidHide không hợp lệ")
}
struct Driver(File);
pub fn allow_current_app() -> io::Result<()> {
    Driver::open()?.allow_self()
}
pub(crate) fn driver_ready() -> io::Result<()> {
    Driver::open()?.flag(ACTIVE).map(|_| ())
}
impl Driver {
    fn open() -> io::Result<Self> {
        Ok(Self(
            OpenOptions::new()
                .read(true)
                .share_mode(7)
                .open(r"\\.\HidHide")?,
        ))
    }
    // The driver serializes access for the lifetime of this handle.
    fn ctl(&self, id: u32, input: &[u8], out: &mut [u8]) -> io::Result<usize> {
        let code = (32769 << 16) | (1 << 14) | (id << 2);
        let mut count = 0;
        let input_ptr = if input.is_empty() {
            null()
        } else {
            input.as_ptr().cast()
        };
        let out_ptr = if out.is_empty() {
            null_mut()
        } else {
            out.as_mut_ptr().cast()
        };
        if unsafe {
            DeviceIoControl(
                self.0.as_raw_handle(),
                code,
                input_ptr,
                input.len() as u32,
                out_ptr,
                out.len() as u32,
                &mut count,
                null_mut(),
            )
        } == 0
        {
            return Err(Error::last_os_error());
        }
        Ok(count as usize)
    }
    fn flag(&self, key: u32) -> io::Result<bool> {
        let mut b = [0];
        if self.ctl(key, &[], &mut b)? != 1 {
            return Err(bad());
        }
        Ok(b[0] != 0)
    }
    fn set_flag(&self, key: u32, value: bool) -> io::Result<()> {
        self.ctl(key + 1, &[value as u8], &mut [])?;
        Ok(())
    }
    fn list(&self, key: u32) -> io::Result<Vec<String>> {
        let n = self.ctl(key, &[], &mut [])?;
        if n == 0 {
            return Ok(vec![]);
        }
        if n % 2 != 0 || n > 16 * 1024 * 1024 {
            return Err(bad());
        }
        let mut buf = vec![0; n];
        if self.ctl(key, &[], &mut buf)? != n {
            return Err(bad());
        }
        decode(&buf)
    }
    fn change(&self, key: u32, name: &str, on: bool) -> io::Result<()> {
        let mut values = self.list(key)?;
        if edit(&mut values, name, on) {
            self.ctl(key + 1, &encode(&values), &mut [])?;
        }
        Ok(())
    }
    fn allow_self(&self) -> io::Result<()> {
        let path = nt_image(&std::env::current_exe()?)?;
        self.change(APPS, &path, !self.flag(INVERSE)?)
    }
}
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}
fn edit(v: &mut Vec<String>, name: &str, on: bool) -> bool {
    if v.iter().any(|n| same(n, name)) == on {
        return false;
    }
    if on {
        v.push(name.to_owned())
    } else {
        v.retain(|n| !same(n, name))
    }
    true
}
fn encode(v: &[String]) -> Vec<u8> {
    let mut w = vec![];
    for s in v {
        w.extend(s.encode_utf16());
        w.push(0)
    }
    w.push(0);
    w.into_iter().flat_map(u16::to_le_bytes).collect()
}
fn decode(b: &[u8]) -> io::Result<Vec<String>> {
    if b.len() % 2 != 0 {
        return Err(bad());
    }
    let w: Vec<_> = b
        .chunks_exact(2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .collect();
    if w.last() != Some(&0) {
        return Err(bad());
    }
    w.split(|&x| x == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf16(s).map_err(|_| bad()))
        .collect()
}
fn nt_image(p: &Path) -> io::Result<String> {
    let file = File::open(p)?;
    let mut buf = vec![0; 32768];
    let n = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            VOLUME_NAME_NT,
        )
    } as usize;
    if n == 0 {
        return Err(Error::last_os_error());
    }
    if n >= buf.len() {
        return Err(bad());
    }
    String::from_utf16(&buf[..n]).map_err(|_| bad())
}
fn instance(id: usize) -> Option<String> {
    unsafe {
        let mut n = 0;
        let h = id as _;
        if GetRawInputDeviceInfoW(h, RIDI_DEVICENAME, null_mut(), &mut n) == u32::MAX
            || n == 0
            || n > 32768
        {
            return None;
        }
        let mut interface = vec![0u16; n as usize + 1];
        if GetRawInputDeviceInfoW(h, RIDI_DEVICENAME, interface.as_mut_ptr().cast(), &mut n)
            == u32::MAX
        {
            return None;
        }
        if interface.starts_with(&[92, 63, 63, 92]) {
            interface[1] = 92;
        }
        interface_instance(&interface)
    }
}
fn interface_instance(interface: &[u16]) -> Option<String> {
    unsafe {
        let mut buf = [0u16; 256];
        let mut bytes = 512;
        let mut ty = 0;
        if CM_Get_Device_Interface_PropertyW(
            interface.as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut ty,
            buf.as_mut_ptr().cast(),
            &mut bytes,
            0,
        ) != 0
            || ty != DEVPROP_TYPE_STRING
        {
            return None;
        }
        let s = String::from_utf16(&buf[..buf.iter().position(|&v| v == 0)?]).ok()?;
        s.to_ascii_uppercase().starts_with("HID\\").then_some(s)
    }
}
fn pick_exe() -> Option<PathBuf> {
    unsafe {
        let mut file = vec![0u16; 32768];
        let filter: Vec<u16> = "Ứng dụng Windows (*.exe)\0*.exe\0\0"
            .encode_utf16()
            .collect();
        let mut dialog: OPENFILENAMEW = std::mem::zeroed();
        dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        dialog.lpstrFilter = filter.as_ptr();
        dialog.lpstrFile = file.as_mut_ptr();
        dialog.nMaxFile = file.len() as u32;
        dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
        if GetOpenFileNameW(&mut dialog) == 0 {
            return None;
        }
        Some(OsString::from_wide(&file[..file.iter().position(|&v| v == 0)?]).into())
    }
}
#[derive(Default)]
struct Snapshot {
    active: bool,
    inverse: bool,
    apps: Vec<String>,
    hidden: Vec<String>,
}
impl Snapshot {
    fn read() -> io::Result<Self> {
        let d = Driver::open()?;
        Ok(Self {
            active: d.flag(ACTIVE)?,
            inverse: d.flag(INVERSE)?,
            apps: d.list(APPS)?,
            hidden: d.list(DEVICES)?,
        })
    }
}
#[derive(Default)]
pub struct Panel {
    snapshot: Option<Snapshot>,
    instances: std::collections::HashMap<usize, Option<String>>,
    setup_available: bool,
    loaded: bool,
    error: String,
    message: String,
}
enum Action {
    Allow,
    App(String, bool),
    Device(String, bool),
    Active(bool),
    Inverse(bool),
}
impl Action {
    fn apply(self) -> io::Result<()> {
        let d = Driver::open()?;
        match self {
            Self::Allow => d.allow_self(),
            Self::App(p, on) => d.change(APPS, &p, on),
            Self::Device(id, on) => {
                if on {
                    d.allow_self()?
                }
                d.change(DEVICES, &id, on)
            }
            Self::Active(on) => {
                if on {
                    d.allow_self()?
                }
                d.set_flag(ACTIVE, on)
            }
            Self::Inverse(on) => d.set_flag(INVERSE, on),
        }
    }
}
impl Panel {
    fn refresh(&mut self) {
        self.loaded = true;
        self.instances.clear();
        self.error.clear();
        self.setup_available = false;
        self.snapshot = match Snapshot::read() {
            Ok(s) => {
                self.setup_available = matches!(crate::driver_setup::filter_attached(), Ok(false));
                Some(s)
            }
            Err(e) => {
                self.setup_available = matches!(e.raw_os_error(), Some(2 | 3));
                self.error=match e.raw_os_error(){Some(2|3)=>"Chưa tìm thấy driver HidHide. Cài driver rồi khởi động lại Windows nếu trình cài yêu cầu.".into(),Some(5|32)=>format!("Windows từ chối truy cập HidHide. Hãy đóng HidHide Configuration Client rồi bấm Đọc lại ({e})."),_=>format!("Không đọc được cấu hình HidHide ({e}).")};
                None
            }
        }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        ui.horizontal(|ui| {
            ui.heading("Ẩn tay cầm thật");
            if ui.button("Đọc lại").clicked() || !self.loaded {
                self.refresh();
            }
        });
        if !self.error.is_empty() {
            ui.label(&self.error);
        }
        if self.setup_available {
            ui.label(
                "Driver HidHide x64 đã nằm trong ứng dụng. Windows sẽ hỏi quyền quản trị khi cài.",
            );
            if ui.button("Cài HidHide ngoại tuyến").clicked() {
                self.message = match crate::driver_setup::request() {
                    Ok(()) => "Hoàn tất cửa sổ cài đặt rồi bấm Đọc lại.".into(),
                    Err(e) => format!("Chưa mở được trình cài ({e})."),
                };
            }
        }
        let Some(s) = &self.snapshot else {
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
            return;
        };
        let mut action = None;
        ui.label(if s.active {
            "HidHide đang bật trên Windows"
        } else {
            "HidHide đang tắt trên Windows"
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Cho phép Tay Cầm Việt đọc tay thật").clicked() {
                action = Some(Action::Allow);
            }
            if ui
                .button(if s.active {
                    "Tắt ẩn toàn hệ thống"
                } else {
                    "Bật ẩn toàn hệ thống"
                })
                .clicked()
            {
                action = Some(Action::Active(!s.active))
            }
        });
        ui.separator();
        ui.strong("Thiết bị");
        ui.label("Chọn tay cầm HID cần ẩn với game. Kết nối lại tay sau khi đổi.");
        let devices: Vec<_> = shared
            .lock()
            .unwrap()
            .devices
            .iter()
            .map(|(k, v)| (*k, v.0.clone()))
            .collect();
        self.instances
            .retain(|k, _| devices.iter().any(|(id, _)| id == k));
        let mut shown = vec![];
        for (h, name) in devices {
            if crate::engine::is_xinput(h) { continue; }
            let id = if h == crate::direct::KEY {
                let path = shared.lock().unwrap().direct_path.clone();
                let w: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
                interface_instance(&w)
            } else {
                self.instances
                    .entry(h)
                    .or_insert_with(|| instance(h))
                    .clone()
            };
            if let Some(id) = id {
                let mut on = s.hidden.iter().any(|x| same(x, &id));
                if ui.checkbox(&mut on, format!("{name} · {id}")).changed() {
                    action = Some(Action::Device(id.clone(), on));
                }
                shown.push(id);
            } else {
                ui.label(format!("{name} · Windows chưa cung cấp mã thiết bị."));
            }
        }
        if shown.is_empty() && s.hidden.is_empty() {
            ui.label("Chưa thấy tay cầm. Hãy cấp quyền ở trên rồi kết nối lại tay.");
        }
        for id in &s.hidden {
            if !shown.iter().any(|x| same(x, id)) {
                let mut on = true;
                if ui
                    .checkbox(&mut on, format!("Đã có trong danh sách ẩn · {id}"))
                    .changed()
                {
                    action = Some(Action::Device(id.clone(), false));
                }
            }
        }
        ui.separator();
        ui.strong(if s.inverse {
            "Ứng dụng bị chặn (chế độ đảo)"
        } else {
            "Ứng dụng được đọc tay thật"
        });
        if ui.button("Thêm ứng dụng…").clicked() {
            if let Some(p) = pick_exe() {
                match nt_image(&p) {
                    Ok(s) => action = Some(Action::App(s, true)),
                    Err(e) => self.message = format!("Không đọc được đường dẫn ({e})."),
                }
            }
        }
        for path in &s.apps {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Gỡ").clicked() {
                    action = Some(Action::App(path.clone(), false))
                }
                ui.small(path);
            });
        }
        let mut inverse = s.inverse;
        if ui
            .checkbox(&mut inverse, "Đảo quy tắc cho toàn bộ danh sách ứng dụng")
            .changed()
        {
            action = Some(Action::Inverse(inverse))
        }
        if let Some(a) = action {
            self.message = match a.apply() {
                Ok(()) => "Đã cập nhật HidHide.".into(),
                Err(e) => format!("Không hoàn tất thay đổi ({e})."),
            };
            self.refresh();
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_roundtrip() {
        for entries in [
            vec![],
            vec!["\\Device\\Việt\\Tay.exe".to_string(), "Khác".into()],
        ] {
            assert_eq!(decode(&encode(&entries)).unwrap(), entries)
        }
    }
    #[test]
    fn preserve_other_apps() {
        let mut v = vec!["DS4Windows.exe".into(), "Tools.exe".into()];
        assert!(edit(&mut v, "TayCamViet.exe", true));
        assert!(!edit(&mut v, "taycamviet.EXE", true));
        assert!(edit(&mut v, "TOOLS.exe", false));
        assert_eq!(v, ["DS4Windows.exe", "TayCamViet.exe"]);
    }
    #[test]
    fn current_app_nt_path() {
        let p = nt_image(&std::env::current_exe().unwrap()).unwrap();
        assert!(p.starts_with(r"\Device\"));
    }
}
