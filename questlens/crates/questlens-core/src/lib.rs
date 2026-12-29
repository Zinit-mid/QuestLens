#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Home,
    ModGame,
    Controller,
    Steam,
    Web,
    Settings,
}
impl Page {
    pub fn from_menu(id: &str) -> Option<Self> {
        match id {
            "home" => Some(Self::Home),
            "modgame" => Some(Self::ModGame),
            "controller" => Some(Self::Controller),
            "steam" => Some(Self::Steam),
            "web" => Some(Self::Web),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
}
#[test]
fn routes() {
    assert_eq!(Page::from_menu("steam"), Some(Page::Steam));
    assert_eq!(Page::from_menu("web"), Some(Page::Web));
    assert_eq!(Page::from_menu("modgame"), Some(Page::ModGame));
    assert_eq!(Page::from_menu("controller"), Some(Page::Controller));
    assert_eq!(Page::from_menu("exit"), None);
}
#[cfg(windows)]
pub mod capture;

pub fn crop([x, y, w, h]: [f64; 4], width: u32, height: u32) -> Result<[u32; 4], String> {
    if [x, y, w, h].iter().any(|v| !v.is_finite() || *v < 0.0)
        || x + w > 1.000001
        || y + h > 1.000001
    {
        return Err("Vùng chọn nằm ngoài màn hình".into());
    }
    let [l, t, r, b] = [
        (x * width as f64) as u32,
        (y * height as f64) as u32,
        (((x + w) * width as f64).round() as u32).min(width),
        (((y + h) * height as f64).round() as u32).min(height),
    ];
    if r < l + 4 || b < t + 4 {
        return Err("Vùng chọn quá nhỏ".into());
    }
    Ok([l, t, r, b])
}
pub fn edge(down: [bool; 15], mask: u16, held: &mut bool) -> bool {
    let bits = down
        .iter()
        .enumerate()
        .fold(0u16, |bits, (i, v)| bits | ((*v as u16) << i));
    let hit = mask != 0 && bits & mask == mask;
    let fire = hit && !*held;
    *held = hit;
    fire
}
#[test]
fn crop_bounds() {
    assert_eq!(
        crop([0.25, 0.0, 0.75, 0.5], 1920, 1080).unwrap(),
        [480, 0, 1920, 540]
    );
    assert!(crop([0.9, 0., 0.3, 0.1], 100, 100).is_err());
    assert!(crop([0.; 4], 100, 100).is_err());
}
#[test]
fn once_per_press() {
    let mut held = false;
    let mut d = [false; 15];
    for i in 4..7 {
        d[i] = true
    }
    assert!(edge(d, 112, &mut held));
    assert!(!edge(d, 112, &mut held));
    assert!(!edge([false; 15], 112, &mut held));
    assert!(edge(d, 112, &mut held));
    assert!(!edge(d, 0, &mut held));
}

pub fn valid<const N: usize>(m: [u16; N]) -> bool {
    m.iter().enumerate().all(|(i, &a)| {
        a == 0
            || (a < 32768
                && a.count_ones() >= 2
                && m.iter()
                    .skip(i + 1)
                    .all(|&b| b == 0 || (a & b != a && a & b != b)))
    })
}
#[cfg(test)]
mod tests {
    #[test]
    fn combos() {
        assert!(super::valid([112, 0, 176]));
        assert!(super::valid([112, 0, 176, 272]));
        assert!(!super::valid([112, 48, 0]));
        assert!(!super::valid([1, 2, 3, 0]));
    }
}
