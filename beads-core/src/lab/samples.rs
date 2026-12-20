//! Ready-made designs to look at and start from.

use super::coil::CoilPart;
use super::design::{Design, EndFeature, Part, PartKind, Placement, WirePart};

/// The numbers of a barbed rod link: a rod with an eye at each end, and coils of thinner wire
/// wound on its shaft, their ends standing out.
#[derive(Clone, Debug, PartialEq)]
pub struct BarbedSpec {
    /// The rod's and the barb wire's diameters, mm.
    pub d_rod: f64,
    pub d_barb: f64,
    /// The rod from the outside of one eye to the outside of the other, mm.
    pub rod_mm: f64,
    /// An eye's outside diameter, mm.
    pub eye_mm: f64,
    /// Coils on the shaft, how far each tail stands out (mm) and the turns in a coil.
    pub barbs: usize,
    pub barb_mm: f64,
    pub wraps: f64,
}

/// The barbed rod link: part 0 is the rod, then one coil part per barb, each placed on the
/// shaft, evenly spaced, and turned a quarter turn more than the one before.
pub fn barbed_link(spec: &BarbedSpec) -> Design {
    let ro = spec.eye_mm / 2.0;
    let rc = (ro - spec.d_rod / 2.0).max(spec.d_rod);
    // The shaft runs between the two eyes' junctions; the loops curl outwards from them.
    let (x0, x1) = (ro + rc, spec.rod_mm - ro - rc);
    let mut rod = WirePart::new(spec.d_rod, 0, &[[x0, 0.0, 0.0], [x1, 0.0, 0.0]]);
    let eye = EndFeature::Loop {
        outer_d: spec.eye_mm,
        plane_deg: 0.0,
    };
    rod.start = eye;
    rod.end = eye;
    let mut parts = vec![Part {
        name: "Rúd".into(),
        kind: PartKind::Wire(rod),
        note: String::new(),
        place: Placement::default(),
    }];
    for i in 0..spec.barbs {
        let mut coil = CoilPart::new(spec.d_barb, 2, spec.wraps, spec.d_rod);
        coil.tail_a = spec.barb_mm;
        coil.tail_b = spec.barb_mm;
        coil.lean_deg = 0.5f64.to_degrees();
        coil.phase_deg = 90.0 * i as f64;
        parts.push(Part {
            name: format!("Tüske-tekercs {}", i + 1),
            kind: PartKind::Coil(coil),
            note: String::new(),
            place: Placement {
                origin: [x0 + (x1 - x0) * (i + 1) as f64 / (spec.barbs + 1) as f64, 0.0, 0.0],
                rot_deg: [0.0; 3],
            },
        });
    }
    Design {
        name: "Tüskés szem".into(),
        hold_mm: 3.0,
        steps: vec![],
        parts,
    }
}

/// The barbed link in 1.0 mm steel rod with brass barbs, as in the design discussion: a 22 mm rod,
/// 4.5 mm eyes, two coils of 3.5 turns with 4 mm tails.
pub fn barbed_link_steel() -> Design {
    barbed_link(&BarbedSpec {
        d_rod: 1.0,
        d_barb: 1.0,
        rod_mm: 22.0,
        eye_mm: 4.5,
        barbs: 2,
        barb_mm: 4.0,
        wraps: 3.5,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::design::{MarkKind, PartKind};
    use crate::lab::library::Library;
    use crate::linkchain::LinkType;
    use crate::wire::gauge_mm;

    fn cut(d: &Design, i: usize) -> f64 {
        d.parts[i].cut_length(d.hold_mm).unwrap()
    }

    #[test]
    fn steel_sample_matches_the_mockup_numbers() {
        let d = barbed_link_steel();
        assert_eq!(d.parts.len(), 3);
        assert!((cut(&d, 0) - 42.0).abs() < 0.1, "rod {}", cut(&d, 0));
        assert!((cut(&d, 1) - 36.3).abs() < 0.1, "coil {}", cut(&d, 1));
        let eyes: Vec<_> = d.parts[0]
            .marks()
            .into_iter()
            .filter(|m| matches!(m.kind, MarkKind::Eye { .. }))
            .collect();
        assert_eq!(eyes.len(), 2);
        assert!((eyes[0].s_end - 11.0).abs() < 0.05);
    }

    fn default_spec() -> BarbedSpec {
        let l = LinkType::default();
        BarbedSpec {
            d_rod: gauge_mm(l.gauge),
            d_barb: gauge_mm(l.barb_gauge),
            rod_mm: l.rod_mm,
            eye_mm: l.eye_mm,
            barbs: l.barbs,
            barb_mm: l.barb_mm,
            wraps: l.barb_wraps,
        }
    }

    #[test]
    fn agrees_with_the_chain_links_model() {
        let l = LinkType::default();
        let d = barbed_link(&default_spec());
        let cuts = l.cuts();
        assert!(
            (cut(&d, 0) - cuts.rod_mm).abs() < 0.3,
            "rod {} vs {}",
            cut(&d, 0),
            cuts.rod_mm
        );
        for i in 1..=l.barbs {
            assert!(
                (cut(&d, i) - cuts.barb_mm).abs() < 0.3,
                "coil {} vs {}",
                cut(&d, i),
                cuts.barb_mm
            );
        }
    }

    #[test]
    fn coils_sit_on_the_shaft() {
        let l = LinkType::default();
        let d = barbed_link(&default_spec());
        let xs: Vec<f64> = d.parts[1..].iter().map(|p| p.place.origin[0]).collect();
        let want = l.barb_x();
        assert_eq!(xs.len(), want.len());
        for (x, w) in xs.iter().zip(&want) {
            assert!((x - w).abs() < 0.01, "{x} vs {w}");
        }
        assert!(xs.windows(2).all(|p| p[0] < p[1]));
        assert!(d.parts[1..]
            .iter()
            .all(|p| matches!(p.kind, PartKind::Coil(_)) && p.place.origin[1] == 0.0));
    }

    #[test]
    fn sample_round_trips_through_save() {
        let lib = Library::default_set();
        let d = barbed_link_steel();
        assert_eq!(Design::read(&d.write(), &lib), d);
    }
}
