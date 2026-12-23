//! Emit a multiresolution Windows icon from the product's vector mark.
//! Build dependencies are limited to Rust std and the Windows SDK resource compiler.
#[path = "../src/ui/mark.rs"]
mod mark;
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::Command,
};

const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 128];
const ICO_HEADER: u32 = 6;
const DIRECTORY_RECORD: u32 = 16;
const INFO_HEADER: u32 = 40;
const PIXEL_BITS: u16 = 32;
const PIXEL_BYTES: u32 = 4;
const MASK_ALIGNMENT: u32 = 32;
const HEIGHT_WITH_MASK: u32 = 2;
const SAMPLES: u32 = 4;
const CHANNELS: usize = 4;
const TRANSPARENT: [u32; CHANNELS] = [0; CHANNELS];
const OPAQUE: u32 = 255;
const CENTER: f32 = 0.5;
const RADIUS: f32 = 0.232;
const INSET_X: f32 = 0.158;
const INSET_Y: f32 = 0.191;
const MARK_SCALE: f32 = 0.655;
const STEM: [u32; CHANNELS] = [255, 255, 255, OPAQUE];
const TOP: [u32; CHANNELS] = [255, 241, 229, OPAQUE];
const BOTTOM: [u32; CHANNELS] = [255, 199, 156, OPAQUE];
const CORNFLOWER: [f32; 3] = [255., 121., 86.];
const INDIGO: [f32; 3] = [199., 57., 34.];

fn inside(points: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut parity = false;
    let mut previous = points[points.len() - 1];
    for &(cx, cy) in points {
        let (px, py) = previous;
        if (cy > y) != (py > y) && x < (px - cx) * (y - cy) / (py - cy) + cx {
            parity = !parity;
        }
        previous = (cx, cy);
    }
    parity
}

fn pixel(x: f32, y: f32) -> [u32; CHANNELS] {
    let dx = (x - CENTER).abs() - (CENTER - RADIUS);
    let dy = (y - CENTER).abs() - (CENTER - RADIUS);
    if dx.max(0.).hypot(dy.max(0.)) > RADIUS {
        return TRANSPARENT;
    }
    let u = (x - INSET_X) / MARK_SCALE * mark::GRID;
    let v = (y - INSET_Y) / MARK_SCALE * mark::GRID;
    for (path, color) in [(mark::STEM, STEM), (mark::BOTTOM, BOTTOM), (mark::TOP, TOP)] {
        if inside(path, u, v) {
            return color;
        }
    }
    let t = (x + y) * CENTER;
    let [b, g, r] = std::array::from_fn(|i| (CORNFLOWER[i] * (1. - t) + INDIGO[i] * t) as u32);
    [b, g, r, OPAQUE]
}

fn resource(out: &mut Vec<u8>, size: u32) {
    let word = |buf: &mut Vec<u8>, v: u32| buf.extend(v.to_le_bytes());
    word(out, INFO_HEADER);
    word(out, size);
    word(out, size * HEIGHT_WITH_MASK);
    out.extend(1u16.to_le_bytes());
    out.extend(PIXEL_BITS.to_le_bytes());
    word(out, 0);
    word(out, size * size * PIXEL_BYTES);
    const PADDING: usize = 16;
    out.extend([0; PADDING]);
    let row_mask = size.div_ceil(MASK_ALIGNMENT) * PIXEL_BYTES;
    let mut mask = vec![0u8; (row_mask * size) as usize];
    for y in (0..size).rev() {
        for x in 0..size {
            let mut sum = TRANSPARENT;
            let mut hits = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let coord =
                        |n, index| (n as f32 + (index as f32 + CENTER) / SAMPLES as f32) / size as f32;
                    let value = pixel(coord(x, sx), coord(y, sy));
                    if value != TRANSPARENT {
                        hits += 1;
                    }
                    for (dst, src) in sum.iter_mut().zip(value) {
                        *dst += src;
                    }
                }
            }
            let [b, g, r, a] = sum;
            if let Some(count) = std::num::NonZeroU32::new(hits) {
                out.extend([
                    (b / count) as u8,
                    (g / count) as u8,
                    (r / count) as u8,
                    (a / (SAMPLES * SAMPLES)) as u8,
                ]);
            } else {
                let offset = (size - 1 - y) * row_mask + x / u8::BITS;
                mask[offset as usize] |= 1 << (u8::BITS - 1 - x % u8::BITS);
                out.extend([0; CHANNELS]);
            }
        }
    }
    out.extend(mask);
}

fn icon() -> Vec<u8> {
    let mut dir = Vec::new();
    dir.extend(0u16.to_le_bytes());
    dir.extend(1u16.to_le_bytes());
    dir.extend((SIZES.len() as u16).to_le_bytes());
    let mut data = Vec::new();
    let start = ICO_HEADER + DIRECTORY_RECORD * SIZES.len() as u32;
    for n in SIZES {
        let offset = data.len() as u32;
        resource(&mut data, n);
        dir.extend([n as u8, n as u8, 0, 0]);
        dir.extend(1u16.to_le_bytes());
        dir.extend(PIXEL_BITS.to_le_bytes());
        dir.extend((data.len() as u32 - offset).to_le_bytes());
        dir.extend((start + offset).to_le_bytes());
    }
    dir.extend(data);
    dir
}

fn main() -> io::Result<()> {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo build directory"));
    let source = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo project directory"))
        .join("src/platform");
    for file in ["keyfold.manifest", "keyfold.rc"] {
        println!("cargo:rerun-if-changed=src/platform/{file}");
        fs::copy(source.join(file), out.join(file))?;
    }
    println!("cargo:rerun-if-changed=src/ui/mark.rs");
    println!("cargo:rerun-if-changed=scripts/resources.rs");
    println!("cargo:rerun-if-env-changed=RC");
    fs::File::create(out.join("keyfold.ico"))?.write_all(&icon())?;
    let compiler = env::var_os("RC").unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(compiler)
        .current_dir(&out)
        .args(["/nologo", "/fo", "keyfold.res", "keyfold.rc"])
        .status()?;
    if !status.success() {
        return Err(io::Error::other("Windows SDK resource compilation failed"));
    }
    println!("cargo:rustc-link-arg-bin=Keyfold={}", out.join("keyfold.res").display());
    println!("cargo:rustc-link-arg-bin=Keyfold=/MANIFEST:NO");
    // LOAD_LIBRARY_SEARCH_SYSTEM32 for the loader's initial import resolution.
    println!("cargo:rustc-link-arg-bin=Keyfold=/DEPENDENTLOADFLAG:0x800");
    println!("cargo:rustc-link-arg-bin=Keyfold=/CETCOMPAT");
    Ok(())
}
