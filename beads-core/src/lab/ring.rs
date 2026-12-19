//! A closed ring of wire, like a jump ring or a threaded ring.
//!
//! The ring lies in the x-y plane, centred on the origin.

use super::vec3::V3;
use super::wire::Mark;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug, PartialEq)]
pub struct RingPart {
    /// Wire diameter, mm.
    pub d: f64,
    /// Index into the material library.
    pub material: usize,
    /// The inside diameter of the closed ring, mm.
    pub inner_d: f64,
}

impl RingPart {
    /// The wire in the ring: the circumference of its centre line, mm.
    pub fn length(&self) -> f64 {
        PI * (self.inner_d + self.d)
    }

    /// The centre line, a closed circle (the first point is also the last).
    pub fn centre_line(&self) -> Vec<V3> {
        let r = (self.inner_d + self.d) / 2.0;
        (0..=48)
            .map(|k| {
                let a = TAU * k as f64 / 48.0;
                [r * a.cos(), r * a.sin(), 0.0]
            })
            .collect()
    }

    /// A ring has no bends to mark.
    pub fn marks(&self) -> Vec<Mark> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::vec3::len;

    #[test]
    fn ring_length_is_the_centre_line_circumference() {
        let r = RingPart {
            d: 1.0,
            material: 0,
            inner_d: 6.0,
        };
        assert!((r.length() - 7.0 * std::f64::consts::PI).abs() < 1e-9);
    }

    #[test]
    fn ring_centre_line_is_closed_and_round() {
        let r = RingPart {
            d: 1.0,
            material: 0,
            inner_d: 6.0,
        };
        let line = r.centre_line();
        assert_eq!(line.len(), 49);
        assert!(
            len([
                line[0][0] - line[48][0],
                line[0][1] - line[48][1],
                line[0][2] - line[48][2]
            ]) < 1e-9
        );
        assert!(line.iter().all(|p| (len(*p) - 3.5).abs() < 0.01 && p[2] == 0.0));
        assert!(r.marks().is_empty());
    }
}
