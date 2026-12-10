use crate::ai_backends::{
    full_copyable_master_prompt, run_gemini_hoi4_transform, run_local_rembg_cutout,
    run_local_sd_hoi4_transform, AiBackendConfig, AiPortraitProvider,
};
use crate::assets::{BackgroundPreset, BuiltinAssets, NOTO_SANS_BYTES};
use std::sync::mpsc;
use crate::dds::save_dds_bgra8;
use crate::i18n::{tr, tr_ext, Language};
use crate::mcp::McpServer;
use crate::processor::{
    apply_background_removal, apply_smudge_stroke, erase_selection_into_mask,
    export_transparent_png, is_likely_black_and_white,
    magic_wand_select_smart, preview_uv_to_subject_xy,
    render_portrait_full, sample_subject_color_at_preview, subject_px_to_screen_scale,
    BgRemovalMode, ColorBrushMode, ColorPaintLayer, DodgeBurnLayer, ManualMask, OutputSizePreset,
    PortraitParams, SelectionMask, UniformPalette,
};
use eframe::egui::{
    self, Color32, ColorImage, FontData, FontDefinitions, FontFamily, Key, Margin, PointerButton,
    Pos2, Rect, RichText, Rounding, Sense, Stroke, TextureHandle, Vec2,
};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

// Neon Cyber-Studio Palette (Nano Banana Aesthetic)
const BG_VOID: Color32 = Color32::from_rgb(6, 7, 17);
const BG_PANEL: Color32 = Color32::from_rgb(10, 13, 28);
const BG_CARD: Color32 = Color32::from_rgb(15, 20, 42);
const NEON_CYAN: Color32 = Color32::from_rgb(0, 238, 255);
const NEON_MAGENTA: Color32 = Color32::from_rgb(236, 72, 255);
const NEON_EMERALD: Color32 = Color32::from_rgb(34, 255, 152);
const NEON_AMBER: Color32 = Color32::from_rgb(255, 188, 46);
const NEON_RED: Color32 = Color32::from_rgb(255, 76, 114);
const TEXT_MAIN: Color32 = Color32::from_rgb(236, 243, 255);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 165, 200);
const BORDER_DIM: Color32 = Color32::from_rgb(36, 48, 86);

const MAX_UNDO_STEPS: usize = 40;
const PANEL_WIDTH: f32 = 404.0;
const CARD_INNER_W: f32 = 352.0;

