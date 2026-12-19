//! A bead: not wire, so it has a size and a colour but no length to cut.

#[derive(Clone, Debug, PartialEq)]
pub struct BeadPart {
    /// Outside diameter, mm.
    pub diameter: f64,
    /// The hole's diameter, mm (at most 0.9 of the bead).
    pub hole_d: f64,
    pub rgb: [u8; 3],
}

impl BeadPart {
    /// Keeps the sizes sensible: a positive diameter, and a hole that fits inside the bead.
    pub fn clamp(&mut self) {
        if !self.diameter.is_finite() || self.diameter <= 0.0 {
            self.diameter = 1.0;
        }
        self.diameter = self.diameter.min(1000.0);
        self.hole_d = if self.hole_d.is_finite() {
            self.hole_d.clamp(0.0, 0.9 * self.diameter)
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bead_hole_is_clamped_inside_the_bead() {
        let mut b = BeadPart {
            diameter: 4.0,
            hole_d: 9.0,
            rgb: [10, 20, 30],
        };
        b.clamp();
        assert!(b.hole_d <= 0.9 * 4.0 + 1e-9 && b.hole_d >= 0.0);
        let mut n = BeadPart {
            diameter: f64::NAN,
            hole_d: -3.0,
            rgb: [0; 3],
        };
        n.clamp();
        assert!(n.diameter.is_finite() && n.diameter > 0.0 && n.hole_d >= 0.0 && n.hole_d <= 0.9 * n.diameter);
    }
}
