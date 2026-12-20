//! A free wire: a path of points in 3D with a bend radius at each point.
//!
//! The wire's centre line is straight between the points, and each inner
//! point is a bend: a circular arc of the point's radius, tangent to both
//! straights (radius 0 is a sharp corner). Lengths along the wire (`s`) are
//! millimetres from its start.

use super::vec3::{add, any_perpendicular, cross, dot, len, rotate_about, scale, signed_angle, sub, unit, V3};
use std::f64::consts::TAU;

/// A point of the wire, and the centre-line radius of the bend there, mm (0: sharp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub p: V3,
    pub radius: f64,
}

/// How a wire's end is finished. A loop (an eye) or a spiral is made by turning the wire at the
/// end of its straight and curling it round in a plane: `outer_d` is the curl's outside diameter,
/// `plane_deg` turns that plane about the wire (0 is the plane of the nearest bend: the first for a
/// start feature, the last for an end one; for a wire with none, the plane whose normal is
/// [`any_perpendicular`] to the wire).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndFeature {
    Plain,
    Loop { outer_d: f64, plane_deg: f64 },
    Spiral { outer_d: f64, turns: f64, plane_deg: f64 },
}

/// What a mark on the wire stands for. (`Coil` and `Tail` are for coil parts.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkKind {
    Bend { angle_deg: f64, roll_deg: f64, radius: f64 },
    Eye { outer_d: f64 },
    Spiral { outer_d: f64, turns: f64 },
    Coil { turns: f64 },
    Tail,
}

/// A numbered place (or stretch) on a wire, `s` mm from its start; `n` counts from 1 in wire order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub n: usize,
    pub s: f64,
    pub s_end: f64,
    pub kind: MarkKind,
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
    /// The radius the bend ended up with (kept smaller when two arcs share a short straight) and the
    /// one that was asked for.
    pub radius: f64,
    pub requested: f64,
}

/// A piece of the centre line: a straight, a circular arc, or a finished end (sampled points,
/// standing for a length worked out exactly).
#[derive(Clone, Debug)]
pub(crate) enum Elem {
    Line { a: V3, b: V3 },
    Arc { c: V3, u0: V3, ax: V3, r: f64, theta: f64 },
    Poly { pts: Vec<V3>, wire_mm: f64 },
}

impl Elem {
    pub(crate) fn length(&self) -> f64 {
        match self {
            Elem::Line { a, b } => len(sub(*b, *a)),
            Elem::Arc { r, theta, .. } => r * theta,
            Elem::Poly { wire_mm, .. } => *wire_mm,
        }
    }

    /// The point `t` mm along the element.
    pub(crate) fn at(&self, t: f64) -> V3 {
        match self {
            Elem::Line { a, b } => {
                let l = len(sub(*b, *a));
                if l <= 1e-12 {
                    *a
                } else {
                    add(*a, scale(sub(*b, *a), (t / l).clamp(0.0, 1.0)))
                }
            }
            Elem::Arc { c, u0, ax, r, theta } => add(*c, rotate_about(*u0, *ax, (t / r).clamp(0.0, *theta))),
            Elem::Poly { pts, wire_mm } => {
                // The points stand for `wire_mm` of wire: walk them in proportion.
                let sampled: f64 = pts.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
                let mut left = if *wire_mm > 1e-12 {
                    (t / wire_mm).clamp(0.0, 1.0) * sampled
                } else {
                    0.0
                };
                for w in pts.windows(2) {
                    let l = len(sub(w[1], w[0]));
                    if left <= l {
                        return if l > 1e-12 {
                            add(w[0], scale(sub(w[1], w[0]), left / l))
                        } else {
                            w[0]
                        };
                    }
                    left -= l;
                }
                pts.last().copied().unwrap_or([0.0; 3])
            }
        }
    }
}

/// The widest step of an arc in the sampled centre line, radians (5 degrees).
const ARC_STEP: f64 = 5.0 * std::f64::consts::PI / 180.0;

