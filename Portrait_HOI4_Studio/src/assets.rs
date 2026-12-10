use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

pub const BG_HD_PREFERRED_BYTES: &[u8] = include_bytes!("../assets/bg_hd_preferred.png");
pub const BG_CLASSIC_BYTES: &[u8] = include_bytes!("../assets/bg_classic.png");
pub const BG_ALTERNATE_BYTES: &[u8] = include_bytes!("../assets/bg_alternate.png");
pub const BG_MODERN_BYTES: &[u8] = include_bytes!("../assets/bg_modern.png");
pub const WELCOME_HOLO_BYTES: &[u8] = include_bytes!("../assets/welcome_holo.png");
pub const APP_ICON_PNG_BYTES: &[u8] = include_bytes!("../assets/app_icon.png");
pub const NOTO_SANS_BYTES: &[u8] = include_bytes!("../assets/NotoSans-Regular.ttf");

// Nano Banana Neon Cyber-Studio Tool Icons (64x64 transparent RGBA)
pub const ICON_MOVE_BYTES: &[u8] = include_bytes!("../assets/icons/icon_move.png");
pub const ICON_WAND_BYTES: &[u8] = include_bytes!("../assets/icons/icon_wand.png");
pub const ICON_ERASE_BYTES: &[u8] = include_bytes!("../assets/icons/icon_erase.png");
pub const ICON_RESTORE_BYTES: &[u8] = include_bytes!("../assets/icons/icon_restore.png");
pub const ICON_PAINT_BYTES: &[u8] = include_bytes!("../assets/icons/icon_paint.png");
pub const ICON_DODGE_BURN_BYTES: &[u8] = include_bytes!("../assets/icons/icon_dodge_burn.png");
pub const ICON_SMUDGE_BYTES: &[u8] = include_bytes!("../assets/icons/icon_smudge.png");
pub const ICON_EYEDROPPER_BYTES: &[u8] = include_bytes!("../assets/icons/icon_eyedropper.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundPreset {
    TnoOfficial,
    HdPreferred,
    UltimateClassic,
    UltimateAlternate,
    UltimateModern,
    CustomImage,
}

impl Default for BackgroundPreset {
    fn default() -> Self {
        Self::TnoOfficial
    }
}

impl BackgroundPreset {
    pub const ALL: [BackgroundPreset; 6] = [
        BackgroundPreset::TnoOfficial,
        BackgroundPreset::HdPreferred,
        BackgroundPreset::UltimateClassic,
        BackgroundPreset::UltimateAlternate,
        BackgroundPreset::UltimateModern,
        BackgroundPreset::CustomImage,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            BackgroundPreset::TnoOfficial => "TNO Official — Ivory Olive",
            BackgroundPreset::HdPreferred => "HD Studio — Classic HQ",
            BackgroundPreset::UltimateClassic => "Ultimate GFX — Classic",
            BackgroundPreset::UltimateAlternate => "Ultimate GFX — Alternate",
            BackgroundPreset::UltimateModern => "Ultimate GFX — Modern",
            BackgroundPreset::CustomImage => "Custom Image...",
        }
    }
}

pub struct ToolIconSet {
    pub move_icon: RgbaImage,
    pub wand_icon: RgbaImage,
    pub erase_icon: RgbaImage,
    pub restore_icon: RgbaImage,
    pub paint_icon: RgbaImage,
    pub dodge_burn_icon: RgbaImage,
    pub smudge_icon: RgbaImage,
    pub eyedropper_icon: RgbaImage,
}

pub struct BuiltinAssets {
    pub tno_official: RgbaImage,
    pub hd_preferred: RgbaImage,
    pub classic: RgbaImage,
    pub alternate: RgbaImage,
    pub modern: RgbaImage,
    pub welcome_holo: RgbaImage,
    pub tool_icons: ToolIconSet,
}

