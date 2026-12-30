//! `cargo xtask icons`: render Promail's logo and app icon.
//!
//! The logo is drawn here, from the geometry below, so it is Promail's own and every size comes
//! from one definition: a P that is a speech bubble (its leg ends in the bubble's tail), with an
//! envelope's flap filled in at its top. The app icon is that mark in graphite on a rounded
//! yellow square. Each pixel's coverage comes from signed distances (one sample per pixel, antialiased
//! analytically), so small sizes stay sharp without supersampling.
//!
//! Writes the hicolor PNGs (16–512 px, Linux and FreeBSD), a 1024 px master, an SVG of the same
//! drawing, `promail.ico` (Windows), `promail.icns` (macOS), the white mark the app tints
//! (`promail-mark.png`), and the logo's copies in `promail/`. The outputs are committed, so
//! builds and packaging never run this.

use std::path::Path;

pub const ID: &str = "io.github.cabindaferreira.Promail";
const HICOLOR: &[u32] = &[16, 24, 32, 48, 64, 128, 256, 512];
const ICO: &[u32] = &[16, 24, 32, 48, 64, 128, 256];

/// The app's yellow (`theme::APP_COLOR`), and the graphite written on it.
const YELLOW: [f32; 3] = [0xff as f32, 0xd4 as f32, 0x40 as f32];
const INK: [f32; 3] = [0x26 as f32, 0x24 as f32, 0x1f as f32];
const WHITE: [f32; 3] = [255.0; 3];

// The mark, on a 100 × 100 grid: a bubble's outline, and the flap inside its top.
const BOWL: (f32, f32) = (51.0, 43.0);
const BOWL_R: f32 = 30.0;
const LINE: f32 = 11.0;
/// The outline's straight parts: the leg, the tail, and the bubble's foot.
const STRAIGHT: [((f32, f32), (f32, f32)); 3] = [((21.0, 43.0), (21.0, 87.0)), ((21.0, 87.0), (35.0, 73.0)), ((35.0, 73.0), (51.0, 73.0))];
/// The flap's point before rounding, how fast its sides rise, and the point's radius.
const FLAP_TIP: f32 = 54.6;
const FLAP_SLOPE: f32 = 0.9;
const FLAP_R: f32 = 6.0;
/// The mark's box on the grid: left, top, width, height.
const BOX: (f32, f32, f32, f32) = (15.5, 7.5, 71.0, 85.0);
/// The mark as an SVG's elements, on the same grid.
const MARK_SVG: &str = r##"<path d="M21 87V43A30 30 0 1 1 51 73H35z" fill="none" stroke="INK" stroke-width="11" stroke-linejoin="round"/><path d="M21 43A30 30 0 0 1 81 43L79.444 29L54.98 51.07A6 6 0 0 1 47.02 51.07L22.556 29z" fill="INK"/>"##;

/// Distance from `p` to a rounded box centred at `c` with half-size `h` and corner radius `r`.
fn rounded_box(p: (f32, f32), c: (f32, f32), h: (f32, f32), r: f32) -> f32 {
    let qx = (p.0 - c.0).abs() - h.0 + r;
    let qy = (p.1 - c.1).abs() - h.1 + r;
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - r
}

/// Distance from `p` to the segment `a`–`b`.
fn segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py, bx, by) = (p.0 - a.0, p.1 - a.1, b.0 - a.0, b.1 - a.1);
    let t = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (px - bx * t).hypot(py - by * t)
}

/// Distance from `p`, on the grid, to the mark's edge (negative inside).
fn mark(p: (f32, f32)) -> f32 {
    let (dx, dy) = (p.0 - BOWL.0, p.1 - BOWL.1);
    let centre = dx.hypot(dy);
    // Three quarters of a circle: all but the lower left, where the leg and the tail are.
    let mut outline = if dx < 0.0 && dy > 0.0 { f32::MAX } else { (centre - BOWL_R).abs() };
    for (a, b) in STRAIGHT {
        outline = outline.min(segment(p, a, b));
    }
    // The flap: a wedge pointing down with its point rounded, cut by the bowl.
    let long = 1.0f32.hypot(FLAP_SLOPE);
    let (x, y) = (dx.abs(), p.1 - (FLAP_TIP - FLAP_R * long));
    let along = (x - FLAP_SLOPE * y) / long;
    let wedge = if along < 0.0 { x.hypot(y) } else { (FLAP_SLOPE * x + y) / long };
    (outline - LINE / 2.0).min((wedge - FLAP_R).max(centre - BOWL_R))
}

/// Coverage (0..1) of a pixel whose centre is `d` (in pixels) from a shape's edge.
fn coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Paint `src` with coverage `a` over the straight-alpha pixel `dst`.
fn over(dst: &mut [f32; 4], src: [f32; 3], a: f32) {
    let out_a = a + dst[3] * (1.0 - a);
    if out_a <= 0.0 {
        return;
    }
    for i in 0..3 {
        dst[i] = (src[i] * a + dst[i] * dst[3] * (1.0 - a)) / out_a;
    }
    dst[3] = out_a;
}