/// The centre-line radius of a loop's or spiral's outermost turn, mm.
fn curl_radius(outer_d: f64, d: f64) -> f64 {
    (outer_d / 2.0 - d / 2.0).max(d)
}

/// The mark for a finished end occupying `s`..`s_end` (none for a plain end).
pub(crate) fn feature_mark(f: &EndFeature, s: f64, s_end: f64) -> Option<Mark> {
    let kind = match *f {
        EndFeature::Plain => return None,
        EndFeature::Loop { outer_d, .. } => MarkKind::Eye { outer_d },
        EndFeature::Spiral { outer_d, turns, .. } => MarkKind::Spiral { outer_d, turns },
    };
    Some(Mark { n: 0, s, s_end, kind })
}

/// The wire a finished end uses, mm: one full circle for a loop, a spiral winding in to the wire's
/// own size for a spiral. (The sideways step that lets the wire pass beside itself in a picture is
/// not counted.)
pub(crate) fn feature_len(f: &EndFeature, d: f64) -> f64 {
    match *f {
        EndFeature::Plain => 0.0,
        EndFeature::Loop { outer_d, .. } => TAU * curl_radius(outer_d, d),
        EndFeature::Spiral { outer_d, turns, .. } => {
            let rc = curl_radius(outer_d, d);
            TAU * turns.max(0.0) * (rc + rc.min(d)) / 2.0
        }
    }
}

/// The points of a finished end, from `tip` (where the straight ends, heading `u`): the wire turns
/// square to `u` and curls round in a plane whose normal is `ref_n` (made square to `u`) turned
/// about `u` by the feature's `plane_deg`. A loop ends back beside `tip`, stepped aside by 0.9 wire
/// diameters along the plane's normal.
pub(crate) fn feature_points(tip: V3, u: V3, ref_n: V3, d: f64, f: &EndFeature) -> Vec<V3> {
    let (outer_d, turns, plane_deg, spiral) = match *f {
        EndFeature::Plain => return Vec::new(),
        EndFeature::Loop { outer_d, plane_deg } => (outer_d, 1.0, plane_deg, false),
        EndFeature::Spiral {
            outer_d,
            turns,
            plane_deg,
        } => (outer_d, turns.max(0.0), plane_deg, true),
    };
    let u = unit(u);
    let rc = curl_radius(outer_d, d);
    let n0 = unit(sub(ref_n, scale(u, dot(ref_n, u))));
    let n0 = if len(n0) < 0.5 { any_perpendicular(u) } else { n0 };
    let n = rotate_about(n0, u, plane_deg.to_radians());
    let w = unit(cross(n, u));
    let total = TAU * turns;
    let steps = ((total / ARC_STEP).ceil() as usize).max(8);
    let r_end = rc.min(d);
    let c = add(tip, scale(u, rc));
    (0..=steps)
        .map(|k| {
            let t = total * k as f64 / steps as f64;
            let frac = if total > 0.0 { t / total } else { 0.0 };
            let r = if spiral { rc + (r_end - rc) * frac } else { rc };
            let lift = if spiral { 0.0 } else { d * 0.9 * frac };
            let round = add(scale(u, -t.cos()), scale(w, t.sin()));
            add(add(c, scale(round, r)), scale(n, lift))
        })
        .collect()
}

/// The centre line of a run of pieces as points, arcs sampled finely.
pub(crate) fn elems_centre_line(elems: &[Elem]) -> Vec<V3> {
    let Some(first) = elems.first() else { return Vec::new() };
    let mut out = vec![first.at(0.0)];
    for e in elems {
        match e {
            Elem::Line { b, .. } => out.push(*b),
            Elem::Arc { theta, r, .. } => {
                let n = (theta / ARC_STEP).ceil().max(1.0) as usize;
                for k in 1..=n {
                    out.push(e.at(r * theta * k as f64 / n as f64));
                }
            }
            // Each finished end starts where the straight before (or after) it ends.
            Elem::Poly { pts, .. } => out.extend(pts.iter().skip(1).copied()),
        }
    }
    out
}

