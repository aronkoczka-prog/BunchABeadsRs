//! The design as one 3D picture: every part, the picked one standing out.

use super::design::{Design, PartKind};
use super::library::Library;
use crate::stone::{Scene3d, Tube};

/// A picture of `tubes` and `beads` to turn: the middle of its bounding box is the turning point,
/// and it is fitted to the furthest point plus 3 mm (at least 5 mm).
pub fn scene_from(tubes: Vec<Tube>, beads: Vec<([f64; 3], f64, [u8; 3])>) -> Scene3d {
    let pts: Vec<[f64; 3]> = tubes
        .iter()
        .flat_map(|t| t.pts.iter().copied())
        .chain(beads.iter().map(|b| b.0))
        .collect();
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in &pts {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let centre = if pts.is_empty() {
        [0.0; 3]
    } else {
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]
    };
    let reach = pts
        .iter()
        .map(|p| ((p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2) + (p[2] - centre[2]).powi(2)).sqrt())
        .fold(0.0, f64::max)
        + 3.0;
    Scene3d {
        tubes,
        beads,
        centre,
        shell: [reach, reach, reach, 0.0],
        fit_radius: Some(reach.max(5.0)),
        depth_only: true,
        ..Scene3d::default()
    }
}

/// A colour blended 55% of the way to light grey, to stand back behind the part being worked on.
fn dimmed(c: [u8; 3]) -> [u8; 3] {
    let grey = [200.0, 200.0, 205.0];
    [0, 1, 2].map(|i| (c[i] as f64 * 0.45 + grey[i] * 0.55).round() as u8)
}

/// Every part of the design, placed. With a part `selected`, the others are dimmed.
pub fn design_scene(design: &Design, lib: &Library, selected: Option<usize>) -> Scene3d {
    let (mut tubes, mut beads) = (Vec::new(), Vec::new());
    for (i, part) in design.parts.iter().enumerate() {
        let back = selected.is_some_and(|s| s != i);
        let tint = |c: [u8; 3]| if back { dimmed(c) } else { c };
        match &part.kind {
            PartKind::Bead(b) => beads.push((part.place.apply([0.0; 3]), b.diameter / 2.0, tint(b.rgb))),
            _ => {
                let line: Vec<[f64; 3]> = part.centre_line().iter().map(|&p| part.place.apply(p)).collect();
                if line.len() >= 2 {
                    let rgb = part.material().map_or([128; 3], |m| lib.material(m).rgb);
                    tubes.push(Tube {
                        faces: vec![None; line.len()],
                        pts: line,
                        d: part.wire_d().unwrap_or(1.0),
                        rgb: tint(rgb),
                    });
                }
            }
        }
    }
    scene_from(tubes, beads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::bead::BeadPart;
    use crate::lab::design::{Part, PartKind, Placement};
    use crate::lab::samples::barbed_link_steel;

    #[test]
    fn scene_from_centres_the_parts() {
        let t = Tube {
            pts: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]],
            d: 1.0,
            rgb: [1, 2, 3],
            faces: vec![None; 2],
        };
        let s = scene_from(vec![t], vec![]);
        assert!((s.centre[0] - 5.0).abs() < 1e-9 && s.centre[1].abs() < 1e-9 && s.centre[2].abs() < 1e-9);
        assert!((s.fit_radius.unwrap() - 8.0).abs() < 1e-9, "{:?}", s.fit_radius);
        assert!(s.depth_only);
    }

    #[test]
    fn empty_design_gives_a_usable_scene() {
        let d = Design {
            name: String::new(),
            hold_mm: 3.0,
            parts: vec![],
        };
        let s = design_scene(&d, &Library::default_set(), None);
        assert!(s.fit_radius.unwrap() >= 5.0 && s.centre.iter().all(|v| v.is_finite()));
        assert!(s.tubes.is_empty() && s.beads.is_empty());
    }

    #[test]
    fn selected_part_keeps_its_colour() {
        let (lib, d) = (Library::default_set(), barbed_link_steel());
        let s = design_scene(&d, &lib, Some(0));
        assert_eq!(s.tubes.len(), 3);
        assert_eq!(s.tubes[0].rgb, lib.materials[0].rgb);
        // The others are blended towards light grey.
        let (old, new) = (lib.materials[2].rgb, s.tubes[1].rgb);
        assert_ne!(old, new);
        assert!((0..3).all(|i| (new[i] as i32 - 200).abs() <= (old[i] as i32 - 200).abs()));
        assert!((0..3).any(|i| (new[i] as i32 - 200).abs() < (old[i] as i32 - 200).abs()));
    }

    #[test]
    fn no_selection_dims_nothing() {
        let (lib, d) = (Library::default_set(), barbed_link_steel());
        let s = design_scene(&d, &lib, None);
        assert_eq!(s.tubes[0].rgb, lib.materials[0].rgb);
        assert_eq!(s.tubes[1].rgb, lib.materials[2].rgb);
    }

    #[test]
    fn bead_becomes_a_bead() {
        let d = Design {
            name: String::new(),
            hold_mm: 3.0,
            parts: vec![Part {
                name: "B".into(),
                kind: PartKind::Bead(BeadPart {
                    diameter: 4.0,
                    hole_d: 1.0,
                    rgb: [9, 8, 7],
                }),
                note: String::new(),
                place: Placement {
                    origin: [5.0, 0.0, 0.0],
                    rot_deg: [0.0; 3],
                },
            }],
        };
        let s = design_scene(&d, &Library::default_set(), Some(0));
        assert!(s.tubes.is_empty());
        assert_eq!(s.beads, vec![([5.0, 0.0, 0.0], 2.0, [9, 8, 7])]);
    }
}
