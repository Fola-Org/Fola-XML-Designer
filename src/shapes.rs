//! M3 Expressive shape geometry: squircles, cookies (scalloped circles),
//! soft bursts, stars and polygons - the signature shapes of Material 3
//! Expressive (the ones FolaMC morphs between on screen transitions).
//!
//! All shapes are produced as world-space point outlines. Filling uses ear
//! clipping into convex triangles, so concave shapes (cookies, bursts, stars)
//! render correctly with epaint paths (which only fill convex polygons).

use egui::{Pos2, Rect};

/// Rotate `p` around `center` by `degrees` (clockwise, screen space).
pub fn rotate_point(p: Pos2, center: Pos2, degrees: f32) -> Pos2 {
    if degrees.abs() < 1e-6 {
        return p;
    }
    let r = degrees.to_radians();
    let (s, c) = (r.sin(), r.cos());
    let dx = p.x - center.x;
    let dy = p.y - center.y;
    Pos2::new(center.x + dx * c - dy * s, center.y + dx * s + dy * c)
}

/// Sample a rounded-rect outline (used for rotated rectangles, where the
/// native rounded-rect painter can't be used).
pub fn rounded_rect_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let mut pts = Vec::with_capacity(40);
    let r = if radius < 0.0 {
        rect.width().min(rect.height()) * 0.5
    } else {
        radius.min(rect.width().min(rect.height()) * 0.5)
    };
    let (l, t, rt, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());

    // Corner arcs, 8 samples each, clockwise from top-left corner start.
    let corner = |cx: f32, cy: f32, a0: f32| {
        (0..=8)
            .map(|i| {
                let a = (a0 + i as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
                Pos2::new(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect::<Vec<_>>()
    };
    pts.extend(corner(l + r, t + r, 1.0)); // top-left: 90°..180°
    pts.push(Pos2::new(l, b - r));
    pts.extend(corner(l + r, b - r, 2.0)); // bottom-left
    pts.push(Pos2::new(rt - r, b));
    pts.extend(corner(rt - r, b - r, 3.0)); // bottom-right
    pts.push(Pos2::new(rt, t + r));
    pts.extend(corner(rt - r, t + r, 0.0)); // top-right
    pts.push(Pos2::new(l + r, t));
    pts
}

/// Superellipse ("squircle") outline: `|x/a|^n + |y/b|^n = 1`.
/// `exponent` 2 = ellipse, 4 = classic squircle, 5+ = expressive.
pub fn squircle_outline(rect: Rect, exponent: f32) -> Vec<Pos2> {
    let n = exponent.max(2.0);
    let p = 2.0 / n;
    let c = rect.center();
    let a = rect.width() * 0.5;
    let b = rect.height() * 0.5;
    let steps = 72;
    (0..steps)
        .map(|i| {
            let t = i as f32 / steps as f32 * std::f32::consts::TAU;
            let (sin, cos) = (t.sin(), t.cos());
            Pos2::new(
                c.x + a * cos.signum() * cos.abs().powf(p),
                c.y + b * sin.signum() * sin.abs().powf(p),
            )
        })
        .collect()
}

/// M3 Expressive cookie: a circle of `sides` bulges separated by inward
/// scallops, built from outward quadratic arcs between the outer vertices.
pub fn cookie_outline(rect: Rect, sides: u8) -> Vec<Pos2> {
    let n = sides.max(3) as usize;
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let inner = r * 0.80;
    let verts: Vec<Pos2> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    let mut pts = Vec::with_capacity(n * 9);
    for i in 0..n {
        let v0 = verts[i];
        let v1 = verts[(i + 1) % n];
        let mid = Pos2::new((v0.x + v1.x) * 0.5, (v0.y + v1.y) * 0.5);
        let d = mid - c;
        let len = d.length();
        let dir = if len > 1e-6 { d / len } else { egui::Vec2::new(1.0, 0.0) };
        let ctrl = c + dir * inner; // scallop dips toward the center
        // sample the quadratic bezier v0 -> ctrl -> v1
        for s in 0..9 {
            let t = s as f32 / 9.0;
            let q = |a: f32, b: f32, cc: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * (1.0 - t) * t * b + t * t * cc;
            pts.push(Pos2::new(q(v0.x, ctrl.x, v1.x), q(v0.y, ctrl.y, v1.y)));
        }
    }
    pts
}

/// M3 Expressive soft burst: `points` soft outward spikes with rounded
/// valleys between them.
pub fn burst_outline(rect: Rect, points: u8) -> Vec<Pos2> {
    let n = points.max(3) as usize;
    let c = rect.center();
    let r_out = rect.width().min(rect.height()) * 0.5;
    let r_in = r_out * 0.62;
    let mut pts = Vec::with_capacity(n * 8);
    for i in 0..n {
        let a_spike = (i as f32 / n as f32) * std::f32::consts::TAU;
        let a_valley = a_spike + std::f32::consts::PI / n as f32;
        // spike tip (on the outer radius), pulled to a soft point
        let tip = Pos2::new(c.x + r_out * a_spike.cos(), c.y + r_out * a_spike.sin());
        let valley = Pos2::new(c.x + r_in * a_valley.cos(), c.y + r_in * a_valley.sin());
        // spike approach and departure, blended through control points just
        // inside the tip so the spike reads as soft, not sharp
        let a0 = a_spike - 0.34 * std::f32::consts::PI / n as f32;
        let a1 = a_spike + 0.34 * std::f32::consts::PI / n as f32;
        let p1 = Pos2::new(c.x + r_in * a1.cos(), c.y + r_in * a1.sin());
        let ctrl0 = Pos2::new(c.x + r_out * a0.cos(), c.y + r_out * a0.sin());
        let ctrl1 = Pos2::new(c.x + r_out * a1.cos(), c.y + r_out * a1.sin());
        let q = |a: Pos2, b: Pos2, cc: Pos2, steps: usize| {
            (1..steps)
                .map(|s| {
                    let t = s as f32 / steps as f32;
                    Pos2::new(
                        (1.0 - t) * (1.0 - t) * a.x + 2.0 * (1.0 - t) * t * b.x + t * t * cc.x,
                        (1.0 - t) * (1.0 - t) * a.y + 2.0 * (1.0 - t) * t * b.y + t * t * cc.y,
                    )
                })
                .collect::<Vec<_>>()
        };
        pts.extend(q(valley, ctrl0, tip, 6)); // climb into the spike
        pts.extend(q(tip, ctrl1, p1, 6)); // leave the spike
        let a_next = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let next_valley = Pos2::new(c.x + r_in * a_next.cos(), c.y + r_in * a_next.sin());
        pts.extend(q(p1, valley, next_valley, 5)); // valley to next
    }
    pts
}

/// Sharp star outline (`points` spikes, inner radius 0.5).
pub fn star_outline(rect: Rect, points: u8) -> Vec<Pos2> {
    let n = points.max(3) as usize;
    let c = rect.center();
    let r_out = rect.width().min(rect.height()) * 0.5;
    let r_in = r_out * 0.5;
    (0..n * 2)
        .map(|i| {
            let r = if i % 2 == 0 { r_out } else { r_in };
            let a = i as f32 / (n * 2) as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

/// Regular polygon outline.
pub fn polygon_outline(rect: Rect, sides: u8) -> Vec<Pos2> {
    let n = sides.max(3) as usize;
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect()
}

/// Test whether `p` is inside a rotated rectangle.
pub fn point_in_rotated_rect(p: Pos2, rect: Rect, degrees: f32) -> bool {
    if degrees.abs() < 1e-6 {
        return rect.contains(p);
    }
    let local = rotate_point(p, rect.center(), -degrees);
    rect.contains(local)
}

/// Polygon area (positive = counter-clockwise in screen space is negative, so
/// this returns signed area with y-down convention).
fn signed_area(points: &[Pos2]) -> f32 {
    let mut area = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        area += (a.x * b.y - b.x * a.y) * 0.5;
    }
    area
}

/// Simple ear-clipping triangulation for simple polygons (concave included).
/// Returns index triples covering the polygon with exactly `len - 2`
/// triangles (empty when degenerate).
pub fn ear_clip(points: &[Pos2]) -> Vec<[usize; 3]> {
    let n = points.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[0, 1, 2]];
    }
    let cross = |o: Pos2, a: Pos2, b: Pos2| {
        let (u, v) = (a - o, b - o);
        u.x * v.y - u.y * v.x
    };
    let ccw = signed_area(points) > 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris: Vec<[usize; 3]> = Vec::with_capacity(n - 2);
    let mut i = 0usize;
    let mut stalled = 0usize;
    let guard_max = n * n * 8;
    let mut guard = 0usize;
    while idx.len() > 3 && guard < guard_max {
        guard += 1;
        let m = idx.len();
        let ia = idx[i % m];
        let ib = idx[(i + 1) % m];
        let ic = idx[(i + 2) % m];
        let (a, b, c) = (points[ia], points[ib], points[ic]);
        let cr = cross(a, b, c);
        let convex = if ccw { cr > 0.0 } else { cr < 0.0 };
        let empty = !idx.iter().any(|&j| {
            j != ia && j != ib && j != ic && point_in_triangle(points[j], a, b, c)
        });
        if convex && empty {
            tris.push([ia, ib, ic]);
            idx.remove((i + 1) % m);
            i = 0;
            stalled = 0;
        } else {
            i = (i + 1) % m;
            stalled += 1;
            if stalled >= m {
                // No strict ear in a full sweep (float-degenerate outlines):
                // clip the most convex-ish triangle and continue. For the
                // decorative shapes this fallback is invisible.
                let mut best: Option<(f32, usize)> = None;
                for k in 0..m {
                    let ka = idx[k];
                    let kb = idx[(k + 1) % m];
                    let kc = idx[(k + 2) % m];
                    let crk = cross(points[ka], points[kb], points[kc]);
                    let goodness = if ccw { crk } else { -crk };
                    if best.map(|(g, _)| goodness > g).unwrap_or(true) {
                        best = Some((goodness, k));
                    }
                }
                if let Some((_, k)) = best {
                    let ka = idx[k];
                    let kb = idx[(k + 1) % m];
                    let kc = idx[(k + 2) % m];
                    tris.push([ka, kb, kc]);
                    idx.remove((k + 1) % m);
                }
                i = 0;
                stalled = 0;
            }
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

fn point_in_triangle(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let d1 = {
        let (u, v) = (b - a, p - a);
        u.x * v.y - u.y * v.x
    };
    let d2 = {
        let (u, v) = (c - b, p - b);
        u.x * v.y - u.y * v.x
    };
    let d3 = {
        let (u, v) = (a - c, p - c);
        u.x * v.y - u.y * v.x
    };
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

/// Is the polygon convex? (fast path so ellipses and squircles don't ear-clip)
pub fn is_convex(points: &[Pos2]) -> bool {
    if points.len() < 4 {
        return true;
    }
    let mut sign = 0.0;
    let n = points.len();
    for i in 0..n {
        let (u, v) = (
            points[(i + 1) % n] - points[i],
            points[(i + 2) % n] - points[(i + 1) % n],
        );
        let cr = u.x * v.y - u.y * v.x;
        if cr.abs() > 1e-6 {
            if sign == 0.0 {
                sign = cr;
            } else if sign * cr < 0.0 {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_round_trips() {
        let p = Pos2::new(10.0, 0.0);
        let c = Pos2::new(5.0, 5.0);
        let r = rotate_point(p, c, 90.0);
        assert!((r - Pos2::new(10.0, 10.0)).length() < 1e-3);
        assert!((rotate_point(r, c, -90.0) - p).length() < 1e-3);
    }

    #[test]
    fn hit_test_rotates() {
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(100.0, 20.0));
        assert!(point_in_rotated_rect(Pos2::new(50.0, 10.0), rect, 0.0));
        // rotated 90°, the center is still inside but an edge point is not
        assert!(point_in_rotated_rect(Pos2::new(50.0, 10.0), rect, 90.0));
        assert!(!point_in_rotated_rect(Pos2::new(90.0, 10.0), rect, 90.0));
        assert!(point_in_rotated_rect(Pos2::new(50.0, 50.0), rect, 90.0));
    }

    #[test]
    fn outlines_sample_enough_points() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(160.0, 160.0));
        assert!(squircle_outline(rect, 4.0).len() >= 32);
        assert!(cookie_outline(rect, 9).len() >= 81);
        assert!(burst_outline(rect, 12).len() >= 60);
        assert_eq!(star_outline(rect, 5).len(), 10);
        assert_eq!(polygon_outline(rect, 6).len(), 6);
    }

    #[test]
    fn convex_shapes_are_convex_concave_are_not() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 100.0));
        assert!(is_convex(&squircle_outline(rect, 4.0)));
        assert!(is_convex(&polygon_outline(rect, 6)));
        assert!(!is_convex(&star_outline(rect, 5)));
        assert!(!is_convex(&cookie_outline(rect, 9)));
    }

    #[test]
    fn ear_clip_covers_every_point() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(120.0, 120.0));
        for outline in [
            star_outline(rect, 5),
            cookie_outline(rect, 9),
            burst_outline(rect, 12),
        ] {
            let tris = ear_clip(&outline);
            assert_eq!(tris.len(), outline.len() - 2, "must triangulate fully");
            // every triangle must be positive-area
            for [a, b, c] in tris {
                let (p1, p2, p3) = (outline[a], outline[b], outline[c]);
                let (u, v) = (p2 - p1, p3 - p2);
                assert!((u.x * v.y - u.y * v.x).abs() > 0.0);
            }
        }
    }

    #[test]
    fn rounded_rect_outline_closes() {
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(80.0, 40.0));
        let pts = rounded_rect_outline(rect, 8.0);
        assert!(pts.len() >= 32);
        assert!(pts.iter().all(|p| rect.contains_rect(Rect::from_two_pos(*p, *p))));
    }
}
