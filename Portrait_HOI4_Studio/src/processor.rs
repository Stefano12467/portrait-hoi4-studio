use crate::assets::BackgroundPreset;
use crate::hoi4_ai_weights::infer_hoi4_semantic;
use image::{imageops, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BgRemovalMode {
    SmartPortrait,
    AutomaticTopCorners,
    PickedColor,
    SoftPortraitBlend,
    ManualBrushOnly,
    Off,
}

impl Default for BgRemovalMode {
    fn default() -> Self {
        Self::SmartPortrait
    }
}

impl BgRemovalMode {
    pub const ALL: [BgRemovalMode; 6] = [
        BgRemovalMode::SmartPortrait,
        BgRemovalMode::AutomaticTopCorners,
        BgRemovalMode::PickedColor,
        BgRemovalMode::SoftPortraitBlend,
        BgRemovalMode::ManualBrushOnly,
        BgRemovalMode::Off,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            BgRemovalMode::SmartPortrait => "Smart Portrait (Auto Edge-Aware)",
            BgRemovalMode::AutomaticTopCorners => "Automatic Top Corners",
            BgRemovalMode::PickedColor => "Picked Color (Eyedropper)",
            BgRemovalMode::SoftPortraitBlend => "Soft Portrait Blend (Busy BG)",
            BgRemovalMode::ManualBrushOnly => "Manual Brush Only (Pixel Brush)",
            BgRemovalMode::Off => "Off (Keep Original)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UniformPalette {
    FieldGreyOlive,
    AlliedKhaki,
    NavalBlue,
    SovietOlive,
    PoliticianSuit,
    VintageSepia,
}

impl Default for UniformPalette {
    fn default() -> Self {
        Self::FieldGreyOlive
    }
}

impl UniformPalette {
    pub const ALL: [UniformPalette; 6] = [
        UniformPalette::FieldGreyOlive,
        UniformPalette::AlliedKhaki,
        UniformPalette::NavalBlue,
        UniformPalette::SovietOlive,
        UniformPalette::PoliticianSuit,
        UniformPalette::VintageSepia,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            UniformPalette::FieldGreyOlive => "Field Grey / Military Olive",
            UniformPalette::AlliedKhaki => "Allied Khaki / Tan Uniform",
            UniformPalette::NavalBlue => "Admiral / Navy Blue",
            UniformPalette::SovietOlive => "Red Army / Warm Olive",
            UniformPalette::PoliticianSuit => "Politician / Dark Suit",
            UniformPalette::VintageSepia => "HOI4 Warm Archival Tint",
        }
    }

    /// Returns `(shadow_tint, midtone_tint, highlight_tint)` in 0.0..=1.0 RGB multipliers.
    fn tints(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        match self {
            UniformPalette::FieldGreyOlive => (
                [0.24, 0.28, 0.25],
                [0.44, 0.49, 0.43],
                [0.74, 0.76, 0.68],
            ),
            UniformPalette::AlliedKhaki => (
                [0.32, 0.27, 0.19],
                [0.60, 0.52, 0.37],
                [0.84, 0.77, 0.62],
            ),
            UniformPalette::NavalBlue => (
                [0.14, 0.19, 0.30],
                [0.26, 0.35, 0.52],
                [0.66, 0.72, 0.80],
            ),
            UniformPalette::SovietOlive => (
                [0.26, 0.28, 0.18],
                [0.50, 0.52, 0.34],
                [0.78, 0.77, 0.58],
            ),
            UniformPalette::PoliticianSuit => (
                [0.17, 0.19, 0.24],
                [0.33, 0.36, 0.42],
                [0.74, 0.75, 0.77],
            ),
            UniformPalette::VintageSepia => (
                [0.28, 0.23, 0.18],
                [0.58, 0.50, 0.40],
                [0.86, 0.80, 0.70],
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputSizePreset {
    Hoi4Standard,
    Hoi4Advisor,
    Hoi4Ace,
    Hoi4Hd2x,
    UltraHd4x,
}

impl Default for OutputSizePreset {
    fn default() -> Self {
        Self::Hoi4Standard
    }
}

impl OutputSizePreset {
    pub const ALL: [OutputSizePreset; 5] = [
        OutputSizePreset::Hoi4Standard,
        OutputSizePreset::Hoi4Advisor,
        OutputSizePreset::Hoi4Ace,
        OutputSizePreset::Hoi4Hd2x,
        OutputSizePreset::UltraHd4x,
    ];

    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            OutputSizePreset::Hoi4Standard => (156, 210),
            OutputSizePreset::Hoi4Advisor => (65, 67),
            OutputSizePreset::Hoi4Ace => (42, 46),
            OutputSizePreset::Hoi4Hd2x => (312, 420),
            OutputSizePreset::UltraHd4x => (624, 840),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            OutputSizePreset::Hoi4Standard => "Leader / Gen / Sci — 156 × 210",
            OutputSizePreset::Hoi4Advisor => "Advisor / Small — 65 × 67",
            OutputSizePreset::Hoi4Ace => "Air Ace Pilot — 42 × 46",
            OutputSizePreset::Hoi4Hd2x => "HD Archive 2× — 312 × 420",
            OutputSizePreset::UltraHd4x => "Ultra HD 4× — 624 × 840",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            OutputSizePreset::Hoi4Standard => "156 × 210 DDS/TGA/PNG — exact HOI4 large portrait",
            OutputSizePreset::Hoi4Advisor => "65 × 67 DDS/TGA/PNG — exact HOI4 small/advisor portrait",
            OutputSizePreset::Hoi4Ace => "42 × 46 DDS/TGA/PNG — exact HOI4 air ace portrait",
            OutputSizePreset::Hoi4Hd2x => "312 × 420 PNG/DDS — 2× high-res archive",
            OutputSizePreset::UltraHd4x => "624 × 840 PNG/DDS — 4× ultra-sharp archive",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortraitParams {
    pub background_preset: BackgroundPreset,
    pub bg_removal_mode: BgRemovalMode,
    pub picked_bg_color: [u8; 3],
    pub removal_strength: i32, // 0..=100, default 32
    pub edge_softness: i32,    // 0..=100, default 24
    pub zoom_percent: i32,     // 20..=300, default 100
    pub offset_x: i32,         // -200..=200, default 0
    pub offset_y: i32,         // -200..=200, default 0
    pub oil_paint_amount: i32, // 0..=100, default 45
    pub brush_radius: i32,     // 1..=8, default 2
    pub saturation: i32,       // 0..=200, default 88
    pub contrast: i32,         // 0..=200, default 108
    pub vignette: i32,         // 0..=100, default 18
    pub output_size: OutputSizePreset,
    // HOI4 B&W Colorization controls
    #[serde(default)]
    pub colorize_bw: bool,
    #[serde(default = "default_colorize_strength")]
    pub colorize_strength: i32, // 0..=100, default 80
    #[serde(default = "default_skin_warmth")]
    pub skin_warmth: i32, // 0..=100, default 62
    #[serde(default)]
    pub uniform_palette: UniformPalette,
    #[serde(default)]
    pub collar_offset: i32, // -30..=30, shifts skin/uniform boundary
    #[serde(default = "default_auto_hoi4_style")]
    pub auto_hoi4_style: bool,
    // HOI4 Artist Pipeline (from Vanilla / Kaiserreich / TNO portrait guides)
    #[serde(default)]
    pub flip_horizontal: bool,
    #[serde(default = "default_highlights_recovery")]
    pub highlights_recovery: i32, // 0..=100
    #[serde(default = "default_shadow_lift")]
    pub shadow_lift: i32, // 0..=100
    #[serde(default = "default_rim_light")]
    pub rim_light: i32, // 0..=100
    #[serde(default = "default_detail_sharpen")]
    pub detail_sharpen: i32, // 0..=100
    #[serde(default = "default_subdermal_zones")]
    pub subdermal_zones: i32, // 0..=100
    // TNO / Pro HOI4 Painterly Engine controls
    #[serde(default = "default_surface_smooth")]
    pub surface_smooth: i32, // 0..=100 (Edge-preserving bilateral skin/oil smooth)
    #[serde(default = "default_shadow_depth")]
    pub shadow_depth: i32, // 0..=100 (Rich TNO sculpted midtone & shadow depth)
    #[serde(default = "default_clarity")]
    pub clarity: i32, // 0..=100 (High-pass local detail pop on eyes/hair)
    #[serde(default = "default_bg_shadow_halo")]
    pub bg_shadow_halo: i32, // 0..=100 (Soft ambient contact shadow behind subject)
    #[serde(default = "default_painterly_grain")]
    pub painterly_grain: i32, // 0..=100 (Subtle organic canvas/film texture)
    #[serde(default = "default_color_paint_intensity")]
    pub color_paint_intensity: i32, // 50..=200 (Vividness of manual color brush)
    #[serde(default = "default_illustration_strength")]
    pub illustration_strength: i32, // 0..=100 (Photo -> Hand-Painted HOI4 Oil Illustration Engine)
    #[serde(default = "default_cutout_choke")]
    pub cutout_choke: i32, // 0..=4 px edge choke for zero-halo transparent PNG cutout
    #[serde(default = "default_cutout_decontaminate")]
    pub cutout_decontaminate: bool, // Foreground RGB decontamination to eliminate white/grey halos
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorBrushMode {
    VividColor,
    SoftColorize,
    MultiplyShade,
    ScreenGlow,
}

impl Default for ColorBrushMode {
    fn default() -> Self {
        Self::VividColor
    }
}

impl ColorBrushMode {
    pub const ALL: [ColorBrushMode; 4] = [
        ColorBrushMode::VividColor,
        ColorBrushMode::SoftColorize,
        ColorBrushMode::MultiplyShade,
        ColorBrushMode::ScreenGlow,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ColorBrushMode::VividColor => "Vivid Paint (Intenso)",
            ColorBrushMode::SoftColorize => "Soft Colorize (Sutil)",
            ColorBrushMode::MultiplyShade => "Multiply (Sombrear)",
            ColorBrushMode::ScreenGlow => "Glow (Iluminar)",
        }
    }
}

fn default_colorize_strength() -> i32 {
    82
}
fn default_skin_warmth() -> i32 {
    62
}
fn default_auto_hoi4_style() -> bool {
    true
}
fn default_highlights_recovery() -> i32 {
    22
}
fn default_shadow_lift() -> i32 {
    16
}
fn default_rim_light() -> i32 {
    28
}
fn default_detail_sharpen() -> i32 {
    32
}
fn default_subdermal_zones() -> i32 {
    62
}
fn default_surface_smooth() -> i32 {
    52
}
fn default_shadow_depth() -> i32 {
    38
}
fn default_clarity() -> i32 {
    38
}
fn default_bg_shadow_halo() -> i32 {
    36
}
fn default_painterly_grain() -> i32 {
    14
}
fn default_color_paint_intensity() -> i32 {
    145
}
fn default_illustration_strength() -> i32 {
    72
}
fn default_cutout_choke() -> i32 {
    1
}
fn default_cutout_decontaminate() -> bool {
    true
}

impl Default for PortraitParams {
    fn default() -> Self {
        Self {
            background_preset: BackgroundPreset::TnoOfficial,
            bg_removal_mode: BgRemovalMode::SmartPortrait,
            picked_bg_color: [240, 240, 240],
            removal_strength: 32,
            edge_softness: 24,
            zoom_percent: 100,
            offset_x: 0,
            offset_y: 0,
            oil_paint_amount: 34,
            brush_radius: 2,
            saturation: 96,
            contrast: 112,
            vignette: 22,
            output_size: OutputSizePreset::Hoi4Standard,
            colorize_bw: false,
            colorize_strength: 86,
            skin_warmth: 66,
            uniform_palette: UniformPalette::FieldGreyOlive,
            collar_offset: 0,
            auto_hoi4_style: true,
            flip_horizontal: false,
            highlights_recovery: 42,
            shadow_lift: 18,
            rim_light: 26,
            detail_sharpen: 34,
            subdermal_zones: 62,
            surface_smooth: 52,
            shadow_depth: 38,
            clarity: 38,
            bg_shadow_halo: 36,
            painterly_grain: 10,
            color_paint_intensity: 145,
            illustration_strength: 72,
            cutout_choke: 1,
            cutout_decontaminate: true,
        }
    }
}

/// Per-pixel manual mask override in subject space:
/// `0` = automatic, `1` = force erase (transparent), `2` = force restore (opaque).
#[derive(Debug, Clone)]
pub struct ManualMask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl ManualMask {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0; (width as usize) * (height as usize)],
        }
    }

    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    /// Paints a circular brush stamp at subject coordinates `(cx, cy)` with exact `radius_px`.
    /// `mode`: `1` = erase background, `2` = restore subject.
    pub fn paint_circle(&mut self, cx: i32, cy: i32, radius_px: i32, mode: u8) {
        let r = radius_px.max(1);
        let r2 = r * r;
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.width as i32 - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.height as i32 - 1);
        for y in y0..=y1 {
            let dy = y - cy;
            for x in x0..=x1 {
                let dx = x - cx;
                if dx * dx + dy * dy <= r2 {
                    self.data[(y as u32 * self.width + x as u32) as usize] = mode;
                }
            }
        }
    }

    /// Paints a continuous smooth capsule stroke between `(x0, y0)` and `(x1, y1)` with zero gaps.
    pub fn paint_stroke(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, radius_px: i32, mode: u8) {
        let dx = (x1 - x0) as f32;
        let dy = (y1 - y0) as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = (radius_px as f32 * 0.35).max(1.0);
        let steps = (dist / step).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px = (x0 as f32 + dx * t).round() as i32;
            let py = (y0 as f32 + dy * t).round() as i32;
            self.paint_circle(px, py, radius_px, mode);
        }
    }
}


/// Per-pixel manual color paint layer in subject space (RGBA, where `A` is paint opacity `0..=255`).
/// Blended in Luminance-Preserving YCbCr Color Mode so painting uniforms, skin, medals, ties, or
/// hair keeps 100% of the photo's real shadows, highlights, and wrinkles.
#[derive(Debug, Clone)]
pub struct ColorPaintLayer {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl ColorPaintLayer {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0; (width as usize) * (height as usize) * 4],
        }
    }

    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    pub fn has_paint(&self) -> bool {
        self.data.chunks_exact(4).any(|px| px[3] > 0)
    }

    pub fn paint_color_circle(&mut self, cx: i32, cy: i32, radius_px: i32, rgb: [u8; 3], opacity: f32) {
        let r = radius_px.max(1);
        let rf = r as f32;
        let op = opacity.clamp(0.05, 1.0);
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.width as i32 - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.height as i32 - 1);
        for y in y0..=y1 {
            let dy = (y - cy) as f32;
            for x in x0..=x1 {
                let dx = (x - cx) as f32;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= rf {
                    let falloff = (1.0 - (dist / rf).powi(2)).clamp(0.0, 1.0);
                    let stroke_a = (op * (0.35 + 0.65 * falloff)).clamp(0.0, 1.0);
                    let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
                    let old_a = self.data[idx + 3] as f32 / 255.0;
                    let mix = (stroke_a / (old_a + stroke_a).max(0.001)).clamp(0.0, 1.0);
                    let nr = self.data[idx] as f32 * (1.0 - mix) + rgb[0] as f32 * mix;
                    let ng = self.data[idx + 1] as f32 * (1.0 - mix) + rgb[1] as f32 * mix;
                    let nb = self.data[idx + 2] as f32 * (1.0 - mix) + rgb[2] as f32 * mix;
                    let na = old_a.max(stroke_a).min(op.max(old_a));
                    self.data[idx] = nr.clamp(0.0, 255.0).round() as u8;
                    self.data[idx + 1] = ng.clamp(0.0, 255.0).round() as u8;
                    self.data[idx + 2] = nb.clamp(0.0, 255.0).round() as u8;
                    self.data[idx + 3] = (na * 255.0).clamp(0.0, 255.0).round() as u8;
                }
            }
        }
    }

    pub fn paint_color_stroke(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius_px: i32,
        rgb: [u8; 3],
        opacity: f32,
    ) {
        let dx = (x1 - x0) as f32;
        let dy = (y1 - y0) as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = (radius_px as f32 * 0.35).max(1.0);
        let steps = (dist / step).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let cx = (x0 as f32 + dx * t).round() as i32;
            let cy = (y0 as f32 + dy * t).round() as i32;
            self.paint_color_circle(cx, cy, radius_px, rgb, opacity);
        }
    }

    pub fn erase_color_circle(&mut self, cx: i32, cy: i32, radius_px: i32) {
        let r = radius_px.max(1);
        let r2 = r * r;
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.width as i32 - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.height as i32 - 1);
        for y in y0..=y1 {
            let dy = y - cy;
            for x in x0..=x1 {
                let dx = x - cx;
                if dx * dx + dy * dy <= r2 {
                    let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
                    self.data[idx + 3] = 0;
                }
            }
        }
    }

    pub fn erase_color_stroke(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, radius_px: i32) {
        let dx = (x1 - x0) as f32;
        let dy = (y1 - y0) as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = (radius_px as f32 * 0.35).max(1.0);
        let steps = (dist / step).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let cx = (x0 as f32 + dx * t).round() as i32;
            let cy = (y0 as f32 + dy * t).round() as i32;
            self.erase_color_circle(cx, cy, radius_px);
        }
    }
}