// Complete 32-Swatch Pro HOI4 Artist Color Palette (sourced from Vanilla/Kaiserreich/TNO guides)
const PALETTE_GROUPS: [(&str, [(&str, [u8; 3]); 8]); 4] = [
    (
        "Piel & Rostro",
        [
            ("Vanilla Skin #A98A75", [169, 138, 117]),
            ("Warm Skin #946F5F", [148, 111, 95]),
            ("Light Skin #D6B49C", [214, 180, 156]),
            ("Tan / Olive #B08463", [176, 132, 99]),
            ("Deep Skin #7A5643", [122, 86, 67]),
            ("Cheek Blush #D94848", [217, 72, 72]),
            ("HOI4 Lips #69311D", [105, 49, 29]),
            ("5-o'clock Jaw #4E5A72", [78, 90, 114]),
        ],
    ),
    (
        "Uniformes Militares",
        [
            ("Field Grey #3D4136", [61, 65, 54]),
            ("Wehrmacht #4B544A", [75, 84, 74]),
            ("Allied Khaki #8C7650", [140, 118, 80]),
            ("Soviet Olive #5B603C", [91, 96, 60]),
            ("Navy Blue #263858", [38, 56, 88]),
            ("RAF Blue #435870", [67, 88, 112]),
            ("Desert Tan #B49B6E", [180, 155, 110]),
            ("Red Army Brown #5A4634", [90, 70, 52]),
        ],
    ),
    (
        "Trajes & Cabello",
        [
            ("Dark Hair #39291A", [57, 41, 26]),
            ("Chestnut #5E432C", [94, 67, 44]),
            ("Blonde / Grey #A89A7E", [168, 154, 126]),
            ("Silver Hair #C8C4BC", [200, 196, 188]),
            ("Navy Suit #1E2430", [30, 36, 48]),
            ("Charcoal Suit #383C44", [56, 60, 68]),
            ("Brown Suit #4C3C30", [76, 60, 48]),
            ("Ivory Shirt #ECE6DA", [236, 230, 218]),
        ],
    ),
    (
        "Medallas, Corbatas & Ojos",
        [
            ("HOI4 Gold #B39560", [179, 149, 96]),
            ("Bright Brass #D8B44C", [216, 180, 76]),
            ("Silver Medal #B8C0C8", [184, 192, 200]),
            ("Crimson Tie #9A242B", [154, 36, 43]),
            ("Royal Blue #2B508E", [43, 80, 142]),
            ("Emerald #2E6A48", [46, 106, 72]),
            ("Imperial Purple #5E3468", [94, 52, 104]),
            ("Blue Eyes #4A749C", [74, 116, 156]),
        ],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StudioMode {
    Hoi4Portrait,
    PngCutout,
}

enum AiJobResult {
    Hoi4Portrait(Result<RgbaImage, String>),
    NeuralCutout(Result<RgbaImage, String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CanvasTool {
    Move,
    MagicWand,
    Eyedropper,
    PickPaintColor,
    EraseBg,
    RestoreSubject,
    PaintColor,
    EraseColor,
    DodgeLight,
    BurnShadow,
    SmudgeSkin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InspectorTab {
    Photo,
    Cutout,
    Color,
    Style,
    ExportMcp,
}

#[derive(Debug, Clone)]
enum UndoAction {
    Mask(Vec<u8>),
    ColorPaint(Vec<u8>),
    DodgeBurn(Vec<u8>),
    RawSubject(Vec<u8>),
}

struct ToolIconTextures {
    move_tex: TextureHandle,
    wand_tex: TextureHandle,
    erase_tex: TextureHandle,
    restore_tex: TextureHandle,
    paint_tex: TextureHandle,
    dodge_burn_tex: TextureHandle,
    smudge_tex: TextureHandle,
    eyedropper_tex: TextureHandle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedDesign {
    params: PortraitParams,
    source_path: Option<PathBuf>,
    custom_bg_path: Option<PathBuf>,
}

pub struct PortraitStudioApp {
    assets: BuiltinAssets,
    params: PortraitParams,
    language: Language,
    studio_mode: StudioMode,
    active_tab: InspectorTab,

    ai_config: AiBackendConfig,
    ai_extra_prompt: String,
    ai_busy: bool,
    ai_job_rx: Option<mpsc::Receiver<AiJobResult>>,
    paint_hex_input: String,
    last_rendered_preview: Option<RgbaImage>,

    source_path: Option<PathBuf>,
    raw_subject: Option<RgbaImage>,
    cutout_subject: Option<RgbaImage>,
    manual_mask: Option<ManualMask>,
    selection_mask: Option<SelectionMask>,
    color_paint: Option<ColorPaintLayer>,
    dodge_burn: Option<DodgeBurnLayer>,
    undo_stack: Vec<UndoAction>,
    redo_stack: Vec<UndoAction>,
    last_brush_xy: Option<(i32, i32)>,
    is_painting_stroke: bool,
    detected_bw: bool,

    wand_tolerance: i32,
    wand_edge_lock: bool,
    png_cutout_preview: bool,
    png_auto_trim: bool,
    paint_rgb: [u8; 3],
    paint_opacity: i32,
    color_brush_mode: ColorBrushMode,
    sculpt_strength: i32,
    show_framing_guide: bool,

    custom_bg_path: Option<PathBuf>,
    custom_bg: Option<RgbaImage>,

    preview_texture: Option<TextureHandle>,
    welcome_texture: Option<TextureHandle>,
    tool_icons: ToolIconTextures,
    preview_dirty: bool,
    cutout_dirty: bool,

    // Decoupled editing camera viewport (NEVER alters exported portrait zoom/offset)
    view_zoom: f32,
    view_pan: Vec2,
    move_drag_accum: Vec2,

    active_tool: CanvasTool,
    mask_brush_px: i32,
    compare_original: bool,

    // Built-in MCP panel state
    mcp_self_test_status: String,
    mcp_self_test_ok: Option<bool>,
    mcp_exe_path: String,

    status_message: String,
    status_is_error: bool,
}

impl PortraitStudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_with_ctx(&cc.egui_ctx)
    }

    pub fn new_with_ctx(egui_ctx: &egui::Context) -> Self {
        configure_fonts(egui_ctx);
        configure_neon_studio_style(egui_ctx);
        let assets = BuiltinAssets::load().expect("Failed to load embedded HOI4 assets");
        let welcome_img = ColorImage::from_rgba_unmultiplied(
            [
                assets.welcome_holo.width() as usize,
                assets.welcome_holo.height() as usize,
            ],
            assets.welcome_holo.as_raw(),
        );
        let welcome_texture = Some(egui_ctx.load_texture(
            "nano_banana_welcome_holo",
            welcome_img,
            egui::TextureOptions::LINEAR,
        ));

        let load_ico = |name: &str, im: &RgbaImage| -> TextureHandle {
            let ci = ColorImage::from_rgba_unmultiplied(
                [im.width() as usize, im.height() as usize],
                im.as_raw(),
            );
            egui_ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
        };
        let tool_icons = ToolIconTextures {
            move_tex: load_ico("ico_move", &assets.tool_icons.move_icon),
            wand_tex: load_ico("ico_wand", &assets.tool_icons.wand_icon),
            erase_tex: load_ico("ico_erase", &assets.tool_icons.erase_icon),
            restore_tex: load_ico("ico_restore", &assets.tool_icons.restore_icon),
            paint_tex: load_ico("ico_paint", &assets.tool_icons.paint_icon),
            dodge_burn_tex: load_ico("ico_dodge_burn", &assets.tool_icons.dodge_burn_icon),
            smudge_tex: load_ico("ico_smudge", &assets.tool_icons.smudge_icon),
            eyedropper_tex: load_ico("ico_eyedropper", &assets.tool_icons.eyedropper_icon),
        };

        let lang = Language::default();
        let initial_status = tr(lang).status_ready.to_string();
        let mcp_exe_path = detect_mcp_exe_path();

        Self {
            assets,
            params: PortraitParams::default(),
            language: lang,
            studio_mode: StudioMode::Hoi4Portrait,
            active_tab: InspectorTab::Photo,
            ai_config: AiBackendConfig::load(),
            ai_extra_prompt: String::new(),
            ai_busy: false,
            ai_job_rx: None,
            paint_hex_input: "#A98A75".to_string(),
            last_rendered_preview: None,
            source_path: None,
            raw_subject: None,
            cutout_subject: None,
            manual_mask: None,
            selection_mask: None,
            color_paint: None,
            dodge_burn: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_brush_xy: None,
            is_painting_stroke: false,
            detected_bw: false,
            wand_tolerance: 28,
            wand_edge_lock: true,
            png_cutout_preview: false,
            png_auto_trim: true,
            paint_rgb: [169, 138, 117], // HOI4 Skin #A98A75
            paint_opacity: 82,
            color_brush_mode: ColorBrushMode::VividColor,
            sculpt_strength: 55,
            show_framing_guide: false,
            custom_bg_path: None,
            custom_bg: None,
            preview_texture: None,
            welcome_texture,
            tool_icons,
            preview_dirty: true,
            cutout_dirty: false,
            view_zoom: 1.0,
            view_pan: Vec2::ZERO,
            move_drag_accum: Vec2::ZERO,
            active_tool: CanvasTool::Move,
            mask_brush_px: 18,
            compare_original: false,
            mcp_self_test_status: "Ready to test MCP server (5 LLM tools)".to_string(),
            mcp_self_test_ok: None,
            mcp_exe_path,
            status_message: initial_status,
            status_is_error: false,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_message = msg.into();
        self.status_is_error = is_error;
    }

    fn reset_camera_view(&mut self) {
        self.view_zoom = 1.0;
        self.view_pan = Vec2::ZERO;
    }

    fn mcp_config_json_string(&self) -> String {
        let cfg = serde_json::json!({
            "mcpServers": {
                "portrait-hoi4-studio": {
                    "command": self.mcp_exe_path,
                    "args": []
                }
            }
        });
        serde_json::to_string_pretty(&cfg).unwrap_or_default()
    }

    fn run_mcp_self_test(&mut self) {
        match McpServer::new() {
            Ok(srv) => {
                let req = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
"#;
                let mut out = Vec::<u8>::new();
                if let Err(e) = srv.run_stdio(req.as_bytes(), &mut out) {
                    self.mcp_self_test_ok = Some(false);
                    self.mcp_self_test_status = format!("Error MCP I/O: {}", e);
                    return;
                }
                let text = String::from_utf8_lossy(&out);
                let lines: Vec<&str> = text.lines().collect();
                if lines.len() == 2 {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(lines[1]) {
                        let count = v["result"]["tools"]
                            .as_array()
                            .map(|a| a.len())
                            .unwrap_or(0);
                        self.mcp_self_test_ok = Some(count == 5);
                        self.mcp_self_test_status =
                            format!("MCP VERIFICADO OK · {} herramientas JSON-RPC activas", count);
                        self.set_status("Servidor MCP verificado correctamente (5/5 tools).", false);
                        return;
                    }
                }
                self.mcp_self_test_ok = Some(false);
                self.mcp_self_test_status = "Respuesta MCP inesperada".to_string();
            }
            Err(e) => {
                self.mcp_self_test_ok = Some(false);
                self.mcp_self_test_status = format!("Error iniciando MCP: {}", e);
            }
        }
    }

    fn open_subject_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Choose Source Portrait")
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "webp", "bmp", "tga", "gif"],
            )
            .pick_file()
        {
            self.load_subject_from_path(path);
        }
    }

    fn load_subject_from_path(&mut self, path: PathBuf) {
        match image::open(&path) {
            Ok(img) => {
                let rgba = if img.width().max(img.height()) > 1200 {
                    img.resize(1200, 1200, image::imageops::FilterType::Lanczos3)
                        .to_rgba8()
                } else {
                    img.to_rgba8()
                };
                let (w, h) = rgba.dimensions();
                self.detected_bw = is_likely_black_and_white(&rgba);
                self.manual_mask = Some(ManualMask::new(w, h));
                self.selection_mask = Some(SelectionMask::new(w, h));
                self.color_paint = Some(ColorPaintLayer::new(w, h));
                self.dodge_burn = Some(DodgeBurnLayer::new(w, h));
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.last_brush_xy = None;
                self.is_painting_stroke = false;
                self.raw_subject = Some(rgba);
                self.source_path = Some(path.clone());
                self.params.zoom_percent = 100;
                self.params.offset_x = 0;
                self.params.offset_y = 0;
                self.params.colorize_bw = self.detected_bw && self.params.auto_hoi4_style;
                self.reset_camera_view();
                self.cutout_dirty = true;
                self.preview_dirty = true;
                self.compare_original = false;
                self.active_tool = CanvasTool::Move;
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("image");
                if self.detected_bw {
                    self.set_status(
                        format!("B&N \"{}\" ({}×{}) -> Mini-AI v2 HOI4 ON.", fname, w, h),
                        false,
                    );
                } else {
                    self.set_status(
                        format!("\"{}\" ({}×{}) -> Auto HOI4 (156×210).", fname, w, h),
                        false,
                    );
                }
            }
            Err(e) => {
                self.set_status(format!("Error: {}", e), true);
            }
        }
    }

    fn push_mask_undo(&mut self) {
        if let Some(mask) = &self.manual_mask {
            if self.undo_stack.len() >= MAX_UNDO_STEPS {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(UndoAction::Mask(mask.data.clone()));
            self.redo_stack.clear();
        }
    }

    fn push_color_undo(&mut self) {
        if let Some(paint) = &self.color_paint {
            if self.undo_stack.len() >= MAX_UNDO_STEPS {
                self.undo_stack.remove(0);
            }
            self.undo_stack
                .push(UndoAction::ColorPaint(paint.data.clone()));
            self.redo_stack.clear();
        }
    }

    fn push_dodge_burn_undo(&mut self) {
        if let Some(db) = &self.dodge_burn {
            if self.undo_stack.len() >= MAX_UNDO_STEPS {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(UndoAction::DodgeBurn(db.data.clone()));
            self.redo_stack.clear();
        }
    }

    fn push_raw_undo(&mut self) {
        if let Some(raw) = &self.raw_subject {
            if self.undo_stack.len() >= MAX_UNDO_STEPS {
                self.undo_stack.remove(0);
            }
            self.undo_stack
                .push(UndoAction::RawSubject(raw.as_raw().clone()));
            self.redo_stack.clear();
        }
    }

    fn delete_wand_selection(&mut self) {
        let has_sel = self
            .selection_mask
            .as_ref()
            .map(|s| s.has_selection())
            .unwrap_or(false);
        if !has_sel {
            return;
        }
        self.push_mask_undo();
        if let (Some(mask), Some(sel)) = (&mut self.manual_mask, &mut self.selection_mask) {
            let erased = erase_selection_into_mask(mask, sel);
            sel.clear();
            self.cutout_dirty = true;
            self.preview_dirty = true;
            self.set_status(
                format!("Varita Mágica: {} px eliminados (usa Erase BG para restos).", erased),
                false,
            );
        }
    }

    fn undo_action(&mut self) {
        let Some(action) = self.undo_stack.pop() else {
            return;
        };
        match action {
            UndoAction::Mask(prev) => {
                if let Some(mask) = &mut self.manual_mask {
                    if prev.len() == mask.data.len() {
                        if self.redo_stack.len() >= MAX_UNDO_STEPS {
                            self.redo_stack.remove(0);
                        }
                        self.redo_stack.push(UndoAction::Mask(mask.data.clone()));
                        mask.data = prev;
                        self.cutout_dirty = true;
                    }
                }
            }
            UndoAction::ColorPaint(prev) => {
                if let Some(paint) = &mut self.color_paint {
                    if prev.len() == paint.data.len() {
                        if self.redo_stack.len() >= MAX_UNDO_STEPS {
                            self.redo_stack.remove(0);
                        }
                        self.redo_stack
                            .push(UndoAction::ColorPaint(paint.data.clone()));
                        paint.data = prev;
                        self.preview_dirty = true;
                    }
                }
            }
            UndoAction::DodgeBurn(prev) => {
                if let Some(db) = &mut self.dodge_burn {
                    if prev.len() == db.data.len() {
                        if self.redo_stack.len() >= MAX_UNDO_STEPS {
                            self.redo_stack.remove(0);
                        }
                        self.redo_stack.push(UndoAction::DodgeBurn(db.data.clone()));
                        db.data = prev;
                        self.preview_dirty = true;
                    }
                }
            }
            UndoAction::RawSubject(prev) => {
                if let Some(raw) = &mut self.raw_subject {
                    let (w, h) = raw.dimensions();
                    if prev.len() == raw.as_raw().len() {
                        if self.redo_stack.len() >= MAX_UNDO_STEPS {
                            self.redo_stack.remove(0);
                        }
                        self.redo_stack
                            .push(UndoAction::RawSubject(raw.as_raw().clone()));
                        if let Some(img) = RgbaImage::from_raw(w, h, prev) {
                            *raw = img;
                            self.cutout_dirty = true;
                        }
                    }
                }
            }
        }
        self.set_status(
            format!("Undo ({} / {})", self.undo_stack.len(), self.redo_stack.len()),
            false,
        );
    }

    fn redo_action(&mut self) {
        let Some(action) = self.redo_stack.pop() else {
            return;
        };
        match action {
            UndoAction::Mask(next) => {
                if let Some(mask) = &mut self.manual_mask {
                    if next.len() == mask.data.len() {
                        if self.undo_stack.len() >= MAX_UNDO_STEPS {
                            self.undo_stack.remove(0);
                        }
                        self.undo_stack.push(UndoAction::Mask(mask.data.clone()));
                        mask.data = next;
                        self.cutout_dirty = true;
                    }
                }
            }
            UndoAction::ColorPaint(next) => {
                if let Some(paint) = &mut self.color_paint {
                    if next.len() == paint.data.len() {
                        if self.undo_stack.len() >= MAX_UNDO_STEPS {
                            self.undo_stack.remove(0);
                        }
                        self.undo_stack
                            .push(UndoAction::ColorPaint(paint.data.clone()));
                        paint.data = next;
                        self.preview_dirty = true;
                    }
                }
            }
            UndoAction::DodgeBurn(next) => {
                if let Some(db) = &mut self.dodge_burn {
                    if next.len() == db.data.len() {
                        if self.undo_stack.len() >= MAX_UNDO_STEPS {
                            self.undo_stack.remove(0);
                        }
                        self.undo_stack.push(UndoAction::DodgeBurn(db.data.clone()));
                        db.data = next;
                        self.preview_dirty = true;
                    }
                }
            }
            UndoAction::RawSubject(next) => {
                if let Some(raw) = &mut self.raw_subject {
                    let (w, h) = raw.dimensions();
                    if next.len() == raw.as_raw().len() {
                        if self.undo_stack.len() >= MAX_UNDO_STEPS {
                            self.undo_stack.remove(0);
                        }
                        self.undo_stack
                            .push(UndoAction::RawSubject(raw.as_raw().clone()));
                        if let Some(img) = RgbaImage::from_raw(w, h, next) {
                            *raw = img;
                            self.cutout_dirty = true;
                        }
                    }
                }
            }
        }
        self.set_status(
            format!("Redo ({} / {})", self.undo_stack.len(), self.redo_stack.len()),
            false,
        );
    }

    fn load_custom_background(&mut self, path: PathBuf) {
        match image::open(&path) {
            Ok(img) => {
                self.custom_bg = Some(img.to_rgba8());
                self.custom_bg_path = Some(path.clone());
                self.params.background_preset = BackgroundPreset::CustomImage;
                self.preview_dirty = true;
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("background");
                self.set_status(format!("Custom BG: \"{}\".", fname), false);
            }
            Err(e) => {
                self.set_status(format!("Error BG: {}", e), true);
            }
        }
    }

    fn active_background(&self) -> &RgbaImage {
        if self.params.background_preset == BackgroundPreset::CustomImage {
            if let Some(bg) = &self.custom_bg {
                return bg;
            }
        }
        self.assets.get_preset(self.params.background_preset)
    }

    fn rebuild_preview_if_needed(&mut self, ctx: &egui::Context) {
        if self.cutout_dirty {
            if let Some(raw) = &self.raw_subject {
                self.cutout_subject = Some(apply_background_removal(
                    raw,
                    &self.params,
                    self.manual_mask.as_ref(),
                ));
            } else {
                self.cutout_subject = None;
            }
            self.cutout_dirty = false;
            self.preview_dirty = true;
        }

        if self.preview_dirty {
            let (pw, ph) = match self.params.output_size {
                OutputSizePreset::Hoi4Advisor => (260, 268),
                OutputSizePreset::Hoi4Ace => (252, 276),
                _ => (312, 420),
            };
            let bg = self.active_background();

            let mut rendered = if self.compare_original {
                if let Some(raw) = &self.raw_subject {
                    let mut raw_params = self.params.clone();
                    raw_params.oil_paint_amount = 0;
                    raw_params.saturation = 100;
                    raw_params.contrast = 100;
                    raw_params.vignette = 0;
                    raw_params.colorize_bw = false;
                    raw_params.auto_hoi4_style = false;
                    render_portrait_full(Some(raw), None, self.color_brush_mode, None, bg, &raw_params, pw, ph)
                } else {
                    render_portrait_full(None, None, self.color_brush_mode, None, bg, &self.params, pw, ph)
                }
            } else if self.png_cutout_preview {
                // High-contrast dark Photoshop checkerboard so any 1px white/grey halo is immediately visible
                let mut checker = RgbaImage::new(pw, ph);
                for y in 0..ph {
                    for x in 0..pw {
                        let dark = ((x / 10) + (y / 10)) % 2 == 0;
                        let v = if dark { [34u8, 39, 52, 255] } else { [54u8, 61, 79, 255] };
                        checker.put_pixel(x, y, image::Rgba(v));
                    }
                }
                let mut cut_params = self.params.clone();
                cut_params.auto_hoi4_style = false;
                cut_params.bg_shadow_halo = 0;
                cut_params.vignette = 0;
                render_portrait_full(
                    self.cutout_subject.as_ref(),
                    self.color_paint.as_ref(),
                    self.color_brush_mode,
                    self.dodge_burn.as_ref(),
                    &checker,
                    &cut_params,
                    pw,
                    ph,
                )
            } else {
                render_portrait_full(
                    self.cutout_subject.as_ref(),
                    self.color_paint.as_ref(),
                    self.color_brush_mode,
                    self.dodge_burn.as_ref(),
                    bg,
                    &self.params,
                    pw,
                    ph,
                )
            };

            // Tint Magic Wand selection overlay directly on preview (never saved in exported files)
            if let (Some(raw), Some(sel)) = (&self.raw_subject, &self.selection_mask) {
                if sel.has_selection() {
                    let (rw, rh) = rendered.dimensions();
                    for y in 0..rh {
                        let v = (y as f32 + 0.5) / rh as f32;
                        for x in 0..rw {
                            let u = (x as f32 + 0.5) / rw as f32;
                            if let Some((sx, sy)) = preview_uv_to_subject_xy(raw, &self.params, u, v) {
                                let sidx = (sy as u32 * sel.width + sx as u32) as usize;
                                if sel.data.get(sidx).copied().unwrap_or(0) > 0 {
                                    let px = rendered.get_pixel_mut(x, y);
                                    let stripe = ((x + y) / 4) % 2 == 0;
                                    let (tr, tg, tb) = if stripe { (0.0, 238.0, 255.0) } else { (255.0, 42.0, 168.0) };
                                    px[0] = (px[0] as f32 * 0.56 + tr * 0.44) as u8;
                                    px[1] = (px[1] as f32 * 0.56 + tg * 0.44) as u8;
                                    px[2] = (px[2] as f32 * 0.56 + tb * 0.44) as u8;
                                }
                            }
                        }
                    }
                }
            }

            self.last_rendered_preview = Some(rendered.clone());
            let color_image = ColorImage::from_rgba_unmultiplied(
                [rendered.width() as usize, rendered.height() as usize],
                rendered.as_raw(),
            );

            if let Some(tex) = &mut self.preview_texture {
                tex.set(color_image, egui::TextureOptions::LINEAR);
            } else {
                self.preview_texture = Some(ctx.load_texture(
                    "hoi4_live_preview",
                    color_image,
                    egui::TextureOptions::LINEAR,
                ));
            }
            self.preview_dirty = false;
        }
    }

    fn export_to_path(&mut self, path: &Path) {
        let (tw, th) = self.params.output_size.dimensions();
        if self.cutout_dirty {
            if let Some(raw) = &self.raw_subject {
                self.cutout_subject = Some(apply_background_removal(
                    raw,
                    &self.params,
                    self.manual_mask.as_ref(),
                ));
            }
            self.cutout_dirty = false;
        }
        let bg = self.active_background();
        let final_img = render_portrait_full(
            self.cutout_subject.as_ref(),
            self.color_paint.as_ref(),
            self.color_brush_mode,
            self.dodge_burn.as_ref(),
            bg,
            &self.params,
            tw,
            th,
        );

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_else(|| "png".to_string());

        let result = if ext == "dds" {
            save_dds_bgra8(&final_img, path).map_err(|e| e.to_string())
        } else {
            final_img.save(path).map_err(|e| e.to_string())
        };

        match result {
            Ok(()) => {
                self.set_status(
                    format!("Exported {}×{} -> {}", tw, th, path.display()),
                    false,
                );
            }
            Err(e) => {
                self.set_status(format!("Export error: {}", e), true);
            }
        }
    }

    fn export_transparent_png_dialog(&mut self) {
        if self.raw_subject.is_none() {
            self.set_status("Abre una imagen primero para exportar PNG sin fondo.", true);
            return;
        }
        if self.cutout_dirty {
            if let Some(raw) = &self.raw_subject {
                self.cutout_subject = Some(apply_background_removal(
                    raw,
                    &self.params,
                    self.manual_mask.as_ref(),
                ));
            }
            self.cutout_dirty = false;
        }
        let Some(cutout) = &self.cutout_subject else {
            return;
        };
        let stem = self
            .source_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("imagen_recortada");
        let default_name = format!("{stem}_sin_fondo.png");
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Exportar PNG Transparente Sin Fondo (Cero Halos)")
            .set_file_name(&default_name)
            .add_filter("Transparent PNG", &["png"])
            .save_file()
        {
            match export_transparent_png(cutout, &path, self.png_auto_trim) {
                Ok((ow, oh)) => self.set_status(
                    format!("PNG Transparente ({ow}×{oh}) guardado: {}", path.display()),
                    false,
                ),
                Err(e) => self.set_status(e, true),
            }
        }
    }

    fn export_full_hoi4_pack_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose Folder for Full HOI4 Character Pack")
            .pick_folder()
        {
            let stem = self
                .source_path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or("leader")
                .replace(' ', "_");
            let bg = self.active_background();
            let large = render_portrait_full(
                self.cutout_subject.as_ref(),
                self.color_paint.as_ref(),
                self.color_brush_mode,
                self.dodge_burn.as_ref(),
                bg,
                &self.params,
                156,
                210,
            );
            let small = render_portrait_full(
                self.cutout_subject.as_ref(),
                self.color_paint.as_ref(),
                self.color_brush_mode,
                self.dodge_burn.as_ref(),
                bg,
                &self.params,
                65,
                67,
            );
            let ace = render_portrait_full(
                self.cutout_subject.as_ref(),
                self.color_paint.as_ref(),
                self.color_brush_mode,
                self.dodge_burn.as_ref(),
                bg,
                &self.params,
                42,
                46,
            );

            let p_large = folder.join(format!("portrait_{}.dds", stem));
            let p_small = folder.join(format!("portrait_{}_small.dds", stem));
            let p_ace = folder.join(format!("portrait_{}_ace.dds", stem));
            let p_gfx = folder.join(format!("{}_portraits.gfx", stem));

            let gfx = format!(
                "spriteTypes = {{\n\tspriteType = {{\n\t\tname = \"GFX_portrait_{s}\"\n\t\ttexturefile = \"gfx/leaders/portrait_{s}.dds\"\n\t}}\n\tspriteType = {{\n\t\tname = \"GFX_portrait_{s}_small\"\n\t\ttexturefile = \"gfx/interface/ideas/portrait_{s}_small.dds\"\n\t}}\n\tspriteType = {{\n\t\tname = \"GFX_portrait_{s}_ace\"\n\t\ttexturefile = \"gfx/aces/portrait_{s}_ace.dds\"\n\t}}\n}}\n",
                s = stem
            );

            let res = save_dds_bgra8(&large, &p_large)
                .and_then(|_| save_dds_bgra8(&small, &p_small))
                .and_then(|_| save_dds_bgra8(&ace, &p_ace))
                .and_then(|_| std::fs::write(&p_gfx, gfx));

            match res {
                Ok(()) => self.set_status(
                    format!("Pack HOI4 completo (156×210 + 65×67 + 42×46 + .gfx) -> {}", folder.display()),
                    false,
                ),
                Err(e) => self.set_status(format!("Pack export error: {}", e), true),
            }
        }
    }

    fn save_png_dialog(&mut self) {
        let default_name = self
            .source_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .map(|s| format!("{}_hoi4.dds", s))
            .unwrap_or_else(|| "portrait_hoi4.dds".to_string());

        if let Some(path) = rfd::FileDialog::new()
            .set_title("Save HOI4 Portrait")
            .set_file_name(&default_name)
            .add_filter("DDS texture (HOI4 Clausewitz)", &["dds"])
            .add_filter("PNG image (HOI4)", &["png"])
            .add_filter("TGA image (HOI4)", &["tga"])
            .save_file()
        {
            self.export_to_path(&path);
        }
    }

    fn quick_save_portrait(&mut self) {
        if let Some(src) = &self.source_path {
            let stem = src
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("portrait");
            let out_path = src.with_file_name(format!("{}_hoi4.png", stem));
            self.export_to_path(&out_path);
        } else {
            self.save_png_dialog();
        }
    }

    fn save_design_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Save Portrait Design")
            .set_file_name("portrait_design.hoi4design.json")
            .add_filter("HOI4 Portrait Design", &["json"])
            .save_file()
        {
            let design = SavedDesign {
                params: self.params.clone(),
                source_path: self.source_path.clone(),
                custom_bg_path: self.custom_bg_path.clone(),
            };
            match serde_json::to_string_pretty(&design)
                .map_err(|e| e.to_string())
                .and_then(|s| std::fs::write(&path, s).map_err(|e| e.to_string()))
            {
                Ok(()) => self.set_status(format!("Design -> {}", path.display()), false),
                Err(e) => self.set_status(format!("Save design error: {}", e), true),
            }
        }
    }

    fn load_design_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Load Portrait Design")
            .add_filter("HOI4 Portrait Design", &["json"])
            .pick_file()
        {
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| serde_json::from_str::<SavedDesign>(&s).map_err(|e| e.to_string()))
            {
                Ok(design) => {
                    if let Some(sp) = design.source_path {
                        if sp.exists() {
                            self.load_subject_from_path(sp);
                        }
                    }
                    if let Some(bp) = design.custom_bg_path {
                        if bp.exists() {
                            self.load_custom_background(bp);
                        }
                    }
                    self.params = design.params;
                    self.cutout_dirty = true;
                    self.preview_dirty = true;
                    self.set_status(format!("Loaded design: {}", path.display()), false);
                }
                Err(e) => self.set_status(format!("Load design error: {}", e), true),
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let wants_kb = ctx.wants_keyboard_input();
        let (open_p, save_p, save_as_p, undo_p, redo_p, esc_p, dec_b, inc_b, reset_v, del_p, desel_p, wand_p) =
            ctx.input(|i| {
                let cmd = i.modifiers.command;
                let shift = i.modifiers.shift;
                (
                    cmd && i.key_pressed(Key::O),
                    cmd && !shift && i.key_pressed(Key::S),
                    cmd && shift && i.key_pressed(Key::S),
                    cmd && !shift && i.key_pressed(Key::Z),
                    (cmd && i.key_pressed(Key::Y)) || (cmd && shift && i.key_pressed(Key::Z)),
                    i.key_pressed(Key::Escape),
                    i.key_pressed(Key::OpenBracket),
                    i.key_pressed(Key::CloseBracket),
                    cmd && i.key_pressed(Key::Num0),
                    i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                    cmd && i.key_pressed(Key::D),
                    !cmd && !wants_kb && i.key_pressed(Key::W),
                )
            });

        if del_p && !wants_kb {
            self.delete_wand_selection();
        }
        if desel_p {
            if let Some(sel) = &mut self.selection_mask {
                if sel.has_selection() {
                    sel.clear();
                    self.preview_dirty = true;
                }
            }
        }
        if wand_p {
            self.active_tool = CanvasTool::MagicWand;
            self.active_tab = InspectorTab::Cutout;
        }
        if esc_p {
            if let Some(sel) = &mut self.selection_mask {
                if sel.has_selection() {
                    sel.clear();
                    self.preview_dirty = true;
                }
            }
            if self.active_tool != CanvasTool::Move {
                self.active_tool = CanvasTool::Move;
            }
        }
        if undo_p {
            self.undo_action();
        }
        if redo_p {
            self.redo_action();
        }
        if dec_b {
            self.mask_brush_px = (self.mask_brush_px - 3).clamp(1, 120);
        }
        if inc_b {
            self.mask_brush_px = (self.mask_brush_px + 3).clamp(1, 120);
        }
        if reset_v {
            self.reset_camera_view();
        }
        if open_p {
            self.open_subject_dialog();
        } else if save_as_p {
            self.save_png_dialog();
        } else if save_p {
            self.quick_save_portrait();
        }
    }

    fn poll_ai_job(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.ai_job_rx {
            match rx.try_recv() {
                Ok(AiJobResult::Hoi4Portrait(res)) => {
                    self.ai_busy = false;
                    self.ai_job_rx = None;
                    match res {
                        Ok(img) => {
                            self.push_raw_undo();
                            let (w, h) = img.dimensions();
                            self.raw_subject = Some(img);
                            self.manual_mask = Some(ManualMask::new(w, h));
                            self.selection_mask = Some(SelectionMask::new(w, h));
                            self.color_paint = Some(ColorPaintLayer::new(w, h));
                            self.dodge_burn = Some(DodgeBurnLayer::new(w, h));
                            self.params.colorize_bw = false;
                            self.params.bg_removal_mode = BgRemovalMode::Off;
                            self.params.illustration_strength = 18;
                            self.detected_bw = false;
                            self.cutout_dirty = true;
                            self.preview_dirty = true;
                            self.set_status("Portrait HOI4 generado con IA real listo en el lienzo.", false);
                        }
                        Err(e) => {
                            self.set_status(e, true);
                        }
                    }
                }
                Ok(AiJobResult::NeuralCutout(res)) => {
                    self.ai_busy = false;
                    self.ai_job_rx = None;
                    match res {
                        Ok(mut img) => {
                            crate::processor::refine_cutout_zero_halo(
                                &mut img,
                                self.params.cutout_choke,
                                self.params.cutout_decontaminate,
                                self.params.edge_softness,
                            );
                            self.push_raw_undo();
                            let (w, h) = img.dimensions();
                            self.raw_subject = Some(img);
                            self.manual_mask = Some(ManualMask::new(w, h));
                            self.selection_mask = Some(SelectionMask::new(w, h));
                            self.params.bg_removal_mode = BgRemovalMode::ManualBrushOnly;
                            self.cutout_dirty = true;
                            self.preview_dirty = true;
                            self.set_status("Recorte neuronal PNG sin fondo aplicado (Cero Halos).", false);
                        }
                        Err(e) => {
                            self.set_status(e, true);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.ai_busy = false;
                    self.ai_job_rx = None;
                }
            }
        }
    }

    fn trigger_ai_hoi4_transform(&mut self) {
        if self.ai_busy {
            return;
        }
        let Some(raw) = &self.raw_subject else {
            self.set_status("Abre una foto primero antes de transformar con IA.", true);
            return;
        };
        match self.ai_config.provider {
            AiPortraitProvider::BuiltInInstant => {
                self.params.auto_hoi4_style = true;
                self.params.illustration_strength = 76;
                self.params.surface_smooth = 52;
                self.params.shadow_depth = 38;
                self.params.clarity = 38;
                if self.detected_bw {
                    self.params.colorize_bw = true;
                }
                self.preview_dirty = true;
                self.set_status("Estilo HOI4 integrado aplicado al retrato.", false);
            }
            AiPortraitProvider::GeminiImage => {
                let img = raw.clone();
                let key = self.ai_config.gemini_api_key.clone();
                let model = self.ai_config.gemini_model.clone();
                let extra = self.ai_extra_prompt.clone();
                let (tx, rx) = mpsc::channel();
                self.ai_busy = true;
                self.ai_job_rx = Some(rx);
                self.set_status("Generando Portrait HOI4 con Gemini Image API...", false);
                std::thread::spawn(move || {
                    let res = run_gemini_hoi4_transform(&img, &key, &model, &extra);
                    let _ = tx.send(AiJobResult::Hoi4Portrait(res));
                });
            }
            AiPortraitProvider::LocalStableDiffusion => {
                let img = raw.clone();
                let url = self.ai_config.local_sd_url.clone();
                let lora = self.ai_config.local_sd_lora.clone();
                let denoise = self.ai_config.local_sd_denoising;
                let (tx, rx) = mpsc::channel();
                self.ai_busy = true;
                self.ai_job_rx = Some(rx);
                self.set_status("Generando Portrait HOI4 con IA Local GPU (Forge/A1111)...", false);
                std::thread::spawn(move || {
                    let res = run_local_sd_hoi4_transform(&img, &url, &lora, denoise);
                    let _ = tx.send(AiJobResult::Hoi4Portrait(res));
                });
            }
        }
    }

    fn trigger_local_rembg_cutout(&mut self) {
        if self.ai_busy {
            return;
        }
        let Some(raw) = &self.raw_subject else {
            self.set_status("Abre una imagen primero para recortar con IA local.", true);
            return;
        };
        let img = raw.clone();
        let url = self.ai_config.local_rembg_url.clone();
        let (tx, rx) = mpsc::channel();
        self.ai_busy = true;
        self.ai_job_rx = Some(rx);
        self.set_status("Recortando fondo con servidor IA local (rembg)...", false);
        std::thread::spawn(move || {
            let res = run_local_rembg_cutout(&img, &url);
            let _ = tx.send(AiJobResult::NeuralCutout(res));
        });
    }

    fn apply_style_preset(&mut self, preset: u8) {
        self.params.auto_hoi4_style = true;
        match preset {
            // 0: Vanilla HOI4 (CaptainLuck / Paradox)
            0 => {
                self.params.background_preset = BackgroundPreset::HdPreferred;
                self.params.oil_paint_amount = 42;
                self.params.brush_radius = 2;
                self.params.saturation = 96;
                self.params.contrast = 110;
                self.params.vignette = 18;
                self.params.highlights_recovery = 30;
                self.params.shadow_lift = 16;
                self.params.rim_light = 30;
                self.params.detail_sharpen = 34;
                self.params.subdermal_zones = 60;
                self.params.surface_smooth = 44;
                self.params.shadow_depth = 28;
                self.params.clarity = 34;
                self.params.bg_shadow_halo = 32;
                self.params.painterly_grain = 12;
            }
            // 1: Kaiserreich (Ganjaslayer pro tutorial)
            1 => {
                self.params.background_preset = BackgroundPreset::HdPreferred;
                self.params.oil_paint_amount = 48;
                self.params.brush_radius = 2;
                self.params.saturation = 102;
                self.params.contrast = 114;
                self.params.vignette = 24;
                self.params.highlights_recovery = 48;
                self.params.shadow_lift = 22;
                self.params.rim_light = 42;
                self.params.detail_sharpen = 40;
                self.params.subdermal_zones = 72;
                self.params.surface_smooth = 52;
                self.params.shadow_depth = 34;
                self.params.clarity = 40;
                self.params.bg_shadow_halo = 36;
                self.params.painterly_grain = 12;
            }
            // 2: TNO Official Style (creamy bilateral skin, deep sculpted shadows, warm ivory highlights)
            2 => {
                self.params.background_preset = BackgroundPreset::TnoOfficial;
                self.params.oil_paint_amount = 34;
                self.params.brush_radius = 2;
                self.params.saturation = 94;
                self.params.contrast = 114;
                self.params.vignette = 24;
                self.params.highlights_recovery = 48;
                self.params.shadow_lift = 16;
                self.params.rim_light = 22;
                self.params.detail_sharpen = 36;
                self.params.subdermal_zones = 66;
                self.params.surface_smooth = 58;
                self.params.shadow_depth = 44;
                self.params.clarity = 42;
                self.params.bg_shadow_halo = 40;
                self.params.painterly_grain = 16;
            }
            // 3: HD Crisp
            _ => {
                self.params.oil_paint_amount = 18;
                self.params.brush_radius = 1;
                self.params.saturation = 102;
                self.params.contrast = 110;
                self.params.vignette = 10;
                self.params.highlights_recovery = 20;
                self.params.shadow_lift = 18;
                self.params.rim_light = 26;
                self.params.detail_sharpen = 48;
                self.params.subdermal_zones = 48;
                self.params.surface_smooth = 26;
                self.params.shadow_depth = 18;
                self.params.clarity = 46;
                self.params.bg_shadow_halo = 24;
                self.params.painterly_grain = 6;
            }
        }
        self.preview_dirty = true;
    }
}

fn detect_mcp_exe_path() -> String {
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let candidate = dir.join("portrait-hoi4-mcp.exe");
            return candidate.to_string_lossy().to_string();
        }
    }
    r"C:\Portrait HOI4 Studio\portrait-hoi4-mcp.exe".to_string()
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "noto_sans".to_owned(),
        FontData::from_static(NOTO_SANS_BYTES),
    );
    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "noto_sans".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.push("noto_sans".to_owned());
    }

    #[cfg(windows)]
    {
        let cjk_candidates: &[(&str, &str)] = &[
            ("win_msyh", r"C:\Windows\Fonts\msyh.ttc"),
            ("win_simhei", r"C:\Windows\Fonts\simhei.ttf"),
            ("win_yugothic", r"C:\Windows\Fonts\YuGothM.ttc"),
            ("win_meiryo", r"C:\Windows\Fonts\meiryo.ttc"),
            ("win_msgothic", r"C:\Windows\Fonts\msgothic.ttc"),
        ];
        let mut loaded_count = 0usize;
        for (name, path) in cjk_candidates {
            if loaded_count >= 2 {
                break;
            }
            if let Ok(bytes) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert((*name).to_owned(), FontData::from_owned(bytes));
                if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
                    prop.push((*name).to_owned());
                }
                if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
                    mono.push((*name).to_owned());
                }
                loaded_count += 1;
            }
        }
    }

    ctx.set_fonts(fonts);
}

