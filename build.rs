// Zero-dependency build script: embeds the signature Searchify icon into searchify.exe
// so Task Manager, File Explorer, and shortcuts show it (without affecting taskbar visibility).

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn render_icon_dib(size: u32) -> Vec<u8> {
    let s = size as usize;
    let scale = size as f32 / 32.0;
    let center = (size as f32 - 1.0) * 0.5;
    let outer_r = 14.5 * scale;
    let ring_in = 13.2 * scale;
    let lens_c = 13.5 * scale;
    let lens_r = 6.0 * scale;
    let stroke_h = 1.35 * scale;
    let h_min = 17.0 * scale;
    let h_max = 23.0 * scale;

    let mask_row_bytes = (((size + 31) / 32) * 4) as usize;
    let mut out = Vec::with_capacity(40 + s * s * 4 + mask_row_bytes * s);

    // BITMAPINFOHEADER (40 bytes) — height is 2x for color + AND mask
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    out.extend_from_slice(&((s * s * 4) as u32).to_le_bytes()); // biSizeImage
    out.extend_from_slice(&[0u8; 16]); // pels/meter + colors

    let mut alphas = vec![0u8; s * s];

    // Color XOR bitmap (bottom-up BGRA)
    for y in (0..s).rev() {
        for x in 0..s {
            let xf = x as f32;
            let yf = y as f32;
            let dx = xf - center;
            let dy = yf - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = ((outer_r + 0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            alphas[y * s + x] = alpha;
            if alpha == 0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let (mut r, mut g, mut b) = if dist >= ring_in {
                (76u8, 76u8, 84u8)
            } else {
                (28u8, 28u8, 32u8)
            };
            let rdx = xf - lens_c;
            let rdy = yf - lens_c;
            let rdist = (rdx * rdx + rdy * rdy).sqrt();
            let on_ring = (rdist - lens_r).abs() < stroke_h;
            let on_handle =
                xf >= h_min && xf <= h_max && yf >= h_min && yf <= h_max && (xf - yf).abs() <= stroke_h;
            if on_ring || on_handle {
                r = 236;
                g = 236;
                b = 240;
            }
            out.extend_from_slice(&[b, g, r, alpha]);
        }
    }

    // 1-bit AND mask (bottom-up, 1 = transparent)
    for y in (0..s).rev() {
        let mut row = vec![0u8; mask_row_bytes];
        for x in 0..s {
            if alphas[y * s + x] == 0 {
                row[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&row);
    }

    out
}

fn build_ico_bytes(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = sizes.iter().map(|&sz| (sz, render_icon_dib(sz))).collect();
    let count = images.len() as u16;
    let mut ico = Vec::new();
    // ICONDIR header
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (images.len() as u32) * 16u32;
    for (sz, data) in &images {
        let b = if *sz >= 256 { 0u8 } else { *sz as u8 };
        ico.push(b); // width
        ico.push(b); // height
        ico.push(0); // color count
        ico.push(0); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bit count
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes()); // bytes in res
        ico.extend_from_slice(&offset.to_le_bytes()); // offset
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        ico.extend_from_slice(data);
    }
    ico
}

fn find_windows_rc() -> Option<PathBuf> {
    // 1. Check PATH first
    if let Ok(st) = Command::new("rc.exe").arg("/?").output() {
        let _ = st;
        return Some(PathBuf::from("rc.exe"));
    }
    // 2. Scan Windows Kits SDK bin directory (newest version first)
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default().as_str() {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x64",
    };
    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        let p = Path::new(root);
        let Ok(entries) = fs::read_dir(p) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        versions.sort();
        versions.reverse();
        for dir in versions {
            let candidate = dir.join(arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
            let direct = dir.join("rc.exe");
            if direct.is_file() {
                return Some(direct);
            }
        }
    }
    None
}

fn parse_pkg_version(v: &str) -> (u16, u16, u16, u16) {
    let core = v
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("0.0.0");
    let mut parts = core.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let ico_path = out_dir.join("searchify.ico");
    let rc_path = out_dir.join("searchify.rc");
    let ico_bytes = build_ico_bytes(&[16, 24, 32, 48, 64, 128]);
    if fs::write(&ico_path, ico_bytes).is_err() {
        println!("cargo:warning=Could not write searchify.ico");
        return;
    }
    let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let (maj, min, pat, rev) = parse_pkg_version(&pkg_ver);
    let rc_text = format!(
        "1 ICON \"{}\"\r\n\
\r\n\
1 VERSIONINFO\r\n\
FILEVERSION {maj},{min},{pat},{rev}\r\n\
PRODUCTVERSION {maj},{min},{pat},{rev}\r\n\
FILEFLAGSMASK 0x3fL\r\n\
FILEFLAGS 0x0L\r\n\
FILEOS 0x40004L\r\n\
FILETYPE 0x1L\r\n\
FILESUBTYPE 0x0L\r\n\
BEGIN\r\n\
    BLOCK \"StringFileInfo\"\r\n\
    BEGIN\r\n\
        BLOCK \"040904B0\"\r\n\
        BEGIN\r\n\
            VALUE \"CompanyName\", \"Searchify\\0\"\r\n\
            VALUE \"FileDescription\", \"Searchify Desktop Search Widget\\0\"\r\n\
            VALUE \"FileVersion\", \"{pkg_ver}\\0\"\r\n\
            VALUE \"InternalName\", \"Searchify\\0\"\r\n\
            VALUE \"OriginalFilename\", \"Searchify.exe\\0\"\r\n\
            VALUE \"ProductName\", \"Searchify\\0\"\r\n\
            VALUE \"ProductVersion\", \"{pkg_ver}\\0\"\r\n\
        END\r\n\
    END\r\n\
    BLOCK \"VarFileInfo\"\r\n\
    BEGIN\r\n\
        VALUE \"Translation\", 0x0409, 0x04B0\r\n\
    END\r\n\
END\r\n",
        ico_path.to_string_lossy().replace('\\', "\\\\"),
    );
    if fs::write(&rc_path, rc_text).is_err() {
        println!("cargo:warning=Could not write searchify.rc");
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        let obj_path = out_dir.join("searchify_res.o");
        let ok = Command::new("windres")
            .args([
                rc_path.to_string_lossy().as_ref(),
                "-O",
                "coff",
                "-o",
                obj_path.to_string_lossy().as_ref(),
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
        } else {
            println!("cargo:warning=windres not found; exe icon resource skipped.");
        }
        return;
    }

    if let Some(rc) = find_windows_rc() {
        let res_path = out_dir.join("searchify.res");
        let fo_arg = format!("/fo{}", res_path.display());
        let ok = Command::new(rc)
            .args(["/nologo", fo_arg.as_str(), rc_path.to_string_lossy().as_ref()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        } else {
            println!("cargo:warning=rc.exe failed to compile searchify.rc; exe icon resource skipped.");
        }
    } else {
        println!("cargo:warning=rc.exe not found; exe icon resource skipped.");
    }
}
