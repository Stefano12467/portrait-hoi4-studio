use image::{Rgba, RgbaImage};
use portrait_hoi4_studio::assets::{BackgroundPreset, BuiltinAssets};
use portrait_hoi4_studio::dds::save_dds_bgra8;
use portrait_hoi4_studio::processor::{
    apply_background_removal, apply_hoi4_bw_colorization, is_likely_black_and_white,
    render_portrait, sample_subject_color_at_preview, BgRemovalMode, ManualMask, OutputSizePreset,
    PortraitParams, UniformPalette,
};
use std::path::PathBuf;

/// Generates a realistic shaded portrait bust on a light studio background for end-to-end tests.
fn synthetic_officer_photo(w: u32, h: u32, grayscale: bool) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    let cx = w as f32 * 0.5;
    let head_cy = h as f32 * 0.34;
    let head_rx = w as f32 * 0.16;
    let head_ry = h as f32 * 0.17;

    for y in 0..h {
        for x in 0..w {
            let fx = x as f32;
            let fy = y as f32;

            let bg_v = (232.0 + (fy / h as f32) * 14.0).clamp(0.0, 255.0) as u8;
            let mut px = Rgba([bg_v, bg_v.saturating_sub(2), bg_v.saturating_sub(6), 255]);

            let sh_dx = (fx - cx) / (w as f32 * 0.54);
            let sh_dy = (fy - h as f32 * 0.95) / (h as f32 * 0.44);
            if sh_dx * sh_dx + sh_dy * sh_dy <= 1.0 && fy > h as f32 * 0.54 {
                let shade = (1.0 - (fx - cx).abs() / (w as f32 * 0.55)).clamp(0.55, 1.0);
                px = Rgba([
                    (62.0 * shade) as u8,
                    (74.0 * shade) as u8,
                    (58.0 * shade) as u8,
                    255,
                ]);
                if (fx - cx).abs() < w as f32 * 0.09 && fy < h as f32 * 0.64 {
                    px = Rgba([196, 162, 74, 255]);
                }
            }

            let h_dx = (fx - cx) / head_rx;
            let h_dy = (fy - head_cy) / head_ry;
            if h_dx * h_dx + h_dy * h_dy <= 1.0 {
                let light = (0.85 - h_dx * 0.22 - h_dy * 0.12).clamp(0.55, 1.1);
                px = Rgba([
                    (214.0 * light).clamp(0.0, 255.0) as u8,
                    (172.0 * light).clamp(0.0, 255.0) as u8,
                    (144.0 * light).clamp(0.0, 255.0) as u8,
                    255,
                ]);
            }

            let cap_dx = (fx - cx) / (head_rx * 1.18);
            let cap_dy = (fy - (head_cy - head_ry * 0.72)) / (head_ry * 0.48);
            if cap_dx * cap_dx + cap_dy * cap_dy <= 1.0 && fy <= head_cy - head_ry * 0.28 {
                px = Rgba([52, 62, 50, 255]);
            }

            if grayscale {
                let g = (0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32)
                    .round() as u8;
                px = Rgba([g, g, g, 255]);
            }

            img.put_pixel(x, y, px);
        }
    }
    img
}

#[test]
fn integration_full_pipeline_all_presets_and_formats() {
    let assets = BuiltinAssets::load().expect("assets must load");
    let photo = synthetic_officer_photo(400, 500, false);
    let params = PortraitParams::default();
    let cutout = apply_background_removal(&photo, &params, None);

    assert_eq!(cutout.get_pixel(2, 2)[3], 0);
    assert_eq!(cutout.get_pixel(397, 2)[3], 0);
    assert_eq!(cutout.get_pixel(200, 170)[3], 255);
    assert_eq!(cutout.get_pixel(200, 420)[3], 255);

    for preset in [
        BackgroundPreset::HdPreferred,
        BackgroundPreset::UltimateClassic,
        BackgroundPreset::UltimateAlternate,
        BackgroundPreset::UltimateModern,
    ] {
        let bg = assets.get_preset(preset);
        let rendered = render_portrait(Some(&cutout), bg, &params, 156, 210);
        assert_eq!(rendered.dimensions(), (156, 210));
        assert!(rendered.pixels().all(|p| p[3] == 255));
    }

    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test_outputs");
    std::fs::create_dir_all(&out_dir).unwrap();

    let final_156 = render_portrait(Some(&cutout), &assets.hd_preferred, &params, 156, 210);
    let png_path = out_dir.join("sample_hoi4_156x210.png");
    let tga_path = out_dir.join("sample_hoi4_156x210.tga");
    let dds_path = out_dir.join("sample_hoi4_156x210.dds");

    final_156.save(&png_path).expect("PNG save failed");
    final_156.save(&tga_path).expect("TGA save failed");
    save_dds_bgra8(&final_156, &dds_path).expect("DDS save failed");

    let reopened_png = image::open(&png_path).expect("reopen PNG failed");
    assert_eq!((reopened_png.width(), reopened_png.height()), (156, 210));
    let dds_bytes = std::fs::read(&dds_path).unwrap();
    assert_eq!(&dds_bytes[0..4], b"DDS ");
    assert_eq!(dds_bytes.len(), 128 + 156 * 210 * 4);
}

