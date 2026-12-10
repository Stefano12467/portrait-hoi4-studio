use image::RgbaImage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Supported Real Generative AI Portrait Engines (Open Source & Steam Workshop Ready).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiPortraitProvider {
    /// Built-in instant HOI4 engine (works out-of-the-box without API key or GPU).
    BuiltInInstant,
    /// Google Gemini API (Nano Banana / gemini-2.5-flash-image) — real hand-painted HOI4 repaint.
    GeminiImage,
    /// Local Stable Diffusion WebUI (Automatic1111 / Forge img2img) — 100% free on user's GPU.
    LocalStableDiffusion,
}

impl Default for AiPortraitProvider {
    fn default() -> Self {
        Self::GeminiImage
    }
}

impl AiPortraitProvider {
    pub const ALL: [AiPortraitProvider; 3] = [
        AiPortraitProvider::GeminiImage,
        AiPortraitProvider::LocalStableDiffusion,
        AiPortraitProvider::BuiltInInstant,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AiPortraitProvider::GeminiImage => "Gemini Image API (Nano Banana)",
            AiPortraitProvider::LocalStableDiffusion => "IA Local GPU (Forge / A1111)",
            AiPortraitProvider::BuiltInInstant => "Motor Integrado Rápido (Sin API)",
        }
    }
}

/// Persistent user configuration saved next to the executable (never committed to Git).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiBackendConfig {
    pub provider: AiPortraitProvider,
    pub gemini_api_key: String,
    pub gemini_model: String,
    pub local_sd_url: String,
    pub local_sd_lora: String,
    pub local_sd_denoising: f32,
    pub local_rembg_url: String,
}

impl Default for AiBackendConfig {
    fn default() -> Self {
        Self {
            provider: AiPortraitProvider::GeminiImage,
            gemini_api_key: String::new(),
            gemini_model: "gemini-2.5-flash-image".to_string(),
            local_sd_url: "http://127.0.0.1:7860".to_string(),
            local_sd_lora: String::new(),
            local_sd_denoising: 0.45,
            local_rembg_url: "http://127.0.0.1:5100".to_string(),
        }
    }
}

impl AiBackendConfig {
    pub fn config_path() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                return dir.join("portrait_hoi4_studio_config.json");
            }
        }
        PathBuf::from("portrait_hoi4_studio_config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(txt) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<Self>(&txt) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Error serializando configuración IA: {e}"))?;
        std::fs::write(&path, json)
            .map_err(|e| format!("Error guardando configuración IA: {e}"))?;
        Ok(())
    }
}

/// Master-calibrated Hearts of Iron IV Vanilla Portrait Prompt (sourced from verified HOI4 style guidelines).
/// Enforces strict 156x210 (3:4) framing, exact hazy gradient backdrop (#E4E3D6 -> #9A9B8E -> #575B60),
/// matte GREYCstoration-style hand-colorized paint-over smoothness, and zero wasted API generations.
pub const HOI4_MASTER_PROMPT: &str = "\
Restyle the person in Image 1 into an authentic Hearts of Iron IV (HOI4) vanilla leader portrait: \
a soft, hand-colorized matte digital paint-over of a 1930s-1940s vintage studio photograph, \
strictly framed in the vertical 156x210 px portrait format (3:4 vertical aspect ratio), \
explicitly overriding the aspect ratio of wider or square input photographs.\n\
\n\
STRICT RULES (DO):\n\
- BACKGROUND: Place the subject directly in front of the official hazy vertical gradient backdrop shown in Image 2 \
(pale creamy off-white #E4E3D6 at the top behind the head, transitioning softly through muted warm grey #9A9B8E \
in the middle to dark slate-grey #575B60 at the bottom), with soft, slightly feathered outer edges along the hair \
and silhouette so the subject melts naturally into the hazy background without a harsh cutout edge.\n\
- FRAMING: Crop tightly around the head and upper collar within the vertical 156x210 (3:4) frame with modest breathing \
room above the top of the head, showing only the head, neck, collar, tie or lapels, and the very top slope of the shoulders.\n\
- IDENTITY & ATTIRE: Preserve 100% of the subject's authentic photographic likeness, facial proportions, age, expression, \
glasses, hair, and original attire (whether civilian suit and tie or military uniform — NEVER force a military uniform \
if the subject wears civilian clothing).\n\
- RENDERING: Soft, slightly diffused matte photo-paint-over smoothness (like a hand-colorized vintage B&W photograph \
gently smoothed with GREYCstoration / soft airbrush): velvety smoothed skin transitions, understated low-to-medium \
contrast vintage studio shading under the eyes, nose, and jaw, soft natural highlights, and subtle realistic eyes and hair.\n\
- PALETTE: Desaturated vintage historical colorization with muted rosy-taupe / warm-brownish skin tones, natural muted \
lips, and subdued period fabric colors (such as muted olive #383B32 for military uniforms).\n\
\n\
STRICT EXCLUSIONS (DO NOT):\n\
- Never output horizontal, square, or wide aspect ratios.\n\
- Avoid hyper-sharp modern AI digital-illustration detailing, overly chiseled wrinkles, harsh dramatic chiaroscuro \
contrast, visible impasto oil brushstrokes, heavy canvas grain, glossy 3D shading, or comic outlines.\n\
- Avoid wide chest/torso crops, harsh hard-edged background cutouts, or dark blue/olive painterly backgrounds.\n\
- Never add UI frames, borders, arrows, white margins, multi-panel layouts, watermarks, or text overlays.";

