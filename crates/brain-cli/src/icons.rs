//! Starter images for `brain new` (`public/`): the app icon at 192 and 512 px (web manifest) and a 1200×630 Open
//! Graph image. Drawn with plain geometry and written as PNG by hand (zlib over brain-pack's deflate, CRC-32 per
//! chunk): no image library, and the bytes are deterministic. The mark is an outline brain since 0.10.45; the
//! `legacy_*` functions rebuild the earlier "b" set so `brain upgrade` can tell an untouched starter icon from the
//! app's own.

/// Accent of the starter theme (`--accent` in tokens.cssbrain).
const ACCENT: [u8; 3] = [0x00, 0x62, 0xc4];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
const BG: [u8; 3] = [0xf5, 0xf5, 0xf7];
const FG: [u8; 3] = [0x1d, 0x1d, 0x1f];

/// PNG (RGB, 8 bit) of `w`×`h` pixels from a pixel function.
pub fn png(w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(((w * 3 + 1) * h) as usize);
    for y in 0..h {
        raw.push(0); // filter: none
        for x in 0..w {
            raw.extend_from_slice(&px(x, y));
        }
    }
    let mut z = vec![0x78, 0x01];
    z.extend(brain_pack::gzip::deflate(&raw, 0));
    z.extend(adler32(&raw).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]); // depth 8, RGB, deflate, filter 0, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut c = kind.to_vec();
    c.extend_from_slice(data);
    out.extend(&c);
    out.extend(brain_pack::gzip::crc32(&c).to_be_bytes());
}

fn adler32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in d {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// Coverage (0..1) of a `w`×`h` rectangle with corner radius `r` at pixel (x, y), antialiased over one pixel.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (cx, cy) = (x.clamp(r, w - r), y.clamp(r, h - r));
    let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r;
    let outside = (-x).max(x - w).max(-y).max(y - h);
    (0.5 - d.max(outside)).clamp(0.0, 1.0)
}

/// Coverage of the pre-0.10.45 "b" mark (a stem and a ring) in a unit square, sampled at (u, v) ∈ [0, 1].
fn b_mark(u: f32, v: f32, px: f32) -> f32 {
    let stem = if (0.30..=0.42).contains(&u) && (0.22..=0.78).contains(&v) { 1.0 } else { 0.0 };
    let d = ((u - 0.555).powi(2) + (v - 0.6).powi(2)).sqrt();
    let ring = (1.0 - ((d - 0.155).abs() - 0.06) / px).clamp(0.0, 1.0);
    f32::max(stem, if u >= 0.36 { ring } else { 0.0 })
}