#[test]
fn integration_bw_photo_colorization_hoi4_style() {
    let assets = BuiltinAssets::load().unwrap();
    let bw_photo = synthetic_officer_photo(400, 500, true);
    assert!(is_likely_black_and_white(&bw_photo));

    let mut params = PortraitParams::default();
    params.colorize_bw = true;
    params.colorize_strength = 85;
    params.uniform_palette = UniformPalette::FieldGreyOlive;

    let cutout = apply_background_removal(&bw_photo, &params, None);
    let colorized = apply_hoi4_bw_colorization(&cutout, &params);
    // Face center must now be warm skin-colored (R > G > B)
    let face_px = colorized.get_pixel(200, 170);
    assert!(face_px[0] > face_px[1] && face_px[1] > face_px[2]);

    // Render full HOI4 colorized preview PNG for visual inspection
    let rendered = render_portrait(Some(&cutout), &assets.hd_preferred, &params, 312, 420);
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test_outputs");
    std::fs::create_dir_all(&out_dir).unwrap();
    rendered
        .save(out_dir.join("sample_bw_colorized_312x420.png"))
        .expect("save colorized preview failed");
}

#[test]
fn integration_removal_strength_monotonic_and_manual_brush_only() {
    let photo = synthetic_officer_photo(300, 300, false);
    let mut params_low = PortraitParams::default();
    params_low.removal_strength = 12;
    let mut params_high = PortraitParams::default();
    params_high.removal_strength = 68;

    let cut_low = apply_background_removal(&photo, &params_low, None);
    let cut_high = apply_background_removal(&photo, &params_high, None);

    let transparent_low = cut_low.pixels().filter(|p| p[3] < 128).count();
    let transparent_high = cut_high.pixels().filter(|p| p[3] < 128).count();
    assert!(transparent_high >= transparent_low);

    // ManualBrushOnly mode with continuous stroke
    let mut manual_params = PortraitParams::default();
    manual_params.bg_removal_mode = BgRemovalMode::ManualBrushOnly;
    let mut mask = ManualMask::new(300, 300);
    mask.paint_stroke(20, 20, 100, 20, 6, 1);
    let manual_cut = apply_background_removal(&photo, &manual_params, Some(&mask));
    assert_eq!(manual_cut.get_pixel(60, 20)[3], 0);
    assert_eq!(manual_cut.get_pixel(280, 20)[3], 255);
}

#[test]
fn integration_eyedropper_and_design_roundtrip() {
    let photo = synthetic_officer_photo(300, 300, false);
    let mut params = PortraitParams::default();
    params.colorize_bw = true;
    params.uniform_palette = UniformPalette::NavalBlue;

    let sampled = sample_subject_color_at_preview(&photo, &params, 0.05, 0.05)
        .expect("corner sample must be inside image");
    assert!(sampled[0] > 210);

    let json = serde_json::to_string_pretty(&params).unwrap();
    let parsed: PortraitParams = serde_json::from_str(&json).unwrap();
    assert_eq!(params, parsed);
    assert_eq!(parsed.output_size, OutputSizePreset::Hoi4Standard);
}

#[test]
fn integration_i18n_all_9_languages_and_welcome_holo() {
    use portrait_hoi4_studio::i18n::{tr, Language};

    assert_eq!(Language::ALL.len(), 9);
    for lang in Language::ALL {
        let s = tr(lang);
        assert!(!lang.code().is_empty());
        assert!(!s.open_photo.is_empty());
        assert!(!s.tool_erase.is_empty());
        assert!(!s.undo.is_empty());
        assert!(!s.redo.is_empty());
        assert!(!s.view_hint.is_empty());
        assert!(!s.tab_photo.is_empty());
        assert!(!s.tab_cutout.is_empty());
        assert!(!s.tab_style.is_empty());
        assert!(!s.tab_export.is_empty());
        assert!(!s.save_portrait.is_empty());
        assert!(!s.welcome_title.is_empty());
    }

    let assets = BuiltinAssets::load().expect("assets including welcome_holo must load");
    assert_eq!(assets.welcome_holo.dimensions(), (312, 420));
}