/// The square's margin and the mark's height, as parts of the icon's side: a small icon uses
/// all its room, so the flap stays clear.
fn layout(size: u32) -> (f32, f32) {
    if size <= 32 { (0.0, 0.76) } else { (0.03, 0.64) }
}

/// `w` × `h` pixels with the mark in `ink`, `tall` pixels high and centred, on a yellow square with
/// that margin when `tile` is given.
fn draw(w: u32, h: u32, tall: f32, ink: [f32; 3], tile: Option<f32>) -> Vec<u8> {
    let (fw, fh) = (w as f32, h as f32);
    let k = tall / BOX.3;
    let left = (fw - BOX.2 * k) / 2.0;
    let top = (fh - tall) / 2.0;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let mut c = [0.0f32; 4];
            if let Some(margin) = tile {
                let half = fw * (0.5 - margin);
                over(&mut c, YELLOW, coverage(rounded_box(p, (fw / 2.0, fh / 2.0), (half, half), fw * 0.22)));
            }
            let on_grid = ((p.0 - left) / k + BOX.0, (p.1 - top) / k + BOX.1);
            over(&mut c, ink, coverage(mark(on_grid) * k));
            out.extend(c[..3].iter().map(|v| v.round().clamp(0.0, 255.0) as u8));
            out.push((c[3] * 255.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    out
}

/// The app icon at `size` × `size`, as straight-alpha RGBA bytes.
pub fn render(size: u32) -> Vec<u8> {
    let (margin, tall) = layout(size);
    draw(size, size, size as f32 * tall, INK, Some(margin))
}

/// The app icon as an SVG (hicolor `scalable`), on a 1024 canvas.
pub fn svg() -> String {
    let (margin, tall) = layout(1024);
    let k = tall * 1024.0 / BOX.3;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <!-- Promail app icon. Generated by `cargo xtask icons` (xtask/src/icons.rs); edit there. -->
  <rect x="{m:.1}" y="{m:.1}" width="{side:.1}" height="{side:.1}" rx="{r:.1}" fill="#ffd440"/>
  <g transform="translate({x:.2} {y:.2}) scale({k:.4})">{mark}</g>
</svg>
"##,
        m = margin * 1024.0,
        side = (1.0 - 2.0 * margin) * 1024.0,
        r = 0.22 * 1024.0,
        x = 512.0 - (BOX.0 + BOX.2 / 2.0) * k,
        y = 512.0 - (BOX.1 + BOX.3 / 2.0) * k,
        mark = MARK_SVG.replace("INK", "#26241f"),
    )
}

/// The mark alone as an SVG, in `ink`.
fn mark_svg(ink: &str) -> String {
    let (x, y, w, h) = BOX;
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x} {y} {w} {h}\">{}</svg>\n", MARK_SVG.replace("INK", ink))
}

/// RGBA bytes as a PNG file.
pub fn png(size: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    png_of(size, size, rgba)
}

fn png_of(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let mut w = enc.write_header().map_err(|e| format!("png: {e}"))?;
    w.write_image_data(rgba).map_err(|e| format!("png: {e}"))?;
    w.finish().map_err(|e| format!("png: {e}"))?;
    Ok(out)
}