fn configure_neon_studio_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_VOID;
    visuals.panel_fill = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(8, 10, 22);
    visuals.faint_bg_color = Color32::from_rgb(16, 22, 46);
    visuals.selection.bg_fill = Color32::from_rgb(0, 178, 212);
    visuals.selection.stroke = Stroke::new(1.0_f32, NEON_CYAN);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(20, 26, 54);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(18, 24, 48);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(46, 62, 112));
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    visuals.widgets.inactive.rounding = Rounding::same(7.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(28, 38, 76);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(26, 36, 72);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, NEON_CYAN);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.rounding = Rounding::same(7.0);

    visuals.widgets.active.bg_fill = Color32::from_rgb(0, 145, 196);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, NEON_CYAN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(7.0);

    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    visuals.window_rounding = Rounding::same(10.0);
    visuals.popup_shadow = egui::epaint::Shadow::NONE;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.slider_width = 250.0;
    style.spacing.button_padding = Vec2::new(8.0, 5.0);
    ctx.set_style(style);
}

fn neon_card(
    ui: &mut egui::Ui,
    accent: Color32,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 105),
        ))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(11.0, 9.0))
        .show(ui, |ui| {
            ui.set_max_width(CARD_INNER_W);
            ui.set_min_width(CARD_INNER_W);
            ui.horizontal(|ui| {
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 3.4, accent);
                ui.label(RichText::new(title).color(accent).strong().size(11.0));
            });
            ui.add_space(4.0);
            add_contents(ui);
        });
}

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    suffix: &str,
) -> bool {
    let mut changed = false;
    ui.label(RichText::new(label).color(TEXT_MUTED).size(11.5));
    ui.horizontal(|ui| {
        let slider = egui::Slider::new(value, range.clone()).show_value(false);
        if ui.add(slider).changed() {
            changed = true;
        }
        let dv = egui::DragValue::new(value)
            .range(range)
            .speed(1)
            .suffix(suffix);
        if ui.add_sized([62.0, 21.0], dv).changed() {
            changed = true;
        }
    });
    changed
}