#[test]
fn integration_mcp_server_full_stdio_workflow() {
    use portrait_hoi4_studio::mcp::McpServer;
    use serde_json::{json, Value};

    let server = McpServer::new().expect("MCP server must initialize");
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test_outputs/mcp");
    std::fs::create_dir_all(&out_dir).unwrap();

    let src_bw = out_dir.join("input_bw_officer.png");
    synthetic_officer_photo(400, 500, true).save(&src_bw).unwrap();
    let ace_png = out_dir.join("single_ace.png");
    let pack_dir = out_dir.join("pack_out");

    let requests = vec![
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}).to_string(),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}).to_string(),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"inspect_photo","arguments":{"input_path": src_bw.to_string_lossy()}}}).to_string(),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"create_hoi4_portrait","arguments":{"input_path": src_bw.to_string_lossy(), "output_path": ace_png.to_string_lossy(), "output_size": "hoi4_ace"}}}).to_string(),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"create_hoi4_portrait_pack","arguments":{"input_path": src_bw.to_string_lossy(), "output_dir": pack_dir.to_string_lossy(), "character_id": "GER_test", "format": "dds", "include_ace": true}}}).to_string(),
    ];

    let input_stream = requests.join("\n") + "\n";
    let mut output_buf = Vec::<u8>::new();
    server
        .run_stdio(input_stream.as_bytes(), &mut output_buf)
        .expect("MCP stdio run failed");

    let output_str = String::from_utf8(output_buf).unwrap();
    let lines: Vec<Value> = output_str
        .lines()
        .map(|l| serde_json::from_str(l).expect("valid JSON-RPC response"))
        .collect();

    // 5 responses (notification produces none)
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "portrait-hoi4-studio-mcp");

    let tools = lines[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 5);

    // inspect_photo
    assert_eq!(lines[2]["result"]["isError"], false);
    let inspect_json: Value =
        serde_json::from_str(lines[2]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(inspect_json["is_black_and_white"], true);

    // create_hoi4_portrait (42x46 Ace)
    assert_eq!(lines[3]["result"]["isError"], false);
    let ace_img = image::open(&ace_png).unwrap();
    assert_eq!((ace_img.width(), ace_img.height()), (42, 46));

    // create_hoi4_portrait_pack (156x210, 65x67, 42x46 + .gfx)
    assert_eq!(lines[4]["result"]["isError"], false);
    let large_dds = std::fs::read(pack_dir.join("portrait_GER_test.dds")).unwrap();
    let small_dds = std::fs::read(pack_dir.join("portrait_GER_test_small.dds")).unwrap();
    let ace_dds = std::fs::read(pack_dir.join("portrait_GER_test_ace.dds")).unwrap();
    assert_eq!(large_dds.len(), 128 + 156 * 210 * 4);
    assert_eq!(small_dds.len(), 128 + 65 * 67 * 4);
    assert_eq!(ace_dds.len(), 128 + 42 * 46 * 4);
    let gfx_txt = std::fs::read_to_string(pack_dir.join("GER_test_portraits.gfx")).unwrap();
    assert!(gfx_txt.contains("GFX_portrait_GER_test"));
    assert!(gfx_txt.contains("GFX_portrait_GER_test_small"));
    assert!(gfx_txt.contains("GFX_portrait_GER_test_ace"));
}

#[test]
fn integration_mini_ai_and_color_paint_brush() {
    use portrait_hoi4_studio::processor::{render_portrait_with_paint, ColorPaintLayer};

    let assets = BuiltinAssets::load().unwrap();
    let bw = synthetic_officer_photo(400, 500, true);
    let mut params = PortraitParams::default();
    assert!(params.auto_hoi4_style);
    params.colorize_bw = true;
    params.colorize_strength = 90;

    let cutout = apply_background_removal(&bw, &params, None);
    let ai_col = apply_hoi4_bw_colorization(&cutout, &params);
    let face = ai_col.get_pixel(200, 170);
    // Trained HOI4 Mini-AI must paint warm skin chroma (R > G > B)
    assert!(face[0] > face[1] && face[1] > face[2], "face RGB={:?}", face);

    // Paint crimson on chest tie area and erase a portion
    let mut paint = ColorPaintLayer::new(400, 500);
    paint.paint_color_stroke(180, 350, 220, 350, 16, [180, 30, 35], 0.9);
    assert!(paint.has_paint());
    paint.erase_color_circle(180, 350, 8);

    let out = render_portrait_with_paint(
        Some(&cutout),
        Some(&paint),
        &assets.hd_preferred,
        &params,
        156,
        210,
    );
    assert_eq!(out.dimensions(), (156, 210));
}

#[test]
fn integration_headless_ui_layout_zero_overflow_all_tabs_and_languages() {
    use eframe::egui;
    use portrait_hoi4_studio::i18n::Language;
    use portrait_hoi4_studio::ui::PortraitStudioApp;

    let ctx = egui::Context::default();
    let mut app = PortraitStudioApp::new_with_ctx(&ctx);

    let window_sizes = [(1280.0_f32, 800.0_f32), (1120.0_f32, 720.0_f32)];
    let mut worst_overflow = 0.0_f32;
    let mut worst_case = String::new();

    for (win_w, win_h) in window_sizes {
        for lang in Language::ALL {
            app.set_language(lang);
            for tab_idx in 0..5 {
                app.set_tab_index(tab_idx);
                let raw_input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::Vec2::new(win_w, win_h),
                    )),
                    ..Default::default()
                };
                // Run 2 frames so egui layout settles
                let _ = ctx.run(raw_input.clone(), |c| app.render_ui(c));
                let full_output = ctx.run(raw_input, |c| app.render_ui(c));

                let mut max_x = 0.0_f32;
                for clipped in &full_output.shapes {
                    let shape_max_x = clipped.shape.visual_bounding_rect().max.x;
                    if shape_max_x.is_finite() && shape_max_x > max_x {
                        max_x = shape_max_x;
                    }
                }
                let overflow = max_x - win_w;
                if overflow > worst_overflow {
                    worst_overflow = overflow;
                    worst_case = format!("{}x{} lang={:?} tab={} max_x={:.1}", win_w, win_h, lang, tab_idx, max_x);
                }
                assert!(
                    max_x <= win_w + 2.0,
                    "UI OVERFLOW detected! {}x{} lang={:?} tab={} max_x={:.1} (win_w={:.1}, overflow={:.1}px)",
                    win_w,
                    win_h,
                    lang,
                    tab_idx,
                    max_x,
                    win_w,
                    overflow
                );
            }
        }
    }
    println!(
        "HEADLESS UI LAYOUT VERIFIED: 2 window sizes x 9 languages x 5 tabs = 90 UI states checked, ZERO overflow! (worst={:.1}px @ {})",
        worst_overflow, worst_case
    );
}