/// Applies manual color paint strokes onto `img` with vivid, rich chroma intensity.
pub fn apply_color_paint_layer(img: &mut RgbaImage, paint: &ColorPaintLayer) {
    apply_color_paint_layer_ex(img, paint, 145, ColorBrushMode::VividColor);
}

/// Applies manual color paint strokes with configurable intensity (50..=200) and blend mode.
pub fn apply_color_paint_layer_ex(
    img: &mut RgbaImage,
    paint: &ColorPaintLayer,
    intensity: i32,
    mode: ColorBrushMode,
) {
    if img.width() != paint.width || img.height() != paint.height || !paint.has_paint() {
        return;
    }
    let boost = (intensity.clamp(50, 200) as f32) / 100.0;
    let (w, h) = img.dimensions();
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel_mut(x, y);
            if p[3] == 0 {
                continue;
            }
            let idx = ((y * w + x) * 4) as usize;
            let pa = paint.data[idx + 3] as f32 / 255.0;
            if pa <= 0.002 {
                continue;
            }
            let br = p[0] as f32 / 255.0;
            let bg = p[1] as f32 / 255.0;
            let bb = p[2] as f32 / 255.0;
            let y_base = 0.299 * br + 0.587 * bg + 0.114 * bb;
            let cb_base = -0.168736 * br - 0.331264 * bg + 0.500000 * bb;
            let cr_base = 0.500000 * br - 0.418688 * bg - 0.081312 * bb;

            let pr = paint.data[idx] as f32 / 255.0;
            let pg = paint.data[idx + 1] as f32 / 255.0;
            let pb = paint.data[idx + 2] as f32 / 255.0;
            let y_paint = 0.299 * pr + 0.587 * pg + 0.114 * pb;
            let cb_paint = -0.168736 * pr - 0.331264 * pg + 0.500000 * pb;
            let cr_paint = 0.500000 * pr - 0.418688 * pg - 0.081312 * pb;

            let (nr, ng, nb) = match mode {
                ColorBrushMode::VividColor => {
                    // Rich chroma boost + gentle tonal pull so colors pop even on bright/dark B&W areas
                    let eff_a = (pa * (0.75 + 0.25 * boost)).clamp(0.0, 1.0);
                    let chroma_gain = (0.85 + 0.55 * boost).clamp(0.7, 2.0);
                    let cb = cb_base * (1.0 - eff_a) + (cb_paint * chroma_gain).clamp(-0.5, 0.5) * eff_a;
                    let cr = cr_base * (1.0 - eff_a) + (cr_paint * chroma_gain).clamp(-0.5, 0.5) * eff_a;
                    let y_pull = (0.28 * eff_a * (boost * 0.7).clamp(0.4, 1.3)).clamp(0.0, 0.48);
                    let y_out = y_base * (1.0 - y_pull) + y_paint * y_pull;
                    let cr_r = (y_out + 1.402 * cr).clamp(0.0, 1.0);
                    let cr_g = (y_out - 0.344136 * cb - 0.714136 * cr).clamp(0.0, 1.0);
                    let cr_b = (y_out + 1.772 * cb).clamp(0.0, 1.0);
                    // Blend 22% direct paint pigment for unmistakable richness
                    let direct = (0.22 * eff_a * (boost - 0.4).clamp(0.0, 1.5)).clamp(0.0, 0.42);
                    (
                        cr_r * (1.0 - direct) + pr * direct,
                        cr_g * (1.0 - direct) + pg * direct,
                        cr_b * (1.0 - direct) + pb * direct,
                    )
                }
                ColorBrushMode::SoftColorize => {
                    let cb = cb_base * (1.0 - pa) + (cb_paint * boost.min(1.4)).clamp(-0.5, 0.5) * pa;
                    let cr = cr_base * (1.0 - pa) + (cr_paint * boost.min(1.4)).clamp(-0.5, 0.5) * pa;
                    (
                        (y_base + 1.402 * cr).clamp(0.0, 1.0),
                        (y_base - 0.344136 * cb - 0.714136 * cr).clamp(0.0, 1.0),
                        (y_base + 1.772 * cb).clamp(0.0, 1.0),
                    )
                }
                ColorBrushMode::MultiplyShade => {
                    let eff = (pa * boost * 0.75).clamp(0.0, 1.0);
                    let mr = br * (0.25 + 0.75 * pr);
                    let mg = bg * (0.25 + 0.75 * pg);
                    let mb = bb * (0.25 + 0.75 * pb);
                    (
                        br * (1.0 - eff) + mr * eff,
                        bg * (1.0 - eff) + mg * eff,
                        bb * (1.0 - eff) + mb * eff,
                    )
                }
                ColorBrushMode::ScreenGlow => {
                    let eff = (pa * boost * 0.65).clamp(0.0, 1.0);
                    let sr = 1.0 - (1.0 - br) * (1.0 - pr);
                    let sg = 1.0 - (1.0 - bg) * (1.0 - pg);
                    let sb = 1.0 - (1.0 - bb) * (1.0 - pb);
                    (
                        br * (1.0 - eff) + sr * eff,
                        bg * (1.0 - eff) + sg * eff,
                        bb * (1.0 - eff) + sb * eff,
                    )
                }
            };

            p[0] = (nr.clamp(0.0, 1.0) * 255.0).round() as u8;
            p[1] = (ng.clamp(0.0, 1.0) * 255.0).round() as u8;
            p[2] = (nb.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

/// Magic Wand selection mask in subject space (`0` = unselected, `255` = selected).
#[derive(Debug, Clone)]
pub struct SelectionMask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl SelectionMask {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0; (width as usize) * (height as usize)],
        }
    }

    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    pub fn has_selection(&self) -> bool {
        self.data.iter().any(|&v| v > 0)
    }

    pub fn selected_count(&self) -> usize {
        self.data.iter().filter(|&&v| v > 0).count()
    }
}

impl SelectionMask {
    /// Expands the current selection by 1 pixel (helps remove stubborn 1px background halos).
    pub fn expand_1px(&mut self) {
        let w = self.width as usize;
        let h = self.height as usize;
        let orig = self.data.clone();
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if orig[idx] > 0 {
                    continue;
                }
                let hit = (x > 0 && orig[idx - 1] > 0)
                    || (x + 1 < w && orig[idx + 1] > 0)
                    || (y > 0 && orig[idx - w] > 0)
                    || (y + 1 < h && orig[idx + w] > 0);
                if hit {
                    self.data[idx] = 255;
                }
            }
        }
    }

    /// Contracts the current selection by 1 pixel (protects subject edges).
    pub fn contract_1px(&mut self) {
        let w = self.width as usize;
        let h = self.height as usize;
        let orig = self.data.clone();
        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                if orig[idx] == 0 {
                    continue;
                }
                let edge = x == 0
                    || x + 1 == w
                    || y == 0
                    || y + 1 == h
                    || orig[idx - 1] == 0
                    || orig[idx + 1] == 0
                    || orig[idx - w] == 0
                    || orig[idx + w] == 0;
                if edge {
                    self.data[idx] = 0;
                }
            }
        }
    }

    /// Inverts the selection mask.
    pub fn invert(&mut self) {
        for v in &mut self.data {
            *v = if *v > 0 { 0 } else { 255 };
        }
    }
}

/// Smart Edge-Aware Magic Wand v2:
/// - 3x3 denoised seed averaging (immune to single-pixel film grain)
/// - Precomputed Sobel edge barrier (stops cleanly at cheek/hair/collar contours)
/// - Dual-condition gradient-adaptive flood-fill (tracks smooth studio background gradients without leaking into face)
/// - 1-pass morphological hole-fill (removes tiny isolated 1-2px noise speckles inside selection)
/// - Supports New (`additive=false, subtract=false`), Add (`Shift+Click`), and Subtract (`Alt+Click`).
pub fn magic_wand_select_smart(
    raw_subject: &RgbaImage,
    selection: &mut SelectionMask,
    start_x: i32,
    start_y: i32,
    tolerance: i32,
    additive: bool,
    subtract: bool,
    edge_lock: bool,
) -> usize {
    let (w, h) = raw_subject.dimensions();
    if w == 0 || h == 0 || start_x < 0 || start_y < 0 || start_x >= w as i32 || start_y >= h as i32 {
        return 0;
    }
    if selection.width != w || selection.height != h {
        *selection = SelectionMask::new(w, h);
    } else if !additive && !subtract {
        selection.clear();
    }

    let wu = w as usize;
    let hu = h as usize;

    // 1. 3x3 denoised seed color (immune to film grain speckle)
    let mut sr = 0.0f32;
    let mut sg = 0.0f32;
    let mut sb = 0.0f32;
    let mut scount = 0.0f32;
    for dy in -1..=1 {
        let sy = (start_y + dy).clamp(0, h as i32 - 1) as u32;
        for dx in -1..=1 {
            let sx = (start_x + dx).clamp(0, w as i32 - 1) as u32;
            let px = raw_subject.get_pixel(sx, sy);
            sr += px[0] as f32;
            sg += px[1] as f32;
            sb += px[2] as f32;
            scount += 1.0;
        }
    }
    sr /= scount;
    sg /= scount;
    sb /= scount;

    // 2. Build 3x3 denoised RGB buffer so film grain never breaks smooth gradient background selection!
    let mut smooth_rgb = vec![[0.0f32; 3]; wu * hu];
    for y in 0..hu {
        for x in 0..wu {
            let mut ar = 0.0f32;
            let mut ag = 0.0f32;
            let mut ab = 0.0f32;
            let mut ac = 0.0f32;
            for dy in -1isize..=1 {
                let sy = (y as isize + dy).clamp(0, hu as isize - 1) as u32;
                for dx in -1isize..=1 {
                    let sx = (x as isize + dx).clamp(0, wu as isize - 1) as u32;
                    let p = raw_subject.get_pixel(sx, sy).0;
                    ar += p[0] as f32;
                    ag += p[1] as f32;
                    ab += p[2] as f32;
                    ac += 1.0;
                }
            }
            smooth_rgb[y * wu + x] = [ar / ac, ag / ac, ab / ac];
        }
    }

    // 3. Precompute Sobel edge map for sharp subject contour locking
    let edges = if edge_lock {
        compute_edge_map(raw_subject)
    } else {
        Vec::new()
    };

    // Perceptual RGB tolerances (denoised & gradient-adaptive)
    let tol_norm = tolerance.clamp(2, 95) as f32;
    let seed_tol = tol_norm * 1.55;
    let seed_tol_grad = seed_tol * 1.95; // Glides cleanly down studio vignette/gradient backgrounds
    let step_tol = (tol_norm * 0.62).clamp(4.0, 44.0);
    let edge_barrier = (0.16 + (tol_norm / 100.0) * 0.24).clamp(0.16, 0.44);

    let mut visited = vec![false; wu * hu];
    let mut region = vec![false; wu * hu];
    let mut queue = VecDeque::with_capacity(4096);

    let sidx = start_y as usize * wu + start_x as usize;
    visited[sidx] = true;
    region[sidx] = true;
    queue.push_back((start_x as u32, start_y as u32));

    while let Some((x, y)) = queue.pop_front() {
        let cidx = y as usize * wu + x as usize;
        let [cr, cg, cb] = smooth_rgb[cidx];

        let neighbors = [
            (x.wrapping_sub(1), y, x > 0),
            (x + 1, y, x + 1 < w),
            (x, y.wrapping_sub(1), y > 0),
            (x, y + 1, y + 1 < h),
        ];
        for (nx, ny, ok) in neighbors {
            if !ok {
                continue;
            }
            let nidx = ny as usize * wu + nx as usize;
            if visited[nidx] {
                continue;
            }
            let [nr, ng, nb] = smooth_rgb[nidx];

            // Denoised perceptual distance to seed
            let dsr = nr - sr;
            let dsg = ng - sg;
            let dsb = nb - sb;
            let seed_dist = (dsr * dsr * 0.30 + dsg * dsg * 0.59 + dsb * dsb * 0.11).sqrt();

            // Denoised local step distance (tiny on smooth gradients, huge on real subject edges!)
            let dnr = nr - cr;
            let dng = ng - cg;
            let dnb = nb - cb;
            let step_dist = (dnr * dnr * 0.30 + dng * dng * 0.59 + dnb * dnb * 0.11).sqrt();

            let edge_val = if edge_lock { edges[nidx] } else { 0.0 };

            let pass = if edge_lock && edge_val > edge_barrier && step_dist > 5.0 {
                false
            } else if seed_dist <= seed_tol && step_dist <= step_tol {
                true
            } else {
                // Smooth gradient background tracking: traverses cleanly when denoised step is very small
                seed_dist <= seed_tol_grad && step_dist <= (step_tol * 0.38).max(4.5) && edge_val < edge_barrier * 0.72
            };

            if pass {
                visited[nidx] = true;
                region[nidx] = true;
                queue.push_back((nx, ny));
            }
        }
    }

    // 3. Fast 1-pass morphological hole-fill inside the selected region (eliminates noisy 1-2px islands)
    let mut filled = region.clone();
    for y in 1..hu.saturating_sub(1) {
        for x in 1..wu.saturating_sub(1) {
            let idx = y * wu + x;
            if region[idx] {
                continue;
            }
            let mut cnt = 0u8;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nidx = ((y as isize + dy) as usize) * wu + ((x as isize + dx) as usize);
                    if region[nidx] {
                        cnt += 1;
                    }
                }
            }
            if cnt >= 5 {
                filled[idx] = true;
            }
        }
    }

    let mut changed = 0usize;
    for (idx, &in_reg) in filled.iter().enumerate() {
        if !in_reg {
            continue;
        }
        if subtract {
            if selection.data[idx] > 0 {
                selection.data[idx] = 0;
                changed += 1;
            }
        } else if selection.data[idx] == 0 {
            selection.data[idx] = 255;
            changed += 1;
        }
    }
    changed
}

/// Contiguous Magic Wand flood-fill selection from `(start_x, start_y)` (uses Smart Edge-Aware v2).
pub fn magic_wand_select(
    raw_subject: &RgbaImage,
    selection: &mut SelectionMask,
    start_x: i32,
    start_y: i32,
    tolerance: i32,
    additive: bool,
) -> usize {
    magic_wand_select_smart(raw_subject, selection, start_x, start_y, tolerance, additive, false, true)
}