/// Generates the authentic TNO (The New Order) ivory-to-olive-slate gradient backdrop
/// matching the measured reference backdrop RGB values.
fn generate_tno_backdrop(w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    for y in 0..h {
        let ny = y as f32 / (h.saturating_sub(1).max(1)) as f32;
        for x in 0..w {
            let nx = x as f32 / (w.saturating_sub(1).max(1)) as f32;
            // Subtle painterly clouding (organic low-frequency waves)
            let cloud = ((nx * 5.2 + ny * 3.1).sin() * 0.45
                + (nx * 9.7 - ny * 6.4).cos() * 0.30
                + ((nx - 0.5) * 3.4 + (ny - 0.4) * 4.2).sin() * 0.25)
                * 5.5;
            // Top warm ivory (220, 219, 205) -> Mid muted olive (168, 167, 151) -> Bottom deep slate-olive (92, 95, 86)
            let (r, g, b) = if ny < 0.52 {
                let t = (ny / 0.52).powf(1.15);
                (
                    220.0 + (168.0 - 220.0) * t,
                    219.0 + (167.0 - 219.0) * t,
                    205.0 + (151.0 - 205.0) * t,
                )
            } else {
                let t = ((ny - 0.52) / 0.48).powf(1.10);
                (
                    168.0 + (92.0 - 168.0) * t,
                    167.0 + (95.0 - 167.0) * t,
                    151.0 + (86.0 - 151.0) * t,
                )
            };
            // Subtle soft center glow behind head
            let dx = (nx - 0.5) * 2.0;
            let dy = (ny - 0.36) * 2.0;
            let radial = (-0.5 * (dx * dx * 1.1 + dy * dy * 1.4)).exp() * 9.0;
            // Subtle fine brush grain
            let hash = (((x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)) >> 13) & 0xFF) as f32;
            let grain = (hash / 255.0 - 0.5) * 3.2;

            img.put_pixel(
                x,
                y,
                Rgba([
                    (r + cloud + radial + grain).clamp(0.0, 255.0) as u8,
                    (g + cloud + radial + grain).clamp(0.0, 255.0) as u8,
                    (b + cloud * 0.9 + radial * 0.85 + grain).clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    img
}

impl BuiltinAssets {
    pub fn load() -> Result<Self, image::ImageError> {
        Ok(Self {
            tno_official: generate_tno_backdrop(312, 420),
            hd_preferred: image::load_from_memory(BG_HD_PREFERRED_BYTES)?.to_rgba8(),
            classic: image::load_from_memory(BG_CLASSIC_BYTES)?.to_rgba8(),
            alternate: image::load_from_memory(BG_ALTERNATE_BYTES)?.to_rgba8(),
            modern: image::load_from_memory(BG_MODERN_BYTES)?.to_rgba8(),
            welcome_holo: image::load_from_memory(WELCOME_HOLO_BYTES)?.to_rgba8(),
            tool_icons: ToolIconSet {
                move_icon: image::load_from_memory(ICON_MOVE_BYTES)?.to_rgba8(),
                wand_icon: image::load_from_memory(ICON_WAND_BYTES)?.to_rgba8(),
                erase_icon: image::load_from_memory(ICON_ERASE_BYTES)?.to_rgba8(),
                restore_icon: image::load_from_memory(ICON_RESTORE_BYTES)?.to_rgba8(),
                paint_icon: image::load_from_memory(ICON_PAINT_BYTES)?.to_rgba8(),
                dodge_burn_icon: image::load_from_memory(ICON_DODGE_BURN_BYTES)?.to_rgba8(),
                smudge_icon: image::load_from_memory(ICON_SMUDGE_BYTES)?.to_rgba8(),
                eyedropper_icon: image::load_from_memory(ICON_EYEDROPPER_BYTES)?.to_rgba8(),
            },
        })
    }

    pub fn get_preset(&self, preset: BackgroundPreset) -> &RgbaImage {
        match preset {
            BackgroundPreset::TnoOfficial => &self.tno_official,
            BackgroundPreset::HdPreferred => &self.hd_preferred,
            BackgroundPreset::UltimateClassic => &self.classic,
            BackgroundPreset::UltimateAlternate => &self.alternate,
            BackgroundPreset::UltimateModern => &self.modern,
            BackgroundPreset::CustomImage => &self.tno_official,
        }
    }
}

pub fn load_app_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(APP_ICON_PNG_BYTES).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}