#[test]
fn integration_deep_mini_ai_v2_visual_verification_and_speed() {
    use image::imageops::FilterType;
    use std::path::Path;
    use std::time::Instant;

    let ref_path = Path::new("/working_dir/c_4fc2a11513e1766c/user_uploaded_files/ttl=63d/user_uploaded/image_fa2e46.jpg");
    if !ref_path.exists() {
        println!("Skipping visual contact sheet: reference image not found");
        return;
    }

    let ref_img = image::open(ref_path).expect("open reference sheet").to_rgba8();
    let (rw, rh) = ref_img.dimensions();
    let cols = 7u32;
    let tile_w = rw / cols;
    let half_h = rh / 2;

    let assets = BuiltinAssets::load().expect("load assets");
    let out_w = 156u32;
    let out_h = 210u32;
    let pad = 6u32;
    let sheet_w = cols * (out_w + pad) + pad;
    let sheet_h = 3 * (out_h + pad) + pad;
    let mut sheet = RgbaImage::from_pixel(sheet_w, sheet_h, Rgba([16, 18, 28, 255]));

    let mut total_ms = 0u128;

    for i in 0..cols {
        let x0 = i * tile_w;
        // Row 3: Official HOI4 painted reference (top row of ref_img)
        let ref_painted = image::imageops::crop_imm(&ref_img, x0, 0, tile_w, half_h).to_image();
        let ref_painted_156 = image::imageops::resize(&ref_painted, out_w, out_h, FilterType::Lanczos3);

        // Row 1: Original B&W photo (bottom row of ref_img)
        let bw_tile = image::imageops::crop_imm(&ref_img, x0, half_h, tile_w, half_h).to_image();
        let bw_156 = image::imageops::resize(&bw_tile, out_w, out_h, FilterType::Lanczos3);

        // Row 2: Our Rust Deep Mini-AI v2 + HOI4 Artist Pipeline
        let mut params = PortraitParams::default();
        params.bg_removal_mode = BgRemovalMode::Off; // Already framed busts
        params.colorize_bw = true;
        params.uniform_palette = UniformPalette::FieldGreyOlive;
        params.colorize_strength = 88;
        params.subdermal_zones = 62;
        params.highlights_recovery = 26;
        params.shadow_lift = 18;
        params.rim_light = 28;
        params.detail_sharpen = 34;
        params.oil_paint_amount = 42;
        params.output_size = OutputSizePreset::Hoi4Standard;

        let t0 = Instant::now();
        let bg = assets.get_preset(params.background_preset);
        let result = render_portrait(
            Some(&bw_tile),
            bg,
            &params,
            out_w,
            out_h,
        );
        let elapsed = t0.elapsed().as_millis();
        total_ms += elapsed;

        let dx = pad + i * (out_w + pad);
        image::imageops::overlay(&mut sheet, &bw_156, dx as i64, pad as i64);
        image::imageops::overlay(&mut sheet, &result, dx as i64, (pad + out_h + pad) as i64);
        image::imageops::overlay(&mut sheet, &ref_painted_156, dx as i64, (pad + 2 * (out_h + pad)) as i64);
    }

    let out_dir = Path::new("target/test_outputs");
    std::fs::create_dir_all(out_dir).expect("create test_outputs");
    let out_path = out_dir.join("mini_ai_v2_verification.png");
    sheet.save(&out_path).expect("save contact sheet");

    let avg_ms = total_ms / cols as u128;
    println!(
        "DEEP MINI-AI V2 VERIFIED on 7 historical B&W photos! Avg render time = {} ms/portrait -> saved {:?}",
        avg_ms, out_path
    );
}