/// Lucide "brain" (ISC License, Copyright (c) 2026 Lucide Icons and Contributors), flattened to polylines in its
/// 24-unit grid (arcs every 8°); the same paths as `FAVICON_SVG`.
const BRAIN: &[&[(f32, f32)]] = &[
    &[(12.0, 18.0), (12.0, 5.0)],
    &[(15.0, 13.0), (14.496, 12.817), (14.02, 12.571), (13.58, 12.266), (13.182, 11.907), (12.834, 11.5), (12.541, 11.051), (12.307, 10.569), (12.138, 10.06), (12.035, 9.535), (12.0, 9.0), (11.965, 9.535), (11.862, 10.06), (11.693, 10.569), (11.459, 11.051), (11.166, 11.5), (10.818, 11.907), (10.42, 12.266), (9.98, 12.571), (9.504, 12.817), (9.0, 13.0)],
    &[(17.707, 6.294), (17.859, 5.909), (17.957, 5.508), (17.998, 5.096), (17.983, 4.683), (17.911, 4.276), (17.784, 3.882), (17.603, 3.51), (17.374, 3.166), (17.099, 2.857), (16.784, 2.589), (16.435, 2.367), (16.059, 2.194), (15.663, 2.075), (15.255, 2.012), (14.841, 2.005), (14.431, 2.055), (14.031, 2.162), (13.65, 2.322), (13.294, 2.533), (12.971, 2.791), (12.686, 3.091), (12.446, 3.427), (12.254, 3.794), (12.114, 4.183), (12.029, 4.587), (12.0, 5.0), (11.971, 4.587), (11.886, 4.183), (11.746, 3.794), (11.554, 3.427), (11.314, 3.091), (11.029, 2.791), (10.706, 2.533), (10.35, 2.322), (9.969, 2.162), (9.569, 2.055), (9.159, 2.005), (8.745, 2.012), (8.337, 2.075), (7.941, 2.194), (7.565, 2.367), (7.216, 2.589), (6.901, 2.857), (6.626, 3.166), (6.397, 3.51), (6.216, 3.882), (6.089, 4.276), (6.017, 4.683), (6.002, 5.096), (6.043, 5.508), (6.141, 5.909), (6.293, 6.294)],
    &[(17.996, 5.125), (18.525, 5.301), (19.024, 5.549), (19.484, 5.864), (19.896, 6.24), (20.251, 6.669), (20.543, 7.143), (20.767, 7.654), (20.917, 8.191), (20.992, 8.743), (20.989, 9.301), (20.908, 9.852), (20.751, 10.387), (20.522, 10.895)],
    &[(18.0, 18.0), (18.55, 17.962), (19.089, 17.849), (19.607, 17.664), (20.096, 17.408), (20.544, 17.088), (20.944, 16.709), (21.288, 16.279), (21.571, 15.806), (21.785, 15.299), (21.927, 14.767), (21.996, 14.22), (21.988, 13.669), (21.905, 13.125), (21.747, 12.597), (21.519, 12.095), (21.224, 11.63), (20.868, 11.21), (20.457, 10.842), (20.0, 10.535)],
    &[(19.967, 17.482), (20.0, 18.025), (19.959, 18.568), (19.844, 19.101), (19.658, 19.612), (19.405, 20.094), (19.088, 20.537), (18.714, 20.933), (18.29, 21.274), (17.824, 21.555), (17.323, 21.769), (16.799, 21.914), (16.259, 21.986), (15.715, 21.985), (15.175, 21.909), (14.652, 21.761), (14.153, 21.543), (13.688, 21.259), (13.266, 20.915), (12.895, 20.516), (12.581, 20.072), (12.331, 19.588), (12.149, 19.075), (12.038, 18.542), (12.0, 17.999), (11.962, 18.542), (11.851, 19.075), (11.669, 19.588), (11.419, 20.072), (11.105, 20.516), (10.734, 20.915), (10.312, 21.259), (9.847, 21.543), (9.348, 21.761), (8.825, 21.909), (8.285, 21.985), (7.741, 21.986), (7.201, 21.914), (6.677, 21.769), (6.176, 21.555), (5.71, 21.274), (5.286, 20.933), (4.912, 20.537), (4.595, 20.094), (4.342, 19.612), (4.156, 19.101), (4.041, 18.568), (4.0, 18.025), (4.033, 17.482)],
    &[(6.0, 18.0), (5.45, 17.962), (4.911, 17.849), (4.393, 17.664), (3.904, 17.408), (3.456, 17.088), (3.056, 16.709), (2.712, 16.279), (2.429, 15.806), (2.215, 15.299), (2.073, 14.767), (2.004, 14.22), (2.012, 13.669), (2.095, 13.125), (2.253, 12.597), (2.481, 12.095), (2.776, 11.63), (3.132, 11.21), (3.543, 10.842), (4.0, 10.535)],
    &[(6.004, 5.125), (5.475, 5.301), (4.976, 5.549), (4.516, 5.864), (4.104, 6.24), (3.749, 6.669), (3.457, 7.143), (3.233, 7.654), (3.083, 8.191), (3.008, 8.743), (3.011, 9.301), (3.092, 9.852), (3.249, 10.387), (3.478, 10.895)],
];
/// Glyph placement in the 64-unit tile (`translate(7 7) scale(2.0833)`) and half its stroke, in glyph units.
const GLYPH_AT: f32 = 7.0;
const GLYPH_SCALE: f32 = 2.0833;
const HALF_STROKE: f32 = 1.3;

/// The brain mark with a 1-unit grid of the segments near each cell, so a pixel measures a handful of segments.
struct Brain {
    cells: Vec<Vec<((f32, f32), (f32, f32))>>,
}

