//! Offline installation of the fixed, signed DualShock HID filter package.
//! Only the HID class is needed for the physical DS4. Keep Xbox output visible.
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{self, Error},
    mem::{size_of, zeroed},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::*,
    Foundation::*,
    System::SystemInformation::GetWindowsDirectoryW,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
};

const PARTS: [(&str, &[u8]); 3] = [
    (
        "HidHide.inf",
        include_bytes!("../driver-package/HidHide.inf"),
    ),
    (
        "HidHide.sys",
        include_bytes!("../driver-package/HidHide.sys"),
    ),
    (
        "hidhide.cat",
        include_bytes!("../driver-package/hidhide.cat"),
    ),
];
const SWITCH: &str = "--cai-driver-hidhide";
fn wide(x: impl AsRef<OsStr>) -> Vec<u16> {
    x.as_ref().encode_wide().chain(Some(0)).collect()
}
fn check(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn request() -> io::Result<()> {
    let exe = wide(std::env::current_exe()?);
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            wide("runas").as_ptr(),
            exe.as_ptr(),
            wide(SWITCH).as_ptr(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err(Error::last_os_error());
    }
    Ok(())
}
struct Stage(PathBuf);
impl Stage {
    fn create() -> io::Result<Self> {
        let mut dir = vec![0u16; 32768];
        let n = unsafe { GetWindowsDirectoryW(dir.as_mut_ptr(), dir.len() as u32) } as usize;
        if n == 0 || n >= dir.len() {
            return Err(Error::last_os_error());
        }
        // Use an admin-owned parent and create_new semantics. Never reuse an existing directory.
        let root = PathBuf::from(OsString::from_wide(&dir[..n]));
        for i in 0..128 {
            let path = root.join(format!("TayCamViet-setup-{}-{i}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => {
                    let stage = Self(path);
                    for (name, data) in PARTS {
                        fs::write(stage.0.join(name), data)?
                    }
                    return Ok(stage);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(Error::other("Không tạo được thư mục cài đặt riêng."))
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        for (name, _) in PARTS {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
struct DevSet(HDEVINFO);
impl Drop for DevSet {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}
fn update(inf: &Path) -> io::Result<()> {
    let mut reboot = 0;
    let ok = unsafe {
        UpdateDriverForPlugAndPlayDevicesW(
            null_mut(),
            wide(r"ROOT\HidHide").as_ptr(),
            wide(inf).as_ptr(),
            0,
            &mut reboot,
        )
    };
    match check(ok) {
        Err(e) if e.raw_os_error() == Some(ERROR_NO_MORE_ITEMS as i32) => Ok(()),
        res => res,
    }
}
fn bind(inf: &Path) -> io::Result<()> {
    match update(inf) {
        Err(e) if e.raw_os_error() == Some(ERROR_NO_SUCH_DEVINST as i32) => {}
        res => return res,
    }
    unsafe {
        let handle = SetupDiCreateDeviceInfoList(&GUID_DEVCLASS_SYSTEM, null_mut());
        if handle == -1 {
            return Err(Error::last_os_error());
        }
        let set = DevSet(handle);
        let mut device: SP_DEVINFO_DATA = zeroed();
        device.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
        check(SetupDiCreateDeviceInfoW(
            set.0,
            wide(r"ROOT\HIDHIDE\0000").as_ptr(),
            &GUID_DEVCLASS_SYSTEM,
            null(),
            null_mut(),
            0,
            &mut device,
        ))?;
        let ids = wide("ROOT\\HidHide\0");
        check(SetupDiSetDeviceRegistryPropertyW(
            set.0,
            &mut device,
            SPDRP_HARDWAREID,
            ids.as_ptr().cast(),
            (ids.len() * 2) as u32,
        ))?;
        check(SetupDiCallClassInstaller(
            DIF_REGISTERDEVICE,
            set.0,
            &mut device,
        ))?;
        if let Err(e) = update(inf) {
            SetupDiCallClassInstaller(DIF_REMOVE, set.0, &device);
            return Err(e);
        }
    }
    Ok(())
}
fn filters() -> io::Result<Vec<u16>> {
    unsafe {
        let mut n = 0;
        let mut ty = 0;
        let rc = SetupDiGetClassRegistryPropertyW(
            &GUID_DEVCLASS_HIDCLASS,
            SPCRP_UPPERFILTERS,
            &mut ty,
            null_mut(),
            0,
            &mut n,
            null(),
            null(),
        );
        if rc == 0 {
            let e = Error::last_os_error();
            match e.raw_os_error() {
                Some(2 | 13) => return Ok(vec![]),
                Some(122) => {}
                _ => return Err(e),
            }
        }
        if n == 0 {
            return Ok(vec![]);
        }
        if n % 2 != 0 || n > 1024 * 1024 {
            return Err(Error::other("Danh sách bộ lọc không hợp lệ."));
        }
        let mut v = vec![0u16; n as usize / 2];
        check(SetupDiGetClassRegistryPropertyW(
            &GUID_DEVCLASS_HIDCLASS,
            SPCRP_UPPERFILTERS,
            &mut ty,
            v.as_mut_ptr().cast(),
            n,
            &mut n,
            null(),
            null(),
        ))?;
        if ty != 7 || n % 2 != 0 {
            return Err(Error::other("Sai định dạng danh sách bộ lọc."));
        }
        v.truncate(n as usize / 2);
        Ok(v)
    }
}
fn contains_filter(v: &[u16]) -> bool {
    v.split(|&c| c == 0)
        .any(|s| String::from_utf16_lossy(s).eq_ignore_ascii_case("HidHide"))
}
pub fn filter_attached() -> io::Result<bool> {
    Ok(contains_filter(&filters()?))
}
fn add_filter(old: &[u16]) -> Option<Vec<u16>> {
    if contains_filter(old) {
        return None;
    }
    let mut new = wide("HidHide");
    for item in old.split(|&c| c == 0).filter(|s| !s.is_empty()) {
        new.extend(item);
        new.push(0);
    }
    new.push(0);
    Some(new)
}
fn install() -> io::Result<()> {
    let stage = Stage::create()?;
    bind(&stage.0.join("HidHide.inf"))?;
    // Resolve the control device before registering a filter on the HID class.
    crate::hidhide::driver_ready().map_err(|e| Error::other(format!("Driver chưa sẵn sàng ({e}). Đóng công cụ HidHide khác hoặc khởi động lại, rồi bấm cài lại.")))?;
    if let Some(new) = add_filter(&filters()?) {
        unsafe {
            check(SetupDiSetClassRegistryPropertyW(
                &GUID_DEVCLASS_HIDCLASS,
                SPCRP_UPPERFILTERS,
                new.as_ptr().cast(),
                (new.len() * 2) as u32,
                null(),
                null(),
            ))?
        }
    }
    if !filter_attached()? {
        return Err(Error::other("Windows chưa đăng ký bộ lọc HidHide."));
    }
    Ok(())
}
pub fn handle_command() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(OsStr::new(SWITCH)) {
        return false;
    }
    let (msg,icon)=match install(){Ok(())=>("Đã đăng ký driver HidHide. Hãy khởi động lại Windows rồi mở Tay Cầm Việt.".to_string(),MB_ICONINFORMATION),Err(e)=>(format!("Cài HidHide chưa hoàn tất. Lỗi Windows: {e}.\nXem chi tiết trong %WINDIR%\\INF\\setupapi.dev.log."),MB_ICONERROR)};
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(msg).as_ptr(),
            wide("Tay Cầm Việt · HidHide").as_ptr(),
            MB_OK | icon,
        );
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_filter_order() {
        let old = wide("One\0Two\0");
        let new = add_filter(&old).unwrap();
        assert_eq!(new, wide("HidHide\0One\0Two\0"));
        assert!(add_filter(&new).is_none());
        assert_eq!(add_filter(&[]).unwrap(), wide("HidHide\0"));
    }
    #[test]
    fn embeds_signed_package() {
        assert_eq!(&PARTS[1].1[..2], b"MZ");
        assert!(PARTS.iter().all(|(_, data)| data.len() > 1000));
    }
}
