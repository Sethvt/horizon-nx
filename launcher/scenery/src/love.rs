//! "Always and Forever" (Love edition): the picture that replaces the pixel sunset behind the
//! glass look. Seth's approved art (`assets/love-hero.jpg`, from files/art/launcher-hero-3d.png):
//! the two of them, 3D, sitting on an obsidian ledge holding hands under Minecraft hearts.
//!
//! The art is drawn at full resolution as its own image (`hero_image`, placed by `hero_place`),
//! so it stays smooth; the texels behind it (`texels`, the scene's `px` logical pixels square,
//! which the glass plates frost) continue the art's own sky past its edges, and the image's edges
//! fade into them. `hero_place` keeps the couple and their ledge above Home's bottom row (Game
//! version, the instance picker and Play) and right of the sidebar.

use gpui::RenderImage;
use std::sync::{Arc, OnceLock};

/// The love picture replaces the sunset. Set false to bring the sunset back.
pub const ON: bool = true;

const HERO_JPG: &[u8] = include_bytes!("../assets/love-hero.jpg");

/// The sidebar's width (`love_chrome::SIDE`).
const SIDE: f64 = 240.;
/// Room kept free at the window's foot for Home's bottom row: its 36 px margin, the Game version
/// row (about 42), the 10 px gap and the 64 px picker and Play, and a little air.
const BAR_ROOM: f64 = 168.;
/// Room kept at the top for "Welcome back / Ready to play?" over the couple's heads.
const TOP_ROOM: f64 = 64.;
/// In the art's own pixels: the couple's heads, the ledge's foot, the ledge's width and the
/// couple's centre.
const ART_HEADS: f64 = 168.;
const ART_FOOT: f64 = 664.;
const ART_LEDGE_W: f64 = 1130.;
const ART_CENTRE_X: f64 = 700.;
/// How many art pixels each edge fades over.
const FEATHER: f64 = 56.;

struct Hero {
    w: usize,
    h: usize,
    /// The art's sky at its left and right edges, row by row (stars smoothed out), 0 to 1.
    left: Vec<[f64; 3]>,
    right: Vec<[f64; 3]>,
    image: Arc<RenderImage>,
}

fn hero() -> Option<&'static Hero> {
    static HERO: OnceLock<Option<Hero>> = OnceLock::new();
    HERO.get_or_init(|| {
        let art = image::load_from_memory_with_format(HERO_JPG, image::ImageFormat::Jpeg)
            .ok()?
            .to_rgb8();
        let (w, h) = (art.width() as usize, art.height() as usize);
        if w < 2 * FEATHER as usize || h < 2 * FEATHER as usize {
            return None;
        }
        let at = |x: usize, y: usize| {
            let p = art.get_pixel(x as u32, y as u32).0;
            [p[0] as f64 / 255., p[1] as f64 / 255., p[2] as f64 / 255.]
        };
        // Each edge's colour per row: the mean of its outer 24 columns, then of 31 rows around.
        let edge = |cols: std::ops::Range<usize>| -> Vec<[f64; 3]> {
            let n = cols.len() as f64;
            let rows: Vec<[f64; 3]> = (0..h)
                .map(|y| {
                    let mut s = [0.; 3];
                    for x in cols.clone() {
                        let c = at(x, y);
                        for i in 0..3 {
                            s[i] += c[i] / n;
                        }
                    }
                    s
                })
                .collect();
            (0..h)
                .map(|y| {
                    let (a, b) = (y.saturating_sub(15), (y + 16).min(h));
                    let mut s = [0.; 3];
                    for r in &rows[a..b] {
                        for i in 0..3 {
                            s[i] += r[i] / (b - a) as f64;
                        }
                    }
                    s
                })
                .collect()
        };
        let left = edge(0..24);
        let right = edge(w - 24..w);
        // GPUI wants BGRA, its alpha premultiplied; the edges fade out.
        let mut buf = image::RgbaImage::new(w as u32, h as u32);
        for (y, row) in buf.rows_mut().enumerate() {
            let fy = ((y as f64 + 0.5) / FEATHER)
                .min((h as f64 - y as f64 - 0.5) / FEATHER)
                .clamp(0., 1.);
            for (x, px) in row.enumerate() {
                let fx = ((x as f64 + 0.5) / FEATHER)
                    .min((w as f64 - x as f64 - 0.5) / FEATHER)
                    .clamp(0., 1.);
                let a = smooth(fx) * smooth(fy);
                let [r, g, b] = art.get_pixel(x as u32, y as u32).0;
                let pre = |c: u8| (c as f64 * a).round() as u8;
                *px = image::Rgba([pre(b), pre(g), pre(r), (a * 255.).round() as u8]);
            }
        }
        let image = Arc::new(RenderImage::new([image::Frame::new(buf)]));
        Some(Hero {
            w,
            h,
            left,
            right,
            image,
        })
    })
    .as_ref()
}

