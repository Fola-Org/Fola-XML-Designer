//! Smart alignment guides: while elements are dragged, their edges and
//! centers snap to the artboard and to other elements, drawing a full-length
//! guide line plus a `+` cross at the matched center - the alignment aid
//! Figma and other design programs show.

use egui::{Pos2, Rect, Vec2};

/// One drawn guide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guide {
    /// Full-length vertical line at world `x`.
    VLine(f32),
    /// Full-length horizontal line at world `y`.
    HLine(f32),
}

/// The result of a snap pass: the correction to apply + what to draw.
#[derive(Clone, Debug, Default)]
pub struct SnapResult {
    /// Correction in world units (added to the raw move).
    pub dx: f32,
    pub dy: f32,
    /// Guide lines to draw (in world coordinates).
    pub guides: Vec<Guide>,
    /// Where to draw a `+` cross (world coordinates) - center matches.
    pub crosses: Vec<Pos2>,
}

#[derive(Clone, Copy)]
struct AxisBest {
    distance: f32,
    correction: f32,
    /// The world coordinate of the matched edge/center (line anchor).
    line: f32,
    /// The center of the matched candidate (cross anchor).
    candidate_center: Pos2,
    /// Selection-center matched candidate-center?
    center_matched: bool,
}

/// Compute snapping for a selection bbox moving by `raw_delta`.
///
/// * `selection` - the bbox at the *pre-move* position.
/// * `raw_delta` - the uncorrected move.
/// * `artboard` - the design's page rect.
/// * `others` - rects of the non-selected elements (absolute coordinates).
/// * `threshold` - snap distance in world units.
pub fn compute_snap(
    selection: Rect,
    raw_delta: Vec2,
    artboard: Rect,
    others: &[Rect],
    threshold: f32,
) -> SnapResult {
    let moved = selection.translate(raw_delta);
    let mut result = SnapResult::default();

    let sel_x = [moved.left(), moved.center().x, moved.right()];
    let sel_y = [moved.top(), moved.center().y, moved.bottom()];

    let mut best_x: Option<AxisBest> = None;
    let mut best_y: Option<AxisBest> = None;

    let mut consider = |cand: Rect| {
        let cx = [cand.left(), cand.center().x, cand.right()];
        let cy = [cand.top(), cand.center().y, cand.bottom()];
        for (si, &se) in sel_x.iter().enumerate() {
            for &ce in cx.iter() {
                let d = (ce - se).abs();
                let center = si == 1 && (ce - cand.center().x).abs() < 1e-3;
                // strictly closer wins; on a tie, a center match outranks an edge match
                let better = best_x.map(|b| {
                    d < b.distance || ((d - b.distance).abs() < 1e-6 && center && !b.center_matched)
                }).unwrap_or(true);
                if d <= threshold && better {
                    best_x = Some(AxisBest {
                        distance: d,
                        correction: ce - se,
                        line: ce,
                        candidate_center: cand.center(),
                        center_matched: center,
                    });
                }
            }
        }
        for (si, &se) in sel_y.iter().enumerate() {
            for &ce in cy.iter() {
                let d = (ce - se).abs();
                let center = si == 1 && (ce - cand.center().y).abs() < 1e-3;
                let better = best_y.map(|b| {
                    d < b.distance || ((d - b.distance).abs() < 1e-6 && center && !b.center_matched)
                }).unwrap_or(true);
                if d <= threshold && better {
                    best_y = Some(AxisBest {
                        distance: d,
                        correction: ce - se,
                        line: ce,
                        candidate_center: cand.center(),
                        center_matched: center,
                    });
                }
            }
        }
    };

    consider(artboard);
    for rect in others {
        consider(*rect);
    }

    let mut cross_points: Vec<Pos2> = Vec::new();
    if let Some(bx) = best_x {
        result.dx = bx.correction;
        result.guides.push(Guide::VLine(bx.line));
        if bx.center_matched {
            cross_points.push(bx.candidate_center);
        }
    }
    if let Some(by) = best_y {
        result.dy = by.correction;
        result.guides.push(Guide::HLine(by.line));
        if by.center_matched {
            cross_points.push(by.candidate_center);
        }
    }
    for p in cross_points {
        if !result.crosses.iter().any(|q| q.distance(p) < 0.5) {
            result.crosses.push(p);
        }
    }
    result
}

/// The `+` cross half-length in screen pixels when drawn.
pub const CROSS_HALF_LEN: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_selection_center_to_artboard_center() {
        // 100x100 selection whose moved center sits within the snap threshold
        // of the 400x300 artboard center (200, 150)
        let sel = Rect::from_min_size(Pos2::new(95.0, 44.0), Vec2::new(100.0, 100.0));
        let artboard = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0));
        let raw = Vec2::new(49.0, 50.0); // moved center -> (194, 144)
        let snap = compute_snap(sel, raw, artboard, &[], 6.0);
        assert!((snap.dx - 6.0).abs() < 1e-3, "dx {}", snap.dx);
        assert!((snap.dy - 6.0).abs() < 1e-3, "dy {}", snap.dy);
        assert_eq!(snap.guides.len(), 2);
        assert!(!snap.crosses.is_empty());
        assert!(snap.guides.contains(&Guide::VLine(200.0)));
        assert!(snap.guides.contains(&Guide::HLine(150.0)));
        // both centers matched the artboard -> single cross at artboard center
        assert_eq!(snap.crosses.len(), 1);
        assert_eq!(snap.crosses[0], Pos2::new(200.0, 150.0));
    }

    #[test]
    fn snaps_edges_to_other_elements() {
        let sel = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(50.0, 50.0));
        let artboard = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1000.0));
        let other = Rect::from_min_size(Pos2::new(200.0, 0.0), Vec2::new(100.0, 100.0));
        // drag to x=150 -> right edge = 200 matches other.left()
        let snap = compute_snap(sel, Vec2::new(150.0, 0.0), artboard, &[other], 6.0);
        assert_eq!(snap.dx, 0.0); // already aligned
        assert!(snap.guides.contains(&Guide::VLine(200.0)));
        // drag to x=153 -> correction back to 200: dx = -3
        let snap = compute_snap(sel, Vec2::new(153.0, 0.0), artboard, &[other], 6.0);
        assert!((snap.dx - (-3.0)).abs() < 1e-3);
        // edge matches don't draw crosses
        assert!(snap.crosses.is_empty());
    }

    #[test]
    fn center_x_match_to_another_element_draws_cross() {
        let sel = Rect::from_min_size(Pos2::new(50.0, 200.0), Vec2::new(40.0, 40.0));
        let artboard = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1000.0));
        // other element centered at (100, 350)
        let other = Rect::from_min_size(Pos2::new(80.0, 330.0), Vec2::new(40.0, 40.0));
        let snap = compute_snap(sel, Vec2::new(25.0, 0.0), artboard, &[other], 6.0);
        // selection center x: 50+20+25 = 95, target 100 -> corr = +5
        assert!((snap.dx - 5.0).abs() < 1e-3);
        assert_eq!(snap.crosses.len(), 1);
        assert_eq!(snap.crosses[0], Pos2::new(100.0, 350.0));
    }

    #[test]
    fn no_snap_when_far_away() {
        let sel = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(50.0, 50.0));
        let artboard = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1000.0));
        let snap = compute_snap(sel, Vec2::new(300.0, 300.0), artboard, &[], 6.0);
        assert_eq!(snap.dx, 0.0);
        assert_eq!(snap.dy, 0.0);
        assert!(snap.guides.is_empty());
    }
}