fn icon_tool_pill(
    ui: &mut egui::Ui,
    icon: &TextureHandle,
    label: &str,
    active: bool,
    accent: Color32,
) -> bool {
    let fill = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 44)
    } else {
        BG_CARD
    };
    let stroke = if active {
        Stroke::new(1.5_f32, accent)
    } else {
        Stroke::new(1.0_f32, BORDER_DIM)
    };
    let text_col = if active { Color32::WHITE } else { TEXT_MAIN };
    let img = egui::Image::from_texture((icon.id(), Vec2::splat(16.0)));
    let btn = egui::Button::image_and_text(img, RichText::new(label).color(text_col).size(11.0))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(8.0));
    ui.add(btn).clicked()
}

fn tool_pill(ui: &mut egui::Ui, label: &str, active: bool, accent: Color32) -> bool {
    let fill = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 44)
    } else {
        Color32::from_rgb(16, 22, 44)
    };
    let stroke = if active {
        Stroke::new(1.4_f32, accent)
    } else {
        Stroke::new(1.0_f32, BORDER_DIM)
    };
    let text_col = if active { accent } else { TEXT_MAIN };
    ui.add(
        egui::Button::new(RichText::new(label).color(text_col).size(11.0).strong())
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(13.0)),
    )
    .clicked()
}

fn tab_button(ui: &mut egui::Ui, label: &str, active: bool, accent: Color32) -> bool {
    let fill = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 40)
    } else {
        Color32::from_rgb(13, 18, 38)
    };
    let stroke = if active {
        Stroke::new(1.5_f32, accent)
    } else {
        Stroke::new(1.0_f32, BORDER_DIM)
    };
    let text_col = if active { accent } else { TEXT_MUTED };
    ui.add_sized(
        [71.0, 28.0],
        egui::Button::new(RichText::new(label).color(text_col).size(10.5).strong())
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(7.0)),
    )
    .clicked()
}

fn draw_cyber_grid(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, Rounding::same(12.0), Color32::from_rgb(7, 9, 20));
    let step = 30.0_f32;
    let grid_col_cyan = Color32::from_rgba_unmultiplied(0, 238, 255, 14);
    let grid_col_mag = Color32::from_rgba_unmultiplied(236, 72, 255, 11);

    let mut x = rect.left() + step;
    let mut idx = 0usize;
    while x < rect.right() {
        let col = if idx % 4 == 0 {
            grid_col_mag
        } else {
            grid_col_cyan
        };
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0_f32, col),
        );
        x += step;
        idx += 1;
    }

    let mut y = rect.top() + step;
    idx = 0;
    while y < rect.bottom() {
        let col = if idx % 4 == 0 {
            grid_col_mag
        } else {
            grid_col_cyan
        };
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, col),
        );
        y += step;
        idx += 1;
    }

    painter.rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, BORDER_DIM));
}

fn draw_neon_brackets(painter: &egui::Painter, rect: Rect, color: Color32) {
    let len = 18.0_f32;
    let stroke = Stroke::new(2.2_f32, color);
    let r = rect.expand(6.0);

    painter.line_segment([r.left_top(), r.left_top() + Vec2::new(len, 0.0)], stroke);
    painter.line_segment([r.left_top(), r.left_top() + Vec2::new(0.0, len)], stroke);
    painter.line_segment([r.right_top(), r.right_top() + Vec2::new(-len, 0.0)], stroke);
    painter.line_segment([r.right_top(), r.right_top() + Vec2::new(0.0, len)], stroke);
    painter.line_segment(
        [r.left_bottom(), r.left_bottom() + Vec2::new(len, 0.0)],
        stroke,
    );
    painter.line_segment(
        [r.left_bottom(), r.left_bottom() + Vec2::new(0.0, -len)],
        stroke,
    );
    painter.line_segment(
        [r.right_bottom(), r.right_bottom() + Vec2::new(-len, 0.0)],
        stroke,
    );
    painter.line_segment(
        [r.right_bottom(), r.right_bottom() + Vec2::new(0.0, -len)],
        stroke,
    );
}

impl PortraitStudioApp {
    pub fn set_tab_index(&mut self, idx: usize) {
        self.active_tab = match idx {
            0 => InspectorTab::Photo,
            1 => InspectorTab::Cutout,
            2 => InspectorTab::Color,
            3 => InspectorTab::Style,
            _ => InspectorTab::ExportMcp,
        };
    }

    pub fn set_language(&mut self, lang: Language) {
        self.language = lang;
    }

