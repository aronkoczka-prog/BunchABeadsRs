//! A free wire: a path of points in 3D with a bend radius at each point.
//!
//! The wire's centre line is straight between the points, and each inner
//! point is a bend: a circular arc of the point's radius, tangent to both
//! straights (radius 0 is a sharp corner). Lengths along the wire (`s`) are
//! millimetres from its start.

use super::vec3::{add, cross, dot, len, rotate_about, scale, signed_angle, sub, unit, V3};

/// A point of the wire, and the centre-line radius of the bend there, mm (0: sharp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub p: V3,
    pub radius: f64,
}

/// How a wire's end is finished.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndFeature {
    Plain,
}

/// One physical piece of wire.
#[derive(Clone, Debug, PartialEq)]
pub struct WirePart {
    /// Wire diameter, mm.
    pub d: f64,
    /// Index into the material library.
    pub material: usize,
    pub nodes: Vec<Node>,
    pub start: EndFeature,
    pub end: EndFeature,
}

/// One bend, as measured data. `s_start`..`s_end` is where the wire curves (equal for a sharp
/// bend); `angle_deg` is how far the wire turns; `roll_deg` is how far the bend's plane is
/// turned about the wire from the previous bend's plane (0 for the first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub node: usize,
    pub s_start: f64,
    pub s_end: f64,
    pub angle_deg: f64,
    pub roll_deg: f64,
    pub radius: f64,
}

/// A piece of the centre line: a straight, or a circular arc.
#[derive(Clone, Copy, Debug)]
enum Elem {
    Line { a: V3, b: V3 },
    Arc { c: V3, u0: V3, ax: V3, r: f64, theta: f64 },
}

impl Elem {
    fn length(&self) -> f64 {
        match *self {
            Elem::Line { a, b } => len(sub(b, a)),
            Elem::Arc { r, theta, .. } => r * theta,
        }
    }

    /// The point `t` mm along the element.
    fn at(&self, t: f64) -> V3 {
        match *self {
            Elem::Line { a, b } => {
                let l = len(sub(b, a));
                if l <= 1e-12 {
                    a
                } else {
                    add(a, scale(sub(b, a), (t / l).clamp(0.0, 1.0)))
                }
            }
            Elem::Arc { c, u0, ax, r, theta } => add(c, rotate_about(u0, ax, (t / r).clamp(0.0, theta))),
        }
    }
}

/// The widest step of an arc in the sampled centre line, radians (5 degrees).
const ARC_STEP: f64 = 5.0 * std::f64::consts::PI / 180.0;

impl WirePart {
    /// A wire through `points`, every bend sharp, the ends plain.
    pub fn new(d: f64, material: usize, points: &[V3]) -> WirePart {
        WirePart {
            d,
            material,
            nodes: points.iter().map(|&p| Node { p, radius: 0.0 }).collect(),
            start: EndFeature::Plain,
            end: EndFeature::Plain,
        }
    }

