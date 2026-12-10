use image::RgbaImage;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

/// Writes an uncompressed 32-bit BGRA (A8R8G8B8) DirectDraw Surface (.dds) file,
/// directly compatible with Hearts of Iron IV (Clausewitz Engine).
pub fn save_dds_bgra8(img: &RgbaImage, path: &Path) -> io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);

    let width = img.width();
    let height = img.height();
    let pitch = width * 4;

    // Magic "DDS "
    w.write_all(b"DDS ")?;

    // DDS_HEADER (124 bytes)
    let dw_size: u32 = 124;
    // DDSD_CAPS | DDSD_HEIGHT | DDSD_WIDTH | DDSD_PITCH | DDSD_PIXELFORMAT
    let dw_flags: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x1000;
    let dw_depth: u32 = 0;
    let dw_mip_map_count: u32 = 1;

    w.write_all(&dw_size.to_le_bytes())?;
    w.write_all(&dw_flags.to_le_bytes())?;
    w.write_all(&height.to_le_bytes())?;
    w.write_all(&width.to_le_bytes())?;
    w.write_all(&pitch.to_le_bytes())?;
    w.write_all(&dw_depth.to_le_bytes())?;
    w.write_all(&dw_mip_map_count.to_le_bytes())?;

    // dwReserved1[11]
    for _ in 0..11 {
        w.write_all(&0u32.to_le_bytes())?;
    }

    // DDS_PIXELFORMAT (32 bytes)
    let pf_size: u32 = 32;
    // DDPF_ALPHAPIXELS | DDPF_RGB
    let pf_flags: u32 = 0x1 | 0x40;
    let pf_four_cc: u32 = 0;
    let pf_rgb_bit_count: u32 = 32;
    let pf_r_mask: u32 = 0x00FF_0000;
    let pf_g_mask: u32 = 0x0000_FF00;
    let pf_b_mask: u32 = 0x0000_00FF;
    let pf_a_mask: u32 = 0xFF00_0000;

    w.write_all(&pf_size.to_le_bytes())?;
    w.write_all(&pf_flags.to_le_bytes())?;
    w.write_all(&pf_four_cc.to_le_bytes())?;
    w.write_all(&pf_rgb_bit_count.to_le_bytes())?;
    w.write_all(&pf_r_mask.to_le_bytes())?;
    w.write_all(&pf_g_mask.to_le_bytes())?;
    w.write_all(&pf_b_mask.to_le_bytes())?;
    w.write_all(&pf_a_mask.to_le_bytes())?;

    // DDSCAPS_TEXTURE
    let dw_caps: u32 = 0x1000;
    w.write_all(&dw_caps.to_le_bytes())?;
    w.write_all(&0u32.to_le_bytes())?; // dwCaps2
    w.write_all(&0u32.to_le_bytes())?; // dwCaps3
    w.write_all(&0u32.to_le_bytes())?; // dwCaps4
    w.write_all(&0u32.to_le_bytes())?; // dwReserved2

    // Pixel data in BGRA order
    let mut row_buf = Vec::with_capacity((width * 4) as usize);
    for y in 0..height {
        row_buf.clear();
        for x in 0..width {
            let p = img.get_pixel(x, y);
            row_buf.push(p[2]); // B
            row_buf.push(p[1]); // G
            row_buf.push(p[0]); // R
            row_buf.push(p[3]); // A
        }
        w.write_all(&row_buf)?;
    }

    w.flush()?;
    Ok(())
}