/// Calibrated Negative Prompt for Stable Diffusion / Forge / ComfyUI / Flux / external generators.
pub const HOI4_NEGATIVE_PROMPT: &str = "\
horizontal aspect ratio, square aspect ratio, wide chest crop, full body, \
hyper-sharp modern AI detailing, overly chiseled wrinkles, harsh dramatic chiaroscuro contrast, \
visible impasto oil brushstrokes, heavy canvas grain, glossy 3D render, plastic skin, comic outlines, anime, cartoon, \
harsh cutout edge, white halo, dark blue background, busy background, crowd, \
UI frame, border, arrows, white margins, multi-panel layout, split screen, text, watermark, monochrome, grayscale";

/// Generates the exact official hazy vertical gradient HOI4 backdrop
/// (#E4E3D6 top -> #9A9B8E middle -> #575B60 bottom) at 312x420 (3:4) to send as Image 2 reference.
pub fn generate_official_hoi4_hazy_backdrop(w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    let top = [228.0f32, 227.0, 214.0]; // #E4E3D6 Cream Haze Top
    let mid = [154.0f32, 155.0, 142.0]; // #9A9B8E Warm Grey Midtone
    let bot = [87.0f32, 91.0, 96.0];    // #575B60 Slate Haze Bottom
    let hf = (h.saturating_sub(1)).max(1) as f32;
    let wf = (w.saturating_sub(1)).max(1) as f32;
    for y in 0..h {
        let ny = y as f32 / hf;
        let (r0, g0, b0) = if ny < 0.52 {
            let t = ny / 0.52;
            let st = t * t * (3.0 - 2.0 * t);
            (
                top[0] + (mid[0] - top[0]) * st,
                top[1] + (mid[1] - top[1]) * st,
                top[2] + (mid[2] - top[2]) * st,
            )
        } else {
            let t = (ny - 0.52) / 0.48;
            let st = t * t * (3.0 - 2.0 * t);
            (
                mid[0] + (bot[0] - mid[0]) * st,
                mid[1] + (bot[1] - mid[1]) * st,
                mid[2] + (bot[2] - mid[2]) * st,
            )
        };
        for x in 0..w {
            let nx = (x as f32 / wf) * 2.0 - 1.0;
            // Subtle soft studio haze vignette at outer edges
            let vig = 1.0 - (nx * nx * 0.045 + ny * 0.02);
            img.put_pixel(
                x,
                y,
                image::Rgba([
                    (r0 * vig).clamp(0.0, 255.0).round() as u8,
                    (g0 * vig).clamp(0.0, 255.0).round() as u8,
                    (b0 * vig).clamp(0.0, 255.0).round() as u8,
                    255,
                ]),
            );
        }
    }
    img
}

/// Returns the full ready-to-paste Master Prompt + Negative Prompt bundle for ANY external AI generator.
pub fn full_copyable_master_prompt() -> String {
    format!(
        "=== PROMPT (HOI4 VANILLA PORTRAIT 156x210 / 3:4) ===\n{}\n\n=== NEGATIVE PROMPT ===\n{}",
        HOI4_MASTER_PROMPT, HOI4_NEGATIVE_PROMPT
    )
}

// ---- Zero-dependency standard Base64 encoder/decoder ----