/// Erases all Magic Wand selected pixels into `manual_mask` (sets to `1` = force erase).
pub fn erase_selection_into_mask(mask: &mut ManualMask, selection: &SelectionMask) -> usize {
    if mask.width != selection.width || mask.height != selection.height {
        return 0;
    }
    let mut count = 0usize;
    for (m, &s) in mask.data.iter_mut().zip(selection.data.iter()) {
        if s > 0 {
            *m = 1;
            count += 1;
        }
    }
    count
}

/// Per-pixel Dodge (lighten) & Burn (darken) sculpt map in subject space.
/// `128` = neutral, `>128` = Dodge (highlight), `<128` = Burn (shadow).
#[derive(Debug, Clone)]
pub struct DodgeBurnLayer {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl DodgeBurnLayer {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![128; (width as usize) * (height as usize)],
        }
    }

    pub fn clear(&mut self) {
        self.data.fill(128);
    }

    pub fn has_edits(&self) -> bool {
        self.data.iter().any(|&v| v != 128)
    }

    /// `delta_sign`: `+1.0` for Dodge (lighten), `-1.0` for Burn (darken).
    pub fn paint_circle(&mut self, cx: i32, cy: i32, radius_px: i32, delta_sign: f32, strength: f32) {
        let r = radius_px.max(1);
        let rf = r as f32;
        let str_amt = strength.clamp(0.05, 1.0) * 14.0 * delta_sign;
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.width as i32 - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.height as i32 - 1);
        for y in y0..=y1 {
            let dy = (y - cy) as f32;
            for x in x0..=x1 {
                let dx = (x - cx) as f32;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= rf {
                    let falloff = (1.0 - (dist / rf).powi(2)).powi(2);
                    let idx = (y as u32 * self.width + x as u32) as usize;
                    let cur = self.data[idx] as f32;
                    self.data[idx] = (cur + str_amt * falloff).clamp(8.0, 248.0).round() as u8;
                }
            }
        }
    }

    pub fn paint_stroke(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius_px: i32,
        delta_sign: f32,
        strength: f32,
    ) {
        let dx = (x1 - x0) as f32;
        let dy = (y1 - y0) as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let step = (radius_px as f32 * 0.4).max(1.0);
        let steps = (dist / step).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let cx = (x0 as f32 + dx * t).round() as i32;
            let cy = (y0 as f32 + dy * t).round() as i32;
            self.paint_circle(cx, cy, radius_px, delta_sign, strength * 0.45);
        }
    }
}

/// Applies manual Dodge & Burn highlights/shadows onto `img`.
pub fn apply_dodge_burn_layer(img: &mut RgbaImage, db: &DodgeBurnLayer) {
    if img.width() != db.width || img.height() != db.height || !db.has_edits() {
        return;
    }
    let (w, h) = img.dimensions();
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel_mut(x, y);
            if p[3] == 0 {
                continue;
            }
            let v = db.data[(y * w + x) as usize];
            if v == 128 {
                continue;
            }
            let delta = (v as f32 - 128.0) / 120.0; // -1.0..+1.0
            let factor = if delta >= 0.0 {
                1.0 + delta * 0.55
            } else {
                1.0 + delta * 0.52
            };
            // Subtle warm lift on Dodge, rich deep shadow on Burn
            let r = (p[0] as f32 * factor + delta.max(0.0) * 10.0).clamp(0.0, 255.0);
            let g = (p[1] as f32 * factor + delta.max(0.0) * 7.0).clamp(0.0, 255.0);
            let b = (p[2] as f32 * factor + delta.max(0.0) * 4.0).clamp(0.0, 255.0);
            p[0] = r.round() as u8;
            p[1] = g.round() as u8;
            p[2] = b.round() as u8;
        }
    }
}

/// Non-destructive local painterly Smudge/Smooth stroke on an `RgbaImage` (skin/cloth smoothing).
pub fn apply_smudge_stroke(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, radius_px: i32, strength: f32) {
    let (w, h) = img.dimensions();
    let r = radius_px.clamp(2, 60);
    let rf = r as f32;
    let amt = strength.clamp(0.1, 1.0) * 0.55;
    let dx = (x1 - x0) as f32;
    let dy = (y1 - y0) as f32;
    let dist = (dx * dx + dy * dy).sqrt();
    let step = (rf * 0.45).max(1.0);
    let steps = (dist / step).ceil().max(1.0) as i32;

    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let cx = (x0 as f32 + dx * t).round() as i32;
        let cy = (y0 as f32 + dy * t).round() as i32;
        let bx0 = (cx - r).max(1);
        let bx1 = (cx + r).min(w as i32 - 2);
        let by0 = (cy - r).max(1);
        let by1 = (cy + r).min(h as i32 - 2);
        if bx0 > bx1 || by0 > by1 {
            continue;
        }
        let bw = (bx1 - bx0 + 1) as usize;
        let bh = (by1 - by0 + 1) as usize;
        let mut copy = vec![[0u8; 4]; bw * bh];
        for y in by0..=by1 {
            for x in bx0..=bx1 {
                copy[((y - by0) as usize) * bw + (x - bx0) as usize] = img.get_pixel(x as u32, y as u32).0;
            }
        }
        for y in by0..=by1 {
            let fy = (y - cy) as f32;
            for x in bx0..=bx1 {
                let fx = (x - cx) as f32;
                let d = (fx * fx + fy * fy).sqrt();
                if d > rf {
                    continue;
                }
                let falloff = (1.0 - (d / rf).powi(2)).clamp(0.0, 1.0) * amt;
                let cur = copy[((y - by0) as usize) * bw + (x - bx0) as usize];
                if cur[3] == 0 {
                    continue;
                }
                // Edge-preserving 3x3 local average so pores smooth without blurring hard eyes/glasses
                let mut sr = 0.0f32;
                let mut sg = 0.0f32;
                let mut sb = 0.0f32;
                let mut sw = 0.0f32;
                for oy in -1..=1 {
                    for ox in -1..=1 {
                        let nx = (x + ox).clamp(bx0, bx1);
                        let ny = (y + oy).clamp(by0, by1);
                        let nb = copy[((ny - by0) as usize) * bw + (nx - bx0) as usize];
                        if nb[3] == 0 {
                            continue;
                        }
                        let diff = (nb[0] as f32 - cur[0] as f32).abs()
                            + (nb[1] as f32 - cur[1] as f32).abs()
                            + (nb[2] as f32 - cur[2] as f32).abs();
                        let w_edge = (-diff * diff / (2.0 * 55.0 * 55.0)).exp();
                        sr += nb[0] as f32 * w_edge;
                        sg += nb[1] as f32 * w_edge;
                        sb += nb[2] as f32 * w_edge;
                        sw += w_edge;
                    }
                }
                if sw > 0.001 {
                    let p = img.get_pixel_mut(x as u32, y as u32);
                    p[0] = (cur[0] as f32 * (1.0 - falloff) + (sr / sw) * falloff).clamp(0.0, 255.0).round() as u8;
                    p[1] = (cur[1] as f32 * (1.0 - falloff) + (sg / sw) * falloff).clamp(0.0, 255.0).round() as u8;
                    p[2] = (cur[2] as f32 * (1.0 - falloff) + (sb / sw) * falloff).clamp(0.0, 255.0).round() as u8;
                }
            }
        }
    }
}

/// Detects whether a photo is predominantly black-and-white / grayscale or vintage sepia.
pub fn is_likely_black_and_white(img: &RgbaImage) -> bool {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return false;
    }
    let step_x = (w / 48).max(1);
    let step_y = (h / 48).max(1);
    let mut chroma_sum = 0.0f64;
    let mut count = 0u64;
    for y in (0..h).step_by(step_y as usize) {
        for x in (0..w).step_by(step_x as usize) {
            let p = img.get_pixel(x, y);
            if p[3] < 40 {
                continue;
            }
            let max_c = p[0].max(p[1]).max(p[2]) as f64;
            let min_c = p[0].min(p[1]).min(p[2]) as f64;
            chroma_sum += max_c - min_c;
            count += 1;
        }
    }
    if count == 0 {
        return false;
    }
    // Average RGB spread < 18 indicates grayscale or light sepia B&W photo
    (chroma_sum / count as f64) < 18.0
}

/// Fast perceptual color distance (redmean-weighted Delta-E approximation in 0..~255 range).
#[inline]
fn perceptual_distance(a: [u8; 3], b: [u8; 3]) -> f32 {
    let r_mean = (a[0] as f32 + b[0] as f32) * 0.5;
    let dr = a[0] as f32 - b[0] as f32;
    let dg = a[1] as f32 - b[1] as f32;
    let db = a[2] as f32 - b[2] as f32;
    let wr = 2.0 + r_mean / 256.0;
    let wg = 4.0;
    let wb = 2.0 + (255.0 - r_mean) / 256.0;
    ((wr * dr * dr + wg * dg * dg + wb * db * db) / 9.0).sqrt()
}

/// Samples up to 6 representative background colors along the top and upper-side borders
/// (never sampling the bottom corners where shoulders/uniforms sit).
fn sample_top_background_colors(img: &RgbaImage) -> Vec<[u8; 3]> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return vec![[240, 240, 240]];
    }
    let patch = (w.min(h) / 28).clamp(1, 8);
    let coords = [
        (0, 0),
        (w / 4, 0),
        ((w * 3 / 4).min(w.saturating_sub(patch)), 0),
        (w.saturating_sub(patch), 0),
        (0, (h / 4).min(h.saturating_sub(patch))),
        (w.saturating_sub(patch), (h / 4).min(h.saturating_sub(patch))),
    ];

    let mut raw_samples = Vec::with_capacity(6);
    for (sx, sy) in coords {
        let mut r_sum = 0u64;
        let mut g_sum = 0u64;
        let mut b_sum = 0u64;
        let mut count = 0u64;
        for y in sy..(sy + patch).min(h) {
            for x in sx..(sx + patch).min(w) {
                let p = img.get_pixel(x, y);
                if p[3] > 20 {
                    r_sum += p[0] as u64;
                    g_sum += p[1] as u64;
                    b_sum += p[2] as u64;
                    count += 1;
                }
            }
        }
        if count > 0 {
            let c = [
                (r_sum / count) as u8,
                (g_sum / count) as u8,
                (b_sum / count) as u8,
            ];
            // Deduplicate nearly-identical samples for faster inner loop
            if !raw_samples
                .iter()
                .any(|prev| perceptual_distance(*prev, c) < 8.0)
            {
                raw_samples.push(c);
            }
        }
    }
    if raw_samples.is_empty() {
        raw_samples.push([240, 240, 240]);
    }
    raw_samples
}

/// Computes a fast luminance + chroma Sobel gradient magnitude map (0.0..=255.0).
fn compute_edge_map(img: &RgbaImage) -> Vec<f32> {
    let (w, h) = img.dimensions();
    let total = (w as usize) * (h as usize);
    let mut luma = vec![0.0f32; total];
    for (i, p) in img.pixels().enumerate() {
        luma[i] = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    }

    let mut edges = vec![0.0f32; total];
    if w < 3 || h < 3 {
        return edges;
    }
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let idx = (y * w + x) as usize;
            let tl = luma[((y - 1) * w + (x - 1)) as usize];
            let tc = luma[((y - 1) * w + x) as usize];
            let tr = luma[((y - 1) * w + (x + 1)) as usize];
            let ml = luma[(y * w + (x - 1)) as usize];
            let mr = luma[(y * w + (x + 1)) as usize];
            let bl = luma[((y + 1) * w + (x - 1)) as usize];
            let bc = luma[((y + 1) * w + x) as usize];
            let br = luma[((y + 1) * w + (x + 1)) as usize];

            let gx = -tl + tr - 2.0 * ml + 2.0 * mr - bl + br;
            let gy = -tl - 2.0 * tc - tr + bl + 2.0 * bc + br;
            edges[idx] = ((gx * gx + gy * gy).sqrt() * 0.25).min(255.0);
        }
    }
    edges
}

/// Central portrait bust protection factor in `0.0..=1.0` (1.0 = core face/chest, 0.0 = outer background).
#[inline]
fn portrait_subject_protection(x: u32, y: u32, w: u32, h: u32) -> f32 {
    let nx = (x as f32 + 0.5) / w.max(1) as f32;
    let ny = (y as f32 + 0.5) / h.max(1) as f32;

    let hx = (nx - 0.5) / 0.21;
    let hy = (ny - 0.36) / 0.23;
    let head_d2 = hx * hx + hy * hy;

    let tx = (nx - 0.5) / 0.36;
    let ty = (ny - 0.88) / 0.32;
    let torso_d2 = tx * tx + ty * ty;

    let min_d2 = head_d2.min(torso_d2);
    if min_d2 >= 1.0 {
        0.0
    } else {
        (1.0 - min_d2).clamp(0.0, 1.0)
    }
}