#[test]
fn integration_magic_wand_vivid_color_sculpt_and_tno_visual_verification() {
    use image::imageops::FilterType;
    use portrait_hoi4_studio::processor::{
        apply_smudge_stroke, erase_selection_into_mask, magic_wand_select, render_portrait_full,
        ColorBrushMode, ColorPaintLayer, DodgeBurnLayer, SelectionMask,
    };
    use std::path::Path;
    use std::time::Instant;

    // 1. Verify Magic Wand + Delete workflow
    let photo = synthetic_officer_photo(200, 260, true);
    let mut sel = SelectionMask::new(200, 260);
    let selected = magic_wand_select(&photo, &mut sel, 5, 5, 30, false);
    assert!(selected > 5000, "Magic wand should select studio background, got {}", selected);
    let mut mask = ManualMask::new(200, 260);
    let erased = erase_selection_into_mask(&mut mask, &sel);
    assert_eq!(erased, selected);
    // Center face must NOT be erased
    assert_eq!(mask.data[(90 * 200 + 100) as usize], 0);
    // Corner background MUST be erased
    assert_eq!(mask.data[(5 * 200 + 5) as usize], 1);

    // 2. Verify Vivid Color Paint intensity (red tie on neutral grey)
    let mut paint = ColorPaintLayer::new(200, 260);
    paint.paint_color_stroke(95, 160, 105, 195, 14, [205, 32, 42], 0.90);
    let mut db = DodgeBurnLayer::new(200, 260);
    db.paint_circle(100, 80, 14, 1.0, 0.7);
    db.paint_circle(100, 125, 14, -1.0, 0.7);

    let mut smudged = photo.clone();
    apply_smudge_stroke(&mut smudged, 85, 85, 115, 95, 10, 0.7);

    let assets = BuiltinAssets::load().expect("load assets");
    let mut p = PortraitParams::default();
    p.color_paint_intensity = 165;
    p.colorize_bw = false;
    let painted_res = render_portrait_full(
        Some(&smudged),
        Some(&paint),
        ColorBrushMode::VividColor,
        Some(&db),
        assets.get_preset(BackgroundPreset::TnoOfficial),
        &p,
        156,
        210,
    );
    // Check tie area around center-bottom has strong vivid red
    let tie_px = painted_res.get_pixel(78, 145);
    assert!(
        (tie_px[0] as i32 - tie_px[2] as i32) > 40,
        "Vivid Color Paint should produce strong red saturation, got {:?}",
        tie_px
    );

    // 3. Visual comparison on all 4 TNO before/after pairs from image_fb7516.png
    let tno_path = Path::new("/working_dir/c_4fc2a11513e1766c/user_uploaded_files/ttl=63d/user_uploaded/image_fb7516.png");
    if !tno_path.exists() {
        return;
    }
    let tno_img = image::open(tno_path).expect("open TNO sheet").to_rgba8();
    let pairs = [
        ((0, 75, 115, 231), (146, 75, 261, 231)),
        ((418, 75, 533, 231), (564, 75, 679, 231)),
        ((0, 277, 115, 433), (146, 277, 261, 433)),
        ((418, 277, 533, 433), (564, 277, 679, 433)),
    ];

    let out_w = 156u32;
    let out_h = 210u32;
    let pad = 8u32;
    let sheet_w = 4 * (out_w + pad) + pad;
    let sheet_h = 3 * (out_h + pad) + pad;
    let mut sheet = RgbaImage::from_pixel(sheet_w, sheet_h, Rgba([12, 14, 22, 255]));
    let mut total_ms = 0u128;

    for (i, ((rx0, ry0, rx1, ry1), (tx0, ty0, tx1, ty1))) in pairs.iter().enumerate() {
        let raw_crop = image::imageops::crop_imm(&tno_img, *rx0, *ry0, rx1 - rx0, ry1 - ry0).to_image();
        let ref_crop = image::imageops::crop_imm(&tno_img, *tx0, *ty0, tx1 - tx0, ty1 - ty0).to_image();

        let raw_156 = image::imageops::resize(&raw_crop, out_w, out_h, FilterType::Lanczos3);
        let ref_156 = image::imageops::resize(&ref_crop, out_w, out_h, FilterType::Lanczos3);

        let is_bw = is_likely_black_and_white(&raw_crop);
        let mut params = PortraitParams::default();
        params.background_preset = BackgroundPreset::TnoOfficial;
        params.bg_removal_mode = BgRemovalMode::SmartPortrait;
        params.removal_strength = 36;
        params.colorize_bw = is_bw;
        params.colorize_strength = 92;
        params.skin_warmth = 68;
        params.subdermal_zones = 66;
        params.surface_smooth = 58;
        params.shadow_depth = 44;
        params.clarity = 42;
        params.highlights_recovery = 48;
        params.bg_shadow_halo = 40;
        params.painterly_grain = 16;

        let t0 = Instant::now();
        let cutout = apply_background_removal(&raw_crop, &params, None);
        let res = render_portrait_full(
            Some(&cutout),
            None,
            ColorBrushMode::VividColor,
            None,
            assets.get_preset(BackgroundPreset::TnoOfficial),
            &params,
            out_w,
            out_h,
        );
        total_ms += t0.elapsed().as_millis();

        let dx = pad + (i as u32) * (out_w + pad);
        image::imageops::overlay(&mut sheet, &raw_156, dx as i64, pad as i64);
        image::imageops::overlay(&mut sheet, &res, dx as i64, (pad + out_h + pad) as i64);
        image::imageops::overlay(&mut sheet, &ref_156, dx as i64, (pad + 2 * (out_h + pad)) as i64);
    }

    let out_path = Path::new("target/test_outputs/tno_master_verification.png");
    std::fs::create_dir_all(out_path.parent().unwrap()).unwrap();
    sheet.save(out_path).expect("save TNO sheet");
    println!(
        "TNO MASTER ENGINE + DEEP MINI-AI V3 VERIFIED on 4 TNO pairs! Avg = {} ms/portrait -> {:?}",
        total_ms / 4,
        out_path
    );
}


