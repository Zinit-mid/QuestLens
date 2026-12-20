use crate::pad::{decode, Pad, Profile};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    mem::{size_of, zeroed},
    ptr::null_mut,
    sync::{Arc, Mutex},
    thread,
};
use vigem_client::{Client, TargetId, Xbox360Wired};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::*, WindowsAndMessaging::*},
};

#[derive(Default)]
pub struct State {
    pub on_pad: Option<Box<dyn FnMut(Pad) + Send>>,
    pub devices: BTreeMap<usize, (String, Pad, bool)>,
    pub selected: Option<usize>,
    pub test_device: Option<usize>,
    pub test: Option<crate::tester::Session>,
    pub profile: Profile,
    pub requested: bool,
    pub active: bool,
    pub quit: bool,
    pub diagnostic: String,
    pub denied: bool,
    pub rescan: bool,
    pub direct_path: String,
    pub log: VecDeque<String>,
    pub message: String,
}
impl State {
    fn record_input(&mut self, id: usize, pad: Pad) -> bool {
        let Some(device) = self.devices.get_mut(&id) else { return false; };
        device.1 = pad;
        device.2 = true;
        if self.selected == Some(id) { if let Some(callback) = self.on_pad.as_mut() { callback(pad); } }
        if let Some(test) = self.test.as_mut().filter(|test| test.device == id) {
            test.sample(pad);
        }
        true
    }

    fn remove_device(&mut self, id: usize) -> Option<(String, Pad, bool)> {
        if self.test_device == Some(id) {
            self.test_device = None;
        }
        if self.test.as_ref().is_some_and(|test| test.device == id) {
            self.test = None;
        }
        self.devices.remove(&id)
    }

    pub fn note(&mut self, s: String) {
        self.message = s.clone();
        if self.log.len() >= 100 {
            self.log.pop_front();
        }
        self.log.push_back(s);
    }
}
pub type Shared = Arc<Mutex<State>>;
pub fn start(shared: Shared) -> thread::JoinHandle<()> {
    thread::spawn(move || unsafe {
        if let Err(msg) = run(&shared) {
            shared.lock().unwrap().note(msg);
        }
    })
}

unsafe fn identify(h: HANDLE) -> Option<(String, InputKind)> {
    let mut info: RID_DEVICE_INFO = zeroed();
    let mut n = size_of::<RID_DEVICE_INFO>() as u32;
    info.cbSize = n;
    if GetRawInputDeviceInfoW(
        h,
        RIDI_DEVICEINFO,
        (&mut info as *mut RID_DEVICE_INFO).cast(),
        &mut n,
    ) == u32::MAX
        || info.dwType != RIM_TYPEHID
    {
        return None;
    }
    let hid = info.Anonymous.hid;
    if hid.usUsagePage != 1 || !matches!(hid.usUsage, 4 | 5 | 8) {
        return None;
    }
    match (hid.dwVendorId, hid.dwProductId) {
        (0x054c, 0x05c4) => Some(("DualShock 4 · thế hệ 1".into(), InputKind::Ds4)),
        (0x054c, 0x09cc) => Some(("DualShock 4 · thế hệ 2".into(), InputKind::Ds4)),
        (0x054c, 0x0ce6) => Some(("DualSense".into(), InputKind::DualSense)),
        (0x054c, 0x0df2) => Some(("DualSense Edge".into(), InputKind::DualSense)),
        (0x045e, 0x028e) => None, // Xbox 360 and the ViGEm output are handled through XInput.
        (vid, pid) => {
            let mut path = [0u16; 1024];
            let mut len = path.len() as u32;
            let n = GetRawInputDeviceInfoW(h, RIDI_DEVICENAME, path.as_mut_ptr().cast(), &mut len);
            // XInput owns IG_ interfaces, including the ViGEm Xbox output.
            if n as usize >= path.len() || String::from_utf16_lossy(&path[..n as usize]).to_ascii_uppercase().contains("IG_") {
                return None;
            }
            let descriptor = crate::generic_hid::HidPad::open(h)?;
            let name = match (vid, pid) {
                (0x057e, 0x2009) => "Nintendo Switch Pro · HID".into(),
                _ => format!("Tay cầm HID · {vid:04X}:{pid:04X}"),
            };
            Some((name, InputKind::Generic(descriptor)))
        }
    }
}