impl Brain {
    const N: usize = 26; // cells over glyph units -1..25

    fn new() -> Brain {
        let mut cells = vec![Vec::new(); Self::N * Self::N];
        let reach = HALF_STROKE + 1.0; // stroke plus the antialiasing pixel at the smallest icon
        for line in BRAIN {
            for w in line.windows(2) {
                let (a, b) = (w[0], w[1]);
                let lo = |p: f32, q: f32| (((p.min(q) - reach + 1.0).floor().max(0.0)) as usize).min(Self::N - 1);
                let hi = |p: f32, q: f32| (((p.max(q) + reach + 1.0).floor().max(0.0)) as usize).min(Self::N - 1);
                for cy in lo(a.1, b.1)..=hi(a.1, b.1) {
                    for cx in lo(a.0, b.0)..=hi(a.0, b.0) {
                        cells[cy * Self::N + cx].push((a, b));
                    }
                }
            }
        }
        Brain { cells }
    }

    /// Coverage at (u, v) ∈ [0, 1] of the tile, `px` being one pixel in tile units.
    fn mark(&self, u: f32, v: f32, px: f32) -> f32 {
        let (x, y) = ((u * 64.0 - GLYPH_AT) / GLYPH_SCALE, (v * 64.0 - GLYPH_AT) / GLYPH_SCALE);
        let (cx, cy) = ((x + 1.0).floor(), (y + 1.0).floor());
        if cx < 0.0 || cy < 0.0 || cx >= Self::N as f32 || cy >= Self::N as f32 {
            return 0.0;
        }
        let d = self.cells[cy as usize * Self::N + cx as usize].iter().map(|&(a, b)| segment(x, y, a, b)).fold(f32::MAX, f32::min);
        let pixel = px * 64.0 / GLYPH_SCALE;
        ((HALF_STROKE - d) / pixel + 0.5).clamp(0.0, 1.0)
    }
}

/// Distance from (x, y) to the segment a–b.
fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
    ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt()
}

fn icon_with(size: u32, mark: &dyn Fn(f32, f32, f32) -> f32) -> Vec<u8> {
    let s = size as f32;
    png(size, size, |x, y| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let cov = rounded(fx, fy, s, s, s * 0.22);
        mix(BG, mix(ACCENT, WHITE, mark(fx / s, fy / s, 1.0 / s)), cov)
    })
}

/// App icon: accent rounded square with the white brain.
pub fn icon(size: u32) -> Vec<u8> {
    let brain = Brain::new();
    icon_with(size, &|u, v, px| brain.mark(u, v, px))
}

/// The pre-0.10.45 starter icon ("b"), byte for byte.
pub fn legacy_icon(size: u32) -> Vec<u8> {
    icon_with(size, &b_mark)
}

/// Open Graph image (1200×630): light background with a soft accent glow, the icon on the left and three lines that
/// stand for a title and its text (real text arrives with the generated OG images of brain-seo).
pub fn og() -> Vec<u8> {
    let brain = Brain::new();
    og_with(&|u, v, px| brain.mark(u, v, px))
}

/// The pre-0.10.45 starter Open Graph image, byte for byte.
pub fn legacy_og() -> Vec<u8> {
    og_with(&b_mark)
}

fn og_with(mark: &dyn Fn(f32, f32, f32) -> f32) -> Vec<u8> {
    let (w, h) = (1200u32, 630u32);
    png(w, h, |x, y| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let glow = (1.0 - (((fx - 1050.0).powi(2) + (fy + 80.0).powi(2)).sqrt() / 900.0)).clamp(0.0, 1.0) * 0.18;
        let mut c = mix(BG, ACCENT, glow);
        // icon 240 px at (120, 195)
        let (ix, iy, is) = (fx - 120.0, fy - 195.0, 240.0);
        if (-1.0..=is + 1.0).contains(&ix) && (-1.0..=is + 1.0).contains(&iy) {
            let cov = rounded(ix, iy, is, is, is * 0.22);
            c = mix(c, mix(ACCENT, WHITE, mark(ix / is, iy / is, 1.0 / is)), cov);
        }
        // title bar + two text bars
        for (bx, by, bw, bh, col) in [(430.0, 235.0, 560.0, 54.0, FG), (430.0, 325.0, 640.0, 22.0, mix(BG, FG, 0.45)), (430.0, 365.0, 470.0, 22.0, mix(BG, FG, 0.45))] {
            let cov = rounded(fx - bx, fy - by, bw, bh, bh / 2.0);
            c = mix(c, col, cov);
        }
        c
    })
}

