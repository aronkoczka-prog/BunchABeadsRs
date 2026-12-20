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
pub(crate) fn dimmed(c: [u8; 3]) -> [u8; 3] {
    let grey = [200.0, 200.0, 205.0];
    [0, 1, 2].map(|i| (c[i] as f64 * 0.45 + grey[i] * 0.55).round() as u8)
}

/// `pts` with extra points along every segment longer than `step`, so none is longer. The painter
/// sorts a tube in pieces cut at its points; a long straight piece (a rod's shaft) would be sorted
/// as one by its middle depth, and a coil wound on it would be drawn wrongly over or under it.
pub(crate) fn densify(pts: &[[f64; 3]], step: f64) -> Vec<[f64; 3]> {
    let mut out = Vec::with_capacity(pts.len());
    for w in pts.windows(2) {
        out.push(w[0]);
        let l = ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2) + (w[1][2] - w[0][2]).powi(2)).sqrt();
        // A length that is not a number gives 0 pieces; a huge one is capped.
        let n = ((l / step).ceil() as usize).min(10_000);
        for k in 1..n {
            let t = k as f64 / n as f64;
            out.push([0, 1, 2].map(|i| w[0][i] + (w[1][i] - w[0][i]) * t));
        }
    }
    if let Some(&last) = pts.last() {
        out.push(last);
    }
    out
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
                let d = part.wire_d().unwrap_or(1.0);
                let line: Vec<[f64; 3]> = part.centre_line().iter().map(|&p| part.place.apply(p)).collect();
                let line = densify(&line, (d / 2.0).max(0.25));
                if line.len() >= 2 {
                    let rgb = part.material().map_or([128; 3], |m| lib.material(m).rgb);
                    tubes.push(Tube {
                        faces: vec![None; line.len()],
                        pts: line,
                        d,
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
    fn densify_adds_points_along_long_segments() {
        let line = densify(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], 1.0);
        assert_eq!(line.len(), 11);
        assert!(line.windows(2).all(|w| (w[1][0] - w[0][0]).abs() <= 1.0 + 1e-9));
        assert_eq!((line[0], *line.last().unwrap()), ([0.0; 3], [10.0, 0.0, 0.0]));
        // A segment that is short enough already, and a point that repeats, gain nothing.
        assert_eq!(densify(&[[0.0; 3], [0.5, 0.0, 0.0], [0.5, 0.0, 0.0]], 1.0).len(), 3);
        assert!(densify(&[], 1.0).is_empty());
        // Points that are no use cannot blow it up.
        assert!(densify(&[[f64::NAN; 3], [1.0; 3]], 1.0).len() <= 3);
        assert!(densify(&[[0.0; 3], [1e12, 0.0, 0.0]], 1.0).len() < 20_000);
    }

    #[test]
    fn no_tube_has_a_segment_longer_than_half_its_wire_is_thick() {
        // The painter sorts a tube by pieces cut at its points, so a long straight segment (a rod's
        // shaft) is sorted as one piece by its middle depth, and a coil wound on it is drawn wrongly
        // over or under it wherever the shaft slopes away from the viewer.
        let (lib, d) = (Library::default_set(), barbed_link_steel());
        for picked in [None, Some(0)] {
            for t in design_scene(&d, &lib, picked).tubes {
                let step = (t.d / 2.0).max(0.25);
                for w in t.pts.windows(2) {
                    let l = ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2) + (w[1][2] - w[0][2]).powi(2))
                        .sqrt();
                    assert!(
                        l <= step + 1e-6,
                        "a {l:.2} mm segment of a {:.2} mm wire (more than half its thickness)",
                        t.d
                    );
                }
            }
        }
    }

    #[test]
    fn the_coil_is_drawn_both_in_front_of_the_rod_and_behind_it() {
        use crate::stone::{Item3d, View3d};
        let (lib, d) = (Library::default_set(), barbed_link_steel());
        let scene = design_scene(&d, &lib, Some(0));
        for view in [View3d { yaw: 0.5, pitch: -0.6 }, View3d { yaw: 1.2, pitch: -0.2 }] {
            // True for the tan coil wire, false for the grey rod: in the order they are drawn.
            let order: Vec<bool> = scene
                .items(view)
                .iter()
                .filter_map(|it| match it {
                    Item3d::Seg { body, .. } => Some(body[0] > body[2]),
                    _ => None,
                })
                .collect();
            let alternations = order.windows(2).filter(|w| w[0] != w[1]).count();
            assert!(
                alternations >= 6,
                "{view:?}: rod and coil alternate only {alternations} times; the coil does not wind round the rod"
            );
        }
    }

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
            steps: vec![],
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
            steps: vec![],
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
