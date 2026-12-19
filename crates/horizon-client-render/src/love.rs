//! "Always and Forever" (Love edition): the picture that replaces the pixel sunset behind the
//! glass look. Two players' skins sit side by side on a dark ledge, holding hands, under a row
//! of Minecraft hearts, on a sky that runs from black to purple with white sparkles.
//!
//! Ported from Seth's Windows launcher (`launcher/scenery/src/love.rs`) to the Switch build: here
//! it is the title screen's panorama (`gfx::panorama::Faces::love`), the couple on the cube's
//! four sides over the black-to-purple sky. Everything is drawn in texels.
//!
//! The skins are raw 64×64 RGBA (`assets/love/love-*.rgba`, the standard slim-arm layout). To use
//! other skins, replace those two files with the new skins' pixels, row by row, 16384 bytes each.

/// The love picture replaces the title panorama. Set false (or `HORIZON_LOVE_PANORAMA=0`) to
/// bring the resource pack's panorama back.
pub const ON: bool = true;

/// Whether the title shows the love picture.
pub fn on() -> bool {
    ON && !cfg!(test) && std::env::var("HORIZON_LOVE_PANORAMA").map_or(true, |v| v != "0")
}

const LEFT: &[u8; 16384] = include_bytes!("../assets/love/love-left.rgba");
const RIGHT: &[u8; 16384] = include_bytes!("../assets/love/love-right.rgba");

const HEART: [&str; 9] = [
    ".KK...KK.",
    "KRRK.KRRK",
    "KRWRKRRRK",
    "KRRRRRRRK",
    "KRRRRRRRK",
    ".KRRRRRK.",
    "..KRRRK..",
    "...KRK...",
    "....K....",
];
const HEART_RED: [u8; 3] = [220, 30, 50];
const HEART_DARK: [u8; 3] = [176, 24, 40];
const HEART_EDGE: [u8; 3] = [25, 10, 20];
const HEART_SHINE: [u8; 3] = [255, 240, 245];

/// mulberry32, as the scene's own random numbers.
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.
    }
}

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f64; 3]>,
}

impl Canvas {
    fn put(&mut self, x: i64, y: i64, c: [f64; 3], a: f64) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || a <= 0. {
            return;
        }
        let p = &mut self.px[y as usize * self.w + x as usize];
        for i in 0..3 {
            p[i] = p[i] * (1. - a) + c[i] * a;
        }
    }
    fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: [f64; 3], a: f64) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c, a);
            }
        }
    }
}

fn rgb(c: [u8; 3]) -> [f64; 3] {
    [c[0] as f64 / 255., c[1] as f64 / 255., c[2] as f64 / 255.]
}

/// A skin's texel at (`x`, `y`) with its outer layer at (`ox`, `oy`) laid over it.
fn skin_at(skin: &[u8; 16384], x: usize, y: usize, ox: usize, oy: usize) -> ([f64; 3], f64) {
    let read = |x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        (
            [
                skin[i] as f64 / 255.,
                skin[i + 1] as f64 / 255.,
                skin[i + 2] as f64 / 255.,
            ],
            skin[i + 3] as f64 / 255.,
        )
    };
    let (mut c, mut a) = read(x, y);
    let (o, oa) = read(ox, oy);
    if oa > 0. {
        for i in 0..3 {
            c[i] = c[i] * (1. - oa) + o[i] * oa;
        }
        a = a.max(oa);
    }
    (c, a)
}

/// One face of a skin: its rectangle in the base layer and the outer layer's.
#[derive(Clone, Copy)]
struct Face {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    ox: usize,
    oy: usize,
}

const fn face(x: usize, y: usize, w: usize, h: usize, ox: usize, oy: usize) -> Face {
    Face { x, y, w, h, ox, oy }
}

