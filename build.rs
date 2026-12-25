use std::{env, fs, io, path::Path};

fn put16(out: &mut Vec<u8>, n: u16) {
    out.extend_from_slice(&n.to_le_bytes());
}
fn put32(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

// Windows RC expects conventional icon DIBs. Generate them from the same
// PNG artwork used by the GUI, rather than trusting a prebuilt ICO file.
fn make_icon(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let source = image::load_from_memory_with_format(
        include_bytes!("assets/app-icon.png"), image::ImageFormat::Png,
    )?.to_rgba8();
    let sizes = [16u32, 32, 48, 64, 128, 256];
    let mut directory = Vec::new();
    let mut images = Vec::new();
    put16(&mut directory, 0);
    put16(&mut directory, 1);
    put16(&mut directory, sizes.len() as u16);
    let mut offset = 6 + 16 * sizes.len() as u32;
    for size in sizes {
        let rgba = image::imageops::resize(
            &source, size, size, image::imageops::FilterType::Lanczos3,
        );
        let stride = size.div_ceil(32) * 4;
        let mut dib = Vec::new();
        // BITMAPINFOHEADER: height includes both XOR and AND planes.
        put32(&mut dib, 40);
        put32(&mut dib, size);
        put32(&mut dib, size * 2);
        put16(&mut dib, 1);
        put16(&mut dib, 32);
        put32(&mut dib, 0); // BI_RGB
        put32(&mut dib, size * size * 4);
        for _ in 0..4 { put32(&mut dib, 0); }
        // Bottom-up BGRA pixels, followed by a DWORD-aligned AND mask.
        for y in (0..size).rev() {
            for x in 0..size {
                let p = rgba.get_pixel(x, y).0;
                dib.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        for y in (0..size).rev() {
            let mut row = vec![0u8; stride as usize];
            for x in 0..size {
                if rgba.get_pixel(x, y).0[3] == 0 {
                    row[(x / 8) as usize] |= 0x80 >> (x % 8);
                }
            }
            dib.extend_from_slice(&row);
        }
        directory.extend_from_slice(&[size as u8, size as u8, 0, 0]);
        put16(&mut directory, 1);
        put16(&mut directory, 32);
        put32(&mut directory, dib.len() as u32);
        put32(&mut directory, offset);
        offset += dib.len() as u32;
        images.extend_from_slice(&dib);
    }
    directory.extend_from_slice(&images);
    fs::write(path, directory)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=assets/app-icon.png");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_NAME");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_TYPE");
    if env::var("GITHUB_REF_TYPE").as_deref()==Ok("tag") {
        if let Ok(tag)=env::var("GITHUB_REF_NAME") {
            println!("cargo:rustc-env=BEPIS_RELEASE_TAG={tag}");
        }
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    let out = std::path::PathBuf::from(env::var_os("OUT_DIR")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "OUT_DIR missing"))?);
    let icon = out.join("app-generated.ico");
    make_icon(&icon).map_err(|e| io::Error::other(format!("Generate Windows icon: {e}")))?;
    let mut res = winres::WindowsResource::new();
    res.set_icon(icon.to_str().ok_or_else(|| io::Error::other("Invalid icon path"))?);
    res.set("FileDescription", "BepisDB Downloader V2");
    res.set("ProductName", "BepisDB Downloader");
    res.compile().map_err(|e| io::Error::other(format!("Compile Windows resources: {e}")))?;
    Ok(())
}