const B64_ENC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ENC[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ENC[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < input.len() {
            out.push(B64_ENC[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(B64_ENC[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut table = [255u8; 256];
    for (idx, &ch) in B64_ENC.iter().enumerate() {
        table[ch as usize] = idx as u8;
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.len() % 4 != 0 {
        return Err("Base64 inválido (longitud no múltiplo de 4).".to_string());
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    let mut i = 0;
    while i < clean.len() {
        let c0 = clean[i];
        let c1 = clean[i + 1];
        let c2 = clean[i + 2];
        let c3 = clean[i + 3];
        let v0 = table[c0 as usize];
        let v1 = table[c1 as usize];
        if v0 == 255 || v1 == 255 {
            return Err("Carácter Base64 inválido.".to_string());
        }
        out.push((v0 << 2) | (v1 >> 4));
        if c2 != b'=' {
            let v2 = table[c2 as usize];
            if v2 == 255 {
                return Err("Carácter Base64 inválido.".to_string());
            }
            out.push((v1 << 4) | (v2 >> 2));
            if c3 != b'=' {
                let v3 = table[c3 as usize];
                if v3 == 255 {
                    return Err("Carácter Base64 inválido.".to_string());
                }
                out.push((v2 << 6) | v3);
            }
        }
        i += 4;
    }
    Ok(out)
}

fn encode_png_base64(img: &RgbaImage) -> Result<String, String> {
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| format!("Error codificando PNG: {e}"))?;
    Ok(base64_encode(&buf.into_inner()))
}

fn curl_post_json(url: &str, payload: &Value, timeout_secs: u32) -> Result<Vec<u8>, String> {
    let tmp_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let req_path = std::env::temp_dir().join(format!("hoi4_ai_req_{tmp_id}.json"));
    let body_bytes = serde_json::to_vec(payload)
        .map_err(|e| format!("Error serializando JSON: {e}"))?;
    std::fs::write(&req_path, &body_bytes)
        .map_err(|e| format!("Error creando archivo temporal HTTP: {e}"))?;

    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let data_arg = format!("@{}", req_path.display());
    let output = Command::new(curl_bin)
        .args([
            "-sS",
            "--max-time",
            &timeout_secs.to_string(),
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            &data_arg,
            url,
        ])
        .output();

    let _ = std::fs::remove_file(&req_path);

    let output = output.map_err(|e| {
        format!("No se pudo ejecutar `{curl_bin}`: {e}. Verifica que curl esté disponible en tu sistema.")
    })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Error de conexión HTTP: {}", err.trim()));
    }
    Ok(output.stdout)
}

/// Calls Google Gemini Image API (Nano Banana / `gemini-2.5-flash-image`) to repaint `subject`
/// into an authentic Hearts of Iron IV digital oil-painted portrait.
pub fn run_gemini_hoi4_transform(
    subject: &RgbaImage,
    api_key: &str,
    model: &str,
    extra_instructions: &str,
) -> Result<RgbaImage, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Falta tu API Key de Google Gemini (consíguela gratis en aistudio.google.com).".to_string());
    }
    let model_name = if model.trim().is_empty() {
        "gemini-2.5-flash-image"
    } else {
        model.trim()
    };

    // Resize to clean max 768px for fast upload while preserving full facial sharpness
    let (w, h) = subject.dimensions();
    let prep = if w.max(h) > 768 {
        let scale = 768.0 / w.max(h) as f32;
        let nw = (w as f32 * scale).round().max(64.0) as u32;
        let nh = (h as f32 * scale).round().max(64.0) as u32;
        image::imageops::resize(subject, nw, nh, image::imageops::FilterType::CatmullRom)
    } else {
        subject.clone()
    };
    let b64_img = encode_png_base64(&prep)?;
    let backdrop = generate_official_hoi4_hazy_backdrop(312, 420);
    let b64_bg = encode_png_base64(&backdrop)?;

    let prompt = if extra_instructions.trim().is_empty() {
        HOI4_MASTER_PROMPT.to_string()
    } else {
        format!("{HOI4_MASTER_PROMPT}\nAdditional user detail: {}", extra_instructions.trim())
    };

    let payload = serde_json::json!({
        "contents": [{
            "parts": [
                { "text": prompt },
                {
                    "inline_data": {
                        "mime_type": "image/png",
                        "data": b64_img
                    }
                },
                {
                    "inline_data": {
                        "mime_type": "image/png",
                        "data": b64_bg
                    }
                }
            ]
        }],
        "generationConfig": {
            "responseModalities": ["IMAGE", "TEXT"],
            "imageConfig": {
                "aspectRatio": "3:4"
            }
        }
    });

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model_name}:generateContent?key={key}"
    );
    let resp_bytes = curl_post_json(&url, &payload, 90)?;
    parse_gemini_image_response(&resp_bytes)
}

/// Parses a Gemini `generateContent` JSON response and extracts the returned image.
pub fn parse_gemini_image_response(resp_bytes: &[u8]) -> Result<RgbaImage, String> {
    let v: Value = serde_json::from_slice(resp_bytes)
        .map_err(|e| format!("Respuesta JSON inválida de Gemini: {e}"))?;

    if let Some(err_msg) = v.pointer("/error/message").and_then(|m| m.as_str()) {
        return Err(format!("Gemini API error: {err_msg}"));
    }

    if let Some(parts) = v.pointer("/candidates/0/content/parts").and_then(|p| p.as_array()) {
        for part in parts {
            let b64 = part
                .pointer("/inlineData/data")
                .or_else(|| part.pointer("/inline_data/data"))
                .and_then(|d| d.as_str());
            if let Some(data_str) = b64 {
                let raw = base64_decode(data_str)?;
                let img = image::load_from_memory(&raw)
                    .map_err(|e| format!("No se pudo decodificar la imagen de Gemini: {e}"))?
                    .to_rgba8();
                return Ok(img);
            }
        }
    }

    Err("Gemini no devolvió ninguna imagen en la respuesta (verifica el modelo seleccionado).".to_string())
}

/// Calls a local Stable Diffusion WebUI (Automatic1111 / Forge `/sdapi/v1/img2img`) server
/// for 100% free GPU-accelerated HOI4 portrait repainting.
pub fn run_local_sd_hoi4_transform(
    subject: &RgbaImage,
    base_url: &str,
    lora_tag: &str,
    denoising: f32,
) -> Result<RgbaImage, String> {
    let url = format!("{}/sdapi/v1/img2img", base_url.trim_end_matches('/'));
    let prep = image::imageops::resize(subject, 512, 688, image::imageops::FilterType::CatmullRom);
    let b64_img = encode_png_base64(&prep)?;

    let prompt = if lora_tag.trim().is_empty() {
        format!("hoi4 portrait, digital oil painting, {HOI4_MASTER_PROMPT}")
    } else {
        format!("{} hoi4 portrait, digital oil painting, {HOI4_MASTER_PROMPT}", lora_tag.trim())
    };

    let payload = serde_json::json!({
        "init_images": [b64_img],
        "prompt": prompt,
        "negative_prompt": HOI4_NEGATIVE_PROMPT,
        "denoising_strength": denoising.clamp(0.15, 0.78),
        "steps": 26,
        "cfg_scale": 6.5,
        "width": 512,
        "height": 688,
        "sampler_name": "DPM++ 2M Karras"
    });

    let resp_bytes = curl_post_json(&url, &payload, 120)?;
    parse_local_sd_response(&resp_bytes)
}

pub fn parse_local_sd_response(resp_bytes: &[u8]) -> Result<RgbaImage, String> {
    let v: Value = serde_json::from_slice(resp_bytes)
        .map_err(|e| format!("Respuesta inválida de Stable Diffusion local: {e}"))?;
    if let Some(detail) = v.get("detail").and_then(|d| d.as_str()) {
        return Err(format!("Stable Diffusion local error: {detail}"));
    }
    if let Some(b64) = v.pointer("/images/0").and_then(|s| s.as_str()) {
        let clean = b64.split(',').last().unwrap_or(b64);
        let raw = base64_decode(clean)?;
        let img = image::load_from_memory(&raw)
            .map_err(|e| format!("Error decodificando imagen de SD local: {e}"))?
            .to_rgba8();
        return Ok(img);
    }
    Err("No se recibió imagen de Stable Diffusion local. Verifica que esté iniciado con `--api`.".to_string())
}

/// Calls an optional local neural background removal server (`rembg s` / BiRefNet at `/api/remove`)
/// to produce studio-grade transparent PNG cutouts on complex crowd/street backgrounds.
pub fn run_local_rembg_cutout(subject: &RgbaImage, base_url: &str) -> Result<RgbaImage, String> {
    let tmp_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let in_path = std::env::temp_dir().join(format!("hoi4_rembg_in_{tmp_id}.png"));
    subject
        .save_with_format(&in_path, image::ImageFormat::Png)
        .map_err(|e| format!("Error preparando imagen para rembg: {e}"))?;

    let url = format!("{}/api/remove", base_url.trim_end_matches('/'));
    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let file_arg = format!("file=@{}", in_path.display());

    let output = Command::new(curl_bin)
        .args(["-sS", "--max-time", "60", "-X", "POST", "-F", &file_arg, &url])
        .output();

    let _ = std::fs::remove_file(&in_path);

    let output = output.map_err(|e| format!("Error ejecutando `{curl_bin}`: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("No se pudo conectar a rembg local ({url}): {}", err.trim()));
    }
    image::load_from_memory(&output.stdout)
        .map(|im| im.to_rgba8())
        .map_err(|e| format!("rembg no devolvió un PNG válido ({e}). Inicia `rembg s --port 5100`."))
}

/// Helper to test whether a file path exists and is readable.
pub fn _check_file(p: &Path) -> bool {
    p.is_file()
}