fn smooth(t: f64) -> f64 {
    t * t * (3. - 2. * t)
}

/// Where the art goes in a window `win_w` × `win_h` logical pixels: its top-left and its size,
/// in logical pixels. The couple's centre sits in the middle of the room right of the sidebar,
/// their ledge's foot just above Home's bottom row, as large as that room allows.
pub fn hero_place(win_w: f64, win_h: f64) -> Option<[f64; 4]> {
    let hero = hero()?;
    let room = (win_w - SIDE).max(200.);
    let s = ((win_h - BAR_ROOM - TOP_ROOM) / (ART_FOOT - ART_HEADS))
        .min((room - 40.) / ART_LEDGE_W)
        .max(0.12);
    let foot = (win_h - BAR_ROOM).max(TOP_ROOM + 40.);
    let (x, y) = (SIDE + room / 2. - ART_CENTRE_X * s, foot - ART_FOOT * s);
    Some([x, y, hero.w as f64 * s, hero.h as f64 * s])
}

/// The art at full resolution, its edges faded, to draw at `hero_place`.
pub fn hero_image() -> Option<Arc<RenderImage>> {
    hero().map(|h| h.image.clone())
}

/// The picture behind the art for a window `w` × `h` texels, each `px` logical pixels square:
/// colours 0 to 1. It carries the art's own sky on past its edges, so the faded edges vanish.
pub fn texels(w: usize, h: usize, px: f64) -> Vec<[f64; 3]> {
    let mut out = vec![[0.; 3]; w * h];
    let (wf, hf) = (w as f64 * px, h as f64 * px);
    let (Some(hero), Some([ox, oy, dw, dh])) = (hero(), hero_place(wf, hf)) else {
        // No art (it could not be read): the old black-to-purple sky.
        for y in 0..h {
            let t = y as f64 / h.max(1) as f64;
            let c = [8. + 90. * t, 6. + 32. * t, 14. + 140. * t].map(|v| v / 255.);
            for x in 0..w {
                out[y * w + x] = c;
            }
        }
        return out;
    };
    for y in 0..h {
        let ly = (y as f64 + 0.5) * px;
        let row = (((ly - oy) / dh * hero.h as f64) as isize).clamp(0, hero.h as isize - 1) as usize;
        let (l, r) = (hero.left[row], hero.right[row]);
        for x in 0..w {
            let lx = (x as f64 + 0.5) * px;
            let t = ((lx - ox) / dw).clamp(0., 1.);
            out[y * w + x] = [0, 1, 2].map(|i| l[i] + (r[i] - l[i]) * t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_every_texel() {
        let t = texels(320, 200, 4.);
        assert_eq!(t.len(), 320 * 200);
        assert!(t.iter().all(|c| c.iter().all(|v| (0. ..=1.).contains(v))));
    }

    #[test]
    fn couple_clears_the_bottom_row() {
        let [_, y, _, dh] = hero_place(1280., 720.).expect("art reads");
        assert!(y + ART_FOOT / 768. * dh <= 720. - BAR_ROOM + 0.5);
    }
}
