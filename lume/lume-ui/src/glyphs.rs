//! The Dock's own symbols, drawn by code as alpha masks (no image file and no symbol font):
//! a five-point star (Favorites), a gear (Settings) and a clock (Recent). The prototype draws
//! ★ and ⚙ with a symbol font; Roboto has neither. Each mask is `n` x `n`, 4x4 supersampled.

use std::f32::consts::PI;

/// Rasterizes `inside(x, y)` (coordinates in -1..1, y down) into an `n` x `n` alpha mask.
fn mask(n: u32, inside: impl Fn(f32, f32) -> bool) -> Vec<u8> {
    let mut out = Vec::with_capacity((n * n) as usize);
    for py in 0..n {
        for px in 0..n {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = ((px as f32 + (sx as f32 + 0.5) / 4.0) / n as f32) * 2.0 - 1.0;
                    let y = ((py as f32 + (sy as f32 + 0.5) / 4.0) / n as f32) * 2.0 - 1.0;
                    hits += inside(x, y) as u32;
                }
            }
            out.push((hits * 255 / 16) as u8);
        }
    }
    out
}

/// Point in a polygon (even-odd rule).
fn in_polygon(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A filled five-point star, points up, filling the square (inner radius 0.382 of the outer,
/// the regular star), its center a little low so it looks centered.
pub fn star(n: u32) -> Vec<u8> {
    let pts: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 1.0 } else { 0.382 };
            let a = -PI / 2.0 + i as f32 * PI / 5.0;
            (r * a.cos(), 0.1 + r * a.sin())
        })
        .collect();
    mask(n, |x, y| in_polygon(x, y, &pts))
}

/// The same star as an outline (☆, the game menu's "not a favorite"): the star minus a
/// smaller one around the same center.
pub fn star_outline(n: u32) -> Vec<u8> {
    let pts = |k: f32| -> Vec<(f32, f32)> {
        (0..10)
            .map(|i| {
                let r = k * if i % 2 == 0 { 1.0 } else { 0.382 };
                let a = -PI / 2.0 + i as f32 * PI / 5.0;
                (r * a.cos(), 0.1 + r * a.sin())
            })
            .collect()
    };
    let (outer, inner) = (pts(1.0), pts(0.62));
    mask(n, |x, y| in_polygon(x, y, &outer) && !in_polygon(x, y, &inner))
}

/// A gear: eight teeth around a ring, with a hole in the middle.
pub fn gear(n: u32) -> Vec<u8> {
    mask(n, |x, y| {
        let r = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        // a tooth where the angle is within a band of each of 8 directions
        let t = ((a / (2.0 * PI / 8.0)).rem_euclid(1.0) - 0.5).abs();
        let outer = if t < 0.22 { 1.0 } else { 0.76 };
        r <= outer && r >= 0.34
    })
}

/// A clock: a ring and two hands (Recent).
pub fn clock(n: u32) -> Vec<u8> {
    mask(n, |x, y| {
        let r = (x * x + y * y).sqrt();
        let ring = (0.8..=1.0).contains(&r);
        let w = 0.09;
        // the hour hand up to the right, the minute hand straight up
        let minute = x.abs() <= w && (-0.62..=0.0).contains(&y);
        let hour = (y + 0.0).abs() <= w && (0.0..=0.45).contains(&x);
        ring || minute || hour
    })
}

/// Distance from (x, y) to the segment a-b.
fn to_segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let (px, py) = (a.0 + t * dx, a.1 + t * dy);
    ((x - px).powi(2) + (y - py).powi(2)).sqrt()
}

/// A check mark (✓: the chosen option of a Settings list), two strokes.
pub fn check(n: u32) -> Vec<u8> {
    let (a, b, c) = ((-0.8, 0.05), (-0.25, 0.6), (0.85, -0.65));
    mask(n, |x, y| to_segment(x, y, a, b).min(to_segment(x, y, b, c)) <= 0.14)
}

/// Rasterizes `inside(x, y)`, in view units (`vw` x `vh`, y down), into a `w` x `h` alpha
/// mask, 4x4 supersampled: the icons drawn from an SVG's own coordinates.
fn mask_view(w: u32, h: u32, vw: f32, vh: f32, inside: impl Fn(f32, f32) -> bool) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h) as usize);
    for py in 0..h {
        for px in 0..w {
            let mut hits = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (px as f32 + (sx as f32 + 0.5) / 4.0) / w as f32 * vw;
                    let y = (py as f32 + (sy as f32 + 0.5) / 4.0) / h as f32 * vh;
                    hits += inside(x, y) as u32;
                }
            }
            out.push((hits * 255 / 16) as u8);
        }
    }
    out
}

