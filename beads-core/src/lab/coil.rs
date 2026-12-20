//! A coil of wire wound on a mandrel (usually the wire it will sit on), its two ends leaving as
//! tails, like the barbs of barbed wire.
//!
//! The coil's axis is x and its middle is the origin. The wire runs: tail A (and whatever finishes
//! its end), the coil, tail B (and its end).

use super::vec3::{add, scale, sub, unit, V3};
use super::wire::{elems_centre_line, elems_point_at, feature_len, feature_mark, feature_points, Elem};
pub use super::wire::{EndFeature, Mark, MarkKind};
use std::f64::consts::TAU;

/// The widest step of the sampled helix, radians (5 degrees).
const HELIX_STEP: f64 = 5.0 * std::f64::consts::PI / 180.0;

#[derive(Clone, Debug, PartialEq)]
pub struct CoilPart {
    /// Wire diameter, mm.
    pub d: f64,
    /// Index into the material library.
    pub material: usize,
    /// Turns of the coil (a half turn more puts the two tails on opposite sides).
    pub turns: f64,
    /// The diameter of what it is wound on, mm.
    pub mandrel_d: f64,
    /// Centre to centre of neighbouring turns along the axis, mm (the wire's own size: touching).
    pub pitch: f64,
    /// The straight tails' lengths, mm.
    pub tail_a: f64,
    pub tail_b: f64,
    /// How far each tail leans away from the coil along the axis, degrees.
    pub lean_deg: f64,
    /// Where the coil starts round the axis, degrees.
    pub phase_deg: f64,
    pub end_a: EndFeature,
    pub end_b: EndFeature,
}

impl CoilPart {
    pub fn new(d: f64, material: usize, turns: f64, mandrel_d: f64) -> CoilPart {
        CoilPart {
            d,
            material,
            turns,
            mandrel_d,
            pitch: d,
            tail_a: 4.0,
            tail_b: 4.0,
            lean_deg: 28.6,
            phase_deg: 0.0,
            end_a: EndFeature::Plain,
            end_b: EndFeature::Plain,
        }
    }

    /// The centre-line radius of the coil.
    fn rs(&self) -> f64 {
        self.mandrel_d / 2.0 + self.d / 2.0
    }

    fn turns(&self) -> f64 {
        if self.turns.is_finite() {
            self.turns.max(0.0)
        } else {
            0.0
        }
    }

    /// The wire in the coil, mm.
    fn coil_mm(&self) -> f64 {
        self.turns() * ((TAU * self.rs()).powi(2) + self.pitch.powi(2)).sqrt()
    }

    /// The point of the coil `t` radians along it.
    fn helix(&self, t: f64) -> V3 {
        let total = TAU * self.turns();
        let x = if total > 0.0 {
            self.turns() * self.pitch * (t / total - 0.5)
        } else {
            0.0
        };
        let phi = self.phase_deg.to_radians() + t;
        [x, self.rs() * phi.cos(), self.rs() * phi.sin()]
    }

    /// The pieces of the wire in order, and where tail A and tail B leave the coil.
    fn pieces(&self) -> Vec<Elem> {
        let total = TAU * self.turns();
        let lean = self.lean_deg.to_radians();
        let tail = |t: f64, axial: f64, mm: f64| {
            let phi = self.phase_deg.to_radians() + t;
            let out = [axial * lean.sin(), lean.cos() * phi.cos(), lean.cos() * phi.sin()];
            let from = self.helix(t);
            let u = unit(out);
            // The coil's direction of travel there: a curl turns in the plane square to it.
            let tangent = unit(sub(self.helix(t + 1e-3), self.helix(t - 1e-3)));
            (from, u, tangent, add(from, scale(u, mm.max(0.0))))
        };
        let (from_a, u_a, tan_a, tip_a) = tail(0.0, -1.0, self.tail_a);
        let (from_b, u_b, tan_b, tip_b) = tail(total, 1.0, self.tail_b);
        let steps = ((total / HELIX_STEP).ceil() as usize).max(8);
        let coil: Vec<V3> = (0..=steps)
            .map(|k| self.helix(total * k as f64 / steps as f64))
            .collect();
        let mut elems = Vec::new();
        if self.end_a != EndFeature::Plain {
            let mut f = feature_points(tip_a, u_a, tan_a, self.d, &self.end_a);
            f.reverse(); // the wire's start is the curl's tip
            elems.push(Elem::Poly {
                pts: f,
                wire_mm: feature_len(&self.end_a, self.d),
            });
        }
        elems.push(Elem::Line { a: tip_a, b: from_a });
        elems.push(Elem::Poly {
            pts: coil,
            wire_mm: self.coil_mm(),
        });
        elems.push(Elem::Line { a: from_b, b: tip_b });
        if self.end_b != EndFeature::Plain {
            let f = feature_points(tip_b, u_b, tan_b, self.d, &self.end_b);
            elems.push(Elem::Poly {
                pts: f,
                wire_mm: feature_len(&self.end_b, self.d),
            });
        }
        elems
    }

    /// The wire in the coil part, mm.
    pub fn length(&self) -> f64 {
        self.pieces().iter().map(Elem::length).sum()
    }

    /// The centre line from tail A's tip to tail B's tip.
    pub fn centre_line(&self) -> Vec<V3> {
        elems_centre_line(&self.pieces())
    }

    /// The point `s` mm along the wire (kept inside it).
    pub fn point_at(&self, s: f64) -> V3 {
        elems_point_at(&self.pieces(), s).unwrap_or([0.0; 3])
    }