/// Removes background with precision-calibrated `removal_strength` + optional manual pixel brush mask.
pub fn apply_background_removal(
    subject: &RgbaImage,
    params: &PortraitParams,
    manual_mask: Option<&ManualMask>,
) -> RgbaImage {
    let mut out = subject.clone();
    let (w, h) = out.dimensions();
    if w == 0 || h == 0 {
        return out;
    }

    let strength_norm = (params.removal_strength.clamp(0, 100) as f32) / 100.0;
    let softness_norm = (params.edge_softness.clamp(0, 100) as f32) / 100.0;

    // Non-linear perceptual response curve: fine precision at 5..45%, strong expansion at 50..100%
    let hard_thresh = (strength_norm.powf(1.25)) * 118.0;
    let soft_band = (softness_norm * 42.0).max(1.5);
    let max_thresh = hard_thresh + soft_band;

    let run_auto = !matches!(
        params.bg_removal_mode,
        BgRemovalMode::Off | BgRemovalMode::ManualBrushOnly
    ) && params.removal_strength > 0;

    if run_auto {
        match params.bg_removal_mode {
            BgRemovalMode::Off | BgRemovalMode::ManualBrushOnly => {}
            BgRemovalMode::SoftPortraitBlend => {
                let feather = (0.12 + softness_norm * 0.30).clamp(0.08, 0.46);
                let tightness = (0.62 + strength_norm * 0.55).clamp(0.55, 1.25);
                for y in 0..h {
                    let ny = (y as f32 + 0.5) / h as f32;
                    for x in 0..w {
                        let nx = (x as f32 + 0.5) / w as f32;
                        let hx = (nx - 0.5) / (0.34 / tightness);
                        let hy = (ny - 0.40) / (0.36 / tightness);
                        let tx = (nx - 0.5) / (0.54 / tightness);
                        let ty = (ny - 0.96) / (0.48 / tightness);
                        let d = (hx * hx + hy * hy).min(tx * tx + ty * ty).sqrt();
                        if d > 1.0 {
                            let t = ((d - 1.0) / feather).clamp(0.0, 1.0);
                            let alpha_mul = 1.0 - t * t * (3.0 - 2.0 * t);
                            let p = out.get_pixel_mut(x, y);
                            p[3] = ((p[3] as f32) * alpha_mul).round() as u8;
                        }
                    }
                }
            }
            BgRemovalMode::PickedColor => {
                let target = params.picked_bg_color;
                for p in out.pixels_mut() {
                    if p[3] == 0 {
                        continue;
                    }
                    let d = perceptual_distance([p[0], p[1], p[2]], target);
                    if d <= hard_thresh {
                        p[3] = 0;
                    } else if d < max_thresh {
                        let t = (d - hard_thresh) / soft_band;
                        p[3] = ((p[3] as f32) * t.clamp(0.0, 1.0)).round() as u8;
                    }
                }
                if params.edge_softness >= 8 {
                    soften_alpha_edges(&mut out, 1);
                }
            }
            BgRemovalMode::AutomaticTopCorners | BgRemovalMode::SmartPortrait => {
                let is_smart = params.bg_removal_mode == BgRemovalMode::SmartPortrait;
                let bg_colors = sample_top_background_colors(&out);
                let edges = if is_smart {
                    compute_edge_map(&out)
                } else {
                    Vec::new()
                };

                let total = (w as usize) * (h as usize);
                let mut visited = vec![false; total];
                let mut dist_map = vec![f32::MAX; total];
                let mut queue = VecDeque::new();

                let min_bg_dist = |rgb: [u8; 3]| -> f32 {
                    bg_colors
                        .iter()
                        .map(|c| perceptual_distance(rgb, *c))
                        .fold(f32::MAX, f32::min)
                };

                // Seed top edge and upper 76% of left/right borders
                let side_limit = ((h as f32) * 0.76).round() as u32;
                for x in 0..w {
                    let idx = x as usize;
                    let p = out.get_pixel(x, 0);
                    let d = if p[3] == 0 {
                        0.0
                    } else {
                        min_bg_dist([p[0], p[1], p[2]])
                    };
                    if d < max_thresh {
                        visited[idx] = true;
                        dist_map[idx] = d;
                        queue.push_back((x, 0u32));
                    }
                }
                for y in 1..side_limit.min(h) {
                    for &x in &[0, w - 1] {
                        let idx = (y * w + x) as usize;
                        if !visited[idx] {
                            let p = out.get_pixel(x, y);
                            let d = if p[3] == 0 {
                                0.0
                            } else {
                                min_bg_dist([p[0], p[1], p[2]])
                            };
                            if d < max_thresh {
                                visited[idx] = true;
                                dist_map[idx] = d;
                                queue.push_back((x, y));
                            }
                        }
                    }
                }

                // Dynamic edge barrier & neighbor step that scale cleanly with Removal strength
                let edge_barrier = 18.0 + strength_norm * 58.0;
                let step_limit = 14.0 + strength_norm * 64.0;
                // Protection relaxes smoothly when user pushes Removal strength higher
                let prot_weight = (0.56 - strength_norm * 0.24).clamp(0.28, 0.56);

                while let Some((cx, cy)) = queue.pop_front() {
                    let cp = out.get_pixel(cx, cy);
                    let c_rgb = [cp[0], cp[1], cp[2]];

                    let neighbors = [
                        cx.checked_sub(1).map(|nx| (nx, cy)),
                        (cx + 1 < w).then_some((cx + 1, cy)),
                        cy.checked_sub(1).map(|ny| (cx, ny)),
                        (cy + 1 < h).then_some((cx, cy + 1)),
                    ];

                    for (nx, ny) in neighbors.into_iter().flatten() {
                        let idx = (ny * w + nx) as usize;
                        if visited[idx] {
                            continue;
                        }
                        let np = out.get_pixel(nx, ny);
                        if np[3] == 0 {
                            visited[idx] = true;
                            dist_map[idx] = 0.0;
                            queue.push_back((nx, ny));
                            continue;
                        }
                        let n_rgb = [np[0], np[1], np[2]];
                        let d_seed = min_bg_dist(n_rgb);

                        if is_smart {
                            let prot = portrait_subject_protection(nx, ny, w, h);
                            let local_max = max_thresh * (1.0 - prot * prot_weight);
                            let d_step = perceptual_distance(c_rgb, n_rgb);
                            let edge_val = edges[idx];

                            if d_seed < local_max
                                && d_step < step_limit
                                && (edge_val < edge_barrier || d_seed < local_max * 0.52)
                            {
                                visited[idx] = true;
                                dist_map[idx] = d_seed;
                                queue.push_back((nx, ny));
                            }
                        } else if d_seed < max_thresh {
                            visited[idx] = true;
                            dist_map[idx] = d_seed;
                            queue.push_back((nx, ny));
                        }
                    }
                }

                // Subject visibility safety guard: prevents accidental 100% wipeout of the portrait
                let mut core_total = 0u64;
                let mut core_removed = 0u64;
                for y in (h / 5)..(h * 4 / 5).max(h / 5 + 1) {
                    for x in (w / 4)..(w * 3 / 4).max(w / 4 + 1) {
                        core_total += 1;
                        let idx = (y * w + x) as usize;
                        if visited[idx] && dist_map[idx] <= hard_thresh {
                            core_removed += 1;
                        }
                    }
                }

                let safe_to_apply =
                    core_total == 0 || (core_removed as f32 / core_total as f32) < 0.85;

                if safe_to_apply {
                    for y in 0..h {
                        for x in 0..w {
                            let idx = (y * w + x) as usize;
                            if visited[idx] {
                                let d = dist_map[idx];
                                let p = out.get_pixel_mut(x, y);
                                if d <= hard_thresh {
                                    p[3] = 0;
                                } else {
                                    let t = ((d - hard_thresh) / soft_band).clamp(0.0, 1.0);
                                    // Smoothstep alpha ramp for crisp yet natural hair/shoulder edges
                                    let smooth_t = t * t * (3.0 - 2.0 * t);
                                    p[3] = ((p[3] as f32) * smooth_t).round() as u8;
                                }
                            }
                        }
                    }
                    if params.edge_softness >= 8 {
                        let passes = if params.edge_softness >= 55 { 2 } else { 1 };
                        soften_alpha_edges(&mut out, passes);
                    }
                }
            }
        }
    }

    // Apply manual pixel brush overrides (works in ALL modes, including ManualBrushOnly!)
    if let Some(mask) = manual_mask {
        if mask.width == w && mask.height == h {
            let mut has_edits = false;
            for y in 0..h {
                for x in 0..w {
                    let m = mask.data[(y * w + x) as usize];
                    if m == 1 {
                        out.get_pixel_mut(x, y)[3] = 0;
                        has_edits = true;
                    } else if m == 2 {
                        let orig_a = subject.get_pixel(x, y)[3];
                        out.get_pixel_mut(x, y)[3] = orig_a;
                        has_edits = true;
                    }
                }
            }
            if has_edits && params.edge_softness >= 8 {
                soften_alpha_edges(&mut out, 1);
            }
        }
    }

    // Precision Zero-Halo PNG Cutout Refinement (dust removal + edge choke + foreground RGB decontamination)
    if !matches!(params.bg_removal_mode, BgRemovalMode::Off) || manual_mask.is_some() {
        refine_cutout_zero_halo(
            &mut out,
            params.cutout_choke,
            params.cutout_decontaminate,
            params.edge_softness,
        );
    }

    out
}

/// Applies our offline-trained **Deep HOI4 Mini-AI v2** (`16 -> 64 -> 48 -> 24 -> 2` MLP)
/// trained on 463,482 augmented pixels from 9 Paradox HOI4 painted portraits + official HOI4
/// artist subdermal color zones (forehead warmth, cheek/nose/ear blush, lips, cool jaw shadow).
/// Adaptive Paradox HOI4 Studio Exposure & Overexposure Recovery (Carmain + Ganjaslayer "Source Prep").
/// Rescues blown-out/chalky historical B&W faces (like overexposed scans) and lifts murky dark photos
/// so the face always sits in the authentic Paradox tonal sculpting range (p08≈0.13, p50≈0.42, p94≈0.73).
pub fn normalize_hoi4_portrait_exposure(img: &mut RgbaImage, strength: f32) {
    let str_amt = strength.clamp(0.0, 1.0);
    if str_amt <= 0.01 {
        return;
    }
    let (w, h) = img.dimensions();
    if w < 8 || h < 8 {
        return;
    }

    let mut min_x = w;
    let mut max_x = 0u32;
    let mut min_y = h;
    let mut max_y = 0u32;
    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x, y)[3] > 32 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x >= max_x || min_y >= max_y {
        min_x = 0;
        max_x = w - 1;
        min_y = 0;
        max_y = h - 1;
    }
    let bw_w = (max_x - min_x).max(1) as f32;
    let bw_h = (max_y - min_y).max(1) as f32;

    // Sample face-zone luminance histogram (256 bins)
    let mut hist = [0u32; 256];
    let mut total = 0u32;
    let fx0 = (min_x as f32 + bw_w * 0.20) as u32;
    let fx1 = (min_x as f32 + bw_w * 0.80) as u32;
    let fy0 = (min_y as f32 + bw_h * 0.14) as u32;
    let fy1 = (min_y as f32 + bw_h * 0.66) as u32;

    for y in fy0.min(h - 1)..=fy1.min(h - 1) {
        for x in fx0.min(w - 1)..=fx1.min(w - 1) {
            let p = img.get_pixel(x, y);
            if p[3] > 64 {
                let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
                    .clamp(0.0, 255.0) as usize;
                hist[l] += 1;
                total += 1;
            }
        }
    }
    if total < 64 {
        return;
    }

    let pct = |q: f32| -> f32 {
        let target = (total as f32 * q) as u32;
        let mut acc = 0u32;
        for (i, &c) in hist.iter().enumerate() {
            acc += c;
            if acc >= target {
                return i as f32 / 255.0;
            }
        }
        1.0
    };

    let p08 = pct(0.08).clamp(0.02, 0.45);
    let p50 = pct(0.50).clamp(p08 + 0.08, 0.88);
    let p94 = pct(0.94).clamp(p50 + 0.06, 0.99);

    // Paradox Vanilla studio luminance anchors (measured directly from official HOI4 portraits)
    let t08 = 0.13f32;
    let t50 = 0.43f32;
    let t94 = 0.75f32;

    // Build 256-entry smooth monotonic LUT
    let mut lut = [0.0f32; 256];
    for i in 0..256 {
        let x = i as f32 / 255.0;
        let mapped = if x <= p08 {
            let u = (x / p08.max(1e-4)).clamp(0.0, 1.0);
            u * t08
        } else if x <= p50 {
            let u = ((x - p08) / (p50 - p08).max(1e-4)).clamp(0.0, 1.0);
            // Slight S-curve smoothness
            let s = u * u * (3.0 - 2.0 * u) * 0.20 + u * 0.80;
            t08 + s * (t50 - t08)
        } else if x <= p94 {
            let u = ((x - p50) / (p94 - p50).max(1e-4)).clamp(0.0, 1.0);
            t50 + u * (t94 - t50)
        } else {
            let u = ((x - p94) / (1.0 - p94).max(1e-4)).clamp(0.0, 1.0);
            t94 + u.powf(0.85) * (0.94 - t94)
        };
        lut[i] = (x * (1.0 - str_amt) + mapped * str_amt).clamp(0.0, 1.0);
    }

    for p in img.pixels_mut() {
        if p[3] < 8 {
            continue;
        }
        let r = p[0] as f32 / 255.0;
        let g = p[1] as f32 / 255.0;
        let b = p[2] as f32 / 255.0;
        let luma = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 1.0);
        let idx = (luma * 255.0).round().clamp(0.0, 255.0) as usize;
        let nl = lut[idx];
        let ratio = if luma > 0.008 {
            (nl / luma).clamp(0.38, 2.10)
        } else {
            1.0
        };
        // Blend proportional scaling with additive luminance shift to keep saturation natural
        let dl = nl - luma;
        let nr = (r * ratio * 0.72 + (r + dl) * 0.28).clamp(0.0, 1.0);
        let ng = (g * ratio * 0.72 + (g + dl) * 0.28).clamp(0.0, 1.0);
        let nb = (b * ratio * 0.72 + (b + dl) * 0.28).clamp(0.0, 1.0);
        p[0] = (nr * 255.0).round() as u8;
        p[1] = (ng * 255.0).round() as u8;
        p[2] = (nb * 255.0).round() as u8;
    }
}

/// Evaluates a piecewise-linear RGB gradient map at luminance `t in [0, 1]`.
#[inline]
fn eval_gradient_map(stops: &[(f32, [f32; 3])], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let u = ((t - t0) / (t1 - t0).max(1e-5)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * u,
                c0[1] + (c1[1] - c0[1]) * u,
                c0[2] + (c1[2] - c0[2]) * u,
            ];
        }
    }
    stops[stops.len() - 1].1
}