/// The prototype's Wi-Fi icon (its SVG, viewBox 20 x 14): three arcs through (1.5, 5)-(18.5, 5),
/// (4.5, 8)-(15.5, 8) and (7.5, 11)-(12.5, 11) of radius 12, 8 and 4, a 1.8 stroke with
/// round ends, and a dot of radius 1.2 at (10, 12.6). Returns (w, h, mask) for `h` px tall.
pub fn wifi(h: u32) -> (u32, u32, Vec<u8>) {
    let w = (h as f32 * 20.0 / 14.0).round() as u32;
    let half = 0.9;
    // each arc: its circle (center below the chord), its radius and the chord's y
    let arcs = [(1.5f32, 5.0f32, 12.0f32), (4.5, 8.0, 8.0), (7.5, 11.0, 4.0)];
    let m = mask_view(w, h, 20.0, 14.0, |x, y| {
        let on_arc = arcs.iter().any(|&(x0, y0, r)| {
            let dx = 10.0 - x0;
            let cy = y0 + (r * r - dx * dx).sqrt();
            let d = ((x - 10.0).powi(2) + (y - cy).powi(2)).sqrt();
            let body = (d - r).abs() <= half && y <= y0;
            let caps = ((x - x0).powi(2) + (y - y0).powi(2)).sqrt() <= half || ((x - (20.0 - x0)).powi(2) + (y - y0).powi(2)).sqrt() <= half;
            body || caps
        });
        on_arc || ((x - 10.0).powi(2) + (y - 12.6).powi(2)).sqrt() <= 1.2
    });
    (w, h, m)
}

/// The Bluetooth rune in the Wi-Fi icon's style (same 14-unit height, a 1.8 stroke with
/// round ends and joins), viewBox 10 x 14: the stem from (5, 1) to (5, 13) and the two
/// arrows to (8, 4) and (8, 10), crossing back to (2, 4) and (2, 10).
pub fn bluetooth(h: u32) -> (u32, u32, Vec<u8>) {
    let w = (h as f32 * 10.0 / 14.0).round() as u32;
    let pts = [(2.0f32, 4.0f32), (8.0, 10.0), (5.0, 13.0), (5.0, 1.0), (8.0, 4.0), (2.0, 10.0)];
    let m = mask_view(w, h, 10.0, 14.0, |x, y| pts.windows(2).any(|s| to_segment(x, y, s[0], s[1]) <= 0.9));
    (w, h, m)
}

/// Distance from (x, y) to a polyline.
fn to_polyline(x: f32, y: f32, pts: &[(f32, f32)]) -> f32 {
    pts.windows(2).map(|s| to_segment(x, y, s[0], s[1])).fold(f32::MAX, f32::min)
}

