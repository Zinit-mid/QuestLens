use crate::design;
use crate::engine::Shared;
use crate::pad::{Pad, INPUTS};
use eframe::egui::{self, RichText};

const EXTRA: [&str; 3] = ["L2", "R2", "Nhấn bàn rê"];
const BUTTONS: usize = INPUTS.len() + EXTRA.len();

#[derive(Clone, Copy, Default)]
struct ButtonCheck {
    presses: u32,
    released: bool,
}

#[derive(Clone)]
pub struct Session {
    pub device: usize,
    last: Pad,
    checks: [ButtonCheck; BUTTONS],
    min: [u8; 6],
    max: [u8; 6],
}

fn buttons(pad: Pad) -> [bool; BUTTONS] {
    let mut all = [false; BUTTONS];
    all[..INPUTS.len()].copy_from_slice(&pad.down);
    all[INPUTS.len()..].copy_from_slice(&pad.extra_buttons);
    all
}

fn axes(pad: Pad) -> [u8; 6] {
    let [lx, ly, rx, ry] = pad.sticks;
    let [l2, r2] = pad.triggers;
    [lx, ly, rx, ry, l2, r2]
}

impl Session {
    fn new(device: usize, first: Pad) -> Self {
        Self {
            device,
            last: first,
            checks: [ButtonCheck::default(); BUTTONS],
            min: axes(first),
            max: axes(first),
        }
    }

    pub fn sample(&mut self, next: Pad) {
        for ((check, was_down), down) in self.checks.iter_mut().zip(buttons(self.last)).zip(buttons(next)) {
            if down && !was_down {
                check.presses = check.presses.saturating_add(1);
            } else if !down && was_down && check.presses > 0 {
                check.released = true;
            }
        }
        for (i, value) in axes(next).into_iter().enumerate() {
            self.min[i] = self.min[i].min(value);
            self.max[i] = self.max[i].max(value);
        }
        self.last = next;
    }
}

pub fn show(ui: &mut egui::Ui, shared: &Shared) {
    let (selected, devices, snapshot) = {
        let mut state = shared.lock().unwrap();
        let devices: Vec<_> = state.devices.iter()
            .map(|(&id, (name, _, _))| (id, name.clone())).collect();
        let selected = state.test_device.filter(|id| state.devices.contains_key(id))
            .or_else(|| state.selected.filter(|id| state.devices.contains_key(id)))
            .or_else(|| devices.first().map(|(id, _)| *id));
        state.test_device = selected;
        if state.test.is_none() {
            state.test = selected.and_then(|id| state.devices.get(&id)
                .filter(|(_, _, ready)| *ready).map(|(_, pad, _)| Session::new(id, *pad)));
        }
        (selected, devices, state.test.clone())
    };
    if devices.is_empty() {
        ui.label("Kết nối tay cầm qua USB hoặc Bluetooth để kiểm tra.");
        return;
    }

    let mut chosen = selected;
    let mut reset = false;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("test_device")
            .selected_text(devices.iter().find(|(id, _)| Some(*id) == selected)
                .map(|(_, name)| name.as_str()).unwrap_or("Chọn tay cầm"))
            .show_ui(ui, |ui| {
                for (id, name) in &devices {
                    ui.selectable_value(&mut chosen, Some(*id), name);
                }
            });
        reset = ui.button("Đặt lại kết quả").clicked();
    });
    if chosen != selected || reset {
        let mut state = shared.lock().unwrap();
        state.test_device = chosen;
        state.test = chosen.and_then(|id| state.devices.get(&id)
            .filter(|(_, _, ready)| *ready).map(|(_, pad, _)| Session::new(id, *pad)));
        return;
    }
    let Some(test) = snapshot else {
        ui.label("Đang chờ tín hiệu. Hãy bấm một nút trên tay cầm.");
        return;
    };

    let name = devices.iter().find(|(id, _)| *id == test.device).map(|(_, name)| name.as_str()).unwrap_or("");
    let native = crate::engine::is_xinput(test.device);
    let supported = |index: usize| !native || !matches!(index, 10 | 17);
    let passed = test.checks.iter().enumerate().filter(|(i, check)| supported(*i) && check.released).count();
    let total = if native { BUTTONS - 2 } else { BUTTONS };
    ui.label(RichText::new(format!("{passed}/{total} nút đã nhận cả bấm và nhả")).strong());
    ui.label("Bấm nhẹ rồi bấm bình thường từng nút và nhả ra. Nút số báo bật/tắt, không đo lực bấm.");
    design::controller(ui, Some(&test.last));
    egui::Grid::new("checked_buttons").striped(true).show(ui, |ui| {
        ui.strong("Nút"); ui.strong("Tín hiệu"); ui.strong("Số lần bấm"); ui.end_row();
        for (index, (check, down)) in test.checks.into_iter().zip(buttons(test.last)).enumerate() {
            if !supported(index) { continue; }
            ui.label(crate::pad::input_name(name, index));
            if down {
                ui.colored_label(design::MINT, "Đang giữ");
            } else if check.released {
                ui.colored_label(design::MINT, "Đã nhận bấm và nhả");
            } else {
                ui.label("Chưa kiểm tra");
            }
            ui.label(check.presses.to_string());
            ui.end_row();
        }
    });

    ui.separator();
    ui.heading("Cò và cần analog");
    ui.label("Bóp từ từ L2/R2, xoay hết vòng hai cần rồi thả tay để xem độ lệch so với tâm 128.");
    egui::Grid::new("analog_ranges").striped(true).show(ui, |ui| {
        ui.strong("Trục"); ui.strong("Hiện tại"); ui.strong("Thấp – cao"); ui.end_row();
        for (i, label) in ["Cần trái X", "Cần trái Y", "Cần phải X", "Cần phải Y", "L2", "R2"].into_iter().enumerate() {
            let value = axes(test.last)[i];
            ui.label(label);
            ui.label(if i < 4 { format!("{value}/255 ({:+})", i16::from(value) - 128) }
                else { format!("{value}/255 ({}%)", u16::from(value) * 100 / 255) });
            ui.label(format!("{} – {}", test.min[i], test.max[i]));
            ui.end_row();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_short_press_release_and_analog_range() {
        let neutral = Pad::default();
        let mut session = Session::new(1, neutral);
        let mut pressed = neutral;
        pressed.down[1] = true;
        pressed.extra_buttons[2] = true;
        pressed.triggers[0] = 223;
        pressed.sticks[0] = 5;
        session.sample(pressed);
        session.sample(pressed);
        session.sample(neutral);
        assert!(session.checks[1].released);
        assert_eq!(session.checks[1].presses, 1);
        assert!(session.checks[17].released);
        assert_eq!((session.min[0], session.max[4]), (5, 223));
        assert!(!session.checks[0].released);
    }
}