    pub fn render_ui(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.into_iter().find_map(|f| f.path) {
            self.load_subject_from_path(file);
        }

        self.poll_ai_job(ctx);
        self.handle_shortcuts(ctx);
        self.rebuild_preview_if_needed(ctx);

        let s = tr(self.language);
        let e = tr_ext(self.language);

        // ============================================================
        // TOP NEON HEADER BAR (Clean Single-Line Toolbar)
        // ============================================================
        egui::TopBottomPanel::top("neon_header_bar")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(9, 12, 26))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(0, 238, 255, 70),
                    ))
                    .inner_margin(Margin::symmetric(12.0, 7.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("HOI4 STUDIO")
                            .color(NEON_CYAN)
                            .strong()
                            .size(13.5),
                    );
                    ui.separator();

                    let ico_btn = |ui: &mut egui::Ui, tex: &TextureHandle, tip: &str, active: bool, accent: Color32| -> bool {
                        let fill = if active {
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 52)
                        } else {
                            BG_CARD
                        };
                        let stroke = if active {
                            Stroke::new(1.6_f32, accent)
                        } else {
                            Stroke::new(1.0_f32, BORDER_DIM)
                        };
                        let img = egui::Image::from_texture((tex.id(), Vec2::splat(18.0)));
                        ui.add(egui::Button::image(img).fill(fill).stroke(stroke).rounding(Rounding::same(7.0)))
                            .on_hover_text(tip)
                            .clicked()
                    };
                    if ico_btn(ui, &self.tool_icons.move_tex, s.tool_move, self.active_tool == CanvasTool::Move, NEON_CYAN) {
                        self.active_tool = CanvasTool::Move;
                    }
                    if ico_btn(ui, &self.tool_icons.wand_tex, "Varita Mágica (W) · Clic fondo + Supr/Delete", self.active_tool == CanvasTool::MagicWand, NEON_CYAN) {
                        self.active_tool = CanvasTool::MagicWand;
                        self.active_tab = InspectorTab::Cutout;
                    }
                    if ico_btn(ui, &self.tool_icons.erase_tex, s.tool_erase, self.active_tool == CanvasTool::EraseBg, NEON_MAGENTA) {
                        self.active_tool = CanvasTool::EraseBg;
                        self.active_tab = InspectorTab::Cutout;
                    }
                    if ico_btn(ui, &self.tool_icons.restore_tex, s.tool_restore, self.active_tool == CanvasTool::RestoreSubject, NEON_EMERALD) {
                        self.active_tool = CanvasTool::RestoreSubject;
                        self.active_tab = InspectorTab::Cutout;
                    }
                    if ico_btn(ui, &self.tool_icons.paint_tex, "Paint Color (Pintar Color Vívido)", self.active_tool == CanvasTool::PaintColor, NEON_AMBER) {
                        self.active_tool = CanvasTool::PaintColor;
                        self.active_tab = InspectorTab::Color;
                    }
                    if ico_btn(ui, &self.tool_icons.dodge_burn_tex, "Dodge / Burn (Esculpir Luz y Sombra)", matches!(self.active_tool, CanvasTool::DodgeLight | CanvasTool::BurnShadow), NEON_AMBER) {
                        self.active_tool = if self.active_tool == CanvasTool::DodgeLight { CanvasTool::BurnShadow } else { CanvasTool::DodgeLight };
                        self.active_tab = InspectorTab::Style;
                    }
                    if ico_btn(ui, &self.tool_icons.smudge_tex, "Smudge (Difuminar Piel / Óleo)", self.active_tool == CanvasTool::SmudgeSkin, NEON_EMERALD) {
                        self.active_tool = CanvasTool::SmudgeSkin;
                        self.active_tab = InspectorTab::Style;
                    }
                    if ico_btn(ui, &self.tool_icons.eyedropper_tex, "Cuentagotas Fondo", self.active_tool == CanvasTool::Eyedropper, NEON_CYAN) {
                        self.active_tool = CanvasTool::Eyedropper;
                        self.active_tab = InspectorTab::Cutout;
                    }

                    ui.separator();

                    let is_hoi4_mode = self.studio_mode == StudioMode::Hoi4Portrait;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(e.mode_hoi4)
                                    .color(if is_hoi4_mode { Color32::from_rgb(5, 14, 24) } else { NEON_CYAN })
                                    .strong()
                                    .size(11.0),
                            )
                            .fill(if is_hoi4_mode { NEON_CYAN } else { BG_CARD })
                            .stroke(Stroke::new(1.0_f32, if is_hoi4_mode { NEON_CYAN } else { BORDER_DIM }))
                            .rounding(Rounding::same(7.0)),
                        )
                        .on_hover_text("Estudio completo de Portraits para Hearts of Iron IV")
                        .clicked()
                    {
                        self.studio_mode = StudioMode::Hoi4Portrait;
                        self.png_cutout_preview = false;
                        self.preview_dirty = true;
                    }
                    let is_png_mode = self.studio_mode == StudioMode::PngCutout;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(e.mode_png)
                                    .color(if is_png_mode { Color32::from_rgb(5, 16, 12) } else { NEON_EMERALD })
                                    .strong()
                                    .size(11.0),
                            )
                            .fill(if is_png_mode { NEON_EMERALD } else { BG_CARD })
                            .stroke(Stroke::new(1.0_f32, if is_png_mode { NEON_EMERALD } else { BORDER_DIM }))
                            .rounding(Rounding::same(7.0)),
                        )
                        .on_hover_text("Estudio dedicado para quitar el fondo de cualquier imagen y exportar PNG sin halos")
                        .clicked()
                    {
                        self.studio_mode = StudioMode::PngCutout;
                        self.png_cutout_preview = true;
                        self.preview_dirty = true;
                    }

                    ui.separator();

                    let can_undo = !self.undo_stack.is_empty();
                    let can_redo = !self.redo_stack.is_empty();
                    if vector_undo_redo_btn(ui, true, can_undo, "Deshacer / Undo (Ctrl + Z)") {
                        self.undo_action();
                    }
                    if vector_undo_redo_btn(ui, false, can_redo, "Rehacer / Redo (Ctrl + Y)") {
                        self.redo_action();
                    }

                    let view_pct = (self.view_zoom * 100.0).round() as i32;
                    let view_modified =
                        (self.view_zoom - 1.0).abs() > 0.01 || self.view_pan.length() > 1.0;
                    if tool_pill(ui, &format!("{}%", view_pct), view_modified, NEON_CYAN) {
                        self.reset_camera_view();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(s.open_photo)
                                        .color(Color32::from_rgb(6, 12, 22))
                                        .strong()
                                        .size(11.5),
                                )
                                .fill(NEON_CYAN)
                                .rounding(Rounding::same(7.0)),
                            )
                            .clicked()
                        {
                            self.open_subject_dialog();
                        }

                        egui::ComboBox::from_id_salt("lang_selector")
                            .width(108.0)
                            .selected_text(
                                RichText::new(self.language.code())
                                    .color(NEON_AMBER)
                                    .size(11.0),
                            )
                            .show_ui(ui, |ui| {
                                for lang in Language::ALL {
                                    if ui
                                        .selectable_value(&mut self.language, lang, lang.code())
                                        .clicked()
                                    {
                                        self.set_status(tr(lang).status_ready, false);
                                    }
                                }
                            });

                        if tool_pill(
                            ui,
                            "MCP",
                            self.active_tab == InspectorTab::ExportMcp,
                            NEON_EMERALD,
                        ) {
                            self.active_tab = InspectorTab::ExportMcp;
                        }

                        if self.raw_subject.is_some()
                            && tool_pill(
                                ui,
                                s.compare_original,
                                self.compare_original,
                                NEON_AMBER,
                            )
                        {
                            self.compare_original = !self.compare_original;
                            self.preview_dirty = true;
                        }
                    });
                });
            });

        // ============================================================
        // BOTTOM ACTION BAR
        // ============================================================
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(9, 12, 26))
                    .stroke(Stroke::new(1.0_f32, BORDER_DIM))
                    .inner_margin(Margin::symmetric(12.0, 8.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let status_col = if self.status_is_error {
                        NEON_RED
                    } else {
                        NEON_CYAN
                    };
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.5, status_col);
                    ui.label(
                        RichText::new(&self.status_message)
                            .color(if self.status_is_error {
                                NEON_RED
                            } else {
                                TEXT_MUTED
                            })
                            .size(11.0),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(s.close).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(s.save_portrait)
                                        .color(Color32::from_rgb(5, 16, 12))
                                        .strong(),
                                )
                                .fill(NEON_EMERALD)
                                .rounding(Rounding::same(7.0)),
                            )
                            .clicked()
                        {
                            self.quick_save_portrait();
                        }
                        if ui.button(s.save_as).clicked() {
                            self.save_png_dialog();
                        }
                    });
                });
            });

        // ============================================================
        // RIGHT ORGANIZED 5-TAB INSPECTOR (STRICT ZERO-OVERFLOW WIDTH)
        // ============================================================
        egui::SidePanel::right("controls_panel")
            .exact_width(PANEL_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER_DIM))
                    .inner_margin(Margin::symmetric(10.0, 9.0)),
            )
            .show(ctx, |ui| {
                if self.studio_mode == StudioMode::PngCutout {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(e.png_studio_title)
                                .color(NEON_EMERALD)
                                .strong()
                                .size(13.0),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(e.go_to_hoi4).color(NEON_CYAN).size(11.0),
                                    )
                                    .fill(BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, NEON_CYAN))
                                    .rounding(Rounding::same(6.0)),
                                )
                                .clicked()
                            {
                                self.studio_mode = StudioMode::Hoi4Portrait;
                                self.png_cutout_preview = false;
                                self.preview_dirty = true;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            neon_card(ui, NEON_CYAN, e.png_sec_auto, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(s.open_photo)
                                                    .color(Color32::from_rgb(5, 14, 24))
                                                    .strong(),
                                            )
                                            .fill(NEON_CYAN),
                                        )
                                        .clicked()
                                    {
                                        self.open_subject_dialog();
                                    }
                                    if ui
                                        .add_enabled(
                                            !self.ai_busy,
                                            egui::Button::new(
                                                RichText::new(if self.ai_busy {
                                                    e.png_rembg_busy
                                                } else {
                                                    e.png_rembg_btn
                                                })
                                                .color(NEON_EMERALD),
                                            ),
                                        )
                                        .on_hover_text("Usa servidor local `rembg s --port 5100` para fondos complejos")
                                        .clicked()
                                    {
                                        self.trigger_local_rembg_cutout();
                                    }
                                });
                                ui.add_space(5.0);
                                let mut mode_changed = false;
                                egui::ComboBox::from_id_salt("png_studio_bg_mode")
                                    .width(CARD_INNER_W - 8.0)
                                    .selected_text(self.params.bg_removal_mode.label())
                                    .show_ui(ui, |ui| {
                                        for mode in BgRemovalMode::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut self.params.bg_removal_mode,
                                                    mode,
                                                    mode.label(),
                                                )
                                                .changed()
                                            {
                                                mode_changed = true;
                                            }
                                        }
                                    });
                                if mode_changed {
                                    self.cutout_dirty = true;
                                }
                                ui.add_space(4.0);
                                if slider_row(ui, s.removal_strength, &mut self.params.removal_strength, 0..=100, "%") {
                                    self.cutout_dirty = true;
                                }
                                if slider_row(ui, s.edge_softness, &mut self.params.edge_softness, 0..=100, "%") {
                                    self.cutout_dirty = true;
                                }
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_MAGENTA, e.png_sec_tools, |ui| {
                                let has_sel = self
                                    .selection_mask
                                    .as_ref()
                                    .map(|sel| sel.has_selection())
                                    .unwrap_or(false);
                                ui.horizontal_wrapped(|ui| {
                                    if icon_tool_pill(ui, &self.tool_icons.wand_tex, e.wand_btn, self.active_tool == CanvasTool::MagicWand, NEON_CYAN) {
                                        self.active_tool = CanvasTool::MagicWand;
                                    }
                                    if icon_tool_pill(ui, &self.tool_icons.erase_tex, s.tool_erase, self.active_tool == CanvasTool::EraseBg, NEON_MAGENTA) {
                                        self.active_tool = CanvasTool::EraseBg;
                                    }
                                    if icon_tool_pill(ui, &self.tool_icons.restore_tex, s.tool_restore, self.active_tool == CanvasTool::RestoreSubject, NEON_EMERALD) {
                                        self.active_tool = CanvasTool::RestoreSubject;
                                    }
                                });
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.add_enabled(has_sel, egui::Button::new(e.wand_del)).clicked() {
                                        self.delete_wand_selection();
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new("+1px")).clicked() {
                                        if let Some(sel) = &mut self.selection_mask {
                                            sel.expand_1px();
                                            self.preview_dirty = true;
                                        }
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new("-1px")).clicked() {
                                        if let Some(sel) = &mut self.selection_mask {
                                            sel.contract_1px();
                                            self.preview_dirty = true;
                                        }
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new(e.wand_invert)).clicked() {
                                        if let Some(sel) = &mut self.selection_mask {
                                            sel.invert();
                                            self.preview_dirty = true;
                                        }
                                    }
                                    if ui.button(s.reset_mask).clicked() {
                                        self.push_mask_undo();
                                        if let Some(mask) = &mut self.manual_mask {
                                            mask.clear();
                                            self.cutout_dirty = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                ui.checkbox(&mut self.wand_edge_lock, e.wand_edge_lock);
                                slider_row(ui, e.wand_tol, &mut self.wand_tolerance, 2..=85, "");
                                slider_row(ui, s.brush_size_px, &mut self.mask_brush_px, 1..=120, " px");
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_EMERALD, e.png_sec_export, |ui| {
                                if ui
                                    .checkbox(&mut self.params.cutout_decontaminate, e.png_anti_halo)
                                    .changed()
                                {
                                    self.cutout_dirty = true;
                                }
                                if slider_row(ui, e.png_choke, &mut self.params.cutout_choke, 0..=4, " px") {
                                    self.cutout_dirty = true;
                                }
                                ui.checkbox(&mut self.png_auto_trim, e.png_auto_trim);
                                ui.add_space(6.0);
                                if ui
                                    .add_sized(
                                        [CARD_INNER_W - 6.0, 34.0],
                                        egui::Button::new(
                                            RichText::new(e.png_save_btn)
                                                .color(Color32::from_rgb(5, 16, 12))
                                                .strong()
                                                .size(12.0),
                                        )
                                        .fill(NEON_EMERALD)
                                        .rounding(Rounding::same(8.0)),
                                    )
                                    .clicked()
                                {
                                    self.export_transparent_png_dialog();
                                }
                            });
                        });
                    return;
                }

                // 5 Clean Evenly Spaced Tabs (71px x 5 + 4*6px = 379px <= 384px!)
                ui.horizontal(|ui| {
                    if tab_button(
                        ui,
                        e.tab_photo5,
                        self.active_tab == InspectorTab::Photo,
                        NEON_CYAN,
                    ) {
                        self.active_tab = InspectorTab::Photo;
                    }
                    if tab_button(
                        ui,
                        e.tab_cutout5,
                        self.active_tab == InspectorTab::Cutout,
                        NEON_MAGENTA,
                    ) {
                        self.active_tab = InspectorTab::Cutout;
                    }
                    if tab_button(
                        ui,
                        e.tab_color5,
                        self.active_tab == InspectorTab::Color,
                        NEON_AMBER,
                    ) {
                        self.active_tab = InspectorTab::Color;
                    }
                    if tab_button(
                        ui,
                        e.tab_style5,
                        self.active_tab == InspectorTab::Style,
                        NEON_CYAN,
                    ) {
                        self.active_tab = InspectorTab::Style;
                    }
                    if tab_button(
                        ui,
                        e.tab_export5,
                        self.active_tab == InspectorTab::ExportMcp,
                        NEON_EMERALD,
                    ) {
                        self.active_tab = InspectorTab::ExportMcp;
                    }
                });

                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.active_tab {
                        // ---------------- TAB 1: FOTO & ENCUADRE ----------------
                        InspectorTab::Photo => {
                            neon_card(ui, NEON_CYAN, s.sec_photo, |ui| {
                                let display_path = self
                                    .source_path
                                    .as_ref()
                                    .and_then(|p| p.file_name())
                                    .and_then(|n| n.to_str())
                                    .unwrap_or(s.no_photo);
                                let mut path_text = display_path.to_string();
                                ui.add_enabled(
                                    false,
                                    egui::TextEdit::singleline(&mut path_text)
                                        .desired_width(CARD_INNER_W - 6.0),
                                );
                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(s.choose_photo)
                                                    .color(Color32::from_rgb(6, 14, 24))
                                                    .strong(),
                                            )
                                            .fill(NEON_CYAN),
                                        )
                                        .clicked()
                                    {
                                        self.open_subject_dialog();
                                    }
                                    if self.raw_subject.is_some() && ui.button(s.clear).clicked() {
                                        self.source_path = None;
                                        self.raw_subject = None;
                                        self.cutout_subject = None;
                                        self.manual_mask = None;
                                        self.color_paint = None;
                                        self.undo_stack.clear();
                                        self.redo_stack.clear();
                                        self.detected_bw = false;
                                        self.compare_original = false;
                                        self.reset_camera_view();
                                        self.preview_dirty = true;
                                        self.set_status(s.status_ready, false);
                                    }
                                });
                                ui.add_space(5.0);
                                if ui
                                    .checkbox(
                                        &mut self.params.auto_hoi4_style,
                                        "Auto HOI4 Style (ajuste inmediato al abrir)",
                                    )
                                    .changed()
                                {
                                    self.preview_dirty = true;
                                }
                                ui.horizontal(|ui| {
                                    if ui
                                        .checkbox(&mut self.params.flip_horizontal, "Flip Espejo")
                                        .changed()
                                    {
                                        self.preview_dirty = true;
                                    }
                                    ui.checkbox(&mut self.show_framing_guide, "Guía 40/60 HOI4");
                                });
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_MAGENTA, s.sec_bg, |ui| {
                                let mut bg_changed = false;
                                egui::ComboBox::from_id_salt("bg_preset_combo")
                                    .width(CARD_INNER_W - 8.0)
                                    .selected_text(self.params.background_preset.label())
                                    .show_ui(ui, |ui| {
                                        for preset in BackgroundPreset::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut self.params.background_preset,
                                                    preset,
                                                    preset.label(),
                                                )
                                                .changed()
                                            {
                                                bg_changed = true;
                                            }
                                        }
                                    });
                                if bg_changed {
                                    self.preview_dirty = true;
                                }
                                if self.params.background_preset == BackgroundPreset::CustomImage {
                                    ui.add_space(5.0);
                                    if ui.button(s.choose_custom_bg).clicked() {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .set_title("Choose Custom Background")
                                            .add_filter(
                                                "Images",
                                                &["png", "jpg", "jpeg", "webp", "bmp"],
                                            )
                                            .pick_file()
                                        {
                                            self.load_custom_background(path);
                                        }
                                    }
                                }
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_CYAN, s.sec_position, |ui| {
                                let mut pos_changed = false;
                                pos_changed |= slider_row(
                                    ui,
                                    s.zoom_portrait,
                                    &mut self.params.zoom_percent,
                                    20..=300,
                                    "%",
                                );
                                pos_changed |= slider_row(
                                    ui,
                                    s.pos_x,
                                    &mut self.params.offset_x,
                                    -200..=200,
                                    " px",
                                );
                                pos_changed |= slider_row(
                                    ui,
                                    s.pos_y,
                                    &mut self.params.offset_y,
                                    -200..=200,
                                    " px",
                                );
                                if pos_changed {
                                    self.preview_dirty = true;
                                }
                                ui.add_space(4.0);
                                if ui.button(s.reset_pos).clicked() {
                                    self.params.zoom_percent = 100;
                                    self.params.offset_x = 0;
                                    self.params.offset_y = 0;
                                    self.preview_dirty = true;
                                }
                            });
                        }

                        // ---------------- TAB 2: CUTOUT & PIXEL BRUSH ----------------
                        InspectorTab::Cutout => {
                            neon_card(ui, NEON_EMERALD, s.sec_bg_removal, |ui| {
                                let mut mode_changed = false;
                                egui::ComboBox::from_id_salt("bg_removal_combo")
                                    .width(CARD_INNER_W - 8.0)
                                    .selected_text(self.params.bg_removal_mode.label())
                                    .show_ui(ui, |ui| {
                                        for mode in BgRemovalMode::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut self.params.bg_removal_mode,
                                                    mode,
                                                    mode.label(),
                                                )
                                                .changed()
                                            {
                                                mode_changed = true;
                                            }
                                        }
                                    });
                                if mode_changed {
                                    if self.params.bg_removal_mode
                                        == BgRemovalMode::ManualBrushOnly
                                    {
                                        self.active_tool = CanvasTool::EraseBg;
                                    }
                                    self.cutout_dirty = true;
                                }

                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    let picking = self.active_tool == CanvasTool::Eyedropper;
                                    let pick_label = if picking {
                                        s.click_to_pick
                                    } else {
                                        s.pick_bg_color
                                    };
                                    if ui.button(pick_label).clicked() {
                                        self.active_tool = if picking {
                                            CanvasTool::Move
                                        } else {
                                            CanvasTool::Eyedropper
                                        };
                                    }
                                    let [r, g, b] = self.params.picked_bg_color;
                                    let (swatch_rect, _) = ui
                                        .allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
                                    ui.painter().rect_filled(
                                        swatch_rect,
                                        Rounding::same(5.0),
                                        Color32::from_rgb(r, g, b),
                                    );
                                    ui.painter().rect_stroke(
                                        swatch_rect,
                                        Rounding::same(5.0),
                                        Stroke::new(1.0_f32, NEON_CYAN),
                                    );
                                });

                                ui.add_space(4.0);
                                let auto_enabled = !matches!(
                                    self.params.bg_removal_mode,
                                    BgRemovalMode::Off | BgRemovalMode::ManualBrushOnly
                                );
                                ui.add_enabled_ui(auto_enabled, |ui| {
                                    if slider_row(
                                        ui,
                                        s.removal_strength,
                                        &mut self.params.removal_strength,
                                        0..=100,
                                        "%",
                                    ) {
                                        self.cutout_dirty = true;
                                    }
                                    if slider_row(
                                        ui,
                                        s.edge_softness,
                                        &mut self.params.edge_softness,
                                        0..=100,
                                        "%",
                                    ) {
                                        self.cutout_dirty = true;
                                    }
                                });
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_EMERALD, e.png_studio_title, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .checkbox(&mut self.png_cutout_preview, e.png_preview_grid)
                                        .on_hover_text("Muestra fondo transparente para revisar bordes al píxel")
                                        .changed()
                                    {
                                        self.preview_dirty = true;
                                    }
                                    if ui
                                        .checkbox(&mut self.params.cutout_decontaminate, e.png_anti_halo)
                                        .on_hover_text("Elimina halos blancos/grises reemplazando el borde con color interior")
                                        .changed()
                                    {
                                        self.cutout_dirty = true;
                                    }
                                });
                                ui.add_space(3.0);
                                if slider_row(
                                    ui,
                                    e.png_choke,
                                    &mut self.params.cutout_choke,
                                    0..=4,
                                    " px",
                                ) {
                                    self.cutout_dirty = true;
                                }
                                ui.add_space(3.0);
                                ui.checkbox(&mut self.png_auto_trim, e.png_auto_trim);
                                ui.add_space(4.0);
                                if ui
                                    .add_sized(
                                        [CARD_INNER_W - 6.0, 28.0],
                                        egui::Button::new(
                                            RichText::new(e.png_save_btn)
                                                .color(Color32::from_rgb(5, 16, 12))
                                                .strong()
                                                .size(11.5),
                                        )
                                        .fill(NEON_EMERALD)
                                        .rounding(Rounding::same(7.0)),
                                    )
                                    .clicked()
                                {
                                    self.export_transparent_png_dialog();
                                }
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_CYAN, e.wand_sec, |ui| {
                                ui.label(
                                    RichText::new(e.wand_tip)
                                        .color(TEXT_MUTED)
                                        .size(10.5),
                                );
                                ui.add_space(4.0);
                                let has_sel = self
                                    .selection_mask
                                    .as_ref()
                                    .map(|sel| sel.has_selection())
                                    .unwrap_or(false);
                                ui.horizontal_wrapped(|ui| {
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.wand_tex,
                                        e.wand_btn,
                                        self.active_tool == CanvasTool::MagicWand,
                                        NEON_CYAN,
                                    ) {
                                        self.active_tool = CanvasTool::MagicWand;
                                    }
                                    if ui
                                        .add_enabled(
                                            has_sel,
                                            egui::Button::new(
                                                RichText::new(e.wand_del)
                                                    .color(if has_sel { Color32::WHITE } else { TEXT_MUTED })
                                                    .strong()
                                                    .size(11.0),
                                            )
                                            .fill(if has_sel {
                                                Color32::from_rgba_unmultiplied(255, 42, 128, 120)
                                            } else {
                                                BG_CARD
                                            }),
                                        )
                                        .clicked()
                                    {
                                        self.delete_wand_selection();
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new(e.wand_deselect)).clicked() {
                                        if let Some(sel) = &mut self.selection_mask {
                                            sel.clear();
                                            self.preview_dirty = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                slider_row(ui, e.wand_tol, &mut self.wand_tolerance, 2..=85, "");
                                ui.add_space(3.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(&mut self.wand_edge_lock, e.wand_edge_lock);
                                    if ui.add_enabled(has_sel, egui::Button::new("+1px")).on_hover_text("Expandir selección 1px (quita halos)").clicked() {
                                        if let Some(sel) = &mut self.selection_mask {
                                            sel.expand_1px();
                                            self.preview_dirty = true;
                                        }
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new("-1px")).on_hover_text("Contraer selección 1px (protege sujeto)").clicked() {
                                        if let Some(sel) = &mut self.selection_mask {
                                            sel.contract_1px();
                                            self.preview_dirty = true;
                                        }
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new(e.wand_invert)).clicked() {
                                        if let Some(sel) = &mut self.selection_mask {
                                            sel.invert();
                                            self.preview_dirty = true;
                                        }
                                    }
                                });
                                ui.label(
                                    RichText::new(e.wand_shortcuts)
                                        .color(TEXT_MUTED)
                                        .size(10.0),
                                );
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_MAGENTA, s.sec_pixel_brush, |ui| {
                                ui.label(RichText::new(s.brush_tip).color(TEXT_MUTED).size(10.5));
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.erase_tex,
                                        s.tool_erase,
                                        self.active_tool == CanvasTool::EraseBg,
                                        NEON_MAGENTA,
                                    ) {
                                        self.active_tool = CanvasTool::EraseBg;
                                    }
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.restore_tex,
                                        s.tool_restore,
                                        self.active_tool == CanvasTool::RestoreSubject,
                                        NEON_EMERALD,
                                    ) {
                                        self.active_tool = CanvasTool::RestoreSubject;
                                    }
                                    if ui.button(s.reset_mask).clicked() {
                                        self.push_mask_undo();
                                        if let Some(mask) = &mut self.manual_mask {
                                            mask.clear();
                                            self.cutout_dirty = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                slider_row(
                                    ui,
                                    s.brush_size_px,
                                    &mut self.mask_brush_px,
                                    1..=120,
                                    " px",
                                );
                            });
                        }

                        // ---------------- TAB 3: MINI-AI v2 & FULL 32-COLOR PALETTE ----------------
                        InspectorTab::Color => {
                            neon_card(ui, NEON_AMBER, e.color_auto_sec, |ui| {
                                if self.detected_bw {
                                    ui.horizontal(|ui| {
                                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                        ui.painter().circle_filled(dr.center(), 3.5, NEON_AMBER);
                                        ui.label(
                                            RichText::new(s.bw_detected)
                                                .color(NEON_AMBER)
                                                .size(11.0),
                                        );
                                    });
                                }
                                if ui
                                    .checkbox(&mut self.params.colorize_bw, s.enable_colorize)
                                    .changed()
                                {
                                    self.preview_dirty = true;
                                }

                                ui.add_enabled_ui(self.params.colorize_bw, |ui| {
                                    let mut pal_changed = false;
                                    egui::ComboBox::from_id_salt("uniform_palette_combo")
                                        .width(CARD_INNER_W - 8.0)
                                        .selected_text(self.params.uniform_palette.label())
                                        .show_ui(ui, |ui| {
                                            for pal in UniformPalette::ALL {
                                                if ui
                                                    .selectable_value(
                                                        &mut self.params.uniform_palette,
                                                        pal,
                                                        pal.label(),
                                                    )
                                                    .changed()
                                                {
                                                    pal_changed = true;
                                                }
                                            }
                                        });
                                    if pal_changed {
                                        self.preview_dirty = true;
                                    }

                                    let mut col_changed = false;
                                    col_changed |= slider_row(
                                        ui,
                                        s.colorize_intensity,
                                        &mut self.params.colorize_strength,
                                        0..=100,
                                        "%",
                                    );
                                    col_changed |= slider_row(
                                        ui,
                                        s.skin_warmth,
                                        &mut self.params.skin_warmth,
                                        0..=100,
                                        "%",
                                    );
                                    col_changed |= slider_row(
                                        ui,
                                        e.color_subdermal,
                                        &mut self.params.subdermal_zones,
                                        0..=100,
                                        "%",
                                    );
                                    col_changed |= slider_row(
                                        ui,
                                        s.collar_shift,
                                        &mut self.params.collar_offset,
                                        -30..=30,
                                        "",
                                    );
                                    if col_changed {
                                        self.preview_dirty = true;
                                    }
                                });
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_CYAN, e.palette_sec, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.paint_tex,
                                        e.btn_paint,
                                        self.active_tool == CanvasTool::PaintColor,
                                        NEON_AMBER,
                                    ) {
                                        self.active_tool = CanvasTool::PaintColor;
                                    }
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.eyedropper_tex,
                                        e.btn_copy_color,
                                        self.active_tool == CanvasTool::PickPaintColor,
                                        NEON_CYAN,
                                    ) {
                                        self.active_tool = CanvasTool::PickPaintColor;
                                    }
                                    if tool_pill(
                                        ui,
                                        e.btn_erase_color,
                                        self.active_tool == CanvasTool::EraseColor,
                                        NEON_RED,
                                    ) {
                                        self.active_tool = CanvasTool::EraseColor;
                                    }
                                    if ui.button("Reset").clicked() {
                                        self.push_color_undo();
                                        if let Some(paint) = &mut self.color_paint {
                                            paint.clear();
                                            self.preview_dirty = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                let mut mode_ch = false;
                                egui::ComboBox::from_id_salt("color_brush_mode_combo")
                                    .width(CARD_INNER_W - 8.0)
                                    .selected_text(self.color_brush_mode.label())
                                    .show_ui(ui, |ui| {
                                        for m in ColorBrushMode::ALL {
                                            if ui
                                                .selectable_value(&mut self.color_brush_mode, m, m.label())
                                                .changed()
                                            {
                                                mode_ch = true;
                                            }
                                        }
                                    });
                                if mode_ch {
                                    self.preview_dirty = true;
                                }

                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(e.all_colors).color(TEXT_MUTED).size(11.0));
                                    if ui.color_edit_button_srgb(&mut self.paint_rgb).changed() {
                                        self.paint_hex_input = format!(
                                            "#{:02X}{:02X}{:02X}",
                                            self.paint_rgb[0], self.paint_rgb[1], self.paint_rgb[2]
                                        );
                                        self.active_tool = CanvasTool::PaintColor;
                                    }
                                    let hex_resp = ui.add(
                                        egui::TextEdit::singleline(&mut self.paint_hex_input)
                                            .desired_width(68.0)
                                            .font(egui::TextStyle::Monospace),
                                    );
                                    if hex_resp.changed() {
                                        let h = self.paint_hex_input.trim().trim_start_matches('#');
                                        if h.len() == 6 {
                                            if let (Ok(r), Ok(g), Ok(b)) = (
                                                u8::from_str_radix(&h[0..2], 16),
                                                u8::from_str_radix(&h[2..4], 16),
                                                u8::from_str_radix(&h[4..6], 16),
                                            ) {
                                                self.paint_rgb = [r, g, b];
                                                self.active_tool = CanvasTool::PaintColor;
                                            }
                                        }
                                    }
                                    if ui.button(e.copy_hex).on_hover_text("Copiar código HEX al portapapeles").clicked() {
                                        let hex = format!(
                                            "#{:02X}{:02X}{:02X}",
                                            self.paint_rgb[0], self.paint_rgb[1], self.paint_rgb[2]
                                        );
                                        ui.output_mut(|o| o.copied_text = hex.clone());
                                        self.set_status(format!("Color {hex} copiado."), false);
                                    }
                                });
                                ui.add_space(3.0);
                                let mut c32 = Color32::from_rgb(self.paint_rgb[0], self.paint_rgb[1], self.paint_rgb[2]);
                                if egui::color_picker::color_picker_color32(
                                    ui,
                                    &mut c32,
                                    egui::color_picker::Alpha::Opaque,
                                ) {
                                    self.paint_rgb = [c32.r(), c32.g(), c32.b()];
                                    self.paint_hex_input = format!("#{:02X}{:02X}{:02X}", c32.r(), c32.g(), c32.b());
                                    self.active_tool = CanvasTool::PaintColor;
                                }

                                ui.add_space(4.0);
                                for (group_name, swatches) in PALETTE_GROUPS {
                                    ui.label(RichText::new(group_name).color(TEXT_MUTED).size(10.5));
                                    ui.horizontal(|ui| {
                                        for (sw_name, rgb) in swatches {
                                            let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                            let selected = self.paint_rgb == rgb;
                                            let btn = egui::Button::new("")
                                                .fill(col)
                                                .stroke(Stroke::new(
                                                    if selected { 2.0_f32 } else { 1.0_f32 },
                                                    if selected { NEON_CYAN } else { BORDER_DIM },
                                                ))
                                                .rounding(Rounding::same(5.0));
                                            if ui
                                                .add_sized([37.0, 20.0], btn)
                                                .on_hover_text(sw_name)
                                                .clicked()
                                            {
                                                self.paint_rgb = rgb;
                                                self.paint_hex_input = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                                                self.active_tool = CanvasTool::PaintColor;
                                            }
                                        }
                                    });
                                }

                                ui.add_space(5.0);
                                slider_row(ui, s.brush_size_px, &mut self.mask_brush_px, 1..=120, " px");
                                slider_row(ui, e.brush_opacity, &mut self.paint_opacity, 10..=100, "%");
                                if slider_row(
                                    ui,
                                    e.color_vividness,
                                    &mut self.params.color_paint_intensity,
                                    50..=200,
                                    "%",
                                ) {
                                    self.preview_dirty = true;
                                }
                            });
                        }

                        // ---------------- TAB 4: HOI4 ARTIST STYLE & LIGHTING ----------------
                        InspectorTab::Style => {
                            neon_card(ui, NEON_MAGENTA, e.ai_sec, |ui| {
                                egui::ComboBox::from_id_salt("ai_provider_combo")
                                    .width(CARD_INNER_W - 8.0)
                                    .selected_text(self.ai_config.provider.label())
                                    .show_ui(ui, |ui| {
                                        for prov in AiPortraitProvider::ALL {
                                            ui.selectable_value(&mut self.ai_config.provider, prov, prov.label());
                                        }
                                    });
                                ui.add_space(4.0);
                                match self.ai_config.provider {
                                    AiPortraitProvider::GeminiImage => {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("API Key:").color(TEXT_MUTED).size(11.0));
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.ai_config.gemini_api_key)
                                                    .password(true)
                                                    .desired_width(CARD_INNER_W - 76.0)
                                                    .hint_text("Pega tu API Key de aistudio.google.com"),
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(e.ai_detail_lbl).color(TEXT_MUTED).size(11.0));
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.ai_extra_prompt)
                                                    .desired_width(CARD_INNER_W - 76.0)
                                                    .hint_text(e.ai_detail_hint),
                                            );
                                        });
                                    }
                                    AiPortraitProvider::LocalStableDiffusion => {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("URL Local:").color(TEXT_MUTED).size(11.0));
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.ai_config.local_sd_url)
                                                    .desired_width(CARD_INNER_W - 86.0),
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("LoRA HOI4:").color(TEXT_MUTED).size(11.0));
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.ai_config.local_sd_lora)
                                                    .desired_width(CARD_INNER_W - 86.0)
                                                    .hint_text("Opcional: <lora:hoi4_portrait:0.8>"),
                                            );
                                        });
                                        let mut den_pct = (self.ai_config.local_sd_denoising * 100.0).round() as i32;
                                        if slider_row(ui, e.ai_repaint_strength, &mut den_pct, 20..=75, "%") {
                                            self.ai_config.local_sd_denoising = den_pct as f32 / 100.0;
                                        }
                                    }
                                    AiPortraitProvider::BuiltInInstant => {
                                        ui.label(
                                            RichText::new(e.ai_instant_desc)
                                                .color(TEXT_MUTED)
                                                .size(10.5),
                                        );
                                    }
                                }
                                ui.add_space(5.0);
                                ui.horizontal_wrapped(|ui| {
                                    let btn_label = if self.ai_busy {
                                        e.ai_busy_btn
                                    } else {
                                        e.ai_run_btn
                                    };
                                    if ui
                                        .add_enabled(
                                            !self.ai_busy,
                                            egui::Button::new(
                                                RichText::new(btn_label)
                                                    .color(Color32::from_rgb(10, 6, 18))
                                                    .strong()
                                                    .size(11.5),
                                            )
                                            .fill(NEON_MAGENTA)
                                            .rounding(Rounding::same(7.0)),
                                        )
                                        .clicked()
                                    {
                                        let _ = self.ai_config.save();
                                        self.trigger_ai_hoi4_transform();
                                    }
                                    if self.ai_config.provider != AiPortraitProvider::BuiltInInstant
                                        && ui.button(e.ai_save_cfg).clicked()
                                    {
                                        match self.ai_config.save() {
                                            Ok(()) => self.set_status("Configuración IA guardada localmente.", false),
                                            Err(e) => self.set_status(e, true),
                                        }
                                    }
                                    if ui
                                        .button("Copy Prompt")
                                        .on_hover_text("Copiar Prompt Maestro HOI4 + Negative Prompt para cualquier generador de imágenes")
                                        .clicked()
                                    {
                                        ui.output_mut(|o| o.copied_text = full_copyable_master_prompt());
                                        self.set_status("Prompt Maestro HOI4 + Negative Prompt copiado.", false);
                                    }
                                });
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_CYAN, e.presets_sec, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button(e.p_classic).clicked() {
                                        self.apply_style_preset(0);
                                    }
                                    if ui.button(e.p_oil).clicked() {
                                        self.apply_style_preset(1);
                                    }
                                    if ui.button(e.p_contrast).clicked() {
                                        self.apply_style_preset(2);
                                    }
                                    if ui.button(e.p_hd).clicked() {
                                        self.apply_style_preset(3);
                                    }
                                });
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_EMERALD, e.artist_sec, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.dodge_burn_tex,
                                        "Dodge (Luz)",
                                        self.active_tool == CanvasTool::DodgeLight,
                                        NEON_AMBER,
                                    ) {
                                        self.active_tool = CanvasTool::DodgeLight;
                                    }
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.dodge_burn_tex,
                                        "Burn (Sombra)",
                                        self.active_tool == CanvasTool::BurnShadow,
                                        NEON_MAGENTA,
                                    ) {
                                        self.active_tool = CanvasTool::BurnShadow;
                                    }
                                    if icon_tool_pill(
                                        ui,
                                        &self.tool_icons.smudge_tex,
                                        "Smudge (Piel)",
                                        self.active_tool == CanvasTool::SmudgeSkin,
                                        NEON_EMERALD,
                                    ) {
                                        self.active_tool = CanvasTool::SmudgeSkin;
                                    }
                                    if ui.button(e.reset_light).clicked() {
                                        self.push_dodge_burn_undo();
                                        if let Some(db) = &mut self.dodge_burn {
                                            db.clear();
                                            self.preview_dirty = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                slider_row(ui, s.brush_size_px, &mut self.mask_brush_px, 1..=120, " px");
                                slider_row(ui, e.artist_strength, &mut self.sculpt_strength, 10..=100, "%");
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_AMBER, e.engine_sec, |ui| {
                                let mut ch = false;
                                ch |= slider_row(
                                    ui,
                                    e.sl_illustrate,
                                    &mut self.params.illustration_strength,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_smooth,
                                    &mut self.params.surface_smooth,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_shadow,
                                    &mut self.params.shadow_depth,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_clarity,
                                    &mut self.params.clarity,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_highlights,
                                    &mut self.params.highlights_recovery,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_bg_shadow,
                                    &mut self.params.bg_shadow_halo,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_rim,
                                    &mut self.params.rim_light,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_sharpen,
                                    &mut self.params.detail_sharpen,
                                    0..=100,
                                    "%",
                                );
                                ch |= slider_row(
                                    ui,
                                    e.sl_grain,
                                    &mut self.params.painterly_grain,
                                    0..=100,
                                    "%",
                                );
                                if ch {
                                    self.preview_dirty = true;
                                }
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_MAGENTA, s.sec_paint, |ui| {
                                let mut finish_changed = false;
                                finish_changed |= slider_row(
                                    ui,
                                    s.oil_paint,
                                    &mut self.params.oil_paint_amount,
                                    0..=100,
                                    "%",
                                );
                                finish_changed |= slider_row(
                                    ui,
                                    s.oil_radius,
                                    &mut self.params.brush_radius,
                                    1..=8,
                                    " px",
                                );
                                finish_changed |= slider_row(
                                    ui,
                                    s.saturation,
                                    &mut self.params.saturation,
                                    0..=200,
                                    "%",
                                );
                                finish_changed |= slider_row(
                                    ui,
                                    s.contrast,
                                    &mut self.params.contrast,
                                    0..=200,
                                    "%",
                                );
                                finish_changed |= slider_row(
                                    ui,
                                    s.vignette,
                                    &mut self.params.vignette,
                                    0..=100,
                                    "%",
                                );
                                if finish_changed {
                                    self.preview_dirty = true;
                                }
                            });
                        }

                        // ---------------- TAB 5: EXPORT & MCP SERVER PANEL ----------------
                        InspectorTab::ExportMcp => {
                            neon_card(ui, NEON_EMERALD, s.sec_output, |ui| {
                                let mut size_changed = false;
                                egui::ComboBox::from_id_salt("output_size_combo")
                                    .width(CARD_INNER_W - 8.0)
                                    .selected_text(self.params.output_size.label())
                                    .show_ui(ui, |ui| {
                                        for preset in OutputSizePreset::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut self.params.output_size,
                                                    preset,
                                                    preset.label(),
                                                )
                                                .changed()
                                            {
                                                size_changed = true;
                                            }
                                        }
                                    });
                                if size_changed {
                                    self.preview_dirty = true;
                                }
                                ui.label(
                                    RichText::new(self.params.output_size.subtitle())
                                        .color(NEON_EMERALD)
                                        .size(11.0),
                                );

                                ui.add_space(6.0);
                                if ui
                                    .add_sized(
                                        [CARD_INNER_W - 6.0, 34.0],
                                        egui::Button::new(
                                            RichText::new(s.save_portrait)
                                                .color(Color32::from_rgb(5, 16, 12))
                                                .strong()
                                                .size(12.5),
                                        )
                                        .fill(NEON_EMERALD)
                                        .rounding(Rounding::same(8.0)),
                                    )
                                    .clicked()
                                {
                                    self.quick_save_portrait();
                                }
                                ui.add_space(4.0);
                                if ui
                                    .add_sized(
                                        [CARD_INNER_W - 6.0, 28.0],
                                        egui::Button::new(s.save_as),
                                    )
                                    .clicked()
                                {
                                    self.save_png_dialog();
                                }
                                ui.add_space(4.0);
                                if ui
                                    .add_sized(
                                        [CARD_INNER_W - 6.0, 28.0],
                                        egui::Button::new(
                                            RichText::new(e.export_pack_btn)
                                                .color(NEON_CYAN)
                                                .size(10.5),
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.export_full_hoi4_pack_dialog();
                                }
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_EMERALD, e.png_export_card, |ui| {
                                ui.label(
                                    RichText::new(e.png_export_desc)
                                        .color(TEXT_MUTED)
                                        .size(10.5),
                                );
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.checkbox(&mut self.png_cutout_preview, e.png_preview_grid).changed() {
                                        self.preview_dirty = true;
                                    }
                                    ui.checkbox(&mut self.png_auto_trim, e.png_auto_trim);
                                });
                                ui.add_space(4.0);
                                if ui
                                    .add_sized(
                                        [CARD_INNER_W - 6.0, 28.0],
                                        egui::Button::new(
                                            RichText::new(e.png_save_btn)
                                                .color(NEON_EMERALD)
                                                .strong()
                                                .size(11.5),
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.export_transparent_png_dialog();
                                }
                            });

                            ui.add_space(8.0);

                            // DEDICATED BUILT-IN MCP SERVER CONTROL PANEL
                            neon_card(ui, NEON_CYAN, e.mcp_sec, |ui| {
                                let badge_col = match self.mcp_self_test_ok {
                                    Some(true) => NEON_EMERALD,
                                    Some(false) => NEON_RED,
                                    None => NEON_AMBER,
                                };
                                ui.label(
                                    RichText::new(&self.mcp_self_test_status)
                                        .color(badge_col)
                                        .size(11.0),
                                );
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(e.mcp_test)
                                                    .color(Color32::from_rgb(6, 14, 24))
                                                    .strong(),
                                            )
                                            .fill(NEON_CYAN),
                                        )
                                        .clicked()
                                    {
                                        self.run_mcp_self_test();
                                    }
                                    if ui.button(e.mcp_copy).clicked() {
                                        let cfg = self.mcp_config_json_string();
                                        ctx.output_mut(|o| o.copied_text = cfg);
                                        self.set_status("Configuración MCP copiada al portapapeles.", false);
                                    }
                                    if ui.button(e.mcp_save).clicked() {
                                        if let Some(p) = rfd::FileDialog::new()
                                            .set_title("Guardar configuración MCP")
                                            .set_file_name("mcp_config.json")
                                            .add_filter("JSON", &["json"])
                                            .save_file()
                                        {
                                            let cfg = self.mcp_config_json_string();
                                            match std::fs::write(&p, cfg) {
                                                Ok(()) => self.set_status(
                                                    format!("Config MCP guardada en {}", p.display()),
                                                    false,
                                                ),
                                                Err(e) => self.set_status(format!("Error: {}", e), true),
                                            }
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                let mut cfg_preview = self.mcp_config_json_string();
                                ui.add_enabled(
                                    false,
                                    egui::TextEdit::multiline(&mut cfg_preview)
                                        .desired_width(CARD_INNER_W - 8.0)
                                        .desired_rows(5)
                                        .font(egui::TextStyle::Monospace),
                                );
                                ui.label(
                                    RichText::new(
                                        "Compatible con Claude Desktop, Cursor, Windsurf, VS Code y Gemini CLI.",
                                    )
                                    .color(TEXT_MUTED)
                                    .size(10.0),
                                );
                            });

                            ui.add_space(8.0);

                            neon_card(ui, NEON_MAGENTA, "PROJECT DESIGN (.JSON)", |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button(s.save_design).clicked() {
                                        self.save_design_dialog();
                                    }
                                    if ui.button(s.load_design).clicked() {
                                        self.load_design_dialog();
                                    }
                                    if ui.button(s.reset_all).clicked() {
                                        self.params = PortraitParams::default();
                                        self.params.colorize_bw =
                                            self.detected_bw && self.params.auto_hoi4_style;
                                        self.push_mask_undo();
                                        if let Some(mask) = &mut self.manual_mask {
                                            mask.clear();
                                        }
                                        if let Some(paint) = &mut self.color_paint {
                                            paint.clear();
                                        }
                                        self.reset_camera_view();
                                        self.cutout_dirty = true;
                                        self.preview_dirty = true;
                                    }
                                });
                            });
                        }
                    });
            });

        // ============================================================
        // CENTRAL NEON HOLOGRAPHIC STAGE (DECOUPLED CAMERA PAN & ZOOM)
        // ============================================================
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG_VOID)
                    .inner_margin(Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                let avail = ui.available_size();
                let stage_height = (avail.y - 24.0).max(260.0);
                let (stage_rect, stage_resp) = ui.allocate_exact_size(
                    Vec2::new(avail.x, stage_height),
                    Sense::click_and_drag(),
                );

                let painter = ui.painter_at(stage_rect);
                draw_cyber_grid(&painter, stage_rect);

                let (pw, ph) = self.params.output_size.dimensions();
                let aspect = pw as f32 / ph as f32;
                let max_h = (stage_rect.height() - 60.0).max(160.0);
                let max_w = (stage_rect.width() - 60.0).max(120.0);
                let mut base_h = max_h.min(520.0);
                let mut base_w = base_h * aspect;
                if base_w > max_w {
                    base_w = max_w;
                    base_h = base_w / aspect;
                }

                // 1. Scroll wheel zooms ONLY editing camera view
                if stage_resp.hovered() {
                    let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
                    if scroll_y.abs() > 0.1 {
                        let old_zoom = self.view_zoom;
                        let factor = if scroll_y > 0.0 { 1.14_f32 } else { 1.0 / 1.14_f32 };
                        let new_zoom = (old_zoom * factor).clamp(1.0, 6.0);
                        if (new_zoom - old_zoom).abs() > 0.0001 {
                            if let Some(hover_pos) = stage_resp.hover_pos() {
                                let rel = hover_pos - (stage_rect.center() + self.view_pan);
                                let ratio = new_zoom / old_zoom;
                                self.view_pan += rel * (1.0 - ratio);
                            }
                            self.view_zoom = new_zoom;
                        }
                    }
                }

                // 2. Right-click or Middle-click drag pans ONLY editing camera view
                let right_or_mid_drag = stage_resp.dragged_by(PointerButton::Secondary)
                    || stage_resp.dragged_by(PointerButton::Middle);
                if right_or_mid_drag {
                    self.view_pan += stage_resp.drag_delta();
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                }

                let max_pan_x = (base_w * self.view_zoom * 0.65).max(120.0);
                let max_pan_y = (base_h * self.view_zoom * 0.65).max(120.0);
                self.view_pan.x = self.view_pan.x.clamp(-max_pan_x, max_pan_x);
                self.view_pan.y = self.view_pan.y.clamp(-max_pan_y, max_pan_y);

                let draw_w = base_w * self.view_zoom;
                let draw_h = base_h * self.view_zoom;
                let portrait_center = stage_rect.center() + self.view_pan;
                let portrait_rect =
                    Rect::from_center_size(portrait_center, Vec2::new(draw_w, draw_h));

                let frame_accent = match self.active_tool {
                    CanvasTool::Move | CanvasTool::MagicWand => NEON_CYAN,
                    CanvasTool::Eyedropper | CanvasTool::PickPaintColor | CanvasTool::DodgeLight => NEON_AMBER,
                    CanvasTool::EraseBg | CanvasTool::BurnShadow => NEON_MAGENTA,
                    CanvasTool::RestoreSubject | CanvasTool::SmudgeSkin => NEON_EMERALD,
                    CanvasTool::PaintColor => Color32::from_rgb(
                        self.paint_rgb[0],
                        self.paint_rgb[1],
                        self.paint_rgb[2],
                    ),
                    CanvasTool::EraseColor => NEON_RED,
                };

                painter.rect_filled(
                    portrait_rect.expand(8.0),
                    Rounding::same(10.0),
                    Color32::from_rgba_unmultiplied(
                        frame_accent.r(),
                        frame_accent.g(),
                        frame_accent.b(),
                        20,
                    ),
                );
                draw_neon_brackets(&painter, portrait_rect, frame_accent);

                if self.raw_subject.is_some() {
                    if let Some(tex) = &self.preview_texture {
                        painter.image(
                            tex.id(),
                            portrait_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    // Optional HOI4 40% Head / 60% Torso Framing Guide Overlay
                    if self.show_framing_guide {
                        let guide_col = Color32::from_rgba_unmultiplied(0, 238, 255, 130);
                        let g_stroke = Stroke::new(1.0_f32, guide_col);
                        let cx = portrait_rect.center().x;
                        let eye_y = portrait_rect.top() + portrait_rect.height() * 0.37;
                        let chin_y = portrait_rect.top() + portrait_rect.height() * 0.58;
                        painter.line_segment(
                            [Pos2::new(cx, portrait_rect.top()), Pos2::new(cx, portrait_rect.bottom())],
                            g_stroke,
                        );
                        painter.line_segment(
                            [Pos2::new(portrait_rect.left(), eye_y), Pos2::new(portrait_rect.right(), eye_y)],
                            g_stroke,
                        );
                        painter.line_segment(
                            [Pos2::new(portrait_rect.left(), chin_y), Pos2::new(portrait_rect.right(), chin_y)],
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 188, 46, 130)),
                        );
                    }
                } else {
                    if let Some(wtex) = &self.welcome_texture {
                        painter.image(
                            wtex.id(),
                            portrait_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                        );
                    }
                    let banner_rect = Rect::from_center_size(
                        Pos2::new(portrait_rect.center().x, portrait_rect.bottom() - 46.0),
                        Vec2::new((portrait_rect.width() - 22.0).max(160.0), 62.0),
                    );
                    painter.rect_filled(
                        banner_rect,
                        Rounding::same(10.0),
                        Color32::from_rgba_unmultiplied(8, 12, 26, 222),
                    );
                    painter.rect_stroke(
                        banner_rect,
                        Rounding::same(10.0),
                        Stroke::new(1.2_f32, NEON_CYAN),
                    );
                    painter.text(
                        Pos2::new(banner_rect.center().x, banner_rect.top() + 19.0),
                        egui::Align2::CENTER_CENTER,
                        s.welcome_title,
                        egui::FontId::proportional(12.5),
                        NEON_CYAN,
                    );
                    painter.text(
                        Pos2::new(banner_rect.center().x, banner_rect.top() + 42.0),
                        egui::Align2::CENTER_CENTER,
                        s.welcome_steps,
                        egui::FontId::proportional(9.8),
                        TEXT_MAIN,
                    );

                    if stage_resp.clicked_by(PointerButton::Primary) {
                        if let Some(pos) = stage_resp.interact_pointer_pos() {
                            if portrait_rect.contains(pos) {
                                self.open_subject_dialog();
                            }
                        }
                    }
                }

                painter.rect_stroke(
                    portrait_rect,
                    Rounding::ZERO,
                    Stroke::new(1.8_f32, frame_accent),
                );

                // 3. Primary Left-Click Tool Actions
                let (primary_down, primary_pressed, primary_released, pointer_pos) =
                    ctx.input(|i| {
                        (
                            i.pointer.primary_down(),
                            i.pointer.primary_pressed(),
                            i.pointer.primary_released(),
                            i.pointer.interact_pos(),
                        )
                    });

                if self.raw_subject.is_some() && !right_or_mid_drag {
                    match self.active_tool {
                        CanvasTool::Move => {
                            if stage_resp.dragged_by(PointerButton::Primary) {
                                let delta = stage_resp.drag_delta();
                                self.move_drag_accum.x += delta.x / portrait_rect.width() * 156.0;
                                self.move_drag_accum.y += delta.y / portrait_rect.height() * 210.0;
                                let dx = self.move_drag_accum.x.trunc() as i32;
                                let dy = self.move_drag_accum.y.trunc() as i32;
                                if dx != 0 || dy != 0 {
                                    self.move_drag_accum.x -= dx as f32;
                                    self.move_drag_accum.y -= dy as f32;
                                    self.params.offset_x =
                                        (self.params.offset_x + dx).clamp(-200, 200);
                                    self.params.offset_y =
                                        (self.params.offset_y + dy).clamp(-200, 200);
                                    self.preview_dirty = true;
                                }
                            } else {
                                self.move_drag_accum = Vec2::ZERO;
                            }
                        }

                        CanvasTool::MagicWand => {
                            if stage_resp.clicked_by(PointerButton::Primary) {
                                if let Some(pos) = stage_resp.interact_pointer_pos() {
                                    if portrait_rect.contains(pos) {
                                        let u = (pos.x - portrait_rect.left()) / portrait_rect.width();
                                        let v = (pos.y - portrait_rect.top()) / portrait_rect.height();
                                        let (additive, subtract) = ctx.input(|i| (i.modifiers.shift, i.modifiers.alt));
                                        if let (Some(raw), Some(sel)) =
                                            (&self.raw_subject, &mut self.selection_mask)
                                        {
                                            if let Some((sx, sy)) =
                                                preview_uv_to_subject_xy(raw, &self.params, u, v)
                                            {
                                                let changed = magic_wand_select_smart(
                                                    raw,
                                                    sel,
                                                    sx,
                                                    sy,
                                                    self.wand_tolerance,
                                                    additive,
                                                    subtract,
                                                    self.wand_edge_lock,
                                                );
                                                self.preview_dirty = true;
                                                self.set_status(
                                                    format!(
                                                        "Varita Inteligente: {} px {} · Pulsa Delete/Supr para borrar fondo.",
                                                        changed,
                                                        if subtract { "restados" } else { "seleccionados" }
                                                    ),
                                                    false,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        CanvasTool::DodgeLight | CanvasTool::BurnShadow => {
                            let sign = if self.active_tool == CanvasTool::DodgeLight { 1.0_f32 } else { -1.0_f32 };
                            if primary_pressed {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) && portrait_rect.contains(pos) {
                                        self.push_dodge_burn_undo();
                                        self.is_painting_stroke = true;
                                        self.last_brush_xy = None;
                                    }
                                }
                            }
                            if primary_down && self.is_painting_stroke {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) {
                                        let u = (pos.x - portrait_rect.left()) / portrait_rect.width();
                                        let v = (pos.y - portrait_rect.top()) / portrait_rect.height();
                                        if let (Some(raw), Some(db)) =
                                            (&self.raw_subject, &mut self.dodge_burn)
                                        {
                                            if let Some((sx, sy)) =
                                                preview_uv_to_subject_xy(raw, &self.params, u, v)
                                            {
                                                let radius = self.mask_brush_px.max(2);
                                                let str_val = self.sculpt_strength as f32 / 100.0;
                                                if let Some((lx, ly)) = self.last_brush_xy {
                                                    db.paint_stroke(lx, ly, sx, sy, radius, sign, str_val);
                                                } else {
                                                    db.paint_circle(sx, sy, radius, sign, str_val);
                                                }
                                                self.last_brush_xy = Some((sx, sy));
                                                self.preview_dirty = true;
                                            }
                                        }
                                    }
                                }
                            }
                            if primary_released || !primary_down {
                                self.is_painting_stroke = false;
                                self.last_brush_xy = None;
                            }
                            if let Some(hover) = stage_resp.hover_pos() {
                                if stage_rect.contains(hover) {
                                    if let Some(raw) = &self.raw_subject {
                                        let px_scale = subject_px_to_screen_scale(raw, &self.params, portrait_rect.width());
                                        let screen_r = (self.mask_brush_px as f32 * px_scale).max(2.0);
                                        painter.circle_stroke(hover, screen_r, Stroke::new(1.8_f32, frame_accent));
                                    }
                                }
                            }
                        }

                        CanvasTool::SmudgeSkin => {
                            if primary_pressed {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) && portrait_rect.contains(pos) {
                                        self.push_raw_undo();
                                        self.is_painting_stroke = true;
                                        self.last_brush_xy = None;
                                    }
                                }
                            }
                            if primary_down && self.is_painting_stroke {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) {
                                        let u = (pos.x - portrait_rect.left()) / portrait_rect.width();
                                        let v = (pos.y - portrait_rect.top()) / portrait_rect.height();
                                        if let Some(raw) = &mut self.raw_subject {
                                            if let Some((sx, sy)) =
                                                preview_uv_to_subject_xy(raw, &self.params, u, v)
                                            {
                                                let radius = self.mask_brush_px.clamp(2, 60);
                                                let str_val = self.sculpt_strength as f32 / 100.0;
                                                let (lx, ly) = self.last_brush_xy.unwrap_or((sx, sy));
                                                apply_smudge_stroke(raw, lx, ly, sx, sy, radius, str_val);
                                                self.last_brush_xy = Some((sx, sy));
                                                self.cutout_dirty = true;
                                            }
                                        }
                                    }
                                }
                            }
                            if primary_released || !primary_down {
                                self.is_painting_stroke = false;
                                self.last_brush_xy = None;
                            }
                            if let Some(hover) = stage_resp.hover_pos() {
                                if stage_rect.contains(hover) {
                                    if let Some(raw) = &self.raw_subject {
                                        let px_scale = subject_px_to_screen_scale(raw, &self.params, portrait_rect.width());
                                        let screen_r = (self.mask_brush_px as f32 * px_scale).max(2.0);
                                        painter.circle_stroke(hover, screen_r, Stroke::new(1.8_f32, frame_accent));
                                    }
                                }
                            }
                        }

                        CanvasTool::PickPaintColor => {
                            if stage_resp.clicked_by(PointerButton::Primary) {
                                if let Some(pos) = stage_resp.interact_pointer_pos() {
                                    if portrait_rect.contains(pos) {
                                        let u = ((pos.x - portrait_rect.left()) / portrait_rect.width()).clamp(0.0, 0.999);
                                        let v = ((pos.y - portrait_rect.top()) / portrait_rect.height()).clamp(0.0, 0.999);
                                        let picked = self.last_rendered_preview.as_ref().map(|prev| {
                                            let px = ((u * prev.width() as f32) as u32).min(prev.width() - 1);
                                            let py = ((v * prev.height() as f32) as u32).min(prev.height() - 1);
                                            let p = prev.get_pixel(px, py);
                                            [p[0], p[1], p[2]]
                                        }).or_else(|| {
                                            self.raw_subject.as_ref().and_then(|raw| {
                                                sample_subject_color_at_preview(raw, &self.params, u, v)
                                            })
                                        });
                                        if let Some(rgb) = picked {
                                            self.paint_rgb = rgb;
                                            self.paint_hex_input = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                                            self.active_tool = CanvasTool::PaintColor;
                                            self.set_status(
                                                format!("Color copiado: #{:02X}{:02X}{:02X} (listo para pintar)", rgb[0], rgb[1], rgb[2]),
                                                false,
                                            );
                                        }
                                    }
                                }
                            }
                        }

                        CanvasTool::Eyedropper => {
                            if stage_resp.clicked_by(PointerButton::Primary) {
                                if let Some(pos) = stage_resp.interact_pointer_pos() {
                                    if portrait_rect.contains(pos) {
                                        let u = (pos.x - portrait_rect.left())
                                            / portrait_rect.width();
                                        let v = (pos.y - portrait_rect.top())
                                            / portrait_rect.height();
                                        if let Some(raw) = &self.raw_subject {
                                            if let Some(rgb) = sample_subject_color_at_preview(
                                                raw,
                                                &self.params,
                                                u,
                                                v,
                                            ) {
                                                self.params.picked_bg_color = rgb;
                                                self.params.bg_removal_mode =
                                                    BgRemovalMode::PickedColor;
                                                self.active_tool = CanvasTool::Move;
                                                self.cutout_dirty = true;
                                                self.set_status(
                                                    format!(
                                                        "Picked BG RGB({}, {}, {})",
                                                        rgb[0], rgb[1], rgb[2]
                                                    ),
                                                    false,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        CanvasTool::EraseBg | CanvasTool::RestoreSubject => {
                            let paint_mode = if self.active_tool == CanvasTool::EraseBg {
                                1u8
                            } else {
                                2u8
                            };
                            if primary_pressed {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) && portrait_rect.contains(pos) {
                                        self.push_mask_undo();
                                        self.is_painting_stroke = true;
                                        self.last_brush_xy = None;
                                    }
                                }
                            }
                            if primary_down && self.is_painting_stroke {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) {
                                        let u = (pos.x - portrait_rect.left())
                                            / portrait_rect.width();
                                        let v = (pos.y - portrait_rect.top())
                                            / portrait_rect.height();
                                        if let (Some(raw), Some(mask)) =
                                            (&self.raw_subject, &mut self.manual_mask)
                                        {
                                            if let Some((sx, sy)) =
                                                preview_uv_to_subject_xy(raw, &self.params, u, v)
                                            {
                                                let radius = self.mask_brush_px.max(1);
                                                if let Some((lx, ly)) = self.last_brush_xy {
                                                    mask.paint_stroke(
                                                        lx, ly, sx, sy, radius, paint_mode,
                                                    );
                                                } else {
                                                    mask.paint_circle(sx, sy, radius, paint_mode);
                                                }
                                                self.last_brush_xy = Some((sx, sy));
                                                self.cutout_dirty = true;
                                            }
                                        }
                                    }
                                }
                            }
                            if primary_released || !primary_down {
                                self.is_painting_stroke = false;
                                self.last_brush_xy = None;
                            }
                            if let Some(hover) = stage_resp.hover_pos() {
                                if stage_rect.contains(hover) {
                                    if let Some(raw) = &self.raw_subject {
                                        let px_scale = subject_px_to_screen_scale(
                                            raw,
                                            &self.params,
                                            portrait_rect.width(),
                                        );
                                        let screen_r =
                                            (self.mask_brush_px as f32 * px_scale).max(2.0);
                                        painter.circle_stroke(
                                            hover,
                                            screen_r,
                                            Stroke::new(1.6_f32, frame_accent),
                                        );
                                        painter.circle_filled(hover, 2.0, frame_accent);
                                    }
                                }
                            }
                        }

                        CanvasTool::PaintColor | CanvasTool::EraseColor => {
                            let is_paint = self.active_tool == CanvasTool::PaintColor;
                            if primary_pressed {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) && portrait_rect.contains(pos) {
                                        self.push_color_undo();
                                        self.is_painting_stroke = true;
                                        self.last_brush_xy = None;
                                    }
                                }
                            }
                            if primary_down && self.is_painting_stroke {
                                if let Some(pos) = pointer_pos {
                                    if stage_rect.contains(pos) {
                                        let u = (pos.x - portrait_rect.left())
                                            / portrait_rect.width();
                                        let v = (pos.y - portrait_rect.top())
                                            / portrait_rect.height();
                                        if let (Some(raw), Some(paint)) =
                                            (&self.raw_subject, &mut self.color_paint)
                                        {
                                            if let Some((sx, sy)) =
                                                preview_uv_to_subject_xy(raw, &self.params, u, v)
                                            {
                                                let radius = self.mask_brush_px.max(1);
                                                let opacity =
                                                    (self.paint_opacity.clamp(10, 100) as f32)
                                                        / 100.0;
                                                if is_paint {
                                                    if let Some((lx, ly)) = self.last_brush_xy {
                                                        paint.paint_color_stroke(
                                                            lx,
                                                            ly,
                                                            sx,
                                                            sy,
                                                            radius,
                                                            self.paint_rgb,
                                                            opacity,
                                                        );
                                                    } else {
                                                        paint.paint_color_circle(
                                                            sx,
                                                            sy,
                                                            radius,
                                                            self.paint_rgb,
                                                            opacity,
                                                        );
                                                    }
                                                } else if let Some((lx, ly)) = self.last_brush_xy {
                                                    paint.erase_color_stroke(
                                                        lx, ly, sx, sy, radius,
                                                    );
                                                } else {
                                                    paint.erase_color_circle(sx, sy, radius);
                                                }
                                                self.last_brush_xy = Some((sx, sy));
                                                self.preview_dirty = true;
                                            }
                                        }
                                    }
                                }
                            }
                            if primary_released || !primary_down {
                                self.is_painting_stroke = false;
                                self.last_brush_xy = None;
                            }
                            if let Some(hover) = stage_resp.hover_pos() {
                                if stage_rect.contains(hover) {
                                    if let Some(raw) = &self.raw_subject {
                                        let px_scale = subject_px_to_screen_scale(
                                            raw,
                                            &self.params,
                                            portrait_rect.width(),
                                        );
                                        let screen_r =
                                            (self.mask_brush_px as f32 * px_scale).max(2.0);
                                        painter.circle_stroke(
                                            hover,
                                            screen_r,
                                            Stroke::new(2.0_f32, frame_accent),
                                        );
                                        painter.circle_filled(hover, 2.5, frame_accent);
                                    }
                                }
                            }
                        }
                    }
                }

                let hud_text = match self.active_tool {
                    CanvasTool::Move => s.hud_move.to_string(),
                    CanvasTool::Eyedropper => s.hud_pick.to_string(),
                    CanvasTool::PickPaintColor => e.hud_copy_color.to_string(),
                    CanvasTool::EraseBg => format!("{} ({} px)", s.hud_erase, self.mask_brush_px),
                    CanvasTool::RestoreSubject => {
                        format!("{} ({} px)", s.hud_restore, self.mask_brush_px)
                    }
                    CanvasTool::PaintColor => format!(
                        "PAINT COLOR ({} px · {}%) · CLICK DER: MOVER VISTA",
                        self.mask_brush_px, self.paint_opacity
                    ),
                    CanvasTool::EraseColor => format!(
                        "ERASE COLOR ({} px) · CLICK DER: MOVER VISTA",
                        self.mask_brush_px
                    ),
                    CanvasTool::MagicWand => format!(
                        "VARITA MÁGICA (Tol {}) · CLIC FONDO + SUPR/DEL · SHIFT+CLIC SUMA",
                        self.wand_tolerance
                    ),
                    CanvasTool::DodgeLight => format!(
                        "DODGE LUZ ({} px · {}%) · ILUMINAR ROSTRO/OJOS",
                        self.mask_brush_px, self.sculpt_strength
                    ),
                    CanvasTool::BurnShadow => format!(
                        "BURN SOMBRA ({} px · {}%) · ESCULPIR SOMBRAS TNO",
                        self.mask_brush_px, self.sculpt_strength
                    ),
                    CanvasTool::SmudgeSkin => format!(
                        "SMUDGE PIEL ({} px · {}%) · DIFUMINAR POROS/ÓLEO",
                        self.mask_brush_px, self.sculpt_strength
                    ),
                };
                let hud_bg = Rect::from_min_size(
                    stage_rect.left_top() + Vec2::new(12.0, 10.0),
                    Vec2::new((stage_rect.width() - 24.0).min(450.0), 23.0),
                );
                painter.rect_filled(
                    hud_bg,
                    Rounding::same(11.0),
                    Color32::from_rgba_unmultiplied(8, 12, 26, 205),
                );
                painter.rect_stroke(
                    hud_bg,
                    Rounding::same(11.0),
                    Stroke::new(1.0_f32, frame_accent),
                );
                painter.text(
                    hud_bg.left_center() + Vec2::new(11.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    hud_text,
                    egui::FontId::proportional(10.0),
                    frame_accent,
                );

                ui.add_space(5.0);
                ui.label(RichText::new(s.view_hint).color(TEXT_MUTED).size(11.0));
            });
    }
}