/// Draws `f` with its top-left at (`fx`, `fy`) texels, `dw` × `dh` skin pixels big, each skin
/// pixel `k` texels, turned `angle` radians about (`pvx`, `pvy`) skin pixels into the face.
#[allow(clippy::too_many_arguments)]
fn blit(
    cv: &mut Canvas,
    skin: &[u8; 16384],
    f: Face,
    fx: f64,
    fy: f64,
    dw: f64,
    dh: f64,
    k: f64,
    angle: f64,
    (pvx, pvy): (f64, f64),
    shade: f64,
) {
    let (s, c) = angle.sin_cos();
    // The turned face's bounds, in texels.
    let corners = [(0., 0.), (dw, 0.), (0., dh), (dw, dh)].map(|(x, y): (f64, f64)| {
        let (dx, dy) = (x - pvx, y - pvy);
        (
            fx + (pvx + dx * c - dy * s) * k,
            fy + (pvy + dx * s + dy * c) * k,
        )
    });
    let x0 = corners.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor() as i64;
    let x1 = corners.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as i64;
    let y0 = corners.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor() as i64;
    let y1 = corners.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as i64;
    for ty in y0..y1 {
        for tx in x0..x1 {
            let (gx, gy) = ((tx as f64 + 0.5 - fx) / k - pvx, (ty as f64 + 0.5 - fy) / k - pvy);
            // Back into the face: the inverse turn.
            let (lx, ly) = (pvx + gx * c + gy * s, pvy - gx * s + gy * c);
            if lx < 0. || ly < 0. || lx >= dw || ly >= dh {
                continue;
            }
            let u = ((lx * f.w as f64 / dw) as usize).min(f.w - 1);
            let v = ((ly * f.h as f64 / dh) as usize).min(f.h - 1);
            let (col, a) = skin_at(skin, f.x + u, f.y + v, f.ox + u, f.oy + v);
            cv.put(tx, ty, col.map(|v| (v * shade).min(1.)), a);
        }
    }
}

// Slim (3-pixel arm) skins, front faces.
const HEAD: Face = face(8, 8, 8, 8, 40, 8);
const BODY: Face = face(20, 20, 8, 12, 20, 36);
const ARM_R: Face = face(44, 20, 3, 12, 44, 36);
const ARM_L: Face = face(36, 52, 3, 12, 52, 52);
const LEG_R: Face = face(4, 20, 4, 12, 4, 36);
const LEG_L: Face = face(20, 52, 4, 12, 4, 52);
const TOP_R: Face = face(4, 16, 4, 4, 4, 32);
const TOP_L: Face = face(20, 48, 4, 4, 4, 48);

/// How far the held hands' arms lean in.
const HOLD: f64 = 24. * std::f64::consts::PI / 180.;

/// One player sitting, facing out, their body's top-left at (`x`, `y`) texels. `hold_right`:
/// the hand on the viewer's right reaches over (the left player), else the one on the left.
fn sitter(cv: &mut Canvas, skin: &[u8; 16384], x: f64, y: f64, k: f64, hold_right: bool) {
    let thigh = y + 20. * k;
    for (leg, top, lx) in [(LEG_R, TOP_R, x), (LEG_L, TOP_L, x + 4. * k)] {
        blit(cv, skin, top, lx, thigh, 4., 3., k, 0., (0., 0.), 1.05);
        blit(cv, skin, leg, lx, thigh + 3. * k, 4., 12., k, 0., (0., 0.), 0.85);
    }
    blit(cv, skin, BODY, x, y + 8. * k, 8., 12., k, 0., (0., 0.), 1.);
    blit(cv, skin, HEAD, x, y, 8., 8., k, 0., (0., 0.), 1.);
    // A positive angle swings the hand to the viewer's left.
    let (left, right) = if hold_right { (0., -HOLD) } else { (HOLD, 0.) };
    blit(cv, skin, ARM_R, x - 3. * k, y + 8. * k, 3., 12., k, left, (1.5, 0.5), 1.);
    blit(cv, skin, ARM_L, x + 8. * k, y + 8. * k, 3., 12., k, right, (1.5, 0.5), 1.);
}

fn heart(cv: &mut Canvas, x: i64, y: i64, p: i64) {
    for (j, row) in HEART.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            let c = match ch {
                b'K' => HEART_EDGE,
                b'R' if j >= 5 => HEART_DARK,
                b'R' => HEART_RED,
                b'W' => HEART_SHINE,
                _ => continue,
            };
            cv.rect(x + i as i64 * p, y + j as i64 * p, p, p, rgb(c), 1.);
        }
    }
}

/// The picture for a window `w` × `h` texels, each `px` logical pixels square: colours 0 to 1.
/// The couple stands right of centre, as in the launcher (room for its sidebar).
pub fn texels(w: usize, h: usize, px: f64) -> Vec<[f64; 3]> {
    texels_centred_at(w, h, px, 0.585)
}