/// Deep Semantic HOI4 Master Neural Engine v4 (18 -> 64 -> 48 -> 32 -> 7):
/// 1) Rescues overexposure & flattens film/halftone grain with edge-preserving oil smoothing.
/// 2) Runs the 95.2%-accurate 5-class semantic segmenter [Skin, Hair/Mustache, Uniform, Shirt, Lips].
/// 3) Maps each semantic region through authentic Paradox HOI4 6-stop luminance gradient maps
///    (measured directly from official HOI4 portraits + CaptainLuck & Carmain artist guides).
/// 4) Adds Carmain's subdermal color zones (golden forehead, rosy cheeks/nose, cool under-eye/jaw)
///    and Rootel's Linear-Dodge creamy oil-paint specular sheen on nose/forehead/cheekbones.
pub fn apply_hoi4_bw_colorization(subject: &RgbaImage, params: &PortraitParams) -> RgbaImage {
    let strength = (params.colorize_strength.clamp(0, 100) as f32) / 100.0;
    if !params.colorize_bw || strength <= 0.001 {
        return subject.clone();
    }

    let (w, h) = subject.dimensions();
    if w == 0 || h == 0 {
        return subject.clone();
    }

    // Step 1: Adaptive Paradox Exposure Normalization + Gentle Edge-Tight Film-Grain Denoise
    // (Preserves razor-sharp eyes, eyelids, glasses, mustache strands, and wrinkles!)
    let mut pre = subject.clone();
    normalize_hoi4_portrait_exposure(&mut pre, 0.85);
    pre = apply_bilateral_surface_smooth(&pre, 34, 1);

    let mut min_x = w;
    let mut max_x = 0u32;
    let mut min_y = h;
    let mut max_y = 0u32;
    for y in 0..h {
        for x in 0..w {
            if pre.get_pixel(x, y)[3] > 32 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x >= max_x || min_y >= max_y {
        min_x = 0;
        max_x = w - 1;
        min_y = 0;
        max_y = h - 1;
    }

    let bw_w = (max_x - min_x).max(1) as f32;
    let bw_h = (max_y - min_y).max(1) as f32;
    let collar_shift = (params.collar_offset.clamp(-30, 30) as f32) / 100.0;

    let wu = w as usize;
    let hu = h as usize;
    let mut luma_buf = vec![0.0f32; wu * hu];
    for y in 0..hu {
        for x in 0..wu {
            let p = pre.get_pixel(x as u32, y as u32);
            luma_buf[y * wu + x] =
                (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
        }
    }

    // O(1) integral images for multi-scale context (small, medium, large boxes matching v4 training)
    let stride = wu + 1;
    let mut int_y = vec![0.0f64; (hu + 1) * stride];
    let mut int_y2 = vec![0.0f64; (hu + 1) * stride];
    for y in 0..hu {
        let mut row_s = 0.0f64;
        let mut row_s2 = 0.0f64;
        for x in 0..wu {
            let v = luma_buf[y * wu + x] as f64;
            row_s += v;
            row_s2 += v * v;
            int_y[(y + 1) * stride + (x + 1)] = int_y[y * stride + (x + 1)] + row_s;
            int_y2[(y + 1) * stride + (x + 1)] = int_y2[y * stride + (x + 1)] + row_s2;
        }
    }

    let box_s = ((bw_w.max(bw_h) * 0.025).round() as i32).clamp(2, 8);
    let box_m = (box_s * 2 + 2).clamp(5, 18);
    let box_l = (box_m * 2).clamp(10, 32);

    let box_mean = |cx: i32, cy: i32, r: i32| -> (f32, f32) {
        let x0 = (cx - r).max(0) as usize;
        let x1 = (cx + r).min(w as i32 - 1) as usize;
        let y0 = (cy - r).max(0) as usize;
        let y1 = (cy + r).min(h as i32 - 1) as usize;
        let area = ((x1 - x0 + 1) * (y1 - y0 + 1)) as f64;
        let s1 = int_y[(y1 + 1) * stride + (x1 + 1)]
            - int_y[y0 * stride + (x1 + 1)]
            - int_y[(y1 + 1) * stride + x0]
            + int_y[y0 * stride + x0];
        let s2 = int_y2[(y1 + 1) * stride + (x1 + 1)]
            - int_y2[y0 * stride + (x1 + 1)]
            - int_y2[(y1 + 1) * stride + x0]
            + int_y2[y0 * stride + x0];
        let mean = (s1 / area) as f32;
        let var = (s2 / area - (mean as f64) * (mean as f64)).max(0.0);
        (mean, (var.sqrt() as f32 * 4.0).min(1.0))
    };

    // Authentic 6-stop Paradox Vanilla HOI4 Skin Gradient Map (measured directly from official HOI4 Stalin & leaders)
    const SKIN_STOPS: [(f32, [f32; 3]); 6] = [
        (0.00, [0.145, 0.062, 0.031]), // #251008 deep mahogany shadow
        (0.22, [0.353, 0.200, 0.118]), // #5a331e burnt sienna shadow (exact HOI4)
        (0.40, [0.518, 0.353, 0.267]), // #845a44 warm bronze mid-low (exact HOI4)
        (0.56, [0.675, 0.510, 0.424]), // #ac826c classic Paradox skin (CaptainLuck #a98a75)
        (0.76, [0.828, 0.663, 0.576]), // #d3a993 warm creamy peach highlight
        (0.96, [0.961, 0.835, 0.753]), // #f5d5c0 warm ivory specular peak
    ];

    // Authentic Paradox Hair / Mustache / Eyebrows Gradient Map (CaptainLuck #39291a)
    const HAIR_STOPS: [(f32, [f32; 3]); 5] = [
        (0.00, [0.055, 0.050, 0.048]), // #0e0d0c deep Paradox charcoal black
        (0.24, [0.165, 0.150, 0.138]), // #2a2623 neutral dark mustache/eyebrow
        (0.48, [0.320, 0.295, 0.275]), // #524b46 painted hair/mustache sheen
        (0.74, [0.625, 0.600, 0.575]), // #9f9993 silver-grey hair highlight
        (0.96, [0.885, 0.865, 0.835]), // #e2ddd5 clean ivory white hair
    ];

    // Clean White Shirt / Collar Gradient Map (cool shadow -> warm ivory)
    const SHIRT_STOPS: [(f32, [f32; 3]); 4] = [
        (0.00, [0.220, 0.225, 0.235]),
        (0.45, [0.535, 0.535, 0.525]),
        (0.75, [0.805, 0.790, 0.760]),
        (0.98, [0.945, 0.925, 0.890]),
    ];

    // Lips Gradient Map (CaptainLuck #69311d)
    const LIPS_STOPS: [(f32, [f32; 3]); 4] = [
        (0.00, [0.220, 0.080, 0.055]),
        (0.35, [0.475, 0.215, 0.145]),
        (0.65, [0.675, 0.375, 0.295]),
        (0.92, [0.875, 0.640, 0.565]),
    ];

    let (u_sh, u_mid, u_hi) = params.uniform_palette.tints();
    let uniform_stops: [(f32, [f32; 3]); 4] = [
        (0.00, [u_sh[0] * 0.45, u_sh[1] * 0.45, u_sh[2] * 0.45]),
        (0.28, u_sh),
        (0.62, u_mid),
        (0.96, u_hi),
    ];

    let warmth_bias = ((params.skin_warmth.clamp(0, 100) as f32) - 62.0) / 100.0;
    let subdermal = (params.subdermal_zones.clamp(0, 100) as f32) / 100.0;

    let mut out = pre.clone();
    for y in 0..h {
        let fy = y as f32;
        let ny = ((fy - min_y as f32) / bw_h - collar_shift * 0.5).clamp(0.0, 1.0);
        for x in 0..w {
            let p = out.get_pixel_mut(x, y);
            if p[3] == 0 {
                continue;
            }
            let r0 = p[0] as f32 / 255.0;
            let g0 = p[1] as f32 / 255.0;
            let b0 = p[2] as f32 / 255.0;
            let y_val = luma_buf[y as usize * wu + x as usize];

            let (ys, y_std) = box_mean(x as i32, y as i32, box_s);
            let (ym, _) = box_mean(x as i32, y as i32, box_m);
            let (yl, _) = box_mean(x as i32, y as i32, box_l);

            let xr = (x + 1).min(w - 1) as usize;
            let yb = (y + 1).min(h - 1) as usize;
            let gx = (luma_buf[y as usize * wu + xr] - y_val).abs();
            let gy = (luma_buf[yb * wu + x as usize] - y_val).abs();
            let grad = ((gx * gx + gy * gy).sqrt() * 3.0).min(1.0);

            let nx = (((x as f32 - min_x as f32) / bw_w) * 2.0 - 1.0).clamp(-1.0, 1.0);
            let w_face = (-(((nx / 0.55).powi(2) + ((ny - 0.39) / 0.30).powi(2)))).exp();
            let w_hair_top = (-(((nx / 0.62).powi(2) + ((ny - 0.14) / 0.16).powi(2)))).exp();
            let w_eyes = (-((((nx.abs() - 0.20) / 0.14).powi(2) + ((ny - 0.36) / 0.08).powi(2)))).exp();
            let w_mouth = (-(((nx / 0.20).powi(2) + ((ny - 0.56) / 0.075).powi(2)))).exp();
            let w_torso = 1.0 / (1.0 + (-(ny - 0.66) * 14.0).exp());
            let w_collar = (-(((nx / 0.26).powi(2) + ((ny - 0.76) / 0.16).powi(2)))).exp();

            let y_diff_s = ((y_val - ys) * 2.5).clamp(-1.0, 1.0);
            let y_diff_m = ((y_val - ym) * 2.5).clamp(-1.0, 1.0);
            let y_diff_l = ((y_val - yl) * 2.0).clamp(-1.0, 1.0);

            let feats = [
                y_val, ys, ym, yl,
                y_std, grad,
                nx, nx.abs(), ny,
                w_face, w_hair_top, w_eyes, w_mouth, w_torso, w_collar,
                y_diff_s, y_diff_m, y_diff_l,
            ];

            let (probs, ai_cb, ai_cr) = infer_hoi4_semantic(&feats);
            let mut p_skin = probs[0];
            let mut p_hair = probs[1];
            let mut p_unif = probs[2];
            let mut p_shirt = probs[3];
            let mut p_lips = probs[4];

            // Anatomical gating: white shirt & uniform NEVER bleed onto cheeks/forehead/ears!
            let shirt_gate = ((ny - 0.60) / 0.10).clamp(0.0, 1.0);
            let cap_gate = ((0.27 - ny) / 0.07).clamp(0.0, 1.0);
            let unif_gate = (((ny - 0.54) / 0.12).clamp(0.0, 1.0)).max(cap_gate * 0.90);
            let leaked_shirt = p_shirt * (1.0 - shirt_gate);
            p_shirt *= shirt_gate;
            p_skin += leaked_shirt;

            let leaked_unif = p_unif * (1.0 - unif_gate);
            p_unif *= unif_gate;
            if ny < 0.28 && y_val < 0.42 {
                p_hair += leaked_unif;
            } else {
                p_skin += leaked_unif;
            }
            // If pixel sits in military cap crown zone (ny < 0.25) with mid-tone cloth luma, gently favor uniform over brown hair
            if ny < 0.25 && y_val > 0.16 && y_val < 0.62 {
                let cap_boost = ((0.25 - ny) / 0.12).clamp(0.0, 1.0) * 0.65;
                let shift = (p_hair + p_skin * 0.7) * cap_boost;
                p_hair *= 1.0 - cap_boost;
                p_skin *= 1.0 - cap_boost * 0.7;
                p_unif += shift;
            }

            // Smooth organic lip gating (zero rectangular box around mouth!)
            let lip_ell = (-(((nx / 0.14).powi(2) + ((ny - 0.56) / 0.042).powi(2)))).exp();
            let kept_lips = p_lips * lip_ell * 0.65;
            p_skin += p_lips - kept_lips;
            p_lips = kept_lips;

            // Enforce crisp collar separation below collar_offset
            if ny > 0.70 {
                let extra_u = ((ny - 0.70) / 0.10).clamp(0.0, 1.0);
                let shift = p_skin * extra_u * 0.72;
                p_skin -= shift;
                p_unif += shift;
            }
            // Protect dark hair, eyebrows, eyes & mustache from turning orange/skin-colored
            if y_val < 0.25 && ny < 0.64 {
                let dark_h = ((0.25 - y_val) / 0.20).clamp(0.0, 1.0) * 0.55;
                let shift = p_skin * dark_h;
                p_skin -= shift;
                p_hair += shift;
            }
            // Renormalize cleanly
            let psum = (p_skin + p_hair + p_unif + p_shirt + p_lips).max(1e-5);
            p_skin /= psum;
            p_hair /= psum;
            p_unif /= psum;
            p_shirt /= psum;
            p_lips /= psum;

            let mut c_skin = eval_gradient_map(&SKIN_STOPS, y_val);
            let c_hair = eval_gradient_map(&HAIR_STOPS, y_val);
            let c_unif = eval_gradient_map(&uniform_stops, y_val);
            let c_shirt = eval_gradient_map(&SHIRT_STOPS, y_val);
            let c_lips = eval_gradient_map(&LIPS_STOPS, y_val);

            // Carmain's authentic subdermal facial color zones on skin
            if subdermal > 0.01 && p_skin > 0.10 {
                let w_forehead = (-(((nx / 0.40).powi(2) + ((ny - 0.24) / 0.13).powi(2)))).exp();
                let w_cheek_l = (-((((nx + 0.22) / 0.21).powi(2) + ((ny - 0.44) / 0.15).powi(2)))).exp();
                let w_cheek_r = (-((((nx - 0.22) / 0.21).powi(2) + ((ny - 0.44) / 0.15).powi(2)))).exp();
                let w_nose = (-(((nx / 0.11).powi(2) + ((ny - 0.45) / 0.11).powi(2)))).exp();
                let w_jaw = (-(((nx / 0.34).powi(2) + ((ny - 0.60) / 0.11).powi(2)))).exp();

                let blush = (w_cheek_l + w_cheek_r + w_nose * 0.8).min(1.0) * subdermal;
                // Rosy crimson cheeks & nose tip
                c_skin[0] += blush * 0.045;
                c_skin[1] -= blush * 0.016;
                c_skin[2] -= blush * 0.018;
                // Warm golden forehead
                c_skin[0] += w_forehead * 0.022 * subdermal;
                c_skin[1] += w_forehead * 0.014 * subdermal;
                c_skin[2] -= w_forehead * 0.018 * subdermal;
                // Subtle cool 5-o'clock jaw & under-eye shadow
                let cool = (w_jaw * 0.65 + w_eyes * 0.55) * (1.0 - y_val).clamp(0.0, 1.0) * subdermal;
                c_skin[0] -= cool * 0.028;
                c_skin[1] -= cool * 0.010;
                c_skin[2] += cool * 0.020;
            }

            // User warmth calibration on skin
            c_skin[0] += warmth_bias * 0.075;
            c_skin[1] += warmth_bias * 0.025;
            c_skin[2] -= warmth_bias * 0.045;

            // Rootel's Linear-Dodge creamy oil-paint specular sheen on smooth bright skin ridges
            // (nose bridge, forehead peak, cheekbones — creates 3D Paradox painted volume!)
            if p_skin > 0.35 && y_val > 0.54 {
                let spec_t = ((y_val - 0.54) / 0.32).clamp(0.0, 1.0);
                let ridge = ((y_val - ym) * 3.5).clamp(0.0, 1.0);
                let sheen = (spec_t * spec_t * 0.55 + ridge * spec_t * 0.45) * 0.18 * p_skin;
                c_skin[0] += sheen * 1.05;
                c_skin[1] += sheen * 0.88;
                c_skin[2] += sheen * 0.74;
            }

            // Combine semantic gradient maps
            let mut gr = c_skin[0] * p_skin
                + c_hair[0] * p_hair
                + c_unif[0] * p_unif
                + c_shirt[0] * p_shirt
                + c_lips[0] * p_lips;
            let mut gg = c_skin[1] * p_skin
                + c_hair[1] * p_hair
                + c_unif[1] * p_unif
                + c_shirt[1] * p_shirt
                + c_lips[1] * p_lips;
            let mut gb = c_skin[2] * p_skin
                + c_hair[2] * p_hair
                + c_unif[2] * p_unif
                + c_shirt[2] * p_shirt
                + c_lips[2] * p_lips;

            // Blend 18% of the neural network's learned chroma nuance for natural face variation
            let ai_r = (y_val + 1.402 * ai_cr).clamp(0.0, 1.0);
            let ai_g = (y_val - 0.344136 * ai_cb - 0.714136 * ai_cr).clamp(0.0, 1.0);
            let ai_b = (y_val + 1.772 * ai_cb).clamp(0.0, 1.0);
            gr = (gr * 0.82 + ai_r * 0.18).clamp(0.0, 1.0);
            gg = (gg * 0.82 + ai_g * 0.18).clamp(0.0, 1.0);
            gb = (gb * 0.82 + ai_b * 0.18).clamp(0.0, 1.0);

            let fr = r0 * (1.0 - strength) + gr * strength;
            let fg = g0 * (1.0 - strength) + gg * strength;
            let fb = b0 * (1.0 - strength) + gb * strength;

            p[0] = (fr * 255.0).clamp(0.0, 255.0).round() as u8;
            p[1] = (fg * 255.0).clamp(0.0, 255.0).round() as u8;
            p[2] = (fb * 255.0).clamp(0.0, 255.0).round() as u8;
        }
    }

    out
}

/// Applies HOI4 artist lighting preparation (highlights recovery, shadow lift, and studio rim light
/// along the silhouette edge) directly onto the subject image.
fn apply_hoi4_lighting_and_rim(img: &mut RgbaImage, params: &PortraitParams) {
    let hi_rec = (params.highlights_recovery.clamp(0, 100) as f32) / 100.0;
    let sh_lift = (params.shadow_lift.clamp(0, 100) as f32) / 100.0;
    let rim = (params.rim_light.clamp(0, 100) as f32) / 100.0;

    if hi_rec <= 0.001 && sh_lift <= 0.001 && rim <= 0.001 {
        return;
    }

    let (w, h) = img.dimensions();
    let alpha_copy: Vec<u8> = if rim > 0.001 {
        img.pixels().map(|p| p[3]).collect()
    } else {
        Vec::new()
    };
    let rim_rad = ((w.max(h) as f32 * 0.012).round() as i32).clamp(2, 6);

    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel_mut(x, y);
            if p[3] < 8 {
                continue;
            }
            let mut r = p[0] as f32 / 255.0;
            let mut g = p[1] as f32 / 255.0;
            let mut b = p[2] as f32 / 255.0;

            let luma = 0.299 * r + 0.587 * g + 0.114 * b;

            // 1. Highlights recovery (pulls down blown-out forehead/nose glare)
            if hi_rec > 0.001 && luma > 0.62 {
                let t = ((luma - 0.62) / 0.38).clamp(0.0, 1.0);
                let pull = 1.0 - t * t * hi_rec * 0.26;
                r *= pull;
                g *= pull;
                b *= pull;
            }

            // 2. Shadow lift (reveals uniform & eye detail in dark historical photos)
            if sh_lift > 0.001 && luma < 0.42 {
                let t = ((0.42 - luma) / 0.42).clamp(0.0, 1.0);
                let boost = t * t * sh_lift * 0.16;
                r += boost;
                g += boost;
                b += boost * 1.05;
            }

            // 3. Signature HOI4 Studio Rim Light along upper/side silhouette edges
            if rim > 0.001 && !alpha_copy.is_empty() {
                let mut edge_open = 0.0f32;
                let samples = [
                    (x as i32 - rim_rad, y as i32),
                    (x as i32 + rim_rad, y as i32),
                    (x as i32, y as i32 - rim_rad),
                ];
                for (sx, sy) in samples {
                    if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
                        edge_open += 0.33;
                    } else if alpha_copy[(sy as u32 * w + sx as u32) as usize] < 60 {
                        edge_open += 0.33;
                    }
                }
                if edge_open > 0.05 {
                    // Gently lift darker hair/shoulder edges; never tint bright hair or white collars yellow!
                    let dark_att = (1.0 - luma).clamp(0.0, 1.0).powf(1.4);
                    let glow = edge_open * rim * 0.16 * dark_att;
                    r += glow;
                    g += glow * 0.99;
                    b += glow * 0.97;
                }
            }

            p[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            p[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            p[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

/// Crisp unsharp-mask detail pass (preserves sharp HOI4 eyes, hair, mustache, and medals).
fn apply_unsharp_detail(img: &mut RgbaImage, amount: i32) {
    let strength = (amount.clamp(0, 100) as f32) / 100.0 * 0.65;
    if strength <= 0.01 {
        return;
    }
    let (w, h) = img.dimensions();
    if w < 3 || h < 3 {
        return;
    }
    let src = img.clone();
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let c = src.get_pixel(x, y);
            let mut avg = [0.0f32; 3];
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let np = src.get_pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                    avg[0] += np[0] as f32;
                    avg[1] += np[1] as f32;
                    avg[2] += np[2] as f32;
                }
            }
            let dp = img.get_pixel_mut(x, y);
            for ch in 0..3 {
                let blur = avg[ch] / 9.0;
                let diff = c[ch] as f32 - blur;
                dp[ch] = (c[ch] as f32 + diff * strength).clamp(0.0, 255.0).round() as u8;
            }
        }
    }
}

/// Gently blurs only the alpha boundary (pixels adjacent to transparency) for clean anti-aliased edges.
fn soften_alpha_edges(img: &mut RgbaImage, passes: usize) {
    let (w, h) = img.dimensions();
    if w < 3 || h < 3 {
        return;
    }
    for _ in 0..passes {
        let src_alpha: Vec<u8> = img.pixels().map(|p| p[3]).collect();
        for y in 1..(h - 1) {
            for x in 1..(w - 1) {
                let idx = (y * w + x) as usize;
                let a = src_alpha[idx];
                let up = src_alpha[((y - 1) * w + x) as usize];
                let dn = src_alpha[((y + 1) * w + x) as usize];
                let lt = src_alpha[(y * w + (x - 1)) as usize];
                let rt = src_alpha[(y * w + (x + 1)) as usize];
                let min_n = a.min(up).min(dn).min(lt).min(rt);
                let max_n = a.max(up).max(dn).max(lt).max(rt);
                if max_n > min_n {
                    let ul = src_alpha[((y - 1) * w + (x - 1)) as usize] as u32;
                    let ur = src_alpha[((y - 1) * w + (x + 1)) as usize] as u32;
                    let dl = src_alpha[((y + 1) * w + (x - 1)) as usize] as u32;
                    let dr = src_alpha[((y + 1) * w + (x + 1)) as usize] as u32;
                    let weighted = (a as u32) * 4
                        + (up as u32 + dn as u32 + lt as u32 + rt as u32) * 2
                        + (ul + ur + dl + dr);
                    img.get_pixel_mut(x, y)[3] = (weighted / 16) as u8;
                }
            }
        }
    }
}

/// Fast Oil-Paint effect (intensity-binned neighborhood mode filter) blended with original.
fn apply_oil_paint(img: &RgbaImage, amount: i32, radius: i32) -> RgbaImage {
    let blend = (amount.clamp(0, 100) as f32) / 100.0;
    if blend <= 0.001 || radius <= 0 {
        return img.clone();
    }
    let (w, h) = img.dimensions();
    let r = radius.clamp(1, 8);
    const LEVELS: usize = 20;

    let mut out = RgbaImage::new(w, h);
    let raw = img.as_raw();
    let stride = (w * 4) as usize;

    for y in 0..h as i32 {
        let y0 = (y - r).max(0) as usize;
        let y1 = (y + r).min(h as i32 - 1) as usize;
        for x in 0..w as i32 {
            let x0 = (x - r).max(0) as usize;
            let x1 = (x + r).min(w as i32 - 1) as usize;

            let mut counts = [0u16; LEVELS];
            let mut sum_r = [0u32; LEVELS];
            let mut sum_g = [0u32; LEVELS];
            let mut sum_b = [0u32; LEVELS];

            for ny in y0..=y1 {
                let row_off = ny * stride;
                for nx in x0..=x1 {
                    let off = row_off + nx * 4;
                    let pr = raw[off] as u32;
                    let pg = raw[off + 1] as u32;
                    let pb = raw[off + 2] as u32;
                    let intensity = ((pr * 77 + pg * 150 + pb * 29) >> 8) as usize;
                    let bin = ((intensity * (LEVELS - 1)) / 255).min(LEVELS - 1);
                    counts[bin] += 1;
                    sum_r[bin] += pr;
                    sum_g[bin] += pg;
                    sum_b[bin] += pb;
                }
            }

            let mut best_bin = 0usize;
            let mut best_cnt = 0u16;
            for b in 0..LEVELS {
                if counts[b] > best_cnt {
                    best_cnt = counts[b];
                    best_bin = b;
                }
            }

            let c = best_cnt.max(1) as f32;
            let oil_r = sum_r[best_bin] as f32 / c;
            let oil_g = sum_g[best_bin] as f32 / c;
            let oil_b = sum_b[best_bin] as f32 / c;

            let orig = img.get_pixel(x as u32, y as u32);
            let fr = orig[0] as f32 * (1.0 - blend) + oil_r * blend;
            let fg = orig[1] as f32 * (1.0 - blend) + oil_g * blend;
            let fb = orig[2] as f32 * (1.0 - blend) + oil_b * blend;

            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    fr.clamp(0.0, 255.0).round() as u8,
                    fg.clamp(0.0, 255.0).round() as u8,
                    fb.clamp(0.0, 255.0).round() as u8,
                    orig[3],
                ]),
            );
        }
    }
    out
}

