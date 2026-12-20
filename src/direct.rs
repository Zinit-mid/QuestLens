use std::{
    fs::{File, OpenOptions},
    io::{self, Error},
    mem::zeroed,
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr::null_mut,
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::DeviceAndDriverInstallation::*,
        Foundation::*,
        Storage::FileSystem::{ReadFile, FILE_FLAG_OVERLAPPED},
        System::{
            Threading::{CreateEventW, ResetEvent},
            IO::*,
        },
    },
};
pub const KEY: usize = usize::MAX;
const HID: GUID = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);
pub fn model(path: &str) -> Option<&'static str> {
    let p = path.to_ascii_uppercase();
    let hw = p.split('#').nth(1)?;
    if !(hw.contains("_VID&0002054C_PID&") || hw.contains("VID_054C&PID_")) {
        return None;
    }
    let bt = hw.contains("_VID&");
    if hw.contains("PID&09CC") || hw.contains("PID_09CC") {
        Some(if bt {
            "DualShock 4 đời 2 · Bluetooth"
        } else {
            "DualShock 4 đời 2 · USB"
        })
    } else if hw.contains("PID&05C4") || hw.contains("PID_05C4") {
        Some(if bt {
            "DualShock 4 đời 1 · Bluetooth"
        } else {
            "DualShock 4 đời 1 · USB"
        })
    } else {
        None
    }
}
pub fn scan() -> Result<Vec<(String, &'static str)>, String> {
    unsafe {
        for _ in 0..3 {
            let mut n = 0;
            let r = CM_Get_Device_Interface_List_SizeW(&mut n, &HID, std::ptr::null(), 0);
            if r != 0 {
                return Err(format!("Lỗi quét thiết bị Windows ({r})."));
            }
            let mut data = vec![0u16; n as usize];
            let r = CM_Get_Device_Interface_ListW(&HID, std::ptr::null(), data.as_mut_ptr(), n, 0);
            if r == CR_BUFFER_SMALL {
                continue;
            }
            if r != 0 {
                return Err(format!("Lỗi danh sách HID ({r})."));
            }
            return Ok(data
                .split(|&v| v == 0)
                .filter_map(|s| {
                    let p = String::from_utf16(s).ok()?;
                    let name = model(&p)?;
                    Some((p, name))
                })
                .collect());
        }
        Err("Danh sách thiết bị đang thay đổi.".into())
    }
}
pub struct Reader {
    file: File,
    event: OwnedHandle,
    overlap: Box<OVERLAPPED>,
    buf: Box<[u8; 1024]>,
    pending: bool,
}
impl Reader {
    pub fn open(path: &str) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .share_mode(3)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(path)?;
        let e = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if e.is_null() {
            return Err(Error::last_os_error());
        }
        let mut me = Self {
            file,
            event: unsafe { OwnedHandle::from_raw_handle(e) },
            overlap: Box::new(unsafe { zeroed() }),
            buf: Box::new([0; 1024]),
            pending: false,
        };
        me.arm()?;
        Ok(me)
    }
    pub fn event(&self) -> HANDLE {
        self.event.as_raw_handle()
    }
    fn arm(&mut self) -> io::Result<()> {
        unsafe {
            ResetEvent(self.event());
            *self.overlap = zeroed();
            self.overlap.hEvent = self.event();
            let r = ReadFile(
                self.file.as_raw_handle(),
                self.buf.as_mut_ptr(),
                1024,
                null_mut(),
                &mut *self.overlap,
            );
            if r == 0 {
                let e = Error::last_os_error();
                if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                    return Err(e);
                }
            }
            self.pending = true;
            Ok(())
        }
    }
    pub fn report(&mut self) -> io::Result<Option<crate::pad::Pad>> {
        let mut n = 0;
        let r =
            unsafe { GetOverlappedResult(self.file.as_raw_handle(), &*self.overlap, &mut n, 0) };
        if r == 0 {
            return Err(Error::last_os_error());
        }
        self.pending = false;
        let p = crate::pad::decode(&self.buf[..n as usize]);
        self.arm()?;
        Ok(p)
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        if self.pending {
            unsafe {
                CancelIoEx(self.file.as_raw_handle(), &*self.overlap);
                let mut n = 0;
                GetOverlappedResult(self.file.as_raw_handle(), &*self.overlap, &mut n, 1);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bluetooth_ids() {
        assert_eq!(
            model(r"\\?\HID#{00001124}_VID&0002054c_PID&09cc#x"),
            Some("DualShock 4 đời 2 · Bluetooth")
        );
        assert!(model(r"\\?\HID#VID_045E&PID_028E#x").is_none());
    }
    #[test]
    fn native_scan() {
        let devices = scan().unwrap();
        for (path, name) in devices {
            println!("{}: {:?}", name, Reader::open(&path).map(|_| "HID mở được"));
        }
    }
}
