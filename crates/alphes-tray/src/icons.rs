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

/// Official AlphesBoots "Concept 05 — Prism Grid Core" brand palette.
const CARBON_BLACK: (f32, f32, f32) = (13.0, 13.0, 13.0); // #0D0D0D
const ACTIVE_BG_TOP: (f32, f32, f32) = (19.0, 51.0, 61.0); // #13333D
const IDLE_BORDER: (f32, f32, f32) = (38.0, 51.0, 69.0); // #263345 (subtle Graphite Navy edge)
const GRAPHITE_NAVY: (f32, f32, f32) = (28.0, 38.0, 51.0); // #1C2633
const ACTIVE_CHAMBER: (f32, f32, f32) = (16.0, 38.0, 45.0); // #10262D
const STEEL_GRAY: (f32, f32, f32) = (122.0, 122.0, 122.0); // #7A7A7A
const SOFT_WHITE: (f32, f32, f32) = (245.0, 245.0, 245.0); // #F5F5F5
const ELECTRIC_CYAN: (f32, f32, f32) = (80.0, 235.0, 255.0); // #50EBFF

/// Programmatically generated native Win32 tray icons (zero external asset
/// dependencies, 4x4 supersampled directly from the Concept 05 — Prism Grid Core
/// 64x64 vector geometry for crisp 32x32 and 16x16 Windows 11 taskbar legibility).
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

/// Evaluates the Concept 05 — Prism Grid Core vector graphic at SVG coordinate
/// `(sx, sy)` in `[0.0, 64.0] × [0.0, 64.0]`, returning `(r, g, b, alpha)`.
fn sample_prism_grid_core(sx: f32, sy: f32, active: bool) -> (f32, f32, f32, f32) {
    // 1. Outer rounded-square badge & perimeter ring
    //    Idle:   x=1, y=1, w=62, h=62, rx=10, stroke=#263345, stroke-width=2
    //    Active: x=1.25, y=1.25, w=61.5, h=61.5, rx=10, stroke=#50EBFF, stroke-width=3.2
    //            (slightly reinforced border width keeps the Electric Cyan ring crisp at 16x16)
    let (half_extent, outer_half_stroke, inner_half_stroke) = if active {
        (30.75, 1.25, 1.95)
    } else {
        (31.0, 1.0, 1.0)
    };
    let sdf = rounded_box_sdf(sx - 32.0, sy - 32.0, half_extent, half_extent, 10.0);
    if sdf > outer_half_stroke {
        return (0.0, 0.0, 0.0, 0.0);
    }

    // Perimeter stroke band
    if sdf >= -inner_half_stroke {
        let border_rgb = if active { ELECTRIC_CYAN } else { IDLE_BORDER };
        return (border_rgb.0, border_rgb.1, border_rgb.2, 1.0);
    }

    // Badge canvas background
    let mut rgb = if active {
        let t = (sy / 64.0).clamp(0.0, 1.0);
        lerp_rgb(ACTIVE_BG_TOP, CARBON_BLACK, t)
    } else {
        CARBON_BLACK
    };

    let dx = (sx - 32.0).abs();
    let dy = (sy - 32.0).abs();

    // 2. Inner chamfered octagonal core well:
    //    M23 15 H41 L49 23 V41 L41 49 H23 L15 41 V23 Z
    let in_inner_well = dx <= 17.0 && dy <= 17.0 && (dx + dy) <= 26.0;
    if in_inner_well {
        rgb = if active {
            ACTIVE_CHAMBER
        } else {
            lerp_rgb(rgb, GRAPHITE_NAVY, 0.45)
        };
    }

    // 3. Bold Soft White (#F5F5F5) chamfered octagonal hardware frame with top-right cutout:
    //    M20 8 H38 V15 H23 L15 23 V41 L23 49 H41 L49 41 V26 H56 V44 L44 56 H20 L8 44 V20 Z
    let in_outer_oct = dx <= 24.0 && dy <= 24.0 && (dx + dy) <= 36.0;
    let in_tr_cutout = sx > 38.0 && sy < 26.0;
    if in_outer_oct && !in_inner_well && !in_tr_cutout {
        rgb = SOFT_WHITE;
    }

    // 4. Halftone pixel-matrix top-right corner (exact 4x4 SVG cells -> 2x2 px at 32x32)
    if let Some((tile_rgb, tile_alpha)) = sample_halftone_corner(sx, sy, active) {
        rgb = lerp_rgb(rgb, tile_rgb, tile_alpha);
    }

    // 5. Central Electric Cyan (#50EBFF) Delta Aperture:
    //    Idle:   open chevron Λ (M32 20 L43 41 H37 L32 31 L27 41 H21 Z)
    //    Active: closed overclocked delta Δ with inner slit
    //            (M32 19 L44 42 H20 Z minus M32 30 L28.5 37 H35.5 Z)
    let in_center_core = if active {
        point_in_triangle(sx, sy, (32.0, 19.0), (44.0, 42.0), (20.0, 42.0))
            && !point_in_triangle(sx, sy, (32.0, 30.0), (28.5, 37.0), (35.5, 37.0))
    } else {
        point_in_triangle(sx, sy, (32.0, 20.0), (43.0, 41.0), (21.0, 41.0))
            && !point_in_triangle(sx, sy, (32.0, 31.0), (37.0, 41.0), (27.0, 41.0))
    };
    if in_center_core {
        rgb = ELECTRIC_CYAN;
    }

    (rgb.0, rgb.1, rgb.2, 1.0)
}