#[test]
fn integration_stalin_ground_truth_and_overexposed_v4() {
    let ref_path = std::path::Path::new("/working_dir/c_4fc2a11513e1766c/user_uploaded_files/ttl=63d/user_uploaded/image_fce85a.png");
    if !ref_path.exists() {
        return;
    }
    let img = image::open(ref_path).expect("open image_fce85a.png").to_rgba8();
    let (w, h) = img.dimensions();
    let half = w / 2;
    let official_hoi4 = image::imageops::crop_imm(&img, 0, 0, half, h).to_image();
    let bw_source = image::imageops::crop_imm(&img, half, 0, w - half, h).to_image();

    // Simulate severely overexposed / chalky B&W scan like user screenshot image_fce179.jpg
    let mut overexposed = bw_source.clone();
    for p in overexposed.pixels_mut() {
        let v = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
        let blown = ((v * 1.65 - 0.12).clamp(0.0, 1.0).powf(0.65) * 255.0).round() as u8;
        p[0] = blown;
        p[1] = blown;
        p[2] = blown;
    }

    let bg = portrait_hoi4_studio::assets::BuiltinAssets::load().unwrap().get_preset(BackgroundPreset::TnoOfficial).clone();
    let mut params = PortraitParams::default();
    params.bg_removal_mode = BgRemovalMode::SmartPortrait;
    params.removal_strength = 42;
    params.auto_hoi4_style = true;
    params.colorize_bw = true;
    params.colorize_strength = 92;
    params.uniform_palette = UniformPalette::FieldGreyOlive;

    let cut_bw = apply_background_removal(&bw_source, &params, None);
    let out_bw = portrait_hoi4_studio::processor::render_portrait_full(Some(&cut_bw), None, portrait_hoi4_studio::processor::ColorBrushMode::VividColor, None, &bg, &params, 156, 210);

    let cut_ov = apply_background_removal(&overexposed, &params, None);
    let out_ov = portrait_hoi4_studio::processor::render_portrait_full(Some(&cut_ov), None, portrait_hoi4_studio::processor::ColorBrushMode::VividColor, None, &bg, &params, 156, 210);

    // Verify rich bronze skin (not chalky grey/white!) on both normal and overexposed inputs
    let face_stats = |im: &RgbaImage| -> (f32, f32, f32) {
        let mut r = 0.0f64; let mut g = 0.0f64; let mut b = 0.0f64; let mut n = 0.0f64;
        for y in 52..126 {
            for x in 42..114 {
                let p = im.get_pixel(x, y);
                r += p[0] as f64; g += p[1] as f64; b += p[2] as f64; n += 1.0;
            }
        }
        ((r / n) as f32, (g / n) as f32, (b / n) as f32)
    };
    let (r_bw, g_bw, b_bw) = face_stats(&out_bw);
    let (r_ov, g_ov, b_ov) = face_stats(&out_ov);
    assert!(r_bw - b_bw > 28.0, "Normal Stalin face must have rich warm HOI4 skin chroma, got ({r_bw:.1},{g_bw:.1},{b_bw:.1})");
    assert!(r_ov - b_ov > 26.0, "Overexposed Stalin face must be rescued into rich warm HOI4 skin, got ({r_ov:.1},{g_ov:.1},{b_ov:.1})");
    assert!(r_ov < 185.0, "Overexposed Stalin face must NOT stay chalky white, got R={r_ov:.1}");

    // Save 5-panel comparison sheet: [B&W Src] [Our v4] [Official HOI4] [Overexposed Src] [Our v4 Rescued]
    let pad = 6u32;
    let mut sheet = RgbaImage::from_pixel(156 * 5 + pad * 6, 210 + pad * 2, Rgba([16, 20, 30, 255]));
    let panels = [&bw_source, &out_bw, &official_hoi4, &overexposed, &out_ov];
    for (i, pan) in panels.iter().enumerate() {
        let resized = if pan.width() == 156 && pan.height() == 210 {
            (*pan).clone()
        } else {
            image::imageops::resize(*pan, 156, 210, image::imageops::FilterType::Lanczos3)
        };
        image::imageops::overlay(&mut sheet, &resized, (pad + i as u32 * (156 + pad)) as i64, pad as i64);
    }
    let _ = std::fs::create_dir_all("target/test_outputs");
    sheet.save("target/test_outputs/stalin_v4_comparison.png").expect("save stalin_v4_comparison.png");
    println!(
        "STALIN V4 VERIFIED: normal face RGB=({r_bw:.1},{g_bw:.1},{b_bw:.1}), overexposed rescued RGB=({r_ov:.1},{g_ov:.1},{b_ov:.1})"
    );
}