/// Applies saturation, contrast, and radial vignette in a single fast pass.
fn apply_color_and_vignette(img: &mut RgbaImage, params: &PortraitParams) {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let sat = (params.saturation.clamp(0, 200) as f32) / 100.0;
    let con = (params.contrast.clamp(0, 200) as f32) / 100.0;
    let vig = (params.vignette.clamp(0, 100) as f32) / 100.0;

    let cx = (w as f32) * 0.5;
    let cy = (h as f32) * 0.5;
    let inv_rx = 1.0 / cx.max(1.0);
    let inv_ry = 1.0 / cy.max(1.0);

    for y in 0..h {
        let dy = ((y as f32) + 0.5 - cy) * inv_ry;
        let dy2 = dy * dy;
        for x in 0..w {
            let dx = ((x as f32) + 0.5 - cx) * inv_rx;
            let dist2 = (dx * dx + dy2) * 0.5;

            let p = img.get_pixel_mut(x, y);
            let mut r = p[0] as f32;
            let mut g = p[1] as f32;
            let mut b = p[2] as f32;

            if (sat - 1.0).abs() > 0.001 {
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                r = luma + (r - luma) * sat;
                g = luma + (g - luma) * sat;
                b = luma + (b - luma) * sat;
            }

            if (con - 1.0).abs() > 0.001 {
                r = (r - 128.0) * con + 128.0;
                g = (g - 128.0) * con + 128.0;
                b = (b - 128.0) * con + 128.0;
            }

            if vig > 0.001 {
                let edge = ((dist2 - 0.18).max(0.0) / 0.82).clamp(0.0, 1.0);
                let factor = 1.0 - vig * 0.72 * edge * edge;
                r *= factor;
                g *= factor;
                b *= factor;
            }

            p[0] = r.clamp(0.0, 255.0).round() as u8;
            p[1] = g.clamp(0.0, 255.0).round() as u8;
            p[2] = b.clamp(0.0, 255.0).round() as u8;
        }
    }
}

/// Renders the complete HOI4 portrait at the requested `(target_w, target_h)` dimensions.
pub fn render_portrait(
    subject_cutout: Option<&RgbaImage>,
    background: &RgbaImage,
    params: &PortraitParams,
    target_w: u32,
    target_h: u32,
) -> RgbaImage {
    render_portrait_with_paint(subject_cutout, None, background, params, target_w, target_h)
}

/// Renders the complete HOI4 portrait with an optional manual `ColorPaintLayer`.
pub fn render_portrait_with_paint(
    subject_cutout: Option<&RgbaImage>,
    color_paint: Option<&ColorPaintLayer>,
    background: &RgbaImage,
    params: &PortraitParams,
    target_w: u32,
    target_h: u32,
) -> RgbaImage {
    let tw = target_w.max(1);
    let th = target_h.max(1);

    let mut canvas = if background.width() == tw && background.height() == th {
        background.clone()
    } else {
        imageops::resize(background, tw, th, imageops::FilterType::Lanczos3)
    };

    if let Some(subj_in) = subject_cutout {
        // Apply HOI4 lighting prep, Deep Mini-AI v2 colorization, manual Color Paint, and flip
        let mut working_subj: RgbaImage = subj_in.clone();
        if params.colorize_bw {
            working_subj = apply_hoi4_bw_colorization(&working_subj, params);
            if params.auto_hoi4_style {
                apply_hoi4_lighting_and_rim(&mut working_subj, params);
            }
        } else if params.auto_hoi4_style {
            normalize_hoi4_portrait_exposure(&mut working_subj, 0.55);
            apply_hoi4_lighting_and_rim(&mut working_subj, params);
        }
        if let Some(paint) = color_paint {
            if paint.has_paint() {
                apply_color_paint_layer(&mut working_subj, paint);
            }
        }
        if params.flip_horizontal {
            working_subj = imageops::flip_horizontal(&working_subj);
        }
        let subj = &working_subj;

        let sw = subj.width().max(1) as f32;
        let sh = subj.height().max(1) as f32;
        let cw = tw as f32;
        let ch = th as f32;

        let base_scale = (cw / sw).max(ch / sh);
        let zoom = (params.zoom_percent.clamp(20, 300) as f32) / 100.0;
        let scale = base_scale * zoom;

        let draw_w = (sw * scale).round().max(1.0) as u32;
        let draw_h = (sh * scale).round().max(1.0) as u32;

        let scaled_subj = imageops::resize(subj, draw_w, draw_h, imageops::FilterType::Lanczos3);

        let unit_scale_x = cw / 156.0;
        let unit_scale_y = ch / 210.0;
        let center_x = (cw - draw_w as f32) * 0.5 + (params.offset_x as f32) * unit_scale_x;
        let center_y = (ch - draw_h as f32) * 0.5 + (params.offset_y as f32) * unit_scale_y;

        let ox = center_x.round() as i32;
        let oy = center_y.round() as i32;

        // Soft TNO / HOI4 ambient contact shadow behind subject silhouette so it blends into backdrop
        if params.auto_hoi4_style && params.bg_shadow_halo > 0 {
            let halo_str = (params.bg_shadow_halo.clamp(0, 100) as f32 / 100.0) * 0.34;
            let sh_off_x = (2.2 * unit_scale_x).round() as i32;
            let sh_off_y = (3.0 * unit_scale_y).round() as i32;
            let rad = (3.5 * unit_scale_x).round().clamp(2.0, 8.0) as i32;
            // Build lightweight silhouette alpha map in canvas space
            let mut sil = vec![0.0f32; (tw * th) as usize];
            for y in 0..th as i32 {
                let sy = y - oy - sh_off_y;
                if sy < 0 || sy >= draw_h as i32 {
                    continue;
                }
                for x in 0..tw as i32 {
                    let sx = x - ox - sh_off_x;
                    if sx < 0 || sx >= draw_w as i32 {
                        continue;
                    }
                    sil[(y as u32 * tw + x as u32) as usize] =
                        scaled_subj.get_pixel(sx as u32, sy as u32)[3] as f32 / 255.0;
                }
            }
            // Fast 2-pass separable box blur of silhouette
            let mut tmp = vec![0.0f32; (tw * th) as usize];
            let norm = (2 * rad + 1) as f32;
            for y in 0..th as i32 {
                for x in 0..tw as i32 {
                    let mut acc = 0.0f32;
                    for k in -rad..=rad {
                        let cx = (x + k).clamp(0, tw as i32 - 1);
                        acc += sil[(y as u32 * tw + cx as u32) as usize];
                    }
                    tmp[(y as u32 * tw + x as u32) as usize] = acc / norm;
                }
            }
            for y in 0..th as i32 {
                for x in 0..tw as i32 {
                    let mut acc = 0.0f32;
                    for k in -rad..=rad {
                        let cy = (y + k).clamp(0, th as i32 - 1);
                        acc += tmp[(cy as u32 * tw + x as u32) as usize];
                    }
                    let blur_a = (acc / norm) * halo_str;
                    if blur_a > 0.002 {
                        let dp = canvas.get_pixel_mut(x as u32, y as u32);
                        let dark = 1.0 - blur_a;
                        dp[0] = (dp[0] as f32 * dark).round() as u8;
                        dp[1] = (dp[1] as f32 * dark).round() as u8;
                        dp[2] = (dp[2] as f32 * dark).round() as u8;
                    }
                }
            }
        }

        // Composite subject onto backdrop
        for y in 0..th as i32 {
            let sy = y - oy;
            if sy < 0 || sy >= draw_h as i32 {
                continue;
            }
            for x in 0..tw as i32 {
                let sx = x - ox;
                if sx < 0 || sx >= draw_w as i32 {
                    continue;
                }
                let sp = scaled_subj.get_pixel(sx as u32, sy as u32);
                let sa = sp[3] as f32 / 255.0;
                if sa <= 0.001 {
                    continue;
                }
                let dp = canvas.get_pixel_mut(x as u32, y as u32);
                let inv_sa = 1.0 - sa;
                dp[0] = (sp[0] as f32 * sa + dp[0] as f32 * inv_sa).round() as u8;
                dp[1] = (sp[1] as f32 * sa + dp[1] as f32 * inv_sa).round() as u8;
                dp[2] = (sp[2] as f32 * sa + dp[2] as f32 * inv_sa).round() as u8;
                dp[3] = 255;
            }
        }

        if params.auto_hoi4_style {
            // 1. HOI4 Painted Illustration Engine (melts photo/film grain into silky Paradox digital-oil planes + warm structural contour)
            if params.illustration_strength > 0 {
                apply_hoi4_painted_illustration(&mut canvas, params.illustration_strength);
            }
            // 1b. Edge-Tight Bilateral Surface Smooth (creamy Paradox oil-painted skin while keeping eyes, glasses & hair razor sharp)
            if params.surface_smooth > 0 {
                let smooth_rad = if tw >= 320 { 2 } else { 1 };
                canvas = apply_bilateral_surface_smooth(&canvas, (params.surface_smooth * 65) / 100, smooth_rad);
            }
            // 2. Sculpted TNO Midtone & Shadow Depth + Warm Ivory Highlight Roll-off
            if params.shadow_depth > 0 {
                apply_tno_midtone_depth(&mut canvas, params.shadow_depth);
            }
            // 3. Subtle Oil Brush Stroke Blend
            if params.oil_paint_amount > 0 {
                let scaled_radius = ((params.brush_radius as f32) * (cw / 156.0).clamp(1.0, 2.0))
                    .round()
                    .clamp(1.0, 4.0) as i32;
                canvas = apply_oil_paint(&canvas, (params.oil_paint_amount * 55) / 100, scaled_radius);
            }
            // 4. High-Pass Clarity + Detail Sharpen (crisp eyes, eyebrows, hair strands)
            if params.clarity > 0 {
                apply_highpass_clarity(&mut canvas, params.clarity);
            }
            apply_unsharp_detail(&mut canvas, params.detail_sharpen);
            // 5. Final Saturation, Contrast, Vignette & Organic Painterly Grain
            apply_color_and_vignette(&mut canvas, params);
            if params.painterly_grain > 0 {
                apply_painterly_grain(&mut canvas, params.painterly_grain);
            }
        }
    }

    canvas
}

