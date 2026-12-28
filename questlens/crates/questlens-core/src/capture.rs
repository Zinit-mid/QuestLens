use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};
use windows::{
    core::Interface,
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
};

pub fn png(region: [f64; 4]) -> Result<Vec<u8>, String> {
    let (rgb, w, h) = unsafe { read(region) }.map_err(|e| format!("DXGI • {e}"))?;
    encode(&rgb, w, h)
}
pub struct Frame(Vec<u8>, u32, u32);
impl Frame {
    pub fn freeze() -> Result<Self, String> {
        let (data, w, h) = unsafe { read([0., 0., 1., 1.]) }.map_err(|e| format!("DXGI • {e}"))?;
        Ok(Self(data, w, h))
    }
    pub fn background(&self) -> Result<Vec<u8>, String> {
        encode(&self.0, self.1, self.2)
    }
    pub fn crop(&self, r: [f64; 4]) -> Result<Vec<u8>, String> {
        let [x, y, right, bottom] = super::crop(r, self.1, self.2)?;
        let mut data = Vec::new();
        for row in y..bottom {
            let start = (row * self.1 + x) as usize * 3;
            data.extend_from_slice(&self.0[start..start + 3 * (right - x) as usize]);
        }
        encode(&data, right - x, bottom - y)
    }
}
fn encode(rgb: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    if rgb.iter().all(|&x| x <= 2) {
        return Err("Ảnh đen. Chuyển game sang cửa sổ không viền rồi chụp lại.".into());
    }
    let mut data = Vec::new();
    PngEncoder::new(&mut data)
        .write_image(rgb, w, h, ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(data)
}

/// Downscale oversized PNG screenshots (e.g. 2K/4K) to `max_dim` on the longest side
/// so mobile/background AI uploads stay fast and within provider payload limits.
pub fn downscale_png(png_bytes: &[u8], max_dim: u32) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    if img.width() <= max_dim && img.height() <= max_dim {
        return Ok(png_bytes.to_vec());
    }
    let resized = img
        .resize(max_dim, max_dim, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(
            resized.as_raw(),
            resized.width(),
            resized.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|e| e.to_string())?;
    Ok(if out.len() < png_bytes.len() {
        out
    } else {
        png_bytes.to_vec()
    })
}
// The primary monitor starts at desktop coordinate (0,0). No persistent GPU objects.
unsafe fn read(region: [f64; 4]) -> Result<(Vec<u8>, u32, u32), Box<dyn std::error::Error>> {
    let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
    for a in 0..16 {
        let Ok(adapter) = factory.EnumAdapters1(a) else {
            break;
        };
        for i in 0..32 {
            let Ok(out) = adapter.EnumOutputs(i) else {
                break;
            };
            let desc = out.GetDesc()?;
            if !desc.AttachedToDesktop.as_bool()
                || desc.DesktopCoordinates.left != 0
                || desc.DesktopCoordinates.top != 0
            {
                continue;
            }
            if desc.Rotation != DXGI_MODE_ROTATION_IDENTITY {
                return Err("Cần màn hình ngang chưa xoay".into());
            }
            let mut device = None;
            let mut ctx = None;
            D3D11CreateDevice(
                &adapter.cast::<IDXGIAdapter>()?,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )?;
            let dev = device.ok_or("Thiếu D3D11")?;
            let ctx = ctx.ok_or("Thiếu context")?;
            let dup = out.cast::<IDXGIOutput1>()?.DuplicateOutput(&dev)?;
            let mut resource = None;
            dup.AcquireNextFrame(1200, &mut DXGI_OUTDUPL_FRAME_INFO::default(), &mut resource)?;
            let texture: ID3D11Texture2D = resource.ok_or("Thiếu khung hình")?.cast()?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut d);
            if d.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
                return Err("Định dạng điểm ảnh chưa hỗ trợ".into());
            }
            let [left, top, right, bottom] = super::crop(region, d.Width, d.Height)?;
            let (w, h) = (right - left, bottom - top);
            let mut stage = None;
            d.Width = w;
            d.Height = h;
            d.Usage = D3D11_USAGE_STAGING;
            d.BindFlags = 0;
            d.MiscFlags = 0;
            d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            dev.CreateTexture2D(&d, None, Some(&mut stage))?;
            let stage = stage.ok_or("Không cấp được vùng nhớ")?;
            ctx.CopySubresourceRegion(
                &stage,
                0,
                0,
                0,
                0,
                &texture,
                0,
                Some(&D3D11_BOX {
                    left,
                    top,
                    right,
                    bottom,
                    front: 0,
                    back: 1,
                }),
            );
            dup.ReleaseFrame()?;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(&stage, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let mut rgb = Vec::with_capacity((w * h * 3) as usize);
            for y in 0..h {
                let row = std::slice::from_raw_parts(
                    (mapped.pData as *const u8).add(y as usize * mapped.RowPitch as usize),
                    w as usize * 4,
                );
                for px in row.chunks_exact(4) {
                    rgb.extend_from_slice(&[px[2], px[1], px[0]])
                }
            }
            ctx.Unmap(&stage, 0);
            return Ok((rgb, w, h));
        }
    }
    Err("Không tìm thấy màn hình chính".into())
}

#[cfg(test)]
#[test]
fn frozen_selection_matches_pixels() {
    let mut rgb = vec![0; 8 * 8 * 3];
    for y in 4..8 {
        for x in 0..4 {
            rgb[(8 * y + x) * 3] = 255
        }
    }
    let frame = Frame(rgb, 8, 8);
    let png = frame.crop([0., 0.5, 0.5, 0.5]).unwrap();
    let pixels = image::load_from_memory(&png).unwrap().to_rgb8();
    assert_eq!(pixels.dimensions(), (4, 4));
    assert!(pixels.pixels().all(|p| p.0 == [255, 0, 0]));
    assert!(frame.crop([0.5, 0., 0.5, 0.5]).is_err());
}
