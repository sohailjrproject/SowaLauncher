//! Windows only: embed version metadata + a generated app icon into the
//! exe so Windows/Edge show "Sowa" by sohailjrproject instead of an
//! anonymous file. No-op on Linux/macOS. (This does not code-sign the
//! exe; SmartScreen reputation still comes from downloads/signing.)
#[allow(dead_code)]
const PRODUCT: &str = "Sowa Studios";
#[allow(dead_code)]
const DESCRIPTION: &str = "Sowa Studios - build blocky games";
#[allow(dead_code)]
const FILENAME: &str = "SowaStudios.exe";
#[allow(dead_code)]
const ACCENT: [u8; 3] = [220, 244, 202]; // pistachio


#[cfg(windows)]
fn write_ico(path: &std::path::Path, accent: [u8; 3]) {
    // 64x64 32bpp ICO (BMP/DIB payload), drawn in code: black rounded
    // square, pistachio block, near-black "S" pixels.
    const N: usize = 64;
    let mut px = vec![[0u8; 4]; N * N]; // BGRA, top-down
    let navy = [0u8, 0, 0, 255]; // pure black (BGRA)
    let acc = [accent[2], accent[1], accent[0], 255];
    let white = [13u8, 20, 16, 255]; // near-black S (BGRA)
    // 5x7 "S" bitmap
    let s_map = [
        "01110", "10001", "10000", "01110", "00001", "10001", "01110",
    ];
    for y in 0..N {
        for x in 0..N {
            let corner = (x < 8 || x >= N - 8) && (y < 8 || y >= N - 8)
                && ((x as i32 - 8).pow(2) + (y as i32 - 8).pow(2) > 64
                    && (x as i32 - 55).pow(2) + (y as i32 - 8).pow(2) > 64
                    && (x as i32 - 8).pow(2) + (y as i32 - 55).pow(2) > 64
                    && (x as i32 - 55).pow(2) + (y as i32 - 55).pow(2) > 64);
            if corner {
                continue;
            }
            let mut c = navy;
            if (10..54).contains(&x) && (10..54).contains(&y) {
                c = acc;
            }
            // S glyph scaled x6, centered
            let gx = (x as i32 - 17) / 6;
            let gy = (y as i32 - 11) / 6;
            if (0..5).contains(&gx) && (0..7).contains(&gy)
                && s_map[gy as usize].as_bytes()[gx as usize] == b'1'
            {
                c = white;
            }
            px[y * N + x] = c;
        }
    }
    let mut out: Vec<u8> = Vec::new();
    // ICONDIR + one ICONDIRENTRY
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    out.extend_from_slice(&[N as u8, N as u8, 0, 0, 1, 0, 32, 0]);
    let dib_len = 40 + N * N * 4 + N * (N / 8);
    out.extend_from_slice(&(dib_len as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes()); // offset
    // BITMAPINFOHEADER (height doubled for XOR+AND masks)
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(N as i32).to_le_bytes());
    out.extend_from_slice(&((N * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    // XOR mask, bottom-up
    for y in (0..N).rev() {
        for x in 0..N {
            out.extend_from_slice(&px[y * N + x]);
        }
    }
    // AND mask (all zero = use alpha)
    out.extend(std::iter::repeat(0u8).take(N * (N / 8)));
    std::fs::write(path, out).expect("write icon");
}

fn main() {
    #[cfg(windows)]
    {
        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");
        let icon = std::path::Path::new(&out_dir).join("app.ico");
        write_ico(&icon, ACCENT);
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon.to_str().expect("icon path"));
        res.set("ProductName", PRODUCT);
        res.set("FileDescription", DESCRIPTION);
        res.set("CompanyName", "sohailjrproject");
        res.set("OriginalFilename", FILENAME);
        res.set("LegalCopyright", "Copyright (c) sohailjrproject");
        let v = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.2.0".into());
        res.set("FileVersion", &format!("{v}.0"));
        res.set("ProductVersion", &format!("{v}.0"));
        if let Err(e) = res.compile() {
            // Metadata is nice-to-have; never fail the build over it.
            println!("cargo:warning=winresource failed: {e}");
        }
    }
}