/// Inside a rectangle with round corners (left, top, width, height, radius).
fn in_round_rect(x: f32, y: f32, l: f32, t: f32, w: f32, h: f32, r: f32) -> bool {
    let (cx, cy) = (x.clamp(l + r, l + w - r), y.clamp(t + r, t + h - r));
    x >= l && x <= l + w && y >= t && y <= t + h && (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// The Bluetooth panel's device icons (launcher-adjustments 7.3), from the prototype's SVGs
/// (`bluetooth.js`, viewBox 24 x 24, a 1.8 stroke): a headset, a controller and "other" (the
/// rune). An `n` x `n` mask.
pub fn bt_headset(n: u32) -> Vec<u8> {
    // M4 15v-3a8 8 0 0 1 16 0v3: the band, an arc of radius 8 around (12, 12) with two legs
    mask_view(n, n, 24.0, 24.0, |x, y| {
        let r = ((x - 12.0).powi(2) + (y - 12.0).powi(2)).sqrt();
        let band = y <= 12.0 && (r - 8.0).abs() <= 0.9;
        let legs = (12.0..=15.0).contains(&y) && ((x - 4.0).abs() <= 0.9 || (x - 20.0).abs() <= 0.9);
        band || legs || in_round_rect(x, y, 3.0, 13.5, 4.6, 7.5, 1.6) || in_round_rect(x, y, 16.4, 13.5, 4.6, 7.5, 1.6)
    })
}

/// The controller: the body's outline (its arcs as short segments), the cross and two buttons.
pub fn bt_controller(n: u32) -> Vec<u8> {
    let body = [
        (7.0, 7.5),
        (17.0, 7.5),
        (19.4, 8.1),
        (21.1, 9.6),
        (21.9, 11.6),
        (21.8, 13.9),
        (20.9, 17.0),
        (20.1, 18.3),
        (18.6, 18.9),
        (16.9, 18.0),
        (14.6, 15.5),
        (9.4, 15.5),
        (7.1, 18.0),
        (5.4, 18.9),
        (3.9, 18.3),
        (3.1, 17.0),
        (2.2, 13.9),
        (2.1, 11.6),
        (2.9, 9.6),
        (4.6, 8.1),
        (7.0, 7.5),
    ];
    mask_view(n, n, 24.0, 24.0, |x, y| {
        to_polyline(x, y, &body) <= 0.9
            || to_segment(x, y, (7.5, 10.2), (7.5, 13.6)) <= 0.8
            || to_segment(x, y, (5.8, 11.9), (9.2, 11.9)) <= 0.8
            || ((x - 16.0).powi(2) + (y - 11.0).powi(2)).sqrt() <= 1.1
            || ((x - 18.0).powi(2) + (y - 13.2).powi(2)).sqrt() <= 1.1
    })
}

/// "Other device": the Bluetooth rune of the prototype (M7 7.5l10 9-5 4.5V3l5 4.5-10 9).
pub fn bt_other(n: u32) -> Vec<u8> {
    let pts = [(7.0, 7.5), (17.0, 16.5), (12.0, 21.0), (12.0, 3.0), (17.0, 7.5), (7.0, 16.5)];
    mask_view(n, n, 24.0, 24.0, |x, y| to_polyline(x, y, &pts) <= 0.9)
}

/// The Photos item of the Dock (launcher-adjustments 21.2), the prototype's ICON_SHOTS (viewBox
/// 24 x 24, a 1.8 stroke): a frame with round corners (3, 4, 18 x 16, radius 2.5), the sun (a dot
/// of radius 1.8 at (9, 10)) and the hills (M4 18 l5.5-5.5 3.5 3.5 3-3 L20 17). An `n` x `n` mask.
pub fn photo(n: u32) -> Vec<u8> {
    let hills = [(4.0, 18.0), (9.5, 12.5), (13.0, 16.0), (16.0, 13.0), (20.0, 17.0)];
    mask_view(n, n, 24.0, 24.0, |x, y| {
        let frame = in_round_rect(x, y, 2.1, 3.1, 19.8, 17.8, 3.4) && !in_round_rect(x, y, 3.9, 4.9, 16.2, 14.2, 1.6);
        frame || ((x - 9.0).powi(2) + (y - 10.0).powi(2)).sqrt() <= 1.8 || to_polyline(x, y, &hills) <= 0.9
    })
}

/// The Storage item of the Dock (second-card 4.3), the prototype's ICON of storage.js (viewBox 24 x 24, a 1.8
/// stroke with round ends): a card with its corner cut and three contacts. An `n` x `n` mask.
pub fn card(n: u32) -> Vec<u8> {
    let edge = [(7.0, 3.0), (15.2, 3.0), (19.0, 6.8), (19.0, 19.5), (18.56, 20.56), (17.5, 21.0), (6.5, 21.0), (5.44, 20.56), (5.0, 19.5), (5.0, 5.0), (5.59, 3.59), (7.0, 3.0)];
    let contacts = [((9.0, 6.5), (9.0, 9.5)), ((12.0, 6.5), (12.0, 9.5)), ((15.0, 7.5), (15.0, 9.5))];
    mask_view(n, n, 24.0, 24.0, |x, y| to_polyline(x, y, &edge) <= 0.9 || contacts.iter().any(|(a, b)| to_segment(x, y, *a, *b) <= 0.9))
}

/// The prototype's charge mark (its SVG path in the 30 x 14 battery viewBox):
/// M15.6 2.6 10.4 7.6 h3.1 l-1 3.8 l5.2-5.2 h-3.2 z. Spans x 10.4..17.7, y 2.6..11.4.
const BOLT: [(f32, f32); 6] = [(15.6, 2.6), (10.4, 7.6), (13.5, 7.6), (12.5, 11.4), (17.7, 6.2), (14.5, 6.2)];
/// The bolt's box in the battery's icon units: (left, top, right, bottom).
pub const BOLT_BOX: (f32, f32, f32, f32) = (10.4, 2.6, 17.7, 11.4);
/// Half of the halo's stroke (1.1 units wide) around the bolt.
pub const BOLT_HALO: f32 = 0.55;

/// The bolt as a mask `h` px tall covering exactly `BOLT_BOX`; returns (w, h, mask).
pub fn bolt(h: u32) -> (u32, u32, Vec<u8>) {
    let (l, t, r, b) = BOLT_BOX;
    let (vw, vh) = (r - l, b - t);
    let w = (h as f32 * vw / vh).round() as u32;
    let m = mask_view(w, h, vw, vh, |x, y| in_polygon(x + l, y + t, &BOLT));
    (w, h, m)
}

/// The bolt's halo: the polygon plus a band of `BOLT_HALO` around its edges (round joins),
/// over `BOLT_BOX` grown by that band on every side; returns (w, h, mask) for `h` px tall.
pub fn bolt_halo(h: u32) -> (u32, u32, Vec<u8>) {
    let (l, t, r, b) = BOLT_BOX;
    let (vw, vh) = (r - l + 2.0 * BOLT_HALO, b - t + 2.0 * BOLT_HALO);
    let w = (h as f32 * vw / vh).round() as u32;
    let m = mask_view(w, h, vw, vh, |x, y| {
        let (x, y) = (x + l - BOLT_HALO, y + t - BOLT_HALO);
        in_polygon(x, y, &BOLT) || (0..BOLT.len()).any(|i| to_segment(x, y, BOLT[i], BOLT[(i + 1) % BOLT.len()]) <= BOLT_HALO)
    });
    (w, h, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_are_square_and_have_shape() {
        for (m, name) in [(star(64), "star"), (gear(64), "gear"), (clock(64), "clock"), (check(64), "check"), (card(64), "card")] {
            assert_eq!(m.len(), 64 * 64, "{name}");
            let on = m.iter().filter(|a| **a > 128).count();
            assert!(on > 64 * 64 / 10 && on < 64 * 64 * 3 / 4, "{name}: {on}");
        }
        // the gear has a hole: its center is empty; the star's center is full
        assert_eq!(gear(64)[32 * 64 + 32], 0);
        assert_eq!(star(64)[34 * 64 + 32], 255);
    }

    #[test]
    fn network_icons_share_the_status_style() {
        // the Wi-Fi icon keeps the prototype's 20:14 box; the rune is as tall, 10:14
        let (w, h, m) = wifi(56);
        assert_eq!((w, h, m.len()), (80, 56, 80 * 56));
        let at = |m: &[u8], w: u32, x: f32, y: f32| m[((y / 14.0 * 56.0) as u32 * w + (x / 20.0 * w as f32) as u32) as usize];
        assert_eq!(at(&m, w, 10.0, 12.6), 255, "the dot");
        // the middle arc's top is at 5.81, the small one's at 10.12 (each ±0.9 of stroke)
        assert_eq!(at(&m, w, 10.0, 8.0), 0, "between the arcs");
        assert_eq!(at(&m, w, 10.0, 13.47 - 12.0), 255, "the top of the outer arc");
        let (bw, bh, b) = bluetooth(56);
        assert_eq!((bw, bh), (40, 56));
        assert_eq!(b[(28 * bw + 20) as usize], 255, "the stem");
        assert_eq!(b[(28 * bw + 2) as usize], 0, "left of the stem, mid height");
    }

    #[test]
    fn bluetooth_device_icons_have_their_shapes() {
        let at = |m: &[u8], x: f32, y: f32| m[((y / 24.0 * 96.0) as usize) * 96 + (x / 24.0 * 96.0) as usize];
        let h = bt_headset(96);
        assert_eq!(h.len(), 96 * 96);
        assert_eq!(at(&h, 5.3, 17.0), 255, "left ear cup");
        assert_eq!(at(&h, 12.0, 4.0), 255, "top of the band");
        assert_eq!(at(&h, 12.0, 14.0), 0, "between the cups");
        let c = bt_controller(96);
        assert_eq!(at(&c, 12.0, 7.5), 255, "top edge");
        assert_eq!(at(&c, 7.5, 11.9), 255, "the cross");
        assert_eq!(at(&c, 12.0, 11.5), 0, "inside the body");
        let o = bt_other(96);
        assert_eq!(at(&o, 12.0, 12.0), 255, "the stem");
        assert_eq!(at(&o, 4.0, 12.0), 0);
    }
}
