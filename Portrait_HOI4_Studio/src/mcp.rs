use crate::assets::{BackgroundPreset, BuiltinAssets};
use crate::dds::save_dds_bgra8;
use crate::processor::{
    apply_background_removal, is_likely_black_and_white, render_portrait_with_paint,
    BgRemovalMode, ColorPaintLayer, ManualMask, OutputSizePreset, PortraitParams, UniformPalette,
};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const SERVER_NAME: &str = "portrait-hoi4-studio-mcp";
const SERVER_VERSION: &str = "1.0.0";
const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";

pub struct McpServer {
    assets: BuiltinAssets,
}

impl McpServer {
    pub fn new() -> Result<Self, String> {
        let assets = BuiltinAssets::load().map_err(|e| format!("Failed to load assets: {}", e))?;
        Ok(Self { assets })
    }

    /// Runs the JSON-RPC 2.0 MCP server loop over any `BufRead` / `Write` pair (typically stdio).
    pub fn run_stdio<R: BufRead, W: Write>(&self, reader: R, mut writer: W) -> std::io::Result<()> {
        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(resp) = self.handle_raw_line(trimmed) {
                let encoded = serde_json::to_string(&resp)
                    .unwrap_or_else(|_| r#"{"jsonrpc":"2.0","error":{"code":-32603,"message":"Serialization error"}}"#.to_string());
                writeln!(writer, "{}", encoded)?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    /// Handles a single JSON-RPC request line. Returns `None` for notifications (no `id`).
    pub fn handle_raw_line(&self, line: &str) -> Option<Value> {
        let req: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {
                        "code": -32700,
                        "message": format!("Parse error: {}", e)
                    }
                }));
            }
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        // Notifications have no id and expect no response
        let id = match id {
            Some(v) if !v.is_null() => v,
            _ => return None,
        };