enum InputKind {
    Ds4,
    DualSense,
    Generic(crate::generic_hid::HidPad),
}

unsafe fn add(h: HANDLE, shared: &Shared, known: &mut HashMap<usize, InputKind>) {
    let id = h as usize;
    if known.contains_key(&id) {
        return;
    }
    if let Some((name, kind)) = identify(h) {
        known.insert(id, kind);
        let mut s = shared.lock().unwrap();
        s.note(format!("Đã nhận {name}"));
        s.devices.insert(id, (name, Pad::default(), false));
        s.selected.get_or_insert(id);
    }
}
unsafe fn packet(msg: LPARAM, buf: &mut Vec<usize>, mut consume: impl FnMut(usize, &[u8])) {
    let header = size_of::<RAWINPUTHEADER>();
    let mut size = 0;
    if GetRawInputData(msg as _, RID_INPUT, null_mut(), &mut size, header as u32) != 0
        || size as usize > 1 << 20
    {
        return;
    }
    buf.resize((size as usize).div_ceil(size_of::<usize>()), 0);
    let n = GetRawInputData(
        msg as _,
        RID_INPUT,
        buf.as_mut_ptr().cast(),
        &mut size,
        header as u32,
    ) as usize;
    if n != size as usize || n < header + 8 {
        return;
    }
    let h = &*buf.as_ptr().cast::<RAWINPUTHEADER>();
    if h.dwType != RIM_TYPEHID {
        return;
    }
    let bytes = std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), n);
    let length = u32::from_ne_bytes(bytes[header..header + 4].try_into().unwrap()) as usize;
    let count = u32::from_ne_bytes(bytes[header + 4..header + 8].try_into().unwrap()) as usize;
    if length > 0 {
        for report in bytes[header + 8..].chunks_exact(length).take(count) {
            consume(h.hDevice as usize, report)
        }
    }
}
type Target = Xbox360Wired<Client>;
fn open() -> Result<Target, vigem_client::Error> {
    let mut t = Target::new(Client::connect()?, TargetId::XBOX360_WIRED);
    t.plugin()?;
    t.wait_ready()?;
    Ok(t)
}
fn send(t: &mut Option<Target>, s: &mut State) {
    if let (Some(target), Some((_, pad, _))) =
        (t.as_mut(), s.selected.and_then(|k| s.devices.get(&k)))
    {
        if let Err(err) = target.update(&pad.xbox(&s.profile)) {
            *t = None;
            s.active = false;
            s.requested = false;
            s.note(format!("Mất kết nối Xbox ảo ({err:?})."));
        }
    }
}
unsafe fn scan_raw(shared: &Shared, known: &mut HashMap<usize, InputKind>) {
    let mut count = 0;
    let stride = size_of::<RAWINPUTDEVICELIST>() as u32;
    GetRawInputDeviceList(null_mut(), &mut count, stride);
    let mut devices = vec![zeroed::<RAWINPUTDEVICELIST>(); count as usize];
    let n = GetRawInputDeviceList(devices.as_mut_ptr(), &mut count, stride);
    if n != u32::MAX {
        for d in devices.iter().take(n as usize) {
            if d.dwType == RIM_TYPEHID {
                add(d.hDevice, shared, known)
            }
        }
    }
}
unsafe fn run(shared: &Shared) -> Result<(), String> {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let window = CreateWindowExW(
        0,
        class.as_ptr(),
        class.as_ptr(),
        0,
        0,
        0,
        0,
        0,
        HWND_MESSAGE,
        null_mut(),
        null_mut(),
        null_mut(),
    );
    if window.is_null() {
        return Err("Windows không tạo được cửa sổ nhận tín hiệu.".into());
    }
    let registrations = [4, 5, 8].map(|usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
        hwndTarget: window,
    });
    if RegisterRawInputDevices(
        registrations.as_ptr(),
        registrations.len() as u32,
        size_of::<RAWINPUTDEVICE>() as u32,
    ) == 0
    {
        return Err("Đăng ký nhận tín hiệu tay cầm thất bại.".into());
    }
    let mut known = HashMap::new();
    scan_raw(shared, &mut known);
    if SetTimer(window, 1, 40, None) == 0 {
        return Err("Không khởi tạo được bộ định thời.".into());
    }
    let mut buffer = Vec::new();
    let mut target: Option<Target> = None;
    let mut msg: MSG = zeroed();
    use crate::direct::{Reader, KEY};
    use std::time::{Duration, Instant};
    let mut reader: Option<Reader> = None;
    let mut next_scan = Instant::now();
    loop {
        // Prefer queued window messages so continuous HID traffic cannot starve unplug or exit.
        if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
            let handles: Vec<_> = reader.iter().map(Reader::event).collect();
            let result = MsgWaitForMultipleObjectsEx(
                handles.len() as u32,
                handles.as_ptr(),
                u32::MAX,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if result == WAIT_FAILED {
                return Err("Windows không chờ được tín hiệu HID.".into());
            }
            if result == WAIT_OBJECT_0 {
                if let Some(r) = reader.as_mut() {
                    match r.report() {
                        Ok(Some(p)) => {
                            let mut st = shared.lock().unwrap();
                            if st.record_input(KEY, p) && st.selected == Some(KEY) {
                                send(&mut target, &mut st);
                            }
                        }
                        Ok(None) => {}
                        Err(_) => {
                            reader = None;
                            let mut st = shared.lock().unwrap();
                            st.remove_device(KEY);
                            st.direct_path.clear();
                            if st.selected == Some(KEY) {
                                st.selected = st.devices.keys().next().copied();
                                st.active = false;
                                st.requested = false;
                                target = None;
                            }
                            next_scan = Instant::now();
                        }
                    }
                }
            }
            continue;
        }
        if msg.message == WM_QUIT {
            break;
        }

        match msg.message {
            WM_INPUT_DEVICE_CHANGE if msg.wParam == 1 => add(msg.lParam as _, shared, &mut known),
            WM_INPUT_DEVICE_CHANGE => {
                let id = msg.lParam as usize;
                known.remove(&id);
                let mut s = shared.lock().unwrap();
                if let Some((name, _, _)) = s.remove_device(id) {
                    s.note(format!("Đã ngắt {name}"));
                    if s.selected == Some(id) {
                        target = None;
                        s.active = false;
                        s.requested = false;
                        s.selected = s.devices.keys().next().copied();
                    }
                }
            }
            WM_INPUT => packet(msg.lParam, &mut buffer, |id, bytes| {
                add(id as _, shared, &mut known);
                let mut s = shared.lock().unwrap();
                let pad = match known.get_mut(&id) {
                    Some(InputKind::Ds4) => decode(bytes),
                    Some(InputKind::DualSense) => crate::pad::decode_dualsense(bytes),
                    Some(InputKind::Generic(device)) => device.report(bytes),
                    None => None,
                };
                if let Some(pad) = pad {
                    if s.record_input(id, pad) && s.selected == Some(id) {
                        send(&mut target, &mut s);
                    }
                }
            }),
            WM_TIMER => {
                let force = {
                    let mut st = shared.lock().unwrap();
                    std::mem::take(&mut st.rescan)
                };
                if force || Instant::now() >= next_scan {
                    next_scan = Instant::now() + Duration::from_secs(2);
                    scan_raw(shared, &mut known);
                    let mut st = shared.lock().unwrap();
                    if known.values().any(|kind| matches!(kind, InputKind::Ds4)) {
                        if reader.take().is_some() {
                            st.remove_device(KEY);
                            st.direct_path.clear();
                            if st.selected == Some(KEY) {
                                st.selected = st.devices.keys().next().copied();
                            }
                        }
                        st.diagnostic.clear();
                        st.denied = false;
                    } else if reader.is_none() {
                        drop(st);
                        let found = crate::direct::scan();
                        let mut reason = String::new();
                        let mut denied = false;
                        match found {
                            Ok(list) => {
                                for (path, name) in list {
                                    match Reader::open(&path) {
                                        Ok(r) => {
                                            reader = Some(r);
                                            let mut st = shared.lock().unwrap();
                                            st.direct_path = path;
                                            st.devices
                                                .insert(KEY, (name.into(), Pad::default(), false));
                                            st.selected.get_or_insert(KEY);
                                            st.note(format!("Đã mở {name} qua HID."));
                                            break;
                                        }
                                        Err(e) => {
                                            denied |= matches!(e.raw_os_error(), Some(5 | 32));
                                            reason=format!("Windows đã nhận {name}. Chưa mở được dữ liệu tay cầm ({e}).");
                                        }
                                    }
                                }
                            }
                            Err(e) => reason = e,
                        }
                        let mut st = shared.lock().unwrap();
                        st.diagnostic = reason;
                        st.denied = denied;
                    }
                }

                let mut s = shared.lock().unwrap();
                poll_xinput(&mut s, &mut target);
                if s.quit {
                    break;
                }
                if s.requested && target.is_none() && s.selected.is_some_and(|id| !is_xinput(id)) {
                    drop(s);
                    let result = open();
                    s = shared.lock().unwrap();
                    match result {
                        Ok(t) => {
                            target = Some(t);
                            s.active = true;
                            s.note("Đã kết nối tay cầm Xbox 360 ảo.".into());
                        }
                        Err(e) => {
                            s.requested = false;
                            s.note(format!(
                                "Không mở được Xbox ảo ({e:?}). Kiểm tra driver ViGEmBus."
                            ));
                        }
                    }
                }
                if !s.requested && target.is_some() {
                    target = None;
                    s.active = false;
                    s.note("Đã tắt Xbox ảo.".into());
                }
                send(&mut target, &mut s);
            }
            _ => {}
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    drop(target);
    DestroyWindow(window);
    Ok(())
}

#[cfg(test)]
mod integration {
    use super::*;
    #[test]
    fn start_scan_stop() {
        let state = Shared::default();
        let worker = start(state.clone());
        std::thread::sleep(std::time::Duration::from_millis(550));
        let (diagnostic, devices, log) = {
            let mut s = state.lock().unwrap();
            s.quit = true;
            (s.diagnostic.clone(), s.devices.len(), s.log.clone())
        };
        worker.join().unwrap();
        println!("Thiết bị đọc được: {devices}. {diagnostic} {log:?}");
        if !crate::direct::scan().unwrap().is_empty() {
            assert!(
                devices > 0 || !diagnostic.is_empty(),
                "Luồng nhận tay cầm chưa quét thiết bị Windows."
            );
        }
    }
}

const XINPUT_BASE: usize = usize::MAX - 4;

pub fn is_xinput(id: usize) -> bool {
    (XINPUT_BASE..XINPUT_BASE + 4).contains(&id)
}

fn poll_xinput(s: &mut State, target: &mut Option<Target>) {
    use windows_sys::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_STATE};
    let virtual_index = target.as_mut().map(Target::get_user_index);
    for index in 0..4 {
        let id = XINPUT_BASE + index as usize;
        let mut raw: XINPUT_STATE = unsafe { zeroed() };
        let excluded = virtual_index.as_ref().is_some_and(|result| {
            result.as_ref().map_or(true, |virtual_slot| *virtual_slot == index)
        });
        if excluded || unsafe { XInputGetState(index, &mut raw) } != 0 {
            if s.remove_device(id).is_some() && s.selected == Some(id) {
                s.selected = s.devices.keys().next().copied();
            }
            continue;
        }
        let pad = crate::pad::from_xinput(raw.Gamepad);
        s.devices.entry(id).or_insert_with(|| (
            format!("Tay cầm XInput · khe {}", index + 1), pad, true
        ));
        s.selected.get_or_insert(id);
        s.record_input(id, pad);
    }
}