/// [`texels`] with the couple's centre at `centre` of the width (0.5: the middle).
pub fn texels_centred_at(w: usize, h: usize, px: f64, centre: f64) -> Vec<[f64; 3]> {
    let mut cv = Canvas {
        w,
        h,
        px: vec![[0.; 3]; w * h],
    };
    let (wf, hf) = (w as f64, h as f64);
    // Black at the top, through purple, to a deep violet at the bottom.
    for y in 0..h {
        let t = y as f64 / hf;
        let c = if t < 0.55 {
            let k = t / 0.55;
            [8. + 50. * k, 6. + 14. * k, 14. + 80. * k]
        } else {
            let k = (t - 0.55) / 0.45;
            [58. + 40. * k, 20. + 18. * k, 94. + 60. * k]
        };
        for x in 0..w {
            cv.px[y * w + x] = c.map(|v| v / 255.);
        }
    }
    // The couple: right of centre, about 42 % of the window high.
    let k = (0.42 * hf / 37.).round().max(1.);
    // Centred in the room right of the launcher's 240 px sidebar, as the mockup (0.585), or
    // where the caller says.
    let (cx, base) = ((wf * centre).round(), (hf * 0.62).round());
    // A soft lilac glow behind them.
    let (gx, gy, gr) = (cx, base - 10. * k, hf.max(wf) * 0.32);
    for y in 0..h {
        for x in 0..w {
            let d = ((x as f64 - gx).powi(2) + (y as f64 - gy).powi(2)).sqrt() / gr;
            let a = (-d * d * 2.2).exp() * 0.42;
            cv.put(x as i64, y as i64, [170. / 255., 110. / 255., 1.], a);
        }
    }
    // White sparkles, as many as the mockup's per area.
    let mut rand = Rng(7);
    let count = (wf * hf * px * px / 9000.) as usize;
    for _ in 0..count {
        let (x, y) = ((rand.next() * wf) as i64, (rand.next() * hf) as i64);
        let s = if rand.next() < 0.2 { 2 } else { 1 };
        let a = 0.25 + rand.next() * 0.6;
        cv.rect(x, y, s, s, [1., 1., 1.], a);
    }
    // Minecraft hearts: a row of ten across the top, and a few drifting at the sides.
    let hp = (6. / px).round().max(1.) as i64;
    let gap = (10. / px).round().max(1.) as i64;
    let row = 10 * 9 * hp + 9 * gap;
    let hx = (cx as i64 - row / 2).clamp(0, (w as i64 - row).max(0));
    let hy = (hf * 0.13).round() as i64;
    for i in 0..10 {
        heart(&mut cv, hx + i * (9 * hp + gap), hy, hp);
    }
    let small = (hp * 2 / 3).max(1);
    for (fx, fy) in [(0.24, 0.23), (0.935, 0.22), (0.285, 0.33), (0.88, 0.36), (0.215, 0.47)] {
        heart(&mut cv, (wf * fx) as i64, (hf * fy) as i64, small);
    }
    // The ledge they sit on: a row of dark, speckled blocks.
    let pair_w = 20. * k + 14. * k;
    let left_x = cx - pair_w / 2. + 3. * k;
    let block = (8. * k) as i64;
    let lx0 = (left_x - 8. * k) as i64;
    let lx1 = (left_x + pair_w + 4. * k) as i64;
    let ly = (base + 2. * k) as i64;
    let mut bx = lx0 - ((lx0 % block) + block) % block;
    let mut n = 0;
    while bx < lx1 {
        let shade = if n % 2 == 0 { [34., 22., 50.] } else { [28., 18., 40.] };
        let cell = (block / 8).max(1);
        for j in 0..8 {
            for i in 0..8 {
                let v = (rand.next() - 0.5) * 36.;
                let c = shade.map(|s| ((s + v).clamp(0., 255.)) / 255.);
                cv.rect(bx + i * cell, ly + j * cell, cell, cell, c, 1.);
            }
        }
        cv.rect(bx, ly, block, (cell / 2).max(1), [1., 1., 1.], 0.16);
        bx += block;
        n += 1;
    }
    // A soft shadow where they sit.
    for x in (left_x - 2. * k) as i64..(left_x + pair_w - 4. * k) as i64 {
        cv.rect(x, ly, 1, (k as i64).max(1), [0., 0., 0.], 0.35);
    }
    sitter(&mut cv, LEFT, left_x, base - 20. * k, k, true);
    sitter(&mut cv, RIGHT, left_x + 20. * k, base - 20. * k, k, false);
    cv.px
}

/// The top of the sky (black) and its foot (deep violet), as [`texels`] paints them: the
/// panorama's top and bottom faces.
pub const SKY_TOP: [u8; 3] = [8, 6, 14];
pub const SKY_FOOT: [u8; 3] = [98, 38, 154];

/// One square face of the title panorama, `size` texels, as RGBA bytes row by row from the top.
pub fn face_rgba(size: usize) -> Vec<u8> {
    let px = (720.0 / size as f64).max(1.0);
    texels_centred_at(size, size, px, 0.5)
        .into_iter()
        .flat_map(|c| {
            let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            [r, g, b, 255]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_is_square_and_opaque() {
        let face = face_rgba(64);
        assert_eq!(face.len(), 64 * 64 * 4);
        assert!(face.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn fills_every_texel() {
        let t = texels(320, 200, 4.);
        assert_eq!(t.len(), 320 * 200);
        assert!(t.iter().all(|c| c.iter().all(|v| (0. ..=1.).contains(v))));
    }
}