        let response = match method {
            "initialize" => {
                let client_ver = params
                    .get("protocolVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or(DEFAULT_PROTOCOL_VERSION);
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "protocolVersion": client_ver,
                        "capabilities": {
                            "tools": { "listChanged": false }
                        },
                        "serverInfo": {
                            "name": SERVER_NAME,
                            "version": SERVER_VERSION
                        }
                    }
                })
            }
            "ping" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {}
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": tool_definitions()
                }
            }),
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let call_result = self.dispatch_tool(name, &args);
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": call_result
                })
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32601,
                    "message": format!("Method not found: {}", method)
                }
            }),
        };

        Some(response)
    }

    fn dispatch_tool(&self, name: &str, args: &Value) -> Value {
        let res = match name {
            "list_hoi4_presets" => Ok(self.tool_list_presets()),
            "inspect_photo" => self.tool_inspect_photo(args),
            "create_hoi4_portrait" => self.tool_create_portrait(args),
            "create_hoi4_portrait_pack" => self.tool_create_portrait_pack(args),
            "batch_create_portraits" => self.tool_batch_create_portraits(args),
            _ => Err(format!("Unknown tool: {}", name)),
        };

        match res {
            Ok(payload) => json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string())
                }],
                "isError": false
            }),
            Err(msg) => json!({
                "content": [{
                    "type": "text",
                    "text": msg
                }],
                "isError": true
            }),
        }
    }

    fn tool_list_presets(&self) -> Value {
        json!({
            "output_sizes": [
                { "id": "hoi4_standard", "width": 156, "height": 210, "usage": "Country Leaders, Field Marshals, Generals, Admirals, Operatives (La Résistance), Scientists (Götterdämmerung)" },
                { "id": "hoi4_advisor",  "width": 65,  "height": 67,  "usage": "Political Advisors, Military High Command, Theorists, Small Character Portraits" },
                { "id": "hoi4_ace",      "width": 42,  "height": 46,  "usage": "Air Ace Pilots (gfx/aces)" },
                { "id": "hoi4_hd_2x",    "width": 312, "height": 420, "usage": "2x High-Resolution Archive" },
                { "id": "ultra_hd_4x",   "width": 624, "height": 840, "usage": "4x Ultra-HD Archive" }
            ],
            "backgrounds": ["hd_preferred", "classic", "alternate", "modern", "custom"],
            "bg_removal_modes": ["smart_portrait", "automatic_top_corners", "picked_color", "soft_portrait_blend", "manual_brush_only", "off"],
            "style_presets": ["vanilla_hoi4", "kaiserreich", "tno_style", "hd_crisp", "classic_hoi4", "vintage_1940"],
            "uniform_palettes": ["field_grey", "allied_khaki", "naval_blue", "soviet_olive", "politician_suit", "vintage_sepia"],
            "supported_export_formats": ["dds (BGRA8 uncompressed, Paradox native)", "tga", "png"]
        })
    }

    fn tool_inspect_photo(&self, args: &Value) -> Result<Value, String> {
        let input_path = req_str(args, "input_path")?;
        let img = image::open(&input_path)
            .map_err(|e| format!("Failed to open '{}': {}", input_path, e))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let is_bw = is_likely_black_and_white(&img);

        let tl = img.get_pixel(0, 0);
        let tr = img.get_pixel(w.saturating_sub(1), 0);
        let tc = img.get_pixel(w / 2, 0);

        Ok(json!({
            "input_path": input_path,
            "width": w,
            "height": h,
            "aspect_ratio": ((w as f64 / h.max(1) as f64) * 1000.0).round() / 1000.0,
            "is_black_and_white": is_bw,
            "top_edge_rgb_samples": {
                "top_left": [tl[0], tl[1], tl[2]],
                "top_center": [tc[0], tc[1], tc[2]],
                "top_right": [tr[0], tr[1], tr[2]]
            },
            "recommended_params": {
                "bg_removal_mode": "smart_portrait",
                "removal_strength": 32,
                "colorize_bw": is_bw,
                "output_size": "hoi4_standard"
            }
        }))
    }

    fn tool_create_portrait(&self, args: &Value) -> Result<Value, String> {
        let input_path = req_str(args, "input_path")?;
        let output_path = req_str(args, "output_path")?;

        let raw = load_subject_scaled(&input_path)?;
        let detected_bw = is_likely_black_and_white(&raw);
        let (params, custom_bg) = parse_params_from_args(args, detected_bw)?;
        let manual_mask = parse_manual_strokes(args, raw.width(), raw.height());
        let color_paint = parse_color_strokes(args, raw.width(), raw.height());

        let cutout = apply_background_removal(&raw, &params, manual_mask.as_ref());
        let bg = custom_bg
            .as_ref()
            .unwrap_or_else(|| self.assets.get_preset(params.background_preset));

        let (tw, th) = params.output_size.dimensions();
        let rendered = render_portrait_with_paint(Some(&cutout), color_paint.as_ref(), bg, &params, tw, th);
        save_image_auto(&rendered, Path::new(&output_path))?;

        let stem = Path::new(&output_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("custom_portrait");
        let file_name = Path::new(&output_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("portrait.dds");

        Ok(json!({
            "status": "ok",
            "output_path": output_path,
            "width": tw,
            "height": th,
            "detected_bw": detected_bw,
            "colorize_bw_applied": params.colorize_bw,
            "hoi4_gfx_snippet": format!(
                "spriteType = {{\n\tname = \"GFX_{}\"\n\ttexturefile = \"gfx/leaders/TAG/{}\"\n}}",
                stem, file_name
            )
        }))
    }

    fn tool_create_portrait_pack(&self, args: &Value) -> Result<Value, String> {
        let input_path = req_str(args, "input_path")?;
        let output_dir = req_str(args, "output_dir")?;
        let character_id = req_str(args, "character_id")?;
        let format = args
            .get("format")
            .and_then(|v| v.as_str())
            .unwrap_or("dds")
            .to_ascii_lowercase();
        let include_ace = args
            .get("include_ace")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let write_gfx = args
            .get("write_gfx")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let ext = match format.as_str() {
            "png" => "png",
            "tga" => "tga",
            _ => "dds",
        };

        let out_dir = PathBuf::from(&output_dir);
        std::fs::create_dir_all(&out_dir)
            .map_err(|e| format!("Could not create output_dir '{}': {}", output_dir, e))?;

        let raw = load_subject_scaled(&input_path)?;
        let detected_bw = is_likely_black_and_white(&raw);
        let (params, custom_bg) = parse_params_from_args(args, detected_bw)?;
        let manual_mask = parse_manual_strokes(args, raw.width(), raw.height());

        let cutout = apply_background_removal(&raw, &params, manual_mask.as_ref());
        let bg = custom_bg
            .as_ref()
            .unwrap_or_else(|| self.assets.get_preset(params.background_preset));

        let large_name = format!("portrait_{}.{}", character_id, ext);
        let small_name = format!("portrait_{}_small.{}", character_id, ext);
        let large_path = out_dir.join(&large_name);
        let small_path = out_dir.join(&small_name);

        let color_paint = parse_color_strokes(args, raw.width(), raw.height());
        let large_img = render_portrait_with_paint(Some(&cutout), color_paint.as_ref(), bg, &params, 156, 210);
        let small_img = render_portrait_with_paint(Some(&cutout), color_paint.as_ref(), bg, &params, 65, 67);
        save_image_auto(&large_img, &large_path)?;
        save_image_auto(&small_img, &small_path)?;

        let mut files = vec![
            json!({ "role": "large (leader/general/operative/scientist)", "path": large_path.to_string_lossy(), "width": 156, "height": 210 }),
            json!({ "role": "small (advisor/high_command)", "path": small_path.to_string_lossy(), "width": 65, "height": 67 }),
        ];

        let mut gfx_entries = format!(
            "spriteTypes = {{\n\tspriteType = {{\n\t\tname = \"GFX_portrait_{id}\"\n\t\ttexturefile = \"gfx/leaders/{large}\"\n\t}}\n\tspriteType = {{\n\t\tname = \"GFX_portrait_{id}_small\"\n\t\ttexturefile = \"gfx/interface/ideas/{small}\"\n\t}}\n",
            id = character_id,
            large = large_name,
            small = small_name
        );

        if include_ace {
            let ace_name = format!("portrait_{}_ace.{}", character_id, ext);
            let ace_path = out_dir.join(&ace_name);
            let ace_img = render_portrait_with_paint(Some(&cutout), color_paint.as_ref(), bg, &params, 42, 46);
            save_image_auto(&ace_img, &ace_path)?;
            files.push(json!({
                "role": "ace (air_ace)",
                "path": ace_path.to_string_lossy(),
                "width": 42,
                "height": 46
            }));
            gfx_entries.push_str(&format!(
                "\tspriteType = {{\n\t\tname = \"GFX_portrait_{id}_ace\"\n\t\ttexturefile = \"gfx/aces/{ace}\"\n\t}}\n",
                id = character_id,
                ace = ace_name
            ));
        }
        gfx_entries.push_str("}\n");

        let gfx_path_str = if write_gfx {
            let gp = out_dir.join(format!("{}_portraits.gfx", character_id));
            std::fs::write(&gp, &gfx_entries)
                .map_err(|e| format!("Failed writing .gfx file: {}", e))?;
            Some(gp.to_string_lossy().to_string())
        } else {
            None
        };

        Ok(json!({
            "status": "ok",
            "character_id": character_id,
            "detected_bw": detected_bw,
            "colorize_bw_applied": params.colorize_bw,
            "files": files,
            "gfx_file": gfx_path_str,
            "gfx_content": gfx_entries
        }))
    }

    fn tool_batch_create_portraits(&self, args: &Value) -> Result<Value, String> {
        let input_dir = req_str(args, "input_dir")?;
        let output_dir = req_str(args, "output_dir")?;
        let format = args
            .get("format")
            .and_then(|v| v.as_str())
            .unwrap_or("dds")
            .to_ascii_lowercase();
        let ext = match format.as_str() {
            "png" => "png",
            "tga" => "tga",
            _ => "dds",
        };

        let out_dir = PathBuf::from(&output_dir);
        std::fs::create_dir_all(&out_dir)
            .map_err(|e| format!("Could not create output_dir '{}': {}", output_dir, e))?;

        let entries = std::fs::read_dir(&input_dir)
            .map_err(|e| format!("Could not read input_dir '{}': {}", input_dir, e))?;

        let mut processed = Vec::new();
        let mut errors = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if !matches!(
                file_ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga" | "gif"
            ) {
                continue;
            }

            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("portrait");
            let out_path = out_dir.join(format!("{}_hoi4.{}", stem, ext));

            match load_subject_scaled(path.to_string_lossy().as_ref()) {
                Ok(raw) => {
                    let detected_bw = is_likely_black_and_white(&raw);
                    match parse_params_from_args(args, detected_bw) {
                        Ok((params, custom_bg)) => {
                            let cutout = apply_background_removal(&raw, &params, None);
                            let bg = custom_bg
                                .as_ref()
                                .unwrap_or_else(|| self.assets.get_preset(params.background_preset));
                            let (tw, th) = params.output_size.dimensions();
                            let rendered = render_portrait_with_paint(Some(&cutout), None, bg, &params, tw, th);
                            match save_image_auto(&rendered, &out_path) {
                                Ok(()) => processed.push(json!({
                                    "input": path.to_string_lossy(),
                                    "output": out_path.to_string_lossy(),
                                    "width": tw,
                                    "height": th,
                                    "colorized_bw": params.colorize_bw
                                })),
                                Err(e) => errors.push(format!("{}: {}", path.display(), e)),
                            }
                        }
                        Err(e) => errors.push(format!("{}: {}", path.display(), e)),
                    }
                }
                Err(e) => errors.push(format!("{}: {}", path.display(), e)),
            }
        }

        Ok(json!({
            "status": "ok",
            "processed_count": processed.len(),
            "error_count": errors.len(),
            "processed": processed,
            "errors": errors
        }))
    }
}

