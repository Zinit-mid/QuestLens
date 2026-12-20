use crate::pad::Pad;
use std::{mem::zeroed, ptr::null_mut};
use windows_sys::Win32::{Devices::HumanInterfaceDevice::*, Foundation::HANDLE, UI::Input::*};

struct Axis {
    usage: u16,
    caps: HIDP_VALUE_CAPS,
}

pub struct HidPad {
    data: Vec<usize>,
    axes: Vec<Axis>,
    last: Pad,
}

impl HidPad {
    pub unsafe fn open(handle: HANDLE) -> Option<Self> {
        let mut size = 0;
        if GetRawInputDeviceInfoW(handle, RIDI_PREPARSEDDATA, null_mut(), &mut size) == u32::MAX
            || size == 0 || size > 1 << 20
        {
            return None;
        }
        let mut data = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        let ptr = data.as_mut_ptr() as PHIDP_PREPARSED_DATA;
        if GetRawInputDeviceInfoW(handle, RIDI_PREPARSEDDATA, ptr as _, &mut size) == u32::MAX {
            return None;
        }
        let mut caps: HIDP_CAPS = zeroed();
        if HidP_GetCaps(ptr, &mut caps) != HIDP_STATUS_SUCCESS {
            return None;
        }
        let mut count = caps.NumberInputValueCaps;
        let mut values = vec![zeroed::<HIDP_VALUE_CAPS>(); count as usize];
        let mut axes = Vec::new();
        if count > 0 && HidP_GetValueCaps(HidP_Input, values.as_mut_ptr(), &mut count, ptr) == HIDP_STATUS_SUCCESS {
            for caps in values.into_iter().take(count as usize).filter(|c| c.UsagePage == 1 && c.IsAbsolute != 0) {
                let (min, max) = if caps.IsRange != 0 {
                    (caps.Anonymous.Range.UsageMin, caps.Anonymous.Range.UsageMax)
                } else {
                    let usage = caps.Anonymous.NotRange.Usage;
                    (usage, usage)
                };
                for usage in min.max(0x30)..=max.min(0x39) {
                    axes.push(Axis { usage, caps });
                }
            }
        }
        Some(Self { data, axes, last: Pad::default() })
    }

    pub fn report(&mut self, report: &[u8]) -> Option<Pad> {
        let ptr = self.data.as_mut_ptr() as PHIDP_PREPARSED_DATA;
        let mut found = false;
        let mut usages = [USAGE_AND_PAGE { Usage: 0, UsagePage: 0 }; 256];
        let mut count = usages.len() as u32;
        let status = unsafe { HidP_GetUsagesEx(HidP_Input, 0, usages.as_mut_ptr(), &mut count, ptr, report.as_ptr(), report.len() as u32) };
        if status == HIDP_STATUS_SUCCESS {
            found = true;
            self.last.down[..11].fill(false);
            self.last.extra_buttons.fill(false);
            for entry in &usages[..count as usize] {
                if entry.UsagePage != 9 { continue; }
                match entry.Usage {
                    1..=11 => self.last.down[usize::from(entry.Usage - 1)] = true,
                    12..=14 => self.last.extra_buttons[usize::from(entry.Usage - 12)] = true,
                    _ => {}
                }
            }
        }
        let has_rx = self.axes.iter().any(|a| a.usage == 0x33);
        for a in &self.axes {
            let cap = &a.caps;
            let mut raw = 0;
            let status = unsafe { HidP_GetUsageValue(HidP_Input, cap.UsagePage, cap.LinkCollection, a.usage, &mut raw, ptr, report.as_ptr(), report.len() as u32) };
            if status != HIDP_STATUS_SUCCESS { continue; }
            found = true;
            let value = signed(raw, cap.BitSize, cap.LogicalMin);
            let scaled = normalize(value, cap.LogicalMin, cap.LogicalMax);
            let slot = match a.usage {
                0x30 => Some(0),
                0x31 => Some(1),
                0x33 => Some(2),
                0x34 if has_rx => Some(3),
                0x32 if !has_rx => Some(2),
                0x35 if !has_rx => Some(3),
                _ => None,
            };
            if let Some(slot) = slot {
                self.last.sticks[slot] = scaled;
            } else {
                match a.usage {
                    0x32 if has_rx => self.last.triggers[0] = scaled,
                    0x35 if has_rx => self.last.triggers[1] = scaled,
                    0x39 => {
                        let direction = i64::from(value) - i64::from(cap.LogicalMin);
                        self.last.down[11..].copy_from_slice(&[
                            matches!(direction, 0 | 1 | 7),
                            matches!(direction, 1..=3),
                            matches!(direction, 3..=5),
                            matches!(direction, 5..=7),
                        ]);
                    }
                    _ => {}
                }
            }
        }
        found.then_some(self.last)
    }
}

fn signed(raw: u32, bits: u16, min: i32) -> i32 {
    if min < 0 && (1..32).contains(&bits) {
        let shift = 32 - bits;
        ((raw << shift) as i32) >> shift
    } else {
        raw as i32
    }
}

fn normalize(value: i32, min: i32, max: i32) -> u8 {
    let span = i64::from(max) - i64::from(min);
    if span <= 0 { return 0; }
    let offset = (i64::from(value) - i64::from(min)).clamp(0, span);
    ((offset * 255 + span / 2) / span) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_axis_and_center() {
        assert_eq!(signed(0xfff, 12, -2048), -1);
        assert_eq!(normalize(0, -2048, 2047), 128);
        assert_eq!(normalize(2047, -2048, 2047), 255);
    }
}