    /// The straights and arcs of the centre line, and the bends, in wire order. Points that repeat
    /// the one before are skipped, a point in a straight line is no bend, and a radius too big for
    /// the straights either side of it is made smaller.
    fn layout(&self) -> (Vec<Elem>, Vec<Bend>) {
        // The points, without repeats; each keeps its place in `nodes`.
        let mut pts: Vec<(usize, V3, f64)> = Vec::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if !n.p.iter().all(|v| v.is_finite()) {
                continue;
            }
            if pts.last().map_or(true, |l| len(sub(n.p, l.1)) > 1e-9) {
                pts.push((i, n.p, n.radius));
            }
        }
        let (mut elems, mut bends): (Vec<Elem>, Vec<Bend>) = (Vec::new(), Vec::new());
        if pts.len() < 2 {
            return (elems, bends);
        }
        let mut cursor = pts[0].1;
        let mut s = 0.0; // the wire's length up to `cursor`
        let mut prev_normal: Option<V3> = None;
        for k in 1..pts.len() - 1 {
            let (orig, p, radius) = pts[k];
            let a = unit(sub(p, pts[k - 1].1));
            let b = unit(sub(pts[k + 1].1, p));
            let theta = dot(a, b).clamp(-1.0, 1.0).acos();
            if theta < 1e-6 {
                continue; // in a straight line: not a bend
            }
            let axis = cross(a, b);
            let hairpin = len(axis) < 1e-9; // turned right back: no plane to bend in
                                            // Room for the arc: half of each straight shared with another bend, all of an end one.
            let room = |from: usize, to: usize, other: usize| {
                let l = len(sub(pts[to].1, pts[from].1));
                if other == 0 || other == pts.len() - 1 {
                    l
                } else {
                    l * 0.5
                }
            };
            let limit = room(k - 1, k, k - 1).min(room(k, k + 1, k + 1));
            let tan = (theta / 2.0).tan();
            let mut t = if radius > 0.0 && tan.is_finite() {
                radius * tan
            } else {
                0.0
            };
            t = t.min(limit);
            let r_eff = if !hairpin && tan.is_finite() && tan > 1e-12 {
                t / tan
            } else {
                0.0
            };
            let t = if r_eff > 0.0 { t } else { 0.0 };
            let (ts, te) = (sub(p, scale(a, t)), add(p, scale(b, t)));
            let straight = len(sub(ts, cursor));
            if straight > 1e-12 {
                elems.push(Elem::Line { a: cursor, b: ts });
            }
            let s_start = s + straight;
            let mut s_end = s_start;
            if r_eff > 0.0 {
                let m = unit(sub(b, scale(a, dot(a, b))));
                let ax = unit(axis);
                elems.push(Elem::Arc {
                    c: add(ts, scale(m, r_eff)),
                    u0: scale(m, -r_eff),
                    ax,
                    r: r_eff,
                    theta,
                });
                s_end = s_start + r_eff * theta;
            }
            let normal = (!hairpin).then(|| unit(axis));
            let roll = match (prev_normal, normal) {
                (Some(n0), Some(n1)) => signed_angle(n0, n1, a).to_degrees(),
                _ => 0.0,
            };
            bends.push(Bend {
                node: orig,
                s_start,
                s_end,
                angle_deg: theta.to_degrees(),
                roll_deg: roll,
                radius: r_eff,
            });
            if normal.is_some() {
                prev_normal = normal;
            }
            cursor = te;
            s = s_end;
        }
        let last = pts[pts.len() - 1].1;
        if len(sub(last, cursor)) > 1e-12 {
            elems.push(Elem::Line { a: cursor, b: last });
        }
        (elems, bends)
    }

    /// The bends in wire order.
    pub fn bends(&self) -> Vec<Bend> {
        self.layout().1
    }

    /// The wire's length along its centre line, mm.
    pub fn length(&self) -> f64 {
        self.layout().0.iter().map(Elem::length).sum()
    }

    /// The centre line as points, arcs sampled finely.
    pub fn centre_line(&self) -> Vec<V3> {
        let (elems, _) = self.layout();
        let Some(first) = elems.first() else {
            return self
                .nodes
                .first()
                .filter(|n| n.p.iter().all(|v| v.is_finite()))
                .map(|n| vec![n.p])
                .unwrap_or_default();
        };
        let mut out = vec![first.at(0.0)];
        for e in &elems {
            match *e {
                Elem::Line { b, .. } => out.push(b),
                Elem::Arc { theta, r, .. } => {
                    let n = (theta / ARC_STEP).ceil().max(1.0) as usize;
                    for k in 1..=n {
                        out.push(e.at(r * theta * k as f64 / n as f64));
                    }
                }
            }
        }
        out
    }

    /// The point `s` mm along the wire (kept inside the wire).
    pub fn point_at(&self, s: f64) -> V3 {
        let (elems, _) = self.layout();
        let mut left = if s.is_finite() { s.max(0.0) } else { 0.0 };
        for e in &elems {
            let l = e.length();
            if left <= l {
                return e.at(left);
            }
            left -= l;
        }
        match elems.last() {
            Some(e) => e.at(e.length()),
            None => self.nodes.first().map_or([0.0; 3], |n| n.p),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn wire(points: &[V3]) -> WirePart {
        WirePart::new(1.0, 0, points)
    }

    /// The same, every inner point bent with radius `r`.
    fn rounded(points: &[V3], r: f64) -> WirePart {
        let mut w = wire(points);
        let n = w.nodes.len();
        for node in w.nodes.iter_mut().take(n.saturating_sub(1)).skip(1) {
            node.radius = r;
        }
        w
    }

    fn close(a: V3, b: V3) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-6)
    }

    const RIGHT_ANGLE: [V3; 3] = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 20.0, 0.0]];

    #[test]
    fn straight_wire_length_and_no_bends() {
        let w = wire(&[[0.0, 0.0, 0.0], [30.0, 0.0, 0.0]]);
        assert!((w.length() - 30.0).abs() < 1e-9);
        assert!(w.bends().is_empty());
    }

    #[test]
    fn sharp_right_angle() {
        let w = wire(&RIGHT_ANGLE);
        assert!((w.length() - 30.0).abs() < 1e-9);
        let b = w.bends();
        assert_eq!(b.len(), 1);
        assert!((b[0].angle_deg - 90.0).abs() < 1e-6);
        assert!((b[0].s_start - 10.0).abs() < 1e-9 && (b[0].s_end - 10.0).abs() < 1e-9);
        assert_eq!(b[0].roll_deg, 0.0);
        assert_eq!(b[0].node, 1);
    }

    #[test]
    fn rounded_right_angle_length() {
        let w = rounded(&RIGHT_ANGLE, 2.0);
        assert!(
            (w.length() - (10.0 + 20.0 - 4.0 + PI)).abs() < 0.01,
            "length {}",
            w.length()
        );
        let b = &w.bends()[0];
        assert!((b.s_start - 8.0).abs() < 1e-6);
        assert!((b.s_end - (8.0 + PI)).abs() < 1e-6);
        assert!((b.radius - 2.0).abs() < 1e-9);
    }

    #[test]
    fn roll_between_bends() {
        // Left then right in one plane: the bend planes face opposite ways.
        let zigzag = wire(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [20.0, 10.0, 0.0]]);
        assert!((zigzag.bends()[1].roll_deg.abs() - 180.0).abs() < 1e-6);
        // Two turns the same way in one plane: no roll.
        let spiral = wire(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]]);
        assert!(spiral.bends()[1].roll_deg.abs() < 1e-6);
        // A turn out of the plane: a quarter turn of roll.
        let twist = wire(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [10.0, 10.0, 10.0]]);
        assert!((twist.bends()[1].roll_deg.abs() - 90.0).abs() < 1e-6);
    }

    #[test]
    fn collinear_node_is_no_bend() {
        let w = wire(&[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [10.0, 0.0, 0.0]]);
        assert!(w.bends().is_empty());
        assert!((w.length() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn hairpin_is_finite() {
        let w = rounded(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.1, 0.0]], 1.0);
        assert!(w.length().is_finite());
        for b in w.bends() {
            assert!([b.s_start, b.s_end, b.angle_deg, b.roll_deg, b.radius]
                .iter()
                .all(|v| v.is_finite()));
        }
        assert!(w.centre_line().iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn overlapping_arcs_clamp_the_radius() {
        let w = rounded(
            &[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 3.0, 0.0], [20.0, 3.0, 0.0]],
            5.0,
        );
        let b = w.bends();
        assert_eq!(b.len(), 2);
        assert!(b.iter().all(|x| x.s_start <= x.s_end));
        assert!(b[0].s_end <= b[1].s_start + 1e-9, "{b:?}");
        assert!(b[0].radius < 5.0 && w.length().is_finite());
    }

    #[test]
    fn degenerate_inputs_do_not_panic() {
        for pts in [vec![], vec![[1.0, 2.0, 3.0]], vec![[1.0, 2.0, 3.0], [1.0, 2.0, 3.0]]] {
            let w = wire(&pts);
            assert_eq!(w.length(), 0.0);
            assert!(w.bends().is_empty());
            let _ = w.centre_line();
            let _ = w.point_at(5.0);
        }
        // A repeated point is just skipped.
        let w = wire(&[[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]);
        assert!((w.length() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn point_at_walks_the_wire() {
        let w = wire(&RIGHT_ANGLE);
        assert!(close(w.point_at(10.0), [10.0, 0.0, 0.0]));
        assert!(close(w.point_at(20.0), [10.0, 10.0, 0.0]));
        assert!(close(w.point_at(-5.0), [0.0, 0.0, 0.0]));
        assert!(close(w.point_at(99.0), [10.0, 20.0, 0.0]));
    }

    #[test]
    fn centre_line_follows_the_arc() {
        let w = rounded(&RIGHT_ANGLE, 2.0);
        let line = w.centre_line();
        assert!(close(line[0], [0.0, 0.0, 0.0]) && close(*line.last().unwrap(), [10.0, 20.0, 0.0]));
        // The middle of the arc is r*(1 - 1/sqrt(2)) in from the corner.
        let mid = w.point_at(8.0 + PI / 2.0);
        let corner = [10.0, 0.0, 0.0];
        let dist = ((mid[0] - corner[0]).powi(2) + (mid[1] - corner[1]).powi(2)).sqrt();
        assert!((dist - 2.0 * (2f64.sqrt() - 1.0)).abs() < 1e-6, "{dist}");
    }
}