fn req_str(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("Missing required string argument '{}'", key))
}

fn load_subject_scaled(path: &str) -> Result<image::RgbaImage, String> {
    let img = image::open(path).map_err(|e| format!("Failed to open '{}': {}", path, e))?;
    Ok(if img.width().max(img.height()) > 1200 {
        img.resize(1200, 1200, image::imageops::FilterType::Lanczos3)
            .to_rgba8()
    } else {
        img.to_rgba8()
    })
}

fn save_image_auto(img: &image::RgbaImage, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create parent dir: {}", e))?;
        }
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_else(|| "png".to_string());
    if ext == "dds" {
        save_dds_bgra8(img, path).map_err(|e| format!("DDS save failed: {}", e))
    } else {
        img.save(path).map_err(|e| format!("Image save failed: {}", e))
    }
}

fn parse_params_from_args(
    args: &Value,
    detected_bw: bool,
) -> Result<(PortraitParams, Option<image::RgbaImage>), String> {
    let mut params = PortraitParams::default();

    if let Some(size_s) = args.get("output_size").and_then(|v| v.as_str()) {
        params.output_size = match size_s.to_ascii_lowercase().as_str() {
            "hoi4_standard" | "standard" | "large" | "156x210" => OutputSizePreset::Hoi4Standard,
            "hoi4_advisor" | "advisor" | "small" | "65x67" => OutputSizePreset::Hoi4Advisor,
            "hoi4_ace" | "ace" | "42x46" => OutputSizePreset::Hoi4Ace,
            "hoi4_hd_2x" | "hd" | "312x420" => OutputSizePreset::Hoi4Hd2x,
            "ultra_hd_4x" | "ultra" | "624x840" => OutputSizePreset::UltraHd4x,
            other => return Err(format!("Invalid output_size '{}'", other)),
        };
    }

    let mut custom_bg = None;
    if let Some(bg_s) = args.get("background").and_then(|v| v.as_str()) {
        params.background_preset = match bg_s.to_ascii_lowercase().as_str() {
            "hd_preferred" | "hd" => BackgroundPreset::HdPreferred,
            "classic" | "ultimate_classic" => BackgroundPreset::UltimateClassic,
            "alternate" | "ultimate_alternate" => BackgroundPreset::UltimateAlternate,
            "modern" | "ultimate_modern" => BackgroundPreset::UltimateModern,
            "custom" => {
                let bg_path = req_str(args, "custom_bg_path")?;
                let img = image::open(&bg_path)
                    .map_err(|e| format!("Failed to open custom_bg_path '{}': {}", bg_path, e))?
                    .to_rgba8();
                custom_bg = Some(img);
                BackgroundPreset::CustomImage
            }
            other => return Err(format!("Invalid background '{}'", other)),
        };
    }

    if let Some(mode_s) = args.get("bg_removal_mode").and_then(|v| v.as_str()) {
        params.bg_removal_mode = match mode_s.to_ascii_lowercase().as_str() {
            "smart_portrait" | "smart" => BgRemovalMode::SmartPortrait,
            "automatic_top_corners" | "top_corners" => BgRemovalMode::AutomaticTopCorners,
            "picked_color" | "picked" => BgRemovalMode::PickedColor,
            "soft_portrait_blend" | "soft" => BgRemovalMode::SoftPortraitBlend,
            "manual_brush_only" | "manual" => BgRemovalMode::ManualBrushOnly,
            "off" | "none" => BgRemovalMode::Off,
            other => return Err(format!("Invalid bg_removal_mode '{}'", other)),
        };
    }

    if let Some(arr) = args.get("picked_bg_rgb").and_then(|v| v.as_array()) {
        if arr.len() == 3 {
            params.picked_bg_color = [
                arr[0].as_u64().unwrap_or(240).min(255) as u8,
                arr[1].as_u64().unwrap_or(240).min(255) as u8,
                arr[2].as_u64().unwrap_or(240).min(255) as u8,
            ];
        }
    }

    if let Some(preset) = args.get("style_preset").and_then(|v| v.as_str()) {
        match preset.to_ascii_lowercase().as_str() {
            "vanilla_hoi4" | "classic_hoi4" => {
                params.oil_paint_amount = 45;
                params.brush_radius = 2;
                params.saturation = 88;
                params.contrast = 108;
                params.vignette = 18;
                params.highlights_recovery = 22;
                params.shadow_lift = 16;
                params.rim_light = 28;
                params.detail_sharpen = 32;
                params.subdermal_zones = 55;
            }
            "kaiserreich" => {
                params.oil_paint_amount = 52;
                params.brush_radius = 2;
                params.saturation = 94;
                params.contrast = 114;
                params.vignette = 24;
                params.highlights_recovery = 48;
                params.shadow_lift = 24;
                params.rim_light = 40;
                params.detail_sharpen = 42;
                params.subdermal_zones = 70;
            }
            "tno_style" => {
                params.oil_paint_amount = 36;
                params.brush_radius = 2;
                params.saturation = 78;
                params.contrast = 122;
                params.vignette = 32;
                params.highlights_recovery = 32;
                params.shadow_lift = 12;
                params.rim_light = 20;
                params.detail_sharpen = 36;
                params.subdermal_zones = 45;
            }
            "hd_crisp" => {
                params.oil_paint_amount = 20;
                params.brush_radius = 1;
                params.saturation = 98;
                params.contrast = 110;
                params.vignette = 10;
                params.highlights_recovery = 18;
                params.shadow_lift = 18;
                params.rim_light = 26;
                params.detail_sharpen = 48;
                params.subdermal_zones = 45;
            }
            "vintage_1940" => {
                params.oil_paint_amount = 65;
                params.brush_radius = 3;
                params.saturation = 72;
                params.contrast = 116;
                params.vignette = 30;
                params.highlights_recovery = 30;
                params.shadow_lift = 10;
                params.rim_light = 15;
                params.detail_sharpen = 22;
                params.subdermal_zones = 50;
            }
            other => return Err(format!("Invalid style_preset '{}'", other)),
        }
    }

    if let Some(v) = args.get("removal_strength").and_then(|v| v.as_i64()) {
        params.removal_strength = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("edge_softness").and_then(|v| v.as_i64()) {
        params.edge_softness = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("zoom_percent").and_then(|v| v.as_i64()) {
        params.zoom_percent = (v as i32).clamp(20, 300);
    }
    if let Some(v) = args.get("offset_x").and_then(|v| v.as_i64()) {
        params.offset_x = (v as i32).clamp(-200, 200);
    }
    if let Some(v) = args.get("offset_y").and_then(|v| v.as_i64()) {
        params.offset_y = (v as i32).clamp(-200, 200);
    }
    if let Some(v) = args.get("oil_paint_amount").and_then(|v| v.as_i64()) {
        params.oil_paint_amount = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("brush_radius").and_then(|v| v.as_i64()) {
        params.brush_radius = (v as i32).clamp(1, 8);
    }
    if let Some(v) = args.get("saturation").and_then(|v| v.as_i64()) {
        params.saturation = (v as i32).clamp(0, 200);
    }
    if let Some(v) = args.get("contrast").and_then(|v| v.as_i64()) {
        params.contrast = (v as i32).clamp(0, 200);
    }
    if let Some(v) = args.get("vignette").and_then(|v| v.as_i64()) {
        params.vignette = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("highlights_recovery").and_then(|v| v.as_i64()) {
        params.highlights_recovery = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("shadow_lift").and_then(|v| v.as_i64()) {
        params.shadow_lift = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("rim_light").and_then(|v| v.as_i64()) {
        params.rim_light = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("detail_sharpen").and_then(|v| v.as_i64()) {
        params.detail_sharpen = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("subdermal_zones").and_then(|v| v.as_i64()) {
        params.subdermal_zones = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("flip_horizontal").and_then(|v| v.as_bool()) {
        params.flip_horizontal = v;
    }

    // Auto-colorize B&W photos unless caller explicitly sets colorize_bw
    params.colorize_bw = args
        .get("colorize_bw")
        .and_then(|v| v.as_bool())
        .unwrap_or(detected_bw);

    if let Some(pal) = args.get("uniform_palette").and_then(|v| v.as_str()) {
        params.uniform_palette = match pal.to_ascii_lowercase().as_str() {
            "field_grey" => UniformPalette::FieldGreyOlive,
            "allied_khaki" => UniformPalette::AlliedKhaki,
            "naval_blue" => UniformPalette::NavalBlue,
            "soviet_olive" => UniformPalette::SovietOlive,
            "politician_suit" => UniformPalette::PoliticianSuit,
            "vintage_sepia" => UniformPalette::VintageSepia,
            other => return Err(format!("Invalid uniform_palette '{}'", other)),
        };
    }
    if let Some(v) = args.get("colorize_strength").and_then(|v| v.as_i64()) {
        params.colorize_strength = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("skin_warmth").and_then(|v| v.as_i64()) {
        params.skin_warmth = (v as i32).clamp(0, 100);
    }
    if let Some(v) = args.get("collar_offset").and_then(|v| v.as_i64()) {
        params.collar_offset = (v as i32).clamp(-30, 30);
    }
    if let Some(v) = args.get("auto_hoi4_style").and_then(|v| v.as_bool()) {
        params.auto_hoi4_style = v;
    }

    Ok((params, custom_bg))
}

fn parse_manual_strokes(args: &Value, width: u32, height: u32) -> Option<ManualMask> {
    let strokes = args.get("manual_strokes").and_then(|v| v.as_array())?;
    if strokes.is_empty() {
        return None;
    }
    let mut mask = ManualMask::new(width, height);
    for st in strokes {
        let x0 = st.get("x0").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y0 = st.get("y0").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let x1 = st.get("x1").and_then(|v| v.as_i64()).unwrap_or(x0 as i64) as i32;
        let y1 = st.get("y1").and_then(|v| v.as_i64()).unwrap_or(y0 as i64) as i32;
        let radius = st.get("radius_px").and_then(|v| v.as_i64()).unwrap_or(12) as i32;
        let mode = match st.get("mode").and_then(|v| v.as_str()).unwrap_or("erase") {
            "restore" => 2u8,
            _ => 1u8,
        };
        mask.paint_stroke(x0, y0, x1, y1, radius.clamp(1, 120), mode);
    }
    Some(mask)
}


fn parse_color_strokes(args: &Value, width: u32, height: u32) -> Option<ColorPaintLayer> {
    let strokes = args.get("color_strokes").and_then(|v| v.as_array())?;
    if strokes.is_empty() {
        return None;
    }
    let mut layer = ColorPaintLayer::new(width, height);
    for st in strokes {
        let x0 = st.get("x0").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y0 = st.get("y0").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let x1 = st.get("x1").and_then(|v| v.as_i64()).unwrap_or(x0 as i64) as i32;
        let y1 = st.get("y1").and_then(|v| v.as_i64()).unwrap_or(y0 as i64) as i32;
        let radius = st.get("radius_px").and_then(|v| v.as_i64()).unwrap_or(14) as i32;
        let opacity = st.get("opacity").and_then(|v| v.as_f64()).unwrap_or(0.75) as f32;
        let rgb_arr = st.get("rgb").and_then(|v| v.as_array());
        let rgb = if let Some(a) = rgb_arr {
            [
                a.first().and_then(|v| v.as_u64()).unwrap_or(214).min(255) as u8,
                a.get(1).and_then(|v| v.as_u64()).unwrap_or(158).min(255) as u8,
                a.get(2).and_then(|v| v.as_u64()).unwrap_or(128).min(255) as u8,
            ]
        } else {
            [214, 158, 128]
        };
        layer.paint_color_stroke(x0, y0, x1, y1, radius.clamp(1, 120), rgb, opacity);
    }
    Some(layer)
}

fn tool_definitions() -> Value {
    let t_list = json!({
        "name": "list_hoi4_presets",
        "description": "Lists all verified official Hearts of Iron IV portrait sizes (156x210 large, 65x67 advisor/small, 42x46 air ace, 312x420 HD, 624x840 Ultra HD), backgrounds, removal modes, style presets, and B&W uniform palettes.",
        "inputSchema": { "type": "object", "properties": {} }
    });

    let t_inspect = json!({
        "name": "inspect_photo",
        "description": "Analyzes a local photo before conversion: returns width, height, whether it is Black & White, top-edge RGB samples, and recommended HOI4 portrait parameters.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "input_path": { "type": "string", "description": "Path to the input image (PNG, JPG, WEBP, BMP, TGA, GIF)." }
            },
            "required": ["input_path"]
        }
    });

    let mut create_props = serde_json::Map::new();
    create_props.insert("input_path".into(), json!({ "type": "string", "description": "Path to the source photo." }));
    create_props.insert("output_path".into(), json!({ "type": "string", "description": "Destination file path (.dds, .png, or .tga)." }));
    create_props.insert("output_size".into(), json!({ "type": "string", "enum": ["hoi4_standard", "hoi4_advisor", "hoi4_ace", "hoi4_hd_2x", "ultra_hd_4x"], "description": "Exact HOI4 size preset (default: hoi4_standard 156x210)." }));
    create_props.insert("background".into(), json!({ "type": "string", "enum": ["hd_preferred", "classic", "alternate", "modern", "custom"], "description": "HOI4 background preset (default: hd_preferred)." }));
    create_props.insert("custom_bg_path".into(), json!({ "type": "string", "description": "Required only when background is 'custom'." }));
    create_props.insert("bg_removal_mode".into(), json!({ "type": "string", "enum": ["smart_portrait", "automatic_top_corners", "picked_color", "soft_portrait_blend", "manual_brush_only", "off"] }));
    create_props.insert("picked_bg_rgb".into(), json!({ "type": "array", "items": { "type": "integer" }, "minItems": 3, "maxItems": 3 }));
    create_props.insert("removal_strength".into(), json!({ "type": "integer", "minimum": 0, "maximum": 100 }));
    create_props.insert("edge_softness".into(), json!({ "type": "integer", "minimum": 0, "maximum": 100 }));
    create_props.insert("zoom_percent".into(), json!({ "type": "integer", "minimum": 20, "maximum": 300 }));
    create_props.insert("offset_x".into(), json!({ "type": "integer", "minimum": -200, "maximum": 200 }));
    create_props.insert("offset_y".into(), json!({ "type": "integer", "minimum": -200, "maximum": 200 }));
    create_props.insert("style_preset".into(), json!({ "type": "string", "enum": ["vanilla_hoi4", "kaiserreich", "tno_style", "hd_crisp", "classic_hoi4", "vintage_1940"] }));
    create_props.insert("oil_paint_amount".into(), json!({ "type": "integer", "minimum": 0, "maximum": 100 }));
    create_props.insert("brush_radius".into(), json!({ "type": "integer", "minimum": 1, "maximum": 8 }));
    create_props.insert("saturation".into(), json!({ "type": "integer", "minimum": 0, "maximum": 200 }));
    create_props.insert("contrast".into(), json!({ "type": "integer", "minimum": 0, "maximum": 200 }));
    create_props.insert("vignette".into(), json!({ "type": "integer", "minimum": 0, "maximum": 100 }));
    create_props.insert("colorize_bw".into(), json!({ "type": "boolean", "description": "Auto-enabled for B&W photos if omitted." }));
    create_props.insert("uniform_palette".into(), json!({ "type": "string", "enum": ["field_grey", "allied_khaki", "naval_blue", "soviet_olive", "politician_suit", "vintage_sepia"] }));
    create_props.insert("colorize_strength".into(), json!({ "type": "integer", "minimum": 0, "maximum": 100 }));
    create_props.insert("skin_warmth".into(), json!({ "type": "integer", "minimum": 0, "maximum": 100 }));
    create_props.insert("collar_offset".into(), json!({ "type": "integer", "minimum": -30, "maximum": 30 }));
    create_props.insert("auto_hoi4_style".into(), json!({ "type": "boolean", "description": "Automatically applies HOI4 oil-paint and tonal grading (default: true)." }));
    create_props.insert("color_strokes".into(), json!({ "type": "array", "description": "Optional luminance-preserving color paint strokes.", "items": { "type": "object", "properties": { "x0": { "type": "integer" }, "y0": { "type": "integer" }, "x1": { "type": "integer" }, "y1": { "type": "integer" }, "radius_px": { "type": "integer" }, "opacity": { "type": "number" }, "rgb": { "type": "array", "items": { "type": "integer" }, "minItems": 3, "maxItems": 3 } }, "required": ["x0", "y0", "rgb"] } }));
    create_props.insert("manual_strokes".into(), json!({
        "type": "array",
        "description": "Optional pixel-brush erase/restore strokes in subject coordinates.",
        "items": {
            "type": "object",
            "properties": {
                "x0": { "type": "integer" },
                "y0": { "type": "integer" },
                "x1": { "type": "integer" },
                "y1": { "type": "integer" },
                "radius_px": { "type": "integer", "minimum": 1, "maximum": 120 },
                "mode": { "type": "string", "enum": ["erase", "restore"] }
            },
            "required": ["x0", "y0"]
        }
    }));

    let t_create = json!({
        "name": "create_hoi4_portrait",
        "description": "Converts any photo into an authentic Hearts of Iron IV portrait (DDS, TGA, or PNG) with automatic edge-aware background removal, optional pixel-brush strokes, auto B&W colorization, HOI4 oil-paint finish, and exact pixel dimensions.",
        "inputSchema": {
            "type": "object",
            "properties": Value::Object(create_props),
            "required": ["input_path", "output_path"]
        }
    });

    let t_pack = json!({
        "name": "create_hoi4_portrait_pack",
        "description": "Generates a complete Hearts of Iron IV character portrait pack in one step: Large (156x210), Small Advisor (65x67), optional Air Ace (42x46), plus a ready-to-use .gfx file.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "input_path": { "type": "string", "description": "Path to the source photo." },
                "output_dir": { "type": "string", "description": "Directory where portraits and .gfx file will be written." },
                "character_id": { "type": "string", "description": "Character identifier (e.g. 'GER_rommel')." },
                "format": { "type": "string", "enum": ["dds", "png", "tga"] },
                "include_ace": { "type": "boolean" },
                "write_gfx": { "type": "boolean" },
                "background": { "type": "string", "enum": ["hd_preferred", "classic", "alternate", "modern", "custom"] },
                "bg_removal_mode": { "type": "string", "enum": ["smart_portrait", "automatic_top_corners", "picked_color", "soft_portrait_blend", "off"] },
                "style_preset": { "type": "string", "enum": ["vanilla_hoi4", "kaiserreich", "tno_style", "hd_crisp", "classic_hoi4", "vintage_1940"] },
                "colorize_bw": { "type": "boolean" },
                "uniform_palette": { "type": "string", "enum": ["field_grey", "allied_khaki", "naval_blue", "soviet_olive", "politician_suit", "vintage_sepia"] }
            },
            "required": ["input_path", "output_dir", "character_id"]
        }
    });

    let t_batch = json!({
        "name": "batch_create_portraits",
        "description": "Batch-converts all images in a folder into Hearts of Iron IV portraits in one call.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "input_dir": { "type": "string", "description": "Folder containing source images." },
                "output_dir": { "type": "string", "description": "Destination folder for generated HOI4 portraits." },
                "format": { "type": "string", "enum": ["dds", "png", "tga"] },
                "output_size": { "type": "string", "enum": ["hoi4_standard", "hoi4_advisor", "hoi4_ace", "hoi4_hd_2x", "ultra_hd_4x"] },
                "background": { "type": "string", "enum": ["hd_preferred", "classic", "alternate", "modern"] },
                "style_preset": { "type": "string", "enum": ["vanilla_hoi4", "kaiserreich", "tno_style", "hd_crisp", "classic_hoi4", "vintage_1940"] },
                "uniform_palette": { "type": "string", "enum": ["field_grey", "allied_khaki", "naval_blue", "soviet_olive", "politician_suit", "vintage_sepia"] }
            },
            "required": ["input_dir", "output_dir"]
        }
    });

    Value::Array(vec![t_list, t_inspect, t_create, t_pack, t_batch])
}