/// An `.icns` file from PNGs and straight-alpha RGBA pixels keyed by pixel size. macOS misreads
/// PNG in the 16 and 32 px slots of a screen that isn't Retina (a Finder list, the Dock's menu):
/// those are the legacy RGB and mask entries, as Apple's own tools write them (ArtCraft's
/// launcher found it, 8f7847a). The Retina and larger slots keep the PNG.
pub fn icns(pngs: &[(u32, Vec<u8>)], rgba: &[(u32, Vec<u8>)]) -> Result<Vec<u8>, String> {
    // (entry type, pixel size): the @2x variants of 16 and 32 pt, and 64–512 pt.
    const TYPES: &[(&[u8; 4], u32)] =
        &[(b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)];
    let mut body = Vec::new();
    for (colour, mask, size) in [(b"is32", b"s8mk", 16), (b"il32", b"l8mk", 32)] {
        let pixels = rgba.iter().find(|(s, _)| *s == size).map(|(_, p)| p).ok_or(format!("icns: no {size} px pixels"))?;
        if pixels.len() != (size * size * 4) as usize {
            return Err(format!("icns: the {size} px pixels aren't {size}×{size}"));
        }
        // Four bytes a pixel, the first unused (the uncompressed form: macOS's run-length
        // decoder drops the last blue sample), and the alpha apart in the mask.
        let rgb: Vec<u8> = pixels.as_chunks::<4>().0.iter().flat_map(|p| [0, p[0], p[1], p[2]]).collect();
        let alpha: Vec<u8> = pixels.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        entry(&mut body, colour, &rgb)?;
        entry(&mut body, mask, &alpha)?;
    }
    for (kind, size) in TYPES {
        let png = pngs.iter().find(|(s, _)| s == size).map(|(_, p)| p).ok_or(format!("icns: no {size} px image"))?;
        entry(&mut body, kind, png)?;
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&u32::try_from(body.len() + 8).map_err(|_| "icns: too large")?.to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// One entry of an `.icns`: its type, its length with the header, its data.
fn entry(body: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) -> Result<(), String> {
    body.extend_from_slice(kind);
    body.extend_from_slice(&u32::try_from(data.len() + 8).map_err(|_| "icns: image too large")?.to_be_bytes());
    body.extend_from_slice(data);
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("write {}: {e}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}

pub fn run(root: &Path) -> Result<(), String> {
    let dir = root.join("assets").join("app-icon");
    let mut pngs: Vec<(u32, Vec<u8>)> = Vec::new();
    for size in HICOLOR.iter().copied().chain([1024]) {
        pngs.push((size, png(size, &render(size))?));
    }
    for (size, bytes) in &pngs {
        if *size == 1024 {
            write(&dir.join("promail-1024.png"), bytes)?;
        } else {
            write(&dir.join(format!("hicolor/{size}x{size}/apps/{ID}.png")), bytes)?;
        }
    }
    write(&dir.join(format!("hicolor/scalable/apps/{ID}.svg")), svg().as_bytes())?;
    let ico: Vec<Vec<u8>> = ICO.iter().filter_map(|s| pngs.iter().find(|(p, _)| p == s).map(|(_, b)| b.clone())).collect();
    write(&dir.join("promail.ico"), &crate::ico::pack(&ico)?)?;
    let small: Vec<(u32, Vec<u8>)> = [16, 32].into_iter().map(|size| (size, render(size))).collect();
    write(&dir.join("promail.icns"), &icns(&pngs, &small)?)?;
    // The white mark the app tints, with a pixel or two clear around it.
    write(&root.join("crates/ui-egui/src/look/promail-mark.png"), &png_of(216, 256, &draw(216, 256, 252.0, WHITE, None))?)?;
    // The logo's copies for the installer, the README and the company package.
    let copies = root.join("promail").join("icon");
    for (size, bytes) in pngs.iter().filter(|(s, _)| [256, 512, 1024].contains(s)) {
        write(&copies.join(format!("promail-{size}.png")), bytes)?;
    }
    write(&copies.join("promail.ico"), &crate::ico::pack(&ico)?)?;
    write(&copies.join("promail-logo.svg"), mark_svg("#26241f").as_bytes())?;
    write(&copies.join("promail-logo-branco.svg"), mark_svg("#ffffff").as_bytes())?;
    write(&root.join("promail/procenter/promail-logo.png"), &png(256, &render(256))?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(rgba: &[u8], size: u32, x: u32, y: u32) -> &[u8] {
        let i = ((y * size + x) * 4) as usize;
        &rgba[i..i + 4]
    }

    #[test]
    fn draws_the_mark_on_a_yellow_square() {
        let n = 256;
        let img = render(n);
        assert_eq!(img.len(), (n * n * 4) as usize);
        // Corners are transparent (rounded).
        assert_eq!(pixel(&img, n, 0, 0)[3], 0);
        assert_eq!(pixel(&img, n, n - 1, n - 1)[3], 0);
        // Beside the mark: opaque yellow.
        assert_eq!(pixel(&img, n, n / 10, n / 2), &[0xff, 0xd4, 0x40, 255]);
    }

    #[test]
    fn the_mark_has_its_parts() {
        // Inside: the leg, the bowl's right side, the flap. Outside: under the flap, past the tail.
        for p in [(21.0, 60.0), (81.0, 43.0), (51.0, 73.0), (51.0, 30.0), (51.0, 51.0)] {
            assert!(mark(p) < 0.0, "{p:?} should be in the mark");
        }
        for p in [(51.0, 60.0), (32.0, 50.0), (70.0, 50.0), (51.0, 85.0), (5.0, 50.0)] {
            assert!(mark(p) > 0.0, "{p:?} should be clear");
        }
    }

    #[test]
    fn small_sizes_keep_the_space_under_the_flap() {
        let n = 16;
        let img = render(n);
        let lightest = (7..11).flat_map(|y| (6..10).map(move |x| (x, y))).map(|(x, y)| pixel(&img, n, x, y)[1]).max().unwrap_or(0);
        assert!(lightest > 170, "the bubble fills up at 16 px ({lightest})");
    }

    /// The entries of an `.icns`, by type.
    fn entries(icns: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut at = 8;
        while at + 8 <= icns.len() {
            let len = u32::from_be_bytes(icns[at + 4..at + 8].try_into().unwrap()) as usize;
            out.push((String::from_utf8_lossy(&icns[at..at + 4]).into_owned(), icns[at + 8..at + len].to_vec()));
            at += len;
        }
        out
    }

    fn small() -> Vec<(u32, Vec<u8>)> {
        [16, 32].into_iter().map(|s| (s, render(s))).collect()
    }

    #[test]
    fn packs_icns_entries() {
        let pngs: Vec<(u32, Vec<u8>)> = [16, 32, 64, 128, 256, 512, 1024].iter().map(|&s| (s, vec![s as u8; 3])).collect();
        let f = icns(&pngs, &small()).unwrap();
        assert_eq!(&f[..4], b"icns");
        assert_eq!(u32::from_be_bytes(f[4..8].try_into().unwrap()) as usize, f.len());
        let e = entries(&f);
        let kinds: Vec<&str> = e.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(kinds, ["is32", "s8mk", "il32", "l8mk", "ic11", "ic12", "ic07", "ic13", "ic08", "ic14", "ic09", "ic10"]);
        // The small sizes are pixels, never a PNG: four bytes a pixel, and the alpha apart.
        let sixteen = render(16);
        assert_eq!(e[0].1.len(), 16 * 16 * 4);
        assert_eq!(&e[0].1[..4], &[0, sixteen[0], sixteen[1], sixteen[2]]);
        assert_eq!(e[1].1, sixteen.as_chunks::<4>().0.iter().map(|p| p[3]).collect::<Vec<u8>>());
        assert_eq!(e[3].1.len(), 32 * 32);
        assert_eq!(e[4].1, pngs[1].1, "the 16 pt @2x slot keeps the 32 px PNG");
        assert!(icns(&pngs[..6], &small()).is_err(), "no 1024 px image");
        assert!(icns(&pngs, &small()[..1]).is_err());
        assert!(icns(&pngs, &[(16, vec![0; 3]), (32, render(32))]).is_err());
    }

    #[test]
    fn the_committed_icns_has_the_small_sizes_as_pixels() {
        let path = crate::root().join("assets/app-icon/promail.icns");
        let icns = std::fs::read(&path).unwrap();
        let e = entries(&icns);
        for (kind, size) in [("s8mk", 16), ("l8mk", 32)] {
            assert!(e.iter().any(|(k, d)| k == kind && d.len() == size * size), "no {size} px mask in {}", path.display());
        }
        assert!(!e.iter().any(|(k, _)| k == "icp4" || k == "icp5"), "a small PNG macOS misreads");
    }

    /// macOS's own tool reads the small sizes back as drawn: every pixel's colour and alpha.
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_reads_the_small_sizes_as_drawn() {
        let dir = std::env::temp_dir().join(format!("promail-icns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("icon.icns");
        let set = dir.join("icon.iconset");
        let pngs: Vec<(u32, Vec<u8>)> = [32, 64, 128, 256, 512, 1024].iter().map(|&s| (s, png(s, &render(s)).unwrap())).collect();
        std::fs::write(&file, icns(&pngs, &small()).unwrap()).unwrap();
        let out = std::process::Command::new("/usr/bin/iconutil").args(["-c", "iconset"]).arg(&file).arg("-o").arg(&set).output().unwrap();
        assert!(out.status.success(), "iconutil: {}", String::from_utf8_lossy(&out.stderr));
        for (name, size) in [("icon_16x16.png", 16), ("icon_32x32.png", 32)] {
            let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(set.join(name)).unwrap())).read_info().unwrap();
            let mut read = vec![0; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut read).unwrap();
            assert_eq!((info.width, info.height, info.color_type), (size, size, png::ColorType::Rgba), "{name}");
            // The alpha exactly; the colour within what premultiplying a partly clear pixel
            // rounds away; nothing for a clear one.
            let drawn = render(size);
            let differs = |r: &[u8], d: &[u8]| {
                let off = if d[3] == 0 { 255 } else { 255 / u32::from(d[3]) + 1 };
                r[3] != d[3] || (0..3).any(|i| u32::from(r[i].abs_diff(d[i])) > off)
            };
            let first = read.as_chunks::<4>().0.iter().zip(drawn.as_chunks::<4>().0).position(|(r, d)| differs(r, d));
            assert!(first.is_none(), "{name} differs at pixel {first:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn svg_is_well_formed() {
        for s in [svg(), mark_svg("#26241f")] {
            assert!(s.starts_with("<svg") && s.trim_end().ends_with("</svg>"));
            assert!(s.contains("#26241f"), "the logo's graphite");
            assert!(!s.contains("INK"), "every part has its colour");
            assert_eq!(s.matches('"').count() % 2, 0);
        }
    }
}