    /// The marks, each with the point on the wire at the middle of it, from one set of pieces.
    pub fn marks_with_points(&self) -> Vec<(Mark, V3)> {
        let pieces = self.pieces();
        self.marks()
            .into_iter()
            .map(|m| (m, elems_point_at(&pieces, (m.s + m.s_end) / 2.0).unwrap_or([0.0; 3])))
            .collect()
    }

    /// Tail, coil, tail, numbered along the wire.
    pub fn marks(&self) -> Vec<Mark> {
        let (la, lb) = (feature_len(&self.end_a, self.d), feature_len(&self.end_b, self.d));
        let s1 = la + self.tail_a.max(0.0);
        let s2 = s1 + self.coil_mm();
        let s3 = s2 + self.tail_b.max(0.0);
        let total = s3 + lb;
        // A curl on a tail's end is marked by itself; the tail is the straight before it.
        let mut marks: Vec<Mark> = Vec::new();
        marks.extend(feature_mark(&self.end_a, 0.0, la));
        marks.push(Mark {
            n: 0,
            s: la,
            s_end: s1,
            kind: MarkKind::Tail,
        });
        marks.push(Mark {
            n: 0,
            s: s1,
            s_end: s2,
            kind: MarkKind::Coil { turns: self.turns() },
        });
        marks.push(Mark {
            n: 0,
            s: s2,
            s_end: s3,
            kind: MarkKind::Tail,
        });
        marks.extend(feature_mark(&self.end_b, s3, total));
        for (i, m) in marks.iter_mut().enumerate() {
            m.n = i + 1;
        }
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::vec3::{dot, len, sub, V3};

    fn coil() -> CoilPart {
        CoilPart::new(1.0, 0, 3.5, 1.0)
    }

    /// The part of `v` square to the coil's axis (x).
    fn radial(v: V3) -> V3 {
        [0.0, v[1], v[2]]
    }

    #[test]
    fn coil_length_matches_the_formula() {
        let expected = 3.5 * ((2.0 * std::f64::consts::PI * 1.0).powi(2) + 1.0).sqrt() + 4.0 + 4.0;
        assert!(
            (coil().length() - expected).abs() < 0.05,
            "{} vs {expected}",
            coil().length()
        );
        assert!((expected - 30.27).abs() < 0.01);
    }

    #[test]
    fn coil_hugs_the_mandrel() {
        let line = coil().centre_line();
        // The middle of the line is in the coil: its centre line is rs from the axis.
        let mid = line[line.len() / 2];
        assert!((len(radial(mid)) - 1.0).abs() < 0.01, "{}", len(radial(mid)));
        // The tail's tip stands well out from it.
        assert!(len(radial(line[0])) > 1.0 + 3.0);
        assert!(len(radial(*line.last().unwrap())) > 1.0 + 3.0);
    }

    #[test]
    fn half_turn_puts_the_tails_on_opposite_sides() {
        let sides = |turns: f64| {
            let c = CoilPart::new(1.0, 0, turns, 1.0);
            let line = c.centre_line();
            let tail_a = radial(sub(line[0], line[1]));
            let n = line.len();
            let tail_b = radial(sub(line[n - 1], line[n - 2]));
            dot(tail_a, tail_b)
        };
        assert!(sides(3.5) < 0.0);
        assert!(sides(3.0) > 0.0);
    }

    #[test]
    fn coil_marks_cover_tail_coil_tail() {
        let m = coil().marks();
        assert_eq!(m.len(), 3);
        assert!(matches!(m[0].kind, MarkKind::Tail) && matches!(m[2].kind, MarkKind::Tail));
        assert!(matches!(m[1].kind, MarkKind::Coil { .. }));
        assert!(m.windows(2).all(|p| p[0].s < p[1].s));
        assert!((m[1].s_end - m[1].s - 22.27).abs() < 0.05);
        assert_eq!(m.iter().map(|x| x.n).collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn curl_on_a_tail_adds_length() {
        let mut c = coil();
        let plain = c.length();
        c.end_a = EndFeature::Spiral {
            outer_d: 3.0,
            turns: 1.5,
            plane_deg: 0.0,
        };
        assert!(c.length() > plain + 5.0 && c.length().is_finite());
        assert!(c.centre_line().iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn end_features_get_their_own_marks() {
        let mut c = coil();
        c.end_a = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        c.end_b = EndFeature::Spiral {
            outer_d: 3.0,
            turns: 1.5,
            plane_deg: 0.0,
        };
        let m = c.marks();
        let kinds: Vec<&str> = m
            .iter()
            .map(|x| match x.kind {
                MarkKind::Eye { .. } => "eye",
                MarkKind::Tail => "tail",
                MarkKind::Coil { .. } => "coil",
                MarkKind::Spiral { .. } => "spiral",
                MarkKind::Bend { .. } => "bend",
            })
            .collect();
        assert_eq!(kinds, vec!["eye", "tail", "coil", "tail", "spiral"]);
        assert_eq!(m.iter().map(|x| x.n).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
        assert!(m.windows(2).all(|p| p[0].s_end <= p[1].s + 1e-9));
        assert!((m[0].s_end - 2.0 * std::f64::consts::PI * 1.75).abs() < 0.01);
        assert!((m[4].s_end - c.length()).abs() < 1e-6);
    }

    #[test]
    fn coil_point_at_hits_the_ends() {
        let c = coil();
        let line = c.centre_line();
        let (first, last) = (line[0], *line.last().unwrap());
        let (p0, p1) = (c.point_at(0.0), c.point_at(c.length()));
        assert!(len(sub(p0, first)) < 1e-6 && len(sub(p1, last)) < 1e-6);
    }
}
