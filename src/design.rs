use eframe::egui::*;
use crate::pad::Pad;

pub const BG: Color32 = Color32::from_rgb(14, 21, 31);
pub const SIDE: Color32 = Color32::from_rgb(19, 29, 41);
pub const CARD: Color32 = Color32::from_rgb(26, 38, 51);
const EDGE: Color32 = Color32::from_rgb(54, 72, 86);
pub const MINT: Color32 = Color32::from_rgb(132, 243, 207);
const SOFT: Color32 = Color32::from_rgb(168, 187, 202);
pub const PAGES: [&str; 6] = ["Tay cầm", "Hồ sơ nút", "HidHide", "Nhật ký", "Cập nhật", "Kiểm tra tay cầm"];

pub fn theme(ctx: &Context) {
    ctx.set_visuals(Visuals::dark());
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(12., 10.);
        s.spacing.button_padding = vec2(14., 7.);
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = CARD;
        s.visuals.extreme_bg_color = SIDE;
        s.visuals.faint_bg_color = SIDE;
        s.visuals.selection.bg_fill = Color32::from_rgb(31, 91, 81);
        s.visuals.selection.stroke = Stroke::new(1.0_f32, MINT);
        for (state, fill) in [
            (&mut s.visuals.widgets.inactive, Color32::from_rgb(40, 57, 71)),
            (&mut s.visuals.widgets.hovered, Color32::from_rgb(52, 76, 88)),
            (&mut s.visuals.widgets.active, Color32::from_rgb(36, 98, 87)),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.corner_radius = 8.into();
            state.bg_stroke = Stroke::new(1.0_f32, EDGE);
        }
        s.text_styles.insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(15.));
    });
}

pub fn card() -> Frame {
    Frame::new().fill(CARD).inner_margin(20).corner_radius(12).stroke(Stroke::new(1.0_f32, EDGE))
}

pub fn nav(ui: &mut Ui, active: &mut usize, compact: bool) {
    for (i, title) in PAGES.iter().enumerate() {
        let selected = *active == i;
        let width = if compact {
            ui.available_width() / ((PAGES.len()-i) as f32) - 3.
        } else {
            ui.available_width()
        };
        let title = if compact && i == 5 { "Kiểm tra" } else { *title };
        let text = RichText::new(title).size(if compact { 13. } else { 16. }).color(if selected { MINT } else { SOFT });
        let button = Button::new(text)
            .fill(if selected { Color32::from_rgb(29, 62, 64) } else { SIDE })
            .stroke(Stroke::NONE).corner_radius(7);
        if ui.add_sized([width, if compact { 32. } else { 41. }], button).clicked() {
            *active = i;
        }
    }
}

pub fn primary(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).strong().color(BG)).fill(MINT)
}

pub fn controller(ui: &mut Ui, pad: Option<&Pad>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 165.), Sense::hover());
    let painter = ui.painter_at(rect);
    let scale = (rect.width()/280.).min(1.4);
    let point = |x: f32, y: f32| rect.center() + vec2(x,y)*scale;
    let shell = Color32::from_rgb(43, 62, 78);
    let upper = [(-114.,24.),(-110.,2.),(-103.,-23.),(-94.,-41.),(-83.,-49.),(-68.,-52.),(-49.,-49.),(-34.,-46.),(0.,-46.)];
    let lower = [(-114.,24.),(-110.,46.),(-103.,54.),(-94.,56.),(-83.,53.),(-68.,37.),(-49.,21.),(-34.,23.),(0.,23.)];
    for side in [-1.0_f32, 1.0] {
        let mirror = |(x, y): (f32, f32)| point(x*side,y);
        for (top,bottom) in upper.windows(2).zip(lower.windows(2)) {
            painter.add(Shape::convex_polygon(vec![mirror(top[0]),mirror(top[1]),mirror(bottom[1]),mirror(bottom[0])],shell,Stroke::NONE));
        }
        for edge in [&upper, &lower] {
            painter.add(Shape::line(edge.iter().copied().map(mirror).collect(), Stroke::new(1.5*scale,EDGE)));
        }
    }
    painter.rect_filled(Rect::from_two_pos(point(-32.,-39.),point(32.,-9.)),6,SIDE);
    painter.line_segment([point(-23.,-39.),point(23.,-39.)],Stroke::new(2.3*scale,if pad.is_some(){MINT}else{SOFT}));
    let active = |i:usize| pad.is_some_and(|p|p.down[i]);
    for (x,y,i) in [(-73.,-29.,11),(-61.,-17.,12),(-73.,-5.,13),(-85.,-17.,14)] {
        painter.rect_filled(Rect::from_center_size(point(x,y),vec2(10.,10.)*scale),2,if active(i){MINT}else{SIDE});
    }
    for (x,y,i,glyph) in [(63.,-17.,0,"□"),(75.,-5.,1,"×"),(87.,-17.,2,"○"),(75.,-29.,3,"△")] {
        painter.circle(point(x,y),6.8*scale,if active(i){MINT}else{SIDE},Stroke::NONE);
        painter.text(point(x,y),Align2::CENTER_CENTER,glyph,FontId::proportional(10.*scale),if active(i){SIDE}else{SOFT});
    }
    for (i,x) in [(0,-37.),(2,37.)] {
        let center = point(x,9.);
        painter.circle(center,15.*scale,SIDE,Stroke::new(scale,EDGE));
        let motion = pad.map(|p|vec2(p.sticks[i] as f32/127.5 - 1.,p.sticks[i+1] as f32/127.5 - 1.)).unwrap_or_default();
        painter.circle(center+motion*5.*scale,9.*scale,shell,Stroke::new(scale,if pad.is_some(){MINT}else{SOFT}));
    }
}

pub fn icon() -> IconData {
    IconData { rgba: include_bytes!("../assets/taycam.rgba").to_vec(), width: 64, height: 64 }
}