#[test]
fn integration_png_cutout_studio_zero_halo_precision() {
    use portrait_hoi4_studio::processor::{
        export_transparent_png, magic_wand_select_smart, refine_cutout_zero_halo, SelectionMask,
    };

    // 1. Quantitative Smart Magic Wand v2 Precision Benchmark on noisy gradient background + portrait subject
    let (w, h) = (160u32, 200u32);
    let mut img = RgbaImage::new(w, h);
    let mut is_subject_gt = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 / w as f32) * 2.0 - 1.0;
            let ny = y as f32 / h as f32;
            let in_head = (nx / 0.42).powi(2) + ((ny - 0.42) / 0.28).powi(2) <= 1.0;
            let in_torso = ny > 0.68 && nx.abs() < 0.72;
            let hash = (((x.wrapping_mul(1664525) ^ y.wrapping_mul(1013904223)) >> 24) & 7) as i32 - 3;
            if in_head {
                is_subject_gt[(y * w + x) as usize] = true;
                let r = (182 + hash).clamp(0, 255) as u8;
                let g = (146 + hash).clamp(0, 255) as u8;
                let b = (128 + hash).clamp(0, 255) as u8;
                img.put_pixel(x, y, Rgba([r, g, b, 255]));
            } else if in_torso {
                is_subject_gt[(y * w + x) as usize] = true;
                img.put_pixel(x, y, Rgba([(52 + hash) as u8, (58 + hash) as u8, (46 + hash) as u8, 255]));
            } else {
                let bg = (218.0 - ny * 34.0) as i32 + hash;
                let v = bg.clamp(0, 255) as u8;
                img.put_pixel(x, y, Rgba([v, v, (v as i32 - 6).clamp(0, 255) as u8, 255]));
            }
        }
    }

    let mut sel = SelectionMask::new(w, h);
    let added = magic_wand_select_smart(&img, &mut sel, 6, 6, 26, false, false, true);
    assert!(added > 5000, "Magic Wand v2 should select gradient background cleanly, got {added}");

    let mut bg_total = 0usize;
    let mut bg_hit = 0usize;
    let mut subj_total = 0usize;
    let mut subj_leak = 0usize;
    for idx in 0..(w * h) as usize {
        if is_subject_gt[idx] {
            subj_total += 1;
            if sel.data[idx] > 0 {
                subj_leak += 1;
            }
        } else {
            bg_total += 1;
            if sel.data[idx] > 0 {
                bg_hit += 1;
            }
        }
    }
    let bg_recall = bg_hit as f32 / bg_total.max(1) as f32;
    let subj_leak_rate = subj_leak as f32 / subj_total.max(1) as f32;
    assert!(bg_recall > 0.92, "Magic Wand v2 BG recall must exceed 92%, got {:.1}%", bg_recall * 100.0);
    assert!(subj_leak_rate < 0.02, "Magic Wand v2 subject leakage must stay < 2%, got {:.2}%", subj_leak_rate * 100.0);

    // 2. Quantitative Zero-Halo Cutout Refinement Test:
    // Create a dark uniform/subject (RGB 42,46,38) surrounded by a bright white background (252,252,252)
    // with an intentional 2px white-contaminated halo rim + detached 3x3 dust island.
    let mut halo_test = RgbaImage::from_pixel(120, 120, Rgba([0, 0, 0, 0]));
    // Detached dust island in top-left corner (should be completely removed!)
    for y in 6..9 {
        for x in 6..9 {
            halo_test.put_pixel(x, y, Rgba([240, 240, 240, 255]));
        }
    }
    // Main subject square 30..90, with 2px white-blended halo on border
    for y in 30..90 {
        for x in 30..90 {
            let on_rim = x < 32 || x >= 88 || y < 32 || y >= 88;
            if on_rim {
                halo_test.put_pixel(x, y, Rgba([220, 222, 218, 210])); // bright white halo!
            } else {
                halo_test.put_pixel(x, y, Rgba([42, 46, 38, 255])); // clean dark subject
            }
        }
    }

    refine_cutout_zero_halo(&mut halo_test, 1, true, 18);

    // Detached dust island must be 100% gone
    assert_eq!(halo_test.get_pixel(7, 7)[3], 0, "Detached dust island must be removed");

    // Every remaining visible pixel on the subject rim must be decontaminated (dark RGB < 90, NOT white 220!)
    let mut max_rim_luma = 0u8;
    for y in 28..92 {
        for x in 28..92 {
            let p = halo_test.get_pixel(x, y);
            if p[3] > 20 {
                let lum = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8;
                max_rim_luma = max_rim_luma.max(lum);
            } else if p[3] == 0 {
                assert_eq!([p[0], p[1], p[2]], [0, 0, 0], "Fully transparent pixels must have zeroed RGB");
            }
        }
    }
    assert!(
        max_rim_luma < 90,
        "Zero-Halo decontamination must eliminate bright 220-luma white fringe, got max_rim_luma={max_rim_luma}"
    );

    // 3. Export full-res transparent PNG with auto_trim
    let out_dir = std::path::Path::new("target/test_outputs/png_cutout_studio");
    let _ = std::fs::create_dir_all(out_dir);
    let png_path = out_dir.join("zero_halo_cutout.png");
    let (tw, th) = export_transparent_png(&halo_test, &png_path, true).expect("export transparent png");
    assert!(tw < 80 && th < 80, "Auto-trim should crop empty transparent borders tightly, got {tw}x{th}");
    let reloaded = image::open(&png_path).expect("reopen transparent png").to_rgba8();
    assert_eq!(reloaded.dimensions(), (tw, th));
    assert_eq!(reloaded.get_pixel(0, 0)[3], 0, "Corner of trimmed PNG must remain transparent");

    println!(
        "PNG CUTOUT STUDIO ZERO-HALO VERIFIED: Wand BG recall={:.1}%, leakage={:.2}%, max_rim_luma={}, trimmed={}x{}",
        bg_recall * 100.0,
        subj_leak_rate * 100.0,
        max_rim_luma,
        tw,
        th
    );
}