/// Full render entrypoint supporting ColorPaintLayer (with intensity/mode) + DodgeBurnLayer.
pub fn render_portrait_full(
    subject_cutout: Option<&RgbaImage>,
    color_paint: Option<&ColorPaintLayer>,
    color_brush_mode: ColorBrushMode,
    dodge_burn: Option<&DodgeBurnLayer>,
    background: &RgbaImage,
    params: &PortraitParams,
    target_w: u32,
    target_h: u32,
) -> RgbaImage {
    if dodge_burn.map(|d| d.has_edits()).unwrap_or(false)
        || color_paint.map(|c| c.has_paint()).unwrap_or(false)
    {
        if let Some(subj_in) = subject_cutout {
            let mut pre = subj_in.clone();
            if let Some(db) = dodge_burn {
                if db.has_edits() {
                    apply_dodge_burn_layer(&mut pre, db);
                }
            }
            // Apply manual color paint AFTER colorize inside a custom path if needed, or pass through
            let mut working_params = params.clone();
            // Run colorization first if enabled, then paint on top with full intensity!
            if working_params.auto_hoi4_style {
                apply_hoi4_lighting_and_rim(&mut pre, &working_params);
            }
            if working_params.colorize_bw {
                pre = apply_hoi4_bw_colorization(&pre, &working_params);
                working_params.colorize_bw = false;
            }
            if let Some(cp) = color_paint {
                if cp.has_paint() {
                    apply_color_paint_layer_ex(&mut pre, cp, working_params.color_paint_intensity, color_brush_mode);
                }
            }
            // Temporarily disable lighting/rim double-apply since already applied
            let saved_hl = working_params.highlights_recovery;
            let saved_sl = working_params.shadow_lift;
            let saved_rl = working_params.rim_light;
            working_params.highlights_recovery = 0;
            working_params.shadow_lift = 0;
            working_params.rim_light = 0;
            let res = render_portrait_with_paint(Some(&pre), None, background, &working_params, target_w, target_h);
            let _ = (saved_hl, saved_sl, saved_rl);
            return res;
        }
    }
    render_portrait_with_paint(subject_cutout, color_paint, background, params, target_w, target_h)
}

/// Edge-Preserving Bilateral Surface Smooth: melts photographic skin grain/pores into
/// creamy oil-painted planes while preserving sharp eyes, glasses, eyebrows, and collars.
fn apply_bilateral_surface_smooth(img: &RgbaImage, amount: i32, radius: i32) -> RgbaImage {
    let amt = (amount.clamp(0, 100) as f32) / 100.0;
    if amt <= 0.01 {
        return img.clone();
    }
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w, h);
    let r = radius.clamp(1, 3);
    // Color range sigma: tight enough to protect eyes/glasses/hair edges, wide enough to smooth skin pores
    let sigma_c = 13.0 + amt * 14.0;
    let inv_2sc2 = 1.0 / (2.0 * sigma_c * sigma_c);
    let inv_2ss2 = 1.0 / (2.0 * (r as f32 * 0.9).powi(2));

    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let c = img.get_pixel(x as u32, y as u32).0;
            let cr = c[0] as f32;
            let cg = c[1] as f32;
            let cb = c[2] as f32;
            let mut sr = 0.0f32;
            let mut sg = 0.0f32;
            let mut sb = 0.0f32;
            let mut sw = 0.0f32;

            for dy in -r..=r {
                let ny = (y + dy).clamp(0, h as i32 - 1) as u32;
                for dx in -r..=r {
                    let nx = (x + dx).clamp(0, w as i32 - 1) as u32;
                    let nb = img.get_pixel(nx, ny).0;
                    let dr = nb[0] as f32 - cr;
                    let dg = nb[1] as f32 - cg;
                    let db = nb[2] as f32 - cb;
                    let cdist2 = dr * dr * 0.30 + dg * dg * 0.59 + db * db * 0.11;
                    let sdist2 = (dx * dx + dy * dy) as f32;
                    let weight = (-cdist2 * inv_2sc2 - sdist2 * inv_2ss2).exp();
                    sr += nb[0] as f32 * weight;
                    sg += nb[1] as f32 * weight;
                    sb += nb[2] as f32 * weight;
                    sw += weight;
                }
            }
            let mix = (amt * 0.85).clamp(0.0, 0.90);
            let nr = cr * (1.0 - mix) + (sr / sw.max(1e-5)) * mix;
            let ng = cg * (1.0 - mix) + (sg / sw.max(1e-5)) * mix;
            let nb = cb * (1.0 - mix) + (sb / sw.max(1e-5)) * mix;
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    nr.clamp(0.0, 255.0).round() as u8,
                    ng.clamp(0.0, 255.0).round() as u8,
                    nb.clamp(0.0, 255.0).round() as u8,
                    c[3],
                ]),
            );
        }
    }
    out
}

/// Sculpted TNO Midtone & Shadow Depth: prevents pale/washed-out portraits by deepening midtones
/// into rich oil-painted skin values, rolling off harsh whites into warm ivory (<=222),
/// and adding subtle cool-olive atmospheric shadow richness.
fn apply_tno_midtone_depth(img: &mut RgbaImage, depth: i32) {
    let d = (depth.clamp(0, 100) as f32) / 100.0;
    if d <= 0.01 {
        return;
    }
    // Gentle midtone gamma > 1.0 deepens washed-out faces while keeping deep blacks rich
    let gamma = 1.0 + d * 0.24;
    let hi_cap = 1.0 - d * 0.11; // Compresses harsh 255 whites down toward warm ivory ~226

    for p in img.pixels_mut() {
        let r = p[0] as f32 / 255.0;
        let g = p[1] as f32 / 255.0;
        let b = p[2] as f32 / 255.0;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;

        // S-curve midtone depth + soft highlight compression
        let mut nl = luma.powf(gamma);
        if nl > 0.72 {
            let excess = (nl - 0.72) / 0.28;
            nl = 0.72 + (1.0 - (-excess * 1.45).exp()) * 0.28 * hi_cap;
        }
        let ratio = if luma > 0.005 { (nl / luma).clamp(0.62, 1.18) } else { 1.0 };

        // Subtle warm midtone glow + slight cool-olive shadow tint (classic TNO look)
        let mid_w = (4.0 * luma * (1.0 - luma)).clamp(0.0, 1.0) * d;
        let sh_w = (1.0 - luma * 2.2).clamp(0.0, 1.0) * d;

        let nr = (r * ratio + mid_w * 0.022 - sh_w * 0.014).clamp(0.0, 1.0);
        let ng = (g * ratio + mid_w * 0.006 - sh_w * 0.008).clamp(0.0, 1.0);
        let nb = (b * ratio - mid_w * 0.014 + sh_w * 0.008).clamp(0.0, 1.0);

        p[0] = (nr * 255.0).round() as u8;
        p[1] = (ng * 255.0).round() as u8;
        p[2] = (nb * 255.0).round() as u8;
    }
}

/// High-Pass Clarity (local mid-frequency contrast pop on eyes, eyebrows, glasses, and lips).
fn apply_highpass_clarity(img: &mut RgbaImage, amount: i32) {
    let amt = (amount.clamp(0, 100) as f32 / 100.0) * 0.68;
    if amt <= 0.01 {
        return;
    }
    let (w, h) = img.dimensions();
    let orig = img.clone();
    let r = if w >= 300 { 4i32 } else { 2i32 };
    let norm = ((2 * r + 1) * (2 * r + 1)) as f32;

    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut mr = 0.0f32;
            let mut mg = 0.0f32;
            let mut mb = 0.0f32;
            for dy in -r..=r {
                let ny = (y + dy).clamp(0, h as i32 - 1) as u32;
                for dx in -r..=r {
                    let nx = (x + dx).clamp(0, w as i32 - 1) as u32;
                    let nb = orig.get_pixel(nx, ny).0;
                    mr += nb[0] as f32;
                    mg += nb[1] as f32;
                    mb += nb[2] as f32;
                }
            }
            mr /= norm;
            mg /= norm;
            mb /= norm;
            let c = orig.get_pixel(x as u32, y as u32).0;
            // Coring / edge-thresholded high-pass: ignores tiny film-grain ripples (<=7)
            // so skin & uniform stay creamy smooth, while eyes, eyebrows, hair & collars pop crisply!
            let dr = (c[0] as f32 - mr).clamp(-44.0, 44.0);
            let dg = (c[1] as f32 - mg).clamp(-44.0, 44.0);
            let db = (c[2] as f32 - mb).clamp(-44.0, 44.0);
            let mag = (dr * dr * 0.30 + dg * dg * 0.59 + db * db * 0.11).sqrt();
            let edge_w = ((mag - 7.0) / 14.0).clamp(0.0, 1.0);
            let gain = amt * edge_w;
            let p = img.get_pixel_mut(x as u32, y as u32);
            p[0] = (c[0] as f32 + dr * gain).clamp(0.0, 255.0).round() as u8;
            p[1] = (c[1] as f32 + dg * gain).clamp(0.0, 255.0).round() as u8;
            p[2] = (c[2] as f32 + db * gain).clamp(0.0, 255.0).round() as u8;
        }
    }
}

/// Subtle organic oil-canvas / film grain to remove digital flatness.
fn apply_painterly_grain(img: &mut RgbaImage, amount: i32) {
    let amt = (amount.clamp(0, 100) as f32 / 100.0) * 14.0;
    if amt <= 0.2 {
        return;
    }
    let (w, h) = img.dimensions();
    for y in 0..h {
        for x in 0..w {
            let hash = (((x.wrapping_mul(1664525) ^ y.wrapping_mul(1013904223)).wrapping_mul(2246822519)) >> 24) as f32;
            let g = (hash / 255.0 - 0.5) * amt;
            let p = img.get_pixel_mut(x, y);
            p[0] = (p[0] as f32 + g).clamp(0.0, 255.0).round() as u8;
            p[1] = (p[1] as f32 + g).clamp(0.0, 255.0).round() as u8;
            p[2] = (p[2] as f32 + g * 0.9).clamp(0.0, 255.0).round() as u8;
        }
    }
}

/// Converts normalized preview coordinates `(u, v)` in `0.0..=1.0` to raw subject pixel coordinates `(sx, sy)`.
pub fn preview_uv_to_subject_xy(
    raw_subject: &RgbaImage,
    params: &PortraitParams,
    u: f32,
    v: f32,
) -> Option<(i32, i32)> {
    let sw = raw_subject.width() as f32;
    let sh = raw_subject.height() as f32;
    if sw <= 0.0 || sh <= 0.0 {
        return None;
    }

    let cw = 156.0f32;
    let ch = 210.0f32;
    let base_scale = (cw / sw).max(ch / sh);
    let zoom = (params.zoom_percent.clamp(20, 300) as f32) / 100.0;
    let scale = base_scale * zoom;

    let draw_w = sw * scale;
    let draw_h = sh * scale;

    let ox = (cw - draw_w) * 0.5 + params.offset_x as f32;
    let oy = (ch - draw_h) * 0.5 + params.offset_y as f32;

    let px = u.clamp(0.0, 1.0) * cw;
    let py = v.clamp(0.0, 1.0) * ch;

    let sx = ((px - ox) / scale).floor() as i32;
    let sy = ((py - oy) / scale).floor() as i32;

    if sx >= 0 && sx < raw_subject.width() as i32 && sy >= 0 && sy < raw_subject.height() as i32 {
        Some((sx, sy))
    } else {
        None
    }
}

/// Returns how many screen pixels correspond to 1 subject pixel on the preview rect.
pub fn subject_px_to_screen_scale(
    raw_subject: &RgbaImage,
    params: &PortraitParams,
    preview_rect_w: f32,
) -> f32 {
    let sw = raw_subject.width().max(1) as f32;
    let sh = raw_subject.height().max(1) as f32;
    let base_scale = (156.0 / sw).max(210.0 / sh);
    let zoom = (params.zoom_percent.clamp(20, 300) as f32) / 100.0;
    let subj_to_canonical = base_scale * zoom;
    subj_to_canonical * (preview_rect_w / 156.0)
}

/// Samples a pixel RGB from the raw subject at normalized preview coordinates `(u, v)` in `0.0..=1.0`.
pub fn sample_subject_color_at_preview(
    raw_subject: &RgbaImage,
    params: &PortraitParams,
    u: f32,
    v: f32,
) -> Option<[u8; 3]> {
    let (sx, sy) = preview_uv_to_subject_xy(raw_subject, params, u, v)?;
    let p = raw_subject.get_pixel(sx as u32, sy as u32);
    Some([p[0], p[1], p[2]])
}