fn sample_halftone_corner(sx: f32, sy: f32, active: bool) -> Option<((f32, f32, f32), f32)> {
    // Primary diagonal row of 4 tiles along the chamfered top-right edge
    let on_neutral_diag = in_rect(sx, sy, 40.0, 8.0, 4.0, 4.0)
        || in_rect(sx, sy, 44.0, 12.0, 4.0, 4.0)
        || in_rect(sx, sy, 48.0, 16.0, 4.0, 4.0)
        || in_rect(sx, sy, 52.0, 20.0, 4.0, 4.0);
    if on_neutral_diag {
        return Some((if active { ELECTRIC_CYAN } else { STEEL_GRAY }, 1.0));
    }

    // Upper-right Electric Cyan accent tiles (lit in both Idle and Boost Active)
    if in_rect(sx, sy, 48.0, 8.0, 4.0, 4.0) || in_rect(sx, sy, 52.0, 12.0, 4.0, 4.0) {
        return Some((ELECTRIC_CYAN, 1.0));
    }

    // Inner matrix bridge tile
    if in_rect(sx, sy, 40.0, 16.0, 4.0, 4.0) {
        return if active {
            Some((ELECTRIC_CYAN, 0.55))
        } else {
            Some((GRAPHITE_NAVY, 1.0))
        };
    }

    None
}

