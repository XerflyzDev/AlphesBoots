use std::ptr::null_mut;

use windows::core::Error;
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO,
};

const ICON_SIZE: i32 = 32;
const ICON_USIZE: usize = ICON_SIZE as usize;

/// Brand palette (Carbon Black + Graphite Navy + Steel Gray + Soft White + Electric Cyan).
const CARBON_BLACK: (f32, f32, f32) = (13.0, 13.0, 13.0); // #0D0D0D
const GRAPHITE_NAVY: (f32, f32, f32) = (28.0, 38.0, 51.0); // #1C2633
const IDLE_BORDER: (f32, f32, f32) = (52.0, 68.0, 88.0); // Lifted Graphite Navy hairline
const STEEL_GRAY: (f32, f32, f32) = (122.0, 122.0, 122.0); // #7A7A7A
const SOFT_WHITE: (f32, f32, f32) = (245.0, 245.0, 245.0); // #F5F5F5
const ELECTRIC_CYAN: (f32, f32, f32) = (80.0, 235.0, 255.0); // #50EBFF
const CYAN_CORE_GLINT: (f32, f32, f32) = (196.0, 248.0, 255.0); // Energized cyan highlight

#[derive(Clone, Copy, PartialEq, Eq)]
enum CellKind {
    Empty,
    /// Primary blocks of the asymmetric 4x4 modular pixel-block mark.
    Primary,
    /// Inner structural bridge cells (illuminated bright cyan when active).
    Core,
    /// Detached bottom-right telemetry/accent pixel of the modular mark.
    Accent,
    /// Subtle Graphite Navy substrate tile anchoring the geometric matrix.
    Substrate,
}

/// Asymmetric 4x4 modular pixel-block brand mark (aligned on exact 4x4 px cells
/// over [8..24] so 32x32 downscales to exact 2x2 px blocks at 16x16 taskbar DPI).
const PIXEL_MARK_GRID: [[CellKind; 4]; 4] = [
    [CellKind::Empty, CellKind::Primary, CellKind::Primary, CellKind::Empty],
    [CellKind::Primary, CellKind::Core, CellKind::Empty, CellKind::Empty],
    [CellKind::Empty, CellKind::Core, CellKind::Substrate, CellKind::Empty],
    [CellKind::Primary, CellKind::Empty, CellKind::Empty, CellKind::Accent],
];

/// Programmatically generated native Win32 tray icons (zero external asset
/// dependencies, crisp at 16x16–32x32 on both light and dark Windows 11 taskbars).
pub struct TrayIcons {
    pub idle: HICON,
    pub active: HICON,
}

impl TrayIcons {
    pub fn create() -> Result<Self, Error> {
        let idle = create_badge_icon(false)?;
        let active = match create_badge_icon(true) {
            Ok(icon) => icon,
            Err(err) => {
                unsafe {
                    let _ = DestroyIcon(idle);
                }
                return Err(err);
            }
        };
        Ok(Self { idle, active })
    }
}

impl Drop for TrayIcons {
    fn drop(&mut self) {
        unsafe {
            if !self.idle.is_invalid() {
                let _ = DestroyIcon(self.idle);
            }
            if !self.active.is_invalid() {
                let _ = DestroyIcon(self.active);
            }
        }
    }
}