/// Precision Zero-Halo PNG Cutout Refinement:
/// 1. Removes detached tiny background dust islands via connected-component BFS.
/// 2. Applies optional `choke_px` (0..=4) morphological edge choke to slice off stubborn bright/dark borders.
/// 3. Runs Foreground Color Decontamination (outward RGB propagation from solid interior pixels `a >= 235`
///    onto boundary/semi-transparent pixels) so white/grey background halos are mathematically eliminated.
/// 4. Applies clean boundary-only alpha anti-aliasing and zeroes RGB on fully transparent pixels.
pub fn refine_cutout_zero_halo(
    img: &mut RgbaImage,
    choke_px: i32,
    decontaminate: bool,
    edge_softness: i32,
) {
    let (w, h) = img.dimensions();
    if w < 4 || h < 4 {
        return;
    }
    let total = (w as usize) * (h as usize);

    // Check if any transparency exists; if 100% opaque, nothing to refine.
    let mut has_transparent = false;
    for p in img.pixels() {
        if p[3] < 250 {
            has_transparent = true;
            break;
        }
    }
    if !has_transparent {
        return;
    }

    // 1. Detached dust-island removal (BFS on pixels with alpha > 24)
    let mut comp_id = vec![0u32; total];
    let mut comp_sizes: Vec<usize> = vec![0]; // 1-indexed
    let mut current_id = 0u32;
    let mut queue = VecDeque::new();
    let mut fg_total = 0usize;

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if comp_id[idx] != 0 || img.get_pixel(x, y)[3] <= 24 {
                continue;
            }
            current_id += 1;
            let mut size = 0usize;
            comp_id[idx] = current_id;
            queue.push_back((x, y));
            while let Some((cx, cy)) = queue.pop_front() {
                size += 1;
                let nbs = [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ];
                for (nx, ny) in nbs {
                    if nx < w && ny < h {
                        let nidx = (ny * w + nx) as usize;
                        if comp_id[nidx] == 0 && img.get_pixel(nx, ny)[3] > 24 {
                            comp_id[nidx] = current_id;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }
            comp_sizes.push(size);
            fg_total += size;
        }
    }

    if current_id > 1 && fg_total > 0 {
        let min_keep = ((fg_total as f32) * 0.0035).round() as usize;
        let min_keep = min_keep.max(12);
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                let cid = comp_id[idx];
                if cid > 0 && comp_sizes[cid as usize] < min_keep {
                    img.get_pixel_mut(x, y)[3] = 0;
                }
            }
        }
    }

    // 2. Morphological edge choke (0..=4 px) to trim residual bright/dark outline fringes
    let choke = choke_px.clamp(0, 4) as usize;
    if choke > 0 {
        let mut alpha: Vec<u8> = img.pixels().map(|p| p[3]).collect();
        let mut next = alpha.clone();
        for _ in 0..choke {
            for y in 0..h {
                for x in 0..w {
                    let idx = (y * w + x) as usize;
                    let a = alpha[idx];
                    if a == 0 {
                        next[idx] = 0;
                        continue;
                    }
                    let mut min_nb = a;
                    if x > 0 {
                        min_nb = min_nb.min(alpha[idx - 1]);
                    }
                    if x + 1 < w {
                        min_nb = min_nb.min(alpha[idx + 1]);
                    }
                    if y > 0 {
                        min_nb = min_nb.min(alpha[idx - w as usize]);
                    }
                    if y + 1 < h {
                        min_nb = min_nb.min(alpha[idx + w as usize]);
                    }
                    // Also check diagonals for corner fringe pixels
                    if min_nb > 0 && x > 0 && y > 0 {
                        min_nb = min_nb.min(alpha[idx - w as usize - 1]);
                    }
                    if min_nb > 0 && x + 1 < w && y > 0 {
                        min_nb = min_nb.min(alpha[idx - w as usize + 1]);
                    }
                    if min_nb > 0 && x > 0 && y + 1 < h {
                        min_nb = min_nb.min(alpha[idx + w as usize - 1]);
                    }
                    if min_nb > 0 && x + 1 < w && y + 1 < h {
                        min_nb = min_nb.min(alpha[idx + w as usize + 1]);
                    }
                    next[idx] = min_nb;
                }
            }
            std::mem::swap(&mut alpha, &mut next);
        }
        for y in 0..h {
            for x in 0..w {
                img.get_pixel_mut(x, y)[3] = alpha[(y * w + x) as usize];
            }
        }
    }

    // 2b. Clean boundary-only alpha anti-aliasing BEFORE RGB decontamination
    // so newly anti-aliased edge pixels NEVER resurrect un-decontaminated white/grey background RGB!
    if edge_softness >= 8 {
        soften_alpha_edges(img, 1);
    }
    for p in img.pixels_mut() {
        if p[3] <= 32 {
            p[0] = 0;
            p[1] = 0;
            p[2] = 0;
            p[3] = 0;
        }
    }

    // 3. Foreground Color Decontamination (eliminates white/grey background bleed on silhouette pixels)
    if decontaminate {
        // Identify "pure interior" pixels: opaque (a >= 240) and NOT touching any transparent pixel (a < 200)
        let mut solid = vec![false; total];
        let mut touching_bg = vec![false; total];
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                let a = img.get_pixel(x, y)[3];
                if a == 0 {
                    continue;
                }
                let mut near_trans = a < 240;
                if !near_trans {
                    'nb_check: for dy in -2i32..=2 {
                        let ny = y as i32 + dy;
                        if ny < 0 || ny >= h as i32 {
                            continue;
                        }
                        for dx in -2i32..=2 {
                            let nx = x as i32 + dx;
                            if nx < 0 || nx >= w as i32 {
                                continue;
                            }
                            if img.get_pixel(nx as u32, ny as u32)[3] < 200 {
                                near_trans = true;
                                break 'nb_check;
                            }
                        }
                    }
                }
                if near_trans {
                    touching_bg[idx] = true;
                } else {
                    solid[idx] = true;
                }
            }
        }

        // Multi-ring BFS outward propagation of clean interior foreground RGB into boundary pixels
        let mut clean_rgb: Vec<[u8; 3]> = img.pixels().map(|p| [p[0], p[1], p[2]]).collect();
        let mut filled = solid.clone();
        let mut bfs = VecDeque::new();
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if solid[idx] {
                    bfs.push_back((x, y, 0u8));
                }
            }
        }

        while let Some((cx, cy, dist)) = bfs.pop_front() {
            if dist >= 14 {
                continue;
            }
            let src_rgb = clean_rgb[(cy * w + cx) as usize];
            let nbs = [
                (cx.wrapping_sub(1), cy),
                (cx + 1, cy),
                (cx, cy.wrapping_sub(1)),
                (cx, cy + 1),
            ];
            for (nx, ny) in nbs {
                if nx < w && ny < h {
                    let nidx = (ny * w + nx) as usize;
                    if !filled[nidx] && img.get_pixel(nx, ny)[3] > 0 {
                        filled[nidx] = true;
                        clean_rgb[nidx] = src_rgb;
                        bfs.push_back((nx, ny, dist + 1));
                    }
                }
            }
        }

        // Blend/replace contaminated boundary RGB with clean interior foreground RGB
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if touching_bg[idx] && filled[idx] {
                    let p = img.get_pixel_mut(x, y);
                    let mix = if p[3] < 238 { 1.0f32 } else { 0.90f32 };
                    let cr = clean_rgb[idx];
                    p[0] = (p[0] as f32 * (1.0 - mix) + cr[0] as f32 * mix).round().clamp(0.0, 255.0) as u8;
                    p[1] = (p[1] as f32 * (1.0 - mix) + cr[1] as f32 * mix).round().clamp(0.0, 255.0) as u8;
                    p[2] = (p[2] as f32 * (1.0 - mix) + cr[2] as f32 * mix).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    // 4. Final zero-RGB cleanup on fully transparent pixels (prevents halo bleeding in PNG encoders)
    for p in img.pixels_mut() {
        if p[3] == 0 {
            p[0] = 0;
            p[1] = 0;
            p[2] = 0;
        }
    }
}

/// Exports a full-resolution 32-bit RGBA transparent PNG from a cutout image,
/// zeroing RGB on transparent pixels and optionally auto-trimming empty transparent borders.
pub fn export_transparent_png(
    cutout: &RgbaImage,
    path: &std::path::Path,
    auto_trim: bool,
) -> Result<(u32, u32), String> {
    let (w, h) = cutout.dimensions();
    if w == 0 || h == 0 {
        return Err("Empty image cannot be exported.".to_string());
    }

    let mut clean = cutout.clone();
    for p in clean.pixels_mut() {
        if p[3] == 0 {
            p[0] = 0;
            p[1] = 0;
            p[2] = 0;
        }
    }

    let final_img = if auto_trim {
        let mut min_x = w;
        let mut min_y = h;
        let mut max_x = 0u32;
        let mut max_y = 0u32;
        let mut found = false;
        for y in 0..h {
            for x in 0..w {
                if clean.get_pixel(x, y)[3] > 8 {
                    found = true;
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        if found {
            let pad = 2u32;
            let x0 = min_x.saturating_sub(pad);
            let y0 = min_y.saturating_sub(pad);
            let x1 = (max_x + pad).min(w - 1);
            let y1 = (max_y + pad).min(h - 1);
            imageops::crop_imm(&clean, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
        } else {
            clean
        }
    } else {
        clean
    };

    let (ow, oh) = final_img.dimensions();
    final_img
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| format!("Failed to save transparent PNG: {e}"))?;
    Ok((ow, oh))
}

/// HOI4 Painted Illustration Engine ("Ilustrar Estilo HOI4"):
/// Converts photographic film/halftone grain into silky, hand-painted Paradox digital-oil planes
/// (like official HOI4 leader art) via multi-pass edge-preserving bilateral oil smoothing,
/// subtle warm-umber structural contour accents along facial/uniform folds, and soft ivory oil sheen.
pub fn apply_hoi4_painted_illustration(img: &mut RgbaImage, strength: i32) {
    let s = (strength.clamp(0, 100) as f32) / 100.0;
    if s <= 0.01 {
        return;
    }
    let (w, h) = img.dimensions();
    if w < 16 || h < 16 {
        return;
    }

    // 1. Multi-pass edge-preserving bilateral oil smoothing (melts photographic noise & cloth grain
    // into cohesive painted brushstrokes while keeping eyes, mustache, collar & badges crisp).
    let passes = if s >= 0.55 { 3 } else { 2 };
    let rad = if w >= 320 { 3i32 } else { 2i32 };
    let sigma_color = 20.0 + s * 16.0; // edge threshold in RGB space
    let inv_2sc2 = 1.0 / (2.0 * sigma_color * sigma_color);
    let sigma_spatial = (rad as f32) * 0.85;
    let inv_2ss2 = 1.0 / (2.0 * sigma_spatial * sigma_spatial);

    let mut work = img.clone();
    for _ in 0..passes {
        let src = work.clone();
        for y in 0..h {
            for x in 0..w {
                let c = src.get_pixel(x, y).0;
                let cr = c[0] as f32;
                let cg = c[1] as f32;
                let cb = c[2] as f32;

                let mut sum_r = 0.0f32;
                let mut sum_g = 0.0f32;
                let mut sum_b = 0.0f32;
                let mut w_sum = 0.0f32;

                let y0 = (y as i32 - rad).max(0) as u32;
                let y1 = (y as i32 + rad).min(h as i32 - 1) as u32;
                let x0 = (x as i32 - rad).max(0) as u32;
                let x1 = (x as i32 + rad).min(w as i32 - 1) as u32;

                for ny in y0..=y1 {
                    let dy = (ny as i32 - y as i32) as f32;
                    for nx in x0..=x1 {
                        let dx = (nx as i32 - x as i32) as f32;
                        let p = src.get_pixel(nx, ny).0;
                        let dr = p[0] as f32 - cr;
                        let dg = p[1] as f32 - cg;
                        let db = p[2] as f32 - cb;
                        let color_d2 = dr * dr * 0.30 + dg * dg * 0.59 + db * db * 0.11;
                        let w_val = (-(dx * dx + dy * dy) * inv_2ss2 - color_d2 * inv_2sc2).exp();
                        sum_r += p[0] as f32 * w_val;
                        sum_g += p[1] as f32 * w_val;
                        sum_b += p[2] as f32 * w_val;
                        w_sum += w_val;
                    }
                }

                if w_sum > 1e-5 {
                    let out = work.get_pixel_mut(x, y);
                    out[0] = (sum_r / w_sum).clamp(0.0, 255.0).round() as u8;
                    out[1] = (sum_g / w_sum).clamp(0.0, 255.0).round() as u8;
                    out[2] = (sum_b / w_sum).clamp(0.0, 255.0).round() as u8;
                }
            }
        }
    }

    // 2. Painterly warm-umber structural contour shading + silky ivory oil glaze
    // Compute Sobel gradient on the smoothed oil canvas so micro-grain never triggers lines!
    let mut luma = vec![0.0f32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let p = work.get_pixel(x, y).0;
            luma[(y * w + x) as usize] = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
        }
    }

    let blend = (0.42 + s * 0.52).clamp(0.0, 0.94);
    for y in 0..h {
        for x in 0..w {
            let orig = img.get_pixel(x, y).0;
            let oil = work.get_pixel(x, y).0;

            let mut r = orig[0] as f32 * (1.0 - blend) + oil[0] as f32 * blend;
            let mut g = orig[1] as f32 * (1.0 - blend) + oil[1] as f32 * blend;
            let mut b = orig[2] as f32 * (1.0 - blend) + oil[2] as f32 * blend;

            if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let idx = (y * w + x) as usize;
                let stride = w as usize;
                let gx = -luma[idx - stride - 1] + luma[idx - stride + 1]
                    - 2.0 * luma[idx - 1] + 2.0 * luma[idx + 1]
                    - luma[idx + stride - 1] + luma[idx + stride + 1];
                let gy = -luma[idx - stride - 1] - 2.0 * luma[idx - stride] - luma[idx - stride + 1]
                    + luma[idx + stride - 1] + 2.0 * luma[idx + stride] + luma[idx + stride + 1];
                let mag = (gx * gx + gy * gy).sqrt() * 0.25;

                // Subtle warm-umber painterly contour along strong structural creases (eyelids, collar, nose)
                if mag > 16.0 {
                    let edge_t = ((mag - 16.0) / 48.0).clamp(0.0, 1.0) * s * 0.18;
                    r = r * (1.0 - edge_t) + 38.0 * edge_t;
                    g = g * (1.0 - edge_t) + 24.0 * edge_t;
                    b = b * (1.0 - edge_t) + 16.0 * edge_t;
                }
            }

            // Soft warm oil glaze on mid-high lit planes (avoids harsh digital gray shadows)
            let lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            if lum > 0.48 && lum < 0.88 {
                let sheen = ((lum - 0.48) / 0.40).sin() * s * 4.5;
                r += sheen * 1.05;
                g += sheen * 0.88;
                b += sheen * 0.65;
            }

            let out = img.get_pixel_mut(x, y);
            out[0] = r.clamp(0.0, 255.0).round() as u8;
            out[1] = g.clamp(0.0, 255.0).round() as u8;
            out[2] = b.clamp(0.0, 255.0).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::BuiltinAssets;
    use crate::dds::save_dds_bgra8;

    fn make_synthetic_subject(w: u32, h: u32) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(w, h, Rgba([245, 245, 245, 255]));
        for y in (h / 4)..h {
            for x in (w / 4)..(3 * w / 4) {
                img.put_pixel(x, y, Rgba([45, 58, 42, 255]));
            }
        }
        img
    }

    #[test]
    fn test_builtin_assets_decode() {
        let assets = BuiltinAssets::load().expect("builtin assets must decode");
        assert_eq!(assets.hd_preferred.dimensions(), (624, 840));
        assert_eq!(assets.classic.dimensions(), (156, 210));
        assert_eq!(assets.alternate.dimensions(), (156, 210));
        assert_eq!(assets.modern.dimensions(), (156, 210));
    }

    #[test]
    fn test_smart_portrait_removal_preserves_subject_and_shoulders() {
        let mut subj = RgbaImage::from_pixel(160, 210, Rgba([185, 180, 170, 255]));
        for y in 120..210 {
            for x in 0..160 {
                subj.put_pixel(x, y, Rgba([118, 108, 92, 255]));
            }
        }
        for y in 40..118 {
            for x in 50..110 {
                subj.put_pixel(x, y, Rgba([158, 138, 120, 255]));
            }
        }
        let params = PortraitParams::default();
        let cutout = apply_background_removal(&subj, &params, None);

        assert_eq!(cutout.get_pixel(2, 2)[3], 0);
        assert_eq!(cutout.get_pixel(157, 2)[3], 0);
        assert_eq!(cutout.get_pixel(80, 80)[3], 255);
        assert_eq!(cutout.get_pixel(80, 175)[3], 255);
    }

    #[test]
    fn test_manual_brush_only_and_continuous_stroke() {
        let subj = make_synthetic_subject(120, 160);
        let mut params = PortraitParams::default();
        params.bg_removal_mode = BgRemovalMode::ManualBrushOnly;

        let mut mask = ManualMask::new(120, 160);
        mask.paint_stroke(10, 10, 50, 10, 4, 1);

        let cutout = apply_background_removal(&subj, &params, Some(&mask));
        // Midpoint of continuous stroke must be erased (no gaps!)
        assert_eq!(cutout.get_pixel(30, 10)[3], 0);
        // Untouched corner stays opaque in ManualBrushOnly mode
        assert_eq!(cutout.get_pixel(115, 10)[3], 255);
    }

    #[test]
    fn test_bw_detection_and_hoi4_colorization() {
        // Pure grayscale portrait
        let mut bw = RgbaImage::from_pixel(160, 210, Rgba([0, 0, 0, 0]));
        // Face (mid-bright gray)
        for y in 30..105 {
            for x in 55..105 {
                bw.put_pixel(x, y, Rgba([168, 168, 168, 255]));
            }
        }
        // Uniform (darker gray)
        for y in 115..205 {
            for x in 20..140 {
                bw.put_pixel(x, y, Rgba([82, 82, 82, 255]));
            }
        }
        assert!(is_likely_black_and_white(&bw));

        let mut params = PortraitParams::default();
        params.colorize_bw = true;
        params.colorize_strength = 90;
        params.uniform_palette = UniformPalette::AlliedKhaki;

        let colorized = apply_hoi4_bw_colorization(&bw, &params);
        let face_px = colorized.get_pixel(80, 70);
        let uni_px = colorized.get_pixel(80, 165);
        // Face must now have warm skin tone (R > G > B)
        assert!(face_px[0] > face_px[1] && face_px[1] > face_px[2]);
        // Uniform must now be warm khaki (R > B)
        assert!(uni_px[0] > uni_px[2]);
    }

    #[test]
    fn test_dds_export_format() {
        let img = RgbaImage::from_pixel(156, 210, Rgba([100, 150, 200, 255]));
        let tmp = std::env::temp_dir().join("test_hoi4_portrait.dds");
        save_dds_bgra8(&img, &tmp).expect("dds save must succeed");
        let bytes = std::fs::read(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(&bytes[0..4], b"DDS ");
        assert_eq!(bytes.len(), 128 + (156 * 210 * 4));
    }
}