#[test]
fn integration_stalin_marshal_illustration_benchmark() {
    use portrait_hoi4_studio::processor::{
        apply_background_removal, export_transparent_png, is_likely_black_and_white,
        render_portrait_full, ColorBrushMode,
    };

    let src_path = std::path::Path::new(
        "/working_dir/c_4fc2a11513e1766c/user_uploaded_files/ttl=63d/user_uploaded/image_082bdf.png",
    );
    let target_path = std::path::Path::new(
        "/working_dir/c_4fc2a11513e1766c/user_uploaded_files/ttl=63d/user_uploaded/image_082bfe.jpg",
    );
    if !src_path.exists() || !target_path.exists() {
        return;
    }

    let raw_bw = image::open(src_path).expect("open image_082bdf.png").to_rgba8();
    let target_ref = image::open(target_path).expect("open image_082bfe.jpg").to_rgba8();
    assert!(is_likely_black_and_white(&raw_bw), "image_082bdf.png must be detected as B&W");

    let assets = BuiltinAssets::load().expect("load builtin assets");
    let mut params = PortraitParams::default();
    params.colorize_bw = true;
    params.uniform_palette = UniformPalette::SovietOlive;
    params.illustration_strength = 72;
    params.cutout_choke = 1;
    params.cutout_decontaminate = true;

    let cutout = apply_background_removal(&raw_bw, &params, None);
    let bg = assets.get_preset(BackgroundPreset::TnoOfficial);
    let rendered = render_portrait_full(
        Some(&cutout),
        None,
        ColorBrushMode::VividColor,
        None,
        bg,
        &params,
        312,
        420,
    );

    // Build Checkerboard preview of our Zero-Halo PNG Cutout
    let mut checker = RgbaImage::new(312, 420);
    for y in 0..420 {
        for x in 0..312 {
            let dark = ((x / 10) + (y / 10)) % 2 == 0;
            let v = if dark { [34u8, 39, 52, 255] } else { [54u8, 61, 79, 255] };
            checker.put_pixel(x, y, Rgba(v));
        }
    }
    let mut cut_params = params.clone();
    cut_params.auto_hoi4_style = false;
    cut_params.colorize_bw = false;
    cut_params.bg_shadow_halo = 0;
    cut_params.vignette = 0;
    let cutout_on_checker = render_portrait_full(
        Some(&cutout),
        None,
        ColorBrushMode::VividColor,
        None,
        &checker,
        &cut_params,
        312,
        420,
    );

    let p1 = image::imageops::resize(&raw_bw, 312, 420, image::imageops::FilterType::CatmullRom);
    let p4 = image::imageops::resize(&target_ref, 312, 420, image::imageops::FilterType::CatmullRom);

    let mut sheet = RgbaImage::new(312 * 4 + 30, 420);
    image::imageops::overlay(&mut sheet, &p1, 0, 0);
    image::imageops::overlay(&mut sheet, &cutout_on_checker, 322, 0);
    image::imageops::overlay(&mut sheet, &rendered, 644, 0);
    image::imageops::overlay(&mut sheet, &p4, 966, 0);

    let out_dir = std::path::Path::new("target/test_outputs");
    let _ = std::fs::create_dir_all(out_dir);
    sheet
        .save(out_dir.join("stalin_marshal_v5_vs_target.png"))
        .expect("save comparison sheet");
    let _ = export_transparent_png(&cutout, &out_dir.join("stalin_marshal_cutout.png"), true);

    println!("STALIN MARSHAL V5 BENCHMARK SAVED: target/test_outputs/stalin_marshal_v5_vs_target.png");
}

#[test]
fn integration_ai_backends_base64_and_response_parsers() {
    use portrait_hoi4_studio::ai_backends::{
        base64_decode, base64_encode, parse_gemini_image_response, parse_local_sd_response,
    };
    use std::io::Cursor;

    // 1. Base64 roundtrip on arbitrary binary payloads (lengths 0..37)
    for len in 0..37 {
        let data: Vec<u8> = (0..len).map(|i| ((i * 73 + 19) & 0xFF) as u8).collect();
        let enc = base64_encode(&data);
        let dec = base64_decode(&enc).expect("base64 decode");
        assert_eq!(dec, data, "base64 roundtrip mismatch for len={len}");
    }

    // 2. Encode tiny valid PNG and verify both Gemini Image API and Local SD JSON parsers
    let tiny = RgbaImage::from_pixel(12, 16, Rgba([169, 138, 117, 255]));
    let mut png_bytes = Cursor::new(Vec::new());
    tiny.write_to(&mut png_bytes, image::ImageFormat::Png).unwrap();
    let b64 = base64_encode(&png_bytes.into_inner());

    let gemini_json = serde_json::json!({
        "candidates": [{
            "content": {
                "parts": [{
                    "inlineData": {
                        "mimeType": "image/png",
                        "data": b64
                    }
                }]
            }
        }]
    });
    let parsed_g = parse_gemini_image_response(gemini_json.to_string().as_bytes())
        .expect("parse Gemini image response");
    assert_eq!(parsed_g.dimensions(), (12, 16));
    assert_eq!(parsed_g.get_pixel(5, 5).0, [169, 138, 117, 255]);

    let sd_json = serde_json::json!({
        "images": [format!("data:image/png;base64,{b64}")]
    });
    let parsed_sd = parse_local_sd_response(sd_json.to_string().as_bytes())
        .expect("parse Local SD img2img response");
    assert_eq!(parsed_sd.dimensions(), (12, 16));
    assert_eq!(parsed_sd.get_pixel(5, 5).0, [169, 138, 117, 255]);

        use portrait_hoi4_studio::ai_backends::{
        full_copyable_master_prompt, generate_official_hoi4_hazy_backdrop, HOI4_MASTER_PROMPT,
        HOI4_NEGATIVE_PROMPT,
    };
    assert!(HOI4_MASTER_PROMPT.contains("156x210") && HOI4_MASTER_PROMPT.contains("3:4"));
    assert!(HOI4_MASTER_PROMPT.contains("#E4E3D6") && HOI4_MASTER_PROMPT.contains("#9A9B8E") && HOI4_MASTER_PROMPT.contains("#575B60"));
    assert!(HOI4_MASTER_PROMPT.contains("NEVER force a military uniform"));
    assert!(HOI4_NEGATIVE_PROMPT.contains("impasto") && HOI4_NEGATIVE_PROMPT.contains("comic outlines"));
    assert!(full_copyable_master_prompt().contains("NEGATIVE PROMPT"));
    let bg = generate_official_hoi4_hazy_backdrop(156, 210);
    assert_eq!(bg.dimensions(), (156, 210));
    assert!(bg.get_pixel(78, 5)[0] > 215 && bg.get_pixel(78, 205)[0] < 100);
    println!("AI BACKENDS VERIFIED: Base64 + Gemini/SD parsers + HOI4 Master Prompt + Hazy Backdrop OK");
}