/// Renders the 32x32 top-down premultiplied BGRA pixel buffer for the Win32 tray badge:
/// - **Idle**: Carbon Black (`#0D0D0D`) rounded-square badge with subtle Graphite Navy
///   border and substrate tile (`#1C2633`), crisp modular pixel-block mark in Soft White
///   (`#F5F5F5`) + Steel Gray (`#7A7A7A`) accent tile.
/// - **Boost Active**: Same modular pixel-block mark illuminated in vivid Electric Cyan
///   (`#50EBFF`) with a bright Electric Cyan perimeter frame and subtle inner glow on
///   Carbon Black (`#0D0D0D`) for instant Idle vs Active recognition at 16x16 scale.
fn render_badge_pixels(active: bool) -> Vec<u8> {
    let mut pixels = vec![0u8; ICON_USIZE * ICON_USIZE * 4];

    let border_color = if active { ELECTRIC_CYAN } else { IDLE_BORDER };
    let border_width = if active { 2.2 } else { 1.6 };

    for y in 0..ICON_USIZE {
        for x in 0..ICON_USIZE {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            // Sharp technical rounded-square badge: [1..31, 1..31], radius 5.0
            let sdf = rounded_box_sdf(fx - 16.0, fy - 16.0, 14.5, 14.5, 5.0);
            let badge_alpha = clamp01(0.5 - sdf);
            if badge_alpha <= 0.0 {
                continue;
            }

            let mut rgb = CARBON_BLACK;

            // Subtle radial Electric Cyan ambient lift inside the active badge
            if active && sdf < -border_width {
                let dx = fx - 16.0;
                let dy = fy - 16.0;
                let dist = (dx * dx + dy * dy).sqrt();
                let glow = clamp01(1.0 - dist / 14.0) * 0.22;
                rgb = lerp_rgb(rgb, ELECTRIC_CYAN, glow);
            }

            // Crisp modular 4x4 pixel-block mark on exact even-aligned bounds [8..24)
            // (4x4 px per cell -> exact 2x2 px blocks when Windows renders at 16x16)
            if (8..24).contains(&x) && (8..24).contains(&y) {
                let gx = (x - 8) / 4;
                let gy = (y - 8) / 4;
                match PIXEL_MARK_GRID[gy][gx] {
                    CellKind::Empty => {}
                    CellKind::Primary => {
                        rgb = if active { ELECTRIC_CYAN } else { SOFT_WHITE };
                    }
                    CellKind::Core => {
                        rgb = if active { CYAN_CORE_GLINT } else { SOFT_WHITE };
                    }
                    CellKind::Accent => {
                        rgb = if active { ELECTRIC_CYAN } else { STEEL_GRAY };
                    }
                    CellKind::Substrate => {
                        rgb = GRAPHITE_NAVY;
                    }
                }
            }

            // Perimeter border band (rendered cleanly around the badge edge)
            if sdf > -border_width {
                let border_mix = clamp01((sdf + border_width) / 1.0);
                rgb = lerp_rgb(rgb, border_color, border_mix);
            }

            let idx = (y * ICON_USIZE + x) * 4;
            let a = (badge_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            let premul = a as f32 / 255.0;
            // Windows 32-bit DIBSection expects BGRA
            pixels[idx] = (rgb.2 * premul).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = (rgb.1 * premul).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = (rgb.0 * premul).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = a;
        }
    }

    pixels
}

fn create_badge_icon(active: bool) -> Result<HICON, Error> {
    let pixels = render_badge_pixels(active);

    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ICON_SIZE,
                biHeight: -ICON_SIZE, // Top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = null_mut();
        let hbm_color: HBITMAP = CreateDIBSection(
            None,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        )?;

        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(hbm_color.0));
            return Err(Error::from_win32());
        }

        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());

        // 1-bit monochrome AND mask (all zeros because alpha channel handles transparency)
        let mask_bytes = vec![0u8; (ICON_USIZE / 8) * ICON_USIZE];
        let hbm_mask: HBITMAP = CreateBitmap(
            ICON_SIZE,
            ICON_SIZE,
            1,
            1,
            Some(mask_bytes.as_ptr() as *const core::ffi::c_void),
        );
        if hbm_mask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(hbm_color.0));
            return Err(Error::from_win32());
        }

        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };

        let icon_result = CreateIconIndirect(&icon_info);
        let _ = DeleteObject(HGDIOBJ(hbm_color.0));
        let _ = DeleteObject(HGDIOBJ(hbm_mask.0));

        icon_result
    }
}

fn rounded_box_sdf(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let out_x = qx.max(0.0);
    let out_y = qy.max(0.0);
    (out_x * out_x + out_y * out_y).sqrt() + qx.max(qy).min(0.0) - r
}

#[inline]
fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp_rgb(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t), lerp(a.2, b.2, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel_rgba(pixels: &[u8], x: usize, y: usize) -> (u8, u8, u8, u8) {
        let idx = (y * ICON_USIZE + x) * 4;
        // Buffer stores BGRA
        (pixels[idx + 2], pixels[idx + 1], pixels[idx], pixels[idx + 3])
    }

    #[test]
    fn creates_valid_distinct_idle_and_active_icons() {
        let icons = TrayIcons::create().expect("create programmatic HICONs");
        assert!(!icons.idle.is_invalid());
        assert!(!icons.active.is_invalid());
        assert_ne!(icons.idle, icons.active);
    }

    #[test]
    fn pixel_block_palette_matches_carbon_navy_white_and_electric_cyan() {
        let idle = render_badge_pixels(false);
        let active = render_badge_pixels(true);

        // Corner outside rounded badge is fully transparent
        assert_eq!(pixel_rgba(&idle, 0, 0).3, 0);
        assert_eq!(pixel_rgba(&active, 0, 0).3, 0);

        // Carbon Black (#0D0D0D) background cell at grid (0,0) -> px (9, 9)
        assert_eq!(pixel_rgba(&idle, 9, 9), (13, 13, 13, 255));

        // Primary modular mark cell at grid (1,0) -> px (13, 9):
        // Soft White (#F5F5F5) when Idle, Electric Cyan (#50EBFF) when Boost Active
        assert_eq!(pixel_rgba(&idle, 13, 9), (245, 245, 245, 255));
        assert_eq!(pixel_rgba(&active, 13, 9), (80, 235, 255, 255));

        // Subtle Graphite Navy (#1C2633) substrate tile at grid (2,2) -> px (17, 17)
        assert_eq!(pixel_rgba(&idle, 17, 17), (28, 38, 51, 255));

        // Detached bottom-right accent tile at grid (3,3) -> px (21, 21):
        // Steel Gray (#7A7A7A) when Idle, Electric Cyan (#50EBFF) when Active
        assert_eq!(pixel_rgba(&idle, 21, 21), (122, 122, 122, 255));
        assert_eq!(pixel_rgba(&active, 21, 21), (80, 235, 255, 255));

        // Active top perimeter edge at (16, 2) glows Electric Cyan (#50EBFF)
        assert_eq!(pixel_rgba(&active, 16, 2), (80, 235, 255, 255));
    }
}