/// `public/favicon.svg`: the same brain as vector (Lucide's own paths).
pub const FAVICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><!-- Brain glyph: Lucide "brain", ISC License, Copyright (c) 2026 Lucide Icons and Contributors (lucide.dev) --><rect width="64" height="64" rx="14" fill="#0062c4"/><g transform="translate(7 7) scale(2.0833)" fill="none" stroke="#fff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M12 18V5"/><path d="M15 13a4.17 4.17 0 01-3-4 4.17 4.17 0 01-3 4"/><path d="M17.707 6.294A3 3 0 1012 5a3 3 0 10-5.707 1.294"/><path d="M17.996 5.125a4 4 0 012.526 5.77"/><path d="M18 18a4 4 0 002-7.465"/><path d="M19.967 17.482a4 4 0 11-7.967.517 4 4 0 11-7.967-.517"/><path d="M6 18a4 4 0 01-2-7.465"/><path d="M6.004 5.125a4 4 0 00-2.526 5.77"/></g></svg>
"##;

/// The pre-0.10.45 `public/favicon.svg` ("b"), byte for byte.
pub const LEGACY_FAVICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#0062c4"/><rect x="19.2" y="14" width="7.7" height="36" fill="#fff"/><circle cx="35.5" cy="38.4" r="9.9" fill="none" stroke="#fff" stroke-width="7.7"/></svg>
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_is_valid_and_deterministic() {
        let a = icon(32);
        assert_eq!(&a[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&a[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(a[16..20].try_into().unwrap()), 32);
        assert_eq!(a, icon(32), "same bytes every time");
        // the IDAT inflates back to (1 + 32*3) * 32 bytes: check with Node's zlib when available
        let o = og();
        assert_eq!(u32::from_be_bytes(o[16..20].try_into().unwrap()), 1200);
        assert_eq!(u32::from_be_bytes(o[20..24].try_into().unwrap()), 630);
        assert!(o.len() < 200_000, "flat colors compress: {} bytes", o.len());
    }

    #[test]
    fn the_starter_mark_is_the_brain_and_the_legacy_b_stays_reproducible() {
        let brain = Brain::new();
        // on the central fissure (glyph x = 12, y = 12) and inside the left lobe's curl (empty)
        let at = |x: f32, y: f32| ((x * GLYPH_SCALE + GLYPH_AT) / 64.0, (y * GLYPH_SCALE + GLYPH_AT) / 64.0);
        let (u, v) = at(12.0, 12.0);
        assert_eq!(brain.mark(u, v, 1.0 / 512.0), 1.0);
        let (u, v) = at(8.0, 12.0);
        assert_eq!(brain.mark(u, v, 1.0 / 512.0), 0.0);
        assert_eq!(brain.mark(0.02, 0.02, 1.0 / 512.0), 0.0, "the tile corner has no stroke");
        assert_ne!(icon(64), legacy_icon(64));
        // the bytes an earlier `brain new` wrote (the repository's own site/ was scaffolded with them): `brain upgrade`
        // recognizes an untouched starter set by equality, so the legacy set must rebuild exactly
        let sig = |b: Vec<u8>| (b.len(), brain_pack::gzip::crc32(&b));
        assert_eq!(sig(legacy_icon(192)), (2803, 0x1eef441f));
        assert_eq!(sig(legacy_icon(512)), (8973, 0x24393205));
        assert_eq!(sig(legacy_og()), (23471, 0xf483cd74));
        assert!(FAVICON_SVG.contains("Lucide") && FAVICON_SVG.starts_with("<svg "), "the credit lives inside the root element");
        assert!(LEGACY_FAVICON_SVG.contains("<circle"));
    }
}