/// The point `s` mm along a run of pieces (kept inside it); `None` when there are none.
pub(crate) fn elems_point_at(elems: &[Elem], s: f64) -> Option<V3> {
    let mut left = if s.is_finite() { s.max(0.0) } else { 0.0 };
    for e in elems {
        let l = e.length();
        if left <= l {
            return Some(e.at(left));
        }
        left -= l;
    }
    elems.last().map(|e| e.at(e.length()))
}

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
    pub(crate) fn layout(&self) -> (Vec<Elem>, Vec<Bend>) {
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
        let mut s = feature_len(&self.start, self.d); // the wire's length up to `cursor`
        let mut prev_normal: Option<V3> = None;
        let mut first_normal: Option<V3> = None;
        // How much straight each bend asks for on either side of its point (the tangent length),
        // before the arcs are fitted between their neighbours.
        let mut want = vec![0.0; pts.len()];
        for k in 1..pts.len() - 1 {
            let a = unit(sub(pts[k].1, pts[k - 1].1));
            let b = unit(sub(pts[k + 1].1, pts[k].1));
            let theta = dot(a, b).clamp(-1.0, 1.0).acos();
            let tan = (theta / 2.0).tan();
            if theta >= 1e-6 && pts[k].2 > 0.0 && tan.is_finite() {
                want[k] = pts[k].2 * tan;
            }
        }
        // Two arcs that share a straight are made smaller, both in proportion, only as far as it
        // takes for them to meet; a bend beside a sharp corner or an end keeps all the straight.
        let fit = |k: usize| {
            let mut f: f64 = 1.0;
            for (from, to) in [(k - 1, k), (k, k + 1)] {
                let l = len(sub(pts[to].1, pts[from].1));
                let need = want[from] + want[to];
                if need > l {
                    f = f.min(l / need);
                }
            }
            f
        };
        for k in 1..pts.len() - 1 {
            let (orig, p, requested) = pts[k];
            let a = unit(sub(p, pts[k - 1].1));
            let b = unit(sub(pts[k + 1].1, p));
            let theta = dot(a, b).clamp(-1.0, 1.0).acos();
            if theta < 1e-6 {
                continue; // in a straight line: not a bend
            }
            let axis = cross(a, b);
            let hairpin = len(axis) < 1e-9; // turned right back: no plane to bend in
            let tan = (theta / 2.0).tan();
            let t = want[k] * fit(k);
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
                requested: requested.max(0.0),
            });
            if normal.is_some() {
                prev_normal = normal;
                first_normal = first_normal.or(normal);
            }
            cursor = te;
            s = s_end;
        }
        let last = pts[pts.len() - 1].1;
        if len(sub(last, cursor)) > 1e-12 {
            elems.push(Elem::Line { a: cursor, b: last });
        }
        // The finished ends: each turns out of the straight at the wire's end.
        if self.start != EndFeature::Plain {
            let u = unit(sub(pts[0].1, pts[1].1));
            let mut f = feature_points(
                pts[0].1,
                u,
                first_normal.unwrap_or_else(|| any_perpendicular(u)),
                self.d,
                &self.start,
            );
            f.reverse(); // the wire's start is the curl's tip
            elems.insert(
                0,
                Elem::Poly {
                    pts: f,
                    wire_mm: feature_len(&self.start, self.d),
                },
            );
        }
        if self.end != EndFeature::Plain {
            let u = unit(sub(last, pts[pts.len() - 2].1));
            let f = feature_points(
                last,
                u,
                prev_normal.unwrap_or_else(|| any_perpendicular(u)),
                self.d,
                &self.end,
            );
            elems.push(Elem::Poly {
                pts: f,
                wire_mm: feature_len(&self.end, self.d),
            });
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
        if elems.is_empty() {
            return self
                .nodes
                .first()
                .filter(|n| n.p.iter().all(|v| v.is_finite()))
                .map(|n| vec![n.p])
                .unwrap_or_default();
        }
        elems_centre_line(&elems)
    }

    /// The bends and finished ends, numbered along the wire from 1.
    pub fn marks(&self) -> Vec<Mark> {
        let (elems, bends) = self.layout();
        self.marks_from(&elems, &bends)
    }

    /// The marks, each with the point on the wire at the middle of it, from one layout.
    pub fn marks_with_points(&self) -> Vec<(Mark, V3)> {
        let (elems, bends) = self.layout();
        self.marks_from(&elems, &bends)
            .into_iter()
            .map(|m| (m, elems_point_at(&elems, (m.s + m.s_end) / 2.0).unwrap_or([0.0; 3])))
            .collect()
    }

    fn marks_from(&self, elems: &[Elem], bends: &[Bend]) -> Vec<Mark> {
        if elems.is_empty() {
            return Vec::new();
        }
        let total: f64 = elems.iter().map(Elem::length).sum();
        let mut v: Vec<Mark> = bends
            .iter()
            .map(|b| Mark {
                n: 0,
                s: b.s_start,
                s_end: b.s_end,
                kind: MarkKind::Bend {
                    angle_deg: b.angle_deg,
                    roll_deg: b.roll_deg,
                    radius: b.radius,
                },
            })
            .collect();
        v.extend(feature_mark(&self.start, 0.0, feature_len(&self.start, self.d)));
        v.extend(feature_mark(&self.end, total - feature_len(&self.end, self.d), total));
        v.sort_by(|a, b| a.s.total_cmp(&b.s));
        for (i, m) in v.iter_mut().enumerate() {
            m.n = i + 1;
        }
        v
    }

    /// The point `s` mm along the wire (kept inside the wire).
    pub fn point_at(&self, s: f64) -> V3 {
        let (elems, _) = self.layout();
        elems_point_at(&elems, s).unwrap_or_else(|| {
            self.nodes.first().map_or([0.0; 3], |n| {
                if n.p.iter().all(|v| v.is_finite()) {
                    n.p
                } else {
                    [0.0; 3]
                }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::vec3::{len, sub};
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
    fn requested_radius_is_reported() {
        let w = rounded(
            &[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 3.0, 0.0], [20.0, 3.0, 0.0]],
            5.0,
        );
        let b = w.bends();
        assert_eq!(b.len(), 2);
        assert!(b.iter().all(|x| x.requested == 5.0 && x.radius < 5.0));
        // A bend that got all it asked for reports the same number twice.
        let sharp = wire(&RIGHT_ANGLE);
        assert_eq!((sharp.bends()[0].requested, sharp.bends()[0].radius), (0.0, 0.0));
    }

    #[test]
    fn exact_reversal_is_finite() {
        let w = rounded(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 0.0, 0.0]], 1.0);
        let b = w.bends();
        assert_eq!(b.len(), 1);
        assert!((b[0].angle_deg - 180.0).abs() < 1e-6 && b[0].radius == 0.0);
        assert!([b[0].s_start, b[0].s_end, b[0].roll_deg].iter().all(|v| v.is_finite()));
        assert!((w.length() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn a_wire_of_unusable_points_has_a_finite_point_at() {
        let w = wire(&[[f64::NAN, 0.0, 0.0], [f64::INFINITY, 1.0, 1.0]]);
        assert_eq!(w.point_at(3.0), [0.0, 0.0, 0.0]);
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
    fn a_sharp_neighbour_does_not_take_room_from_a_bend() {
        let mut w = wire(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 3.0, 0.0], [20.0, 3.0, 0.0]]);
        w.nodes[1].radius = 3.0; // the next corner is sharp, so the whole 3 mm straight is free
        let b = w.bends();
        assert_eq!(b.len(), 2);
        assert!((b[0].radius - 3.0).abs() < 1e-9, "radius {}", b[0].radius);
        assert!(
            (b[0].s_end - b[1].s_start).abs() < 1e-9,
            "the arc should end right at the sharp corner"
        );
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

    fn rod_with_eyes() -> WirePart {
        let mut w = wire(&[[0.0, 0.0, 0.0], [14.0, 0.0, 0.0]]);
        let eye = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        w.start = eye;
        w.end = eye;
        w
    }

    #[test]
    fn eye_wire_length_matches_the_formula() {
        let w = rod_with_eyes();
        assert!(
            (w.length() - (14.0 + 2.0 * 2.0 * PI * 1.75)).abs() < 0.05,
            "{}",
            w.length()
        );
    }

    #[test]
    fn eye_closes_back_beside_the_shaft() {
        let f = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        let tip = [14.0, 0.0, 0.0];
        let pts = feature_points(tip, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 1.0, &f);
        assert!(close(pts[0], tip));
        let gap = len(sub(*pts.last().unwrap(), tip));
        assert!(gap > 0.1 && gap <= 1.0 + 1e-9, "gap {gap}");
        assert!(feature_points(tip, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 1.0, &EndFeature::Plain).is_empty());
    }

    #[test]
    fn eye_marks_span_the_loop() {
        let m = rod_with_eyes().marks();
        let eyes: Vec<&Mark> = m.iter().filter(|x| matches!(x.kind, MarkKind::Eye { .. })).collect();
        assert_eq!(eyes.len(), 2);
        assert_eq!(eyes[0].s, 0.0);
        assert!((eyes[0].s_end - 11.0).abs() < 0.05);
        assert!((eyes[1].s - 25.0).abs() < 0.05 && (eyes[1].s_end - 36.0).abs() < 0.05);
        assert_eq!((eyes[0].n, eyes[1].n), (1, 2));
    }

    #[test]
    fn spiral_is_longer_with_more_turns_and_finite() {
        let length_of = |turns: f64, outer: f64| {
            let mut w = wire(&[[0.0, 0.0, 0.0], [20.0, 0.0, 0.0]]);
            w.end = EndFeature::Spiral {
                outer_d: outer,
                turns,
                plane_deg: 0.0,
            };
            w.length()
        };
        assert!(length_of(3.0, 8.0) > length_of(1.5, 8.0));
        assert!(length_of(1.5, 8.0) > 20.0);
        assert!(length_of(1.5, 2.0).is_finite());
    }

    #[test]
    fn marks_are_numbered_in_wire_order() {
        let mut w = wire(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [20.0, 10.0, 0.0]]);
        w.end = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        let m = w.marks();
        assert_eq!(m.len(), 3);
        assert!(m.windows(2).all(|p| p[0].s < p[1].s));
        assert_eq!(m.iter().map(|x| x.n).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert!(matches!(m[0].kind, MarkKind::Bend { .. }) && matches!(m[2].kind, MarkKind::Eye { .. }));
        assert!((m[0].s - 10.0).abs() < 1e-9 && (m[1].s - 20.0).abs() < 1e-9 && (m[2].s - 30.0).abs() < 0.05);
    }

    #[test]
    fn loop_plane_follows_plane_deg() {
        let spread = |pts: &[V3], k: usize| {
            let v: Vec<f64> = pts.iter().map(|p| p[k]).collect();
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        // The loop's plane normal is z at 0 degrees, y at 90: across the plane the loop only
        // steps aside by 0.9 wire diameters (so the wire passes beside itself).
        for (deg, thin, wide) in [(0.0, 2usize, 1usize), (90.0, 1, 2)] {
            let mut w = wire(&[[0.0, 0.0, 0.0], [20.0, 0.0, 0.0]]);
            w.end = EndFeature::Loop {
                outer_d: 4.5,
                plane_deg: deg,
            };
            let line = w.centre_line();
            let eye = &line[2..];
            assert!(spread(eye, thin) <= 0.9 + 1e-9, "{deg}: thin {}", spread(eye, thin));
            assert!(
                (spread(eye, wide) - 3.5).abs() < 0.1,
                "{deg}: wide {}",
                spread(eye, wide)
            );
        }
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
