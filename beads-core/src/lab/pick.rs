//! Finding what is under the pointer in a view, and dragging a point there.
//!
//! Everything is in the design's space (a part's placement applied). `uv` is the pointer's place in
//! the view's two coordinates, and `tol_mm` how close counts as on it, both in mm.

use super::design::{Design, Part, PartKind};
use super::edit::move_node;
use super::vec3::V3;
use super::view::View;

type P2 = (f64, f64);

fn dist(a: P2, b: P2) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// How far `p` is from the segment `a`-`b`.
fn dist_to_segment(p: P2, a: P2, b: P2) -> f64 {
    let ab = (b.0 - a.0, b.1 - a.1);
    let len2 = ab.0 * ab.0 + ab.1 * ab.1;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * ab.0 + (p.1 - a.1) * ab.1) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(p, (a.0 + ab.0 * t, a.1 + ab.1 * t))
}

/// A wire's points as the view shows them.
fn wire_points(part: &Part, view: View) -> Vec<P2> {
    match &part.kind {
        PartKind::Wire(w) => w.nodes.iter().map(|n| view.project(part.place.apply(n.p))).collect(),
        _ => Vec::new(),
    }
}

/// The index of the wire point nearest `uv` and within the tolerance (the first of equals).
pub fn pick_node(part: &Part, view: View, uv: P2, tol_mm: f64) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, p) in wire_points(part, view).into_iter().enumerate() {
        let d = dist(p, uv);
        if d <= tol_mm && best.map_or(true, |b| d < b.1) {
            best = Some((i, d));
        }
    }
    best.map(|b| b.0)
}

/// The segment of the wire nearest `uv` within the tolerance, as the index (from 1) of its far point.
pub fn pick_segment(part: &Part, view: View, uv: P2, tol_mm: f64) -> Option<usize> {
    let pts = wire_points(part, view);
    let mut best: Option<(usize, f64)> = None;
    for i in 1..pts.len() {
        let d = dist_to_segment(uv, pts[i - 1], pts[i]);
        if d <= tol_mm && best.map_or(true, |b| d < b.1) {
            best = Some((i, d));
        }
    }
    best.map(|b| b.0)
}

/// The part nearest `uv` within the tolerance: by its centre line (a bead by its edge).
pub fn pick_part(design: &Design, view: View, uv: P2, tol_mm: f64) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, part) in design.parts.iter().enumerate() {
        let d = match &part.kind {
            PartKind::Bead(b) => (dist(view.project(part.place.apply([0.0; 3])), uv) - b.diameter / 2.0).max(0.0),
            _ => {
                let pts: Vec<P2> = part
                    .centre_line()
                    .iter()
                    .map(|&p| view.project(part.place.apply(p)))
                    .collect();
                pts.windows(2)
                    .map(|w| dist_to_segment(uv, w[0], w[1]))
                    .fold(f64::MAX, f64::min)
            }
        };
        if d <= tol_mm && best.map_or(true, |b| d < b.1) {
            best = Some((i, d));
        }
    }
    best.map(|b| b.0)
}