/// Renders the 32x32 top-down premultiplied BGRA pixel buffer for the Win32 tray
/// badge using 4x4 supersampling (16 samples/pixel) over the 64x64 SVG geometry.
fn render_badge_pixels(active: bool) -> Vec<u8> {
    const SS: usize = 4;
    const INV_SAMPLES: f32 = 1.0 / (SS * SS) as f32;

    let mut pixels = vec![0u8; ICON_USIZE * ICON_USIZE * 4];

    for y in 0..ICON_USIZE {
        for x in 0..ICON_USIZE {
            let mut sum_r = 0.0f32;
            let mut sum_g = 0.0f32;
            let mut sum_b = 0.0f32;
            let mut sum_a = 0.0f32;

            for sub_y in 0..SS {
                let sy = (y as f32 + (sub_y as f32 + 0.5) / SS as f32) * 2.0;
                for sub_x in 0..SS {
                    let sx = (x as f32 + (sub_x as f32 + 0.5) / SS as f32) * 2.0;
                    let (r, g, b, a) = sample_prism_grid_core(sx, sy, active);
                    // Accumulate premultiplied RGB + coverage alpha
                    sum_r += r * a;
                    sum_g += g * a;
                    sum_b += b * a;
                    sum_a += a;
                }
            }

            let idx = (y * ICON_USIZE + x) * 4;
            let a = (sum_a * INV_SAMPLES * 255.0).round().clamp(0.0, 255.0) as u8;
            // Windows 32-bit DIBSection expects premultiplied BGRA
            pixels[idx] = (sum_b * INV_SAMPLES).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = (sum_g * INV_SAMPLES).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = (sum_r * INV_SAMPLES).round().clamp(0.0, 255.0) as u8;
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

#[inline]
fn in_rect(x: f32, y: f32, rx: f32, ry: f32, rw: f32, rh: f32) -> bool {
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

fn rounded_box_sdf(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let out_x = qx.max(0.0);
    let out_y = qy.max(0.0);
    (out_x * out_x + out_y * out_y).sqrt() + qx.max(qy).min(0.0) - r
}

fn point_in_triangle(
    px: f32,
    py: f32,
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
) -> bool {
    let sign = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| -> f32 {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };
    let d1 = sign((px, py), a, b);
    let d2 = sign((px, py), b, c);
    let d3 = sign((px, py), c, a);
    let has_neg = (d1 < 0.0) || (d2 < 0.0) || (d3 < 0.0);
    let has_pos = (d1 > 0.0) || (d2 > 0.0) || (d3 > 0.0);
    !(has_neg && has_pos)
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
    fn prism_grid_core_matches_palette_and_open_chevron_vs_closed_delta() {
        let idle = render_badge_pixels(false);
        let active = render_badge_pixels(true);

        // Rounded outer corner is fully transparent
        assert_eq!(pixel_rgba(&idle, 0, 0).3, 0);
        assert_eq!(pixel_rgba(&active, 0, 0).3, 0);

        // Outer badge perimeter ring at top center (16, 0):
        // Subtle Graphite Navy border when Idle vs Electric Cyan (#50EBFF) when Boost Active
        assert_eq!(pixel_rgba(&idle, 16, 0), (38, 51, 69, 255));
        assert_eq!(pixel_rgba(&active, 16, 0), (80, 235, 255, 255));

        // Carbon Black (#0D0D0D) badge interior outside chamfered octagon at (5, 5)
        assert_eq!(pixel_rgba(&idle, 5, 5), (13, 13, 13, 255));

        // Soft White (#F5F5F5) chamfered octagonal hardware frame on left wall at (5, 16)
        assert_eq!(pixel_rgba(&idle, 5, 16), (245, 245, 245, 255));
        assert_eq!(pixel_rgba(&active, 5, 16), (245, 245, 245, 255));

        // Top-right halftone corner tile (40..44, 8..12) -> px (20, 4):
        // Steel Gray (#7A7A7A) when Idle vs Electric Cyan (#50EBFF) when Boost Active
        assert_eq!(pixel_rgba(&idle, 20, 4), (122, 122, 122, 255));
        assert_eq!(pixel_rgba(&active, 20, 4), (80, 235, 255, 255));

        // Upper-right Electric Cyan halftone accent tile (48..52, 8..12) -> px (24, 4):
        assert_eq!(pixel_rgba(&idle, 24, 4), (80, 235, 255, 255));
        assert_eq!(pixel_rgba(&active, 24, 4), (80, 235, 255, 255));

        // Central chevron/delta upper body at (16, 13): Electric Cyan (#50EBFF) in both states
        assert_eq!(pixel_rgba(&idle, 16, 13), (80, 235, 255, 255));
        assert_eq!(pixel_rgba(&active, 16, 13), (80, 235, 255, 255));

        // Key Idle vs Active distinction at bottom center of core (16, 19) [SVG y=38..40]:
        // Idle has an OPEN chevron Λ (dark inner well), while Active closes the Δ crossbar in #50EBFF!
        let idle_bottom = pixel_rgba(&idle, 16, 19);
        assert_ne!(idle_bottom, (80, 235, 255, 255));
        assert!(idle_bottom.2 < 60 && idle_bottom.3 == 255);
        assert_eq!(pixel_rgba(&active, 16, 19), (80, 235, 255, 255));
    }
}