impl eframe::App for PortraitStudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
    }
}


/// Crisp vector-painted Undo / Redo curved-arrow button (never relies on missing Unicode glyphs!).
fn vector_undo_redo_btn(ui: &mut egui::Ui, is_undo: bool, enabled: bool, tooltip: &str) -> bool {
    let size = Vec2::new(28.0, 24.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();
    let fill = if hovered {
        Color32::from_rgba_unmultiplied(0, 238, 255, 36)
    } else {
        BG_CARD
    };
    let border = if hovered { NEON_CYAN } else { BORDER_DIM };
    let ink = if enabled {
        if hovered { NEON_CYAN } else { TEXT_MAIN }
    } else {
        Color32::from_rgb(76, 86, 114)
    };

    let painter = ui.painter();
    painter.rect(rect, Rounding::same(6.0), fill, Stroke::new(1.0_f32, border));

    let c = rect.center();
    let dir = if is_undo { -1.0_f32 } else { 1.0_f32 };
    let pts = vec![
        Pos2::new(c.x + dir * 5.0, c.y + 4.5),
        Pos2::new(c.x + dir * 6.5, c.y + 1.0),
        Pos2::new(c.x + dir * 3.5, c.y - 3.0),
        Pos2::new(c.x - dir * 2.0, c.y - 3.5),
        Pos2::new(c.x - dir * 5.5, c.y - 1.5),
    ];
    painter.add(egui::Shape::line(pts, Stroke::new(1.8_f32, ink)));

    let tip = Pos2::new(c.x - dir * 6.0, c.y - 1.2);
    let head = vec![
        Pos2::new(tip.x + dir * 4.2, tip.y - 3.4),
        tip,
        Pos2::new(tip.x + dir * 4.4, tip.y + 2.8),
    ];
    painter.add(egui::Shape::line(head, Stroke::new(1.8_f32, ink)));

    resp.on_hover_text(tooltip).clicked()
}