/// Drags wire point `index` so it shows at `uv` in this view; the coordinate the view hides is kept
/// (in the design's space), and the point goes back into the part's own frame.
pub fn drag_node(part: &mut Part, index: usize, view: View, uv: P2) {
    let PartKind::Wire(w) = &part.kind else { return };
    let Some(node) = w.nodes.get(index) else { return };
    let world: V3 = part.place.apply(node.p);
    let local = part.place.inverse(view.unproject(world, uv));
    if let PartKind::Wire(w) = &mut part.kind {
        move_node(w, index, local);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::bead::BeadPart;
    use crate::lab::design::{Part, PartKind, Placement, WirePart};

    fn wire_part(points: &[V3], place: Placement) -> Part {
        Part {
            name: "W".into(),
            kind: PartKind::Wire(WirePart::new(1.0, 0, points)),
            note: String::new(),
            place,
        }
    }

    fn wire3() -> Part {
        wire_part(&[[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], Placement::default())
    }

    fn design(parts: Vec<Part>) -> Design {
        Design {
            name: String::new(),
            hold_mm: 3.0,
            steps: vec![],
            parts,
        }
    }

    #[test]
    fn picks_the_nearest_node_inside_the_tolerance() {
        let p = wire3();
        assert_eq!(pick_node(&p, View::Front, (10.4, 0.0), 1.0), Some(1));
        assert_eq!(pick_node(&p, View::Front, (10.2, 9.7), 1.0), Some(2));
        assert_eq!(pick_node(&p, View::Front, (15.0, 0.0), 1.0), None);
    }

    #[test]
    fn picks_through_a_placement() {
        // Turned a quarter about z and moved: the wire's far end is at (1, 12, 3) in the design.
        let place = Placement {
            origin: [1.0, 2.0, 3.0],
            rot_deg: [0.0, 0.0, 90.0],
        };
        let p = wire_part(&[[0.0; 3], [10.0, 0.0, 0.0]], place);
        assert_eq!(pick_node(&p, View::Front, (1.0, 12.0), 0.5), Some(1));
        assert_eq!(
            pick_node(&p, View::Front, (10.0, 0.0), 0.5),
            None,
            "not where it is in its own frame"
        );
    }

    #[test]
    fn pick_segment_finds_the_segment_end() {
        let p = wire3();
        assert_eq!(pick_segment(&p, View::Front, (5.0, 0.3), 1.0), Some(1));
        assert_eq!(pick_segment(&p, View::Front, (10.2, 5.0), 1.0), Some(2));
        assert_eq!(pick_segment(&p, View::Front, (5.0, 5.0), 1.0), None);
        let coil = Part {
            name: "C".into(),
            kind: PartKind::Coil(crate::lab::coil::CoilPart::new(1.0, 0, 3.0, 1.0)),
            note: String::new(),
            place: Placement::default(),
        };
        assert_eq!(pick_segment(&coil, View::Front, (0.0, 0.0), 50.0), None);
    }

    #[test]
    fn pick_part_prefers_the_nearest() {
        let upper = wire_part(&[[0.0; 3], [10.0, 0.0, 0.0]], Placement::default());
        let lower = wire_part(&[[0.0, 10.0, 0.0], [10.0, 10.0, 0.0]], Placement::default());
        let d = design(vec![upper, lower]);
        assert_eq!(pick_part(&d, View::Front, (5.0, 0.5), 1.0), Some(0));
        assert_eq!(pick_part(&d, View::Front, (5.0, 9.6), 1.0), Some(1));
        assert_eq!(pick_part(&d, View::Front, (5.0, 5.0), 1.0), None);
    }

    #[test]
    fn a_bead_is_picked_inside_its_radius() {
        let bead = Part {
            name: "B".into(),
            kind: PartKind::Bead(BeadPart {
                diameter: 6.0,
                hole_d: 1.0,
                rgb: [1, 2, 3],
            }),
            note: String::new(),
            place: Placement {
                origin: [20.0, 0.0, 0.0],
                rot_deg: [0.0; 3],
            },
        };
        let d = design(vec![bead]);
        assert_eq!(pick_part(&d, View::Front, (22.5, 0.0), 0.5), Some(0));
        assert_eq!(pick_part(&d, View::Front, (30.0, 0.0), 0.5), None);
    }

    #[test]
    fn empty_and_wrong_inputs_give_none() {
        assert_eq!(pick_part(&design(vec![]), View::Top, (0.0, 0.0), 5.0), None);
        let one = wire_part(&[[1.0, 2.0, 3.0]], Placement::default());
        assert_eq!(pick_segment(&one, View::Front, (1.0, 2.0), 5.0), None);
        assert_eq!(
            pick_part(&design(vec![one.clone()]), View::Front, (1.0, 2.0), 5.0),
            None
        );
        // The one point itself is still there to be picked.
        assert_eq!(pick_node(&one, View::Front, (1.0, 2.0), 0.5), Some(0));
        let bead = Part {
            name: "B".into(),
            kind: PartKind::Bead(BeadPart {
                diameter: 4.0,
                hole_d: 1.0,
                rgb: [0; 3],
            }),
            note: String::new(),
            place: Placement::default(),
        };
        assert_eq!(pick_node(&bead, View::Front, (0.0, 0.0), 5.0), None);
        let p = wire3();
        for uv in [(f64::NAN, 0.0), (0.0, f64::INFINITY)] {
            assert_eq!(pick_node(&p, View::Front, uv, 1.0), None);
            assert_eq!(pick_segment(&p, View::Front, uv, 1.0), None);
            assert_eq!(pick_part(&design(vec![p.clone()]), View::Front, uv, 1.0), None);
        }
    }

    fn node_of(p: &Part, i: usize) -> V3 {
        match &p.kind {
            PartKind::Wire(w) => w.nodes[i].p,
            _ => panic!("not a wire"),
        }
    }

    #[test]
    fn drag_changes_two_coordinates_only() {
        let mut p = wire_part(&[[0.0; 3], [3.0, 7.0, 5.0]], Placement::default());
        drag_node(&mut p, 1, View::Top, (1.0, 2.0));
        assert_eq!(node_of(&p, 1), [1.0, 7.0, 2.0]);
    }

    #[test]
    fn drag_a_rotated_part_lands_under_the_pointer() {
        let place = Placement {
            origin: [1.0, 2.0, 3.0],
            rot_deg: [20.0, 0.0, 90.0],
        };
        let mut p = wire_part(&[[0.0; 3], [10.0, 0.0, 0.0]], place);
        drag_node(&mut p, 1, View::Front, (7.0, -4.0));
        let PartKind::Wire(w) = &p.kind else { panic!() };
        let (u, v) = View::Front.project(p.place.apply(w.nodes[1].p));
        assert!((u - 7.0).abs() < 1e-6 && (v + 4.0).abs() < 1e-6, "{u} {v}");
    }

    #[test]
    fn drag_tames_wild_values() {
        let mut p = wire3();
        drag_node(&mut p, 1, View::Front, (f64::NAN, 1e12));
        assert!(node_of(&p, 1).iter().all(|v| v.is_finite() && v.abs() <= 10_000.0));
        drag_node(&mut p, 99, View::Front, (1.0, 1.0)); // not a point: nothing happens, nothing panics
    }
}
