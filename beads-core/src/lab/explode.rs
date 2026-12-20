//! The drawings of the assembly steps: what is present at a step, wires as far finished as the step
//! says, optionally pulled apart with an arrow for each part that was moved.

use super::design::{Design, PartKind};
use super::library::Library;
use super::partial::partial_line;
use super::scene::{densify, dimmed, scene_from};
use super::steps::is_new_in;
use super::vec3::{add, len, V3};
use crate::stone::{Scene3d, Tube};

/// How thick an arrow's shaft is, and how big its head, mm.
const ARROW_D: f64 = 0.3;
const HEAD_R: f64 = 0.8;
const ARROW_RGB: [u8; 3] = [200, 60, 60];

/// Step `step` drawn: its parts in their places, wires in the shape the step says. Parts new in
/// the step keep their colour, the others are dimmed. With `exploded` every part is shifted by its
/// offset and, if it was shifted, an arrow runs from there back to where it belongs. A step that
/// does not exist gives an empty scene.
pub fn step_scene(design: &Design, lib: &Library, step: usize, exploded: bool) -> Scene3d {
    let (mut tubes, mut beads) = (Vec::new(), Vec::new());
    let Some(st) = design.steps.get(step) else {
        return scene_from(tubes, beads);
    };
    for sp in &st.parts {
        let Some(part) = design.parts.get(sp.part) else {
            continue;
        };
        let new = is_new_in(design, step, sp.part);
        let tint = |c: [u8; 3]| if new { c } else { dimmed(c) };
        let off = if exploded { sp.offset } else { [0.0; 3] };
        let anchor = part.place.apply([0.0; 3]);
        match &part.kind {
            PartKind::Bead(b) => beads.push((add(anchor, off), b.diameter / 2.0, tint(b.rgb))),
            kind => {
                let own = match kind {
                    PartKind::Wire(w) => partial_line(w, sp.done, sp.from),
                    _ => part.centre_line(),
                };
                let d = part.wire_d().unwrap_or(1.0);
                let line: Vec<V3> = own.iter().map(|&p| add(part.place.apply(p), off)).collect();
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
        if exploded && len(off) > 1e-9 {
            let tail = add(anchor, off);
            let shaft = densify(&[tail, anchor], 0.25);
            tubes.push(Tube {
                faces: vec![None; shaft.len()],
                pts: shaft,
                d: ARROW_D,
                rgb: ARROW_RGB,
            });
            beads.push((anchor, HEAD_R, ARROW_RGB));
        }
    }
    scene_from(tubes, beads)
}

/// Sets the offsets of the parts of a step so they hang apart: the first part stays, the k-th other
/// one is moved k gaps up (y is down, so by -y), a gap being 6 mm more than the tallest part.
pub fn auto_explode(design: &mut Design, step: usize) {
    let Some(st) = design.steps.get(step) else { return };
    let mut order: Vec<usize> = st.parts.iter().map(|p| p.part).collect();
    order.sort_unstable();
    let height = |i: usize| {
        let Some(p) = design.parts.get(i) else { return 0.0 };
        if let PartKind::Bead(b) = &p.kind {
            return b.diameter;
        }
        let ys: Vec<f64> = p.centre_line().iter().map(|&q| p.place.apply(q)[1]).collect();
        let (lo, hi) = ys.iter().fold((f64::MAX, f64::MIN), |(l, h), &y| (l.min(y), h.max(y)));
        if hi >= lo {
            hi - lo + p.wire_d().unwrap_or(0.0)
        } else {
            0.0
        }
    };
    let gap = 6.0 + order.iter().map(|&i| height(i)).fold(0.0, f64::max);
    let first = order.first().copied();
    for sp in &mut design.steps[step].parts {
        let k = order.iter().position(|&i| i == sp.part).unwrap_or(0);
        sp.offset = if Some(sp.part) == first {
            [0.0; 3]
        } else {
            [0.0, -(k as f64) * gap, 0.0]
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::card::WireEnd;
    use crate::lab::samples::barbed_link_steel;
    use crate::lab::scene::design_scene;
    use crate::lab::steps::{add_step, set_present, Step};

    /// The sample with step 0: the rod; step 1: the rod and the first coil.
    fn two_steps() -> Design {
        let mut d = barbed_link_steel();
        d.steps = vec![Step::default()];
        set_present(&mut d, 0, 0, true);
        add_step(&mut d);
        set_present(&mut d, 1, 1, true);
        d
    }

    fn collinear(pts: &[V3]) -> bool {
        let (a, b) = (pts[0], *pts.last().unwrap());
        let l = len([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
        let v = [(b[0] - a[0]) / l, (b[1] - a[1]) / l, (b[2] - a[2]) / l];
        pts.iter().all(|p| {
            let u = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
            let c = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            len(c) < 1e-6
        })
    }

    #[test]
    fn an_unfinished_step_draws_the_straight_wire() {
        let (lib, mut d) = (Library::default_set(), two_steps());
        let marks = d.parts[0].marks().len();
        let s = step_scene(&d, &lib, 0, false);
        assert!(collinear(&s.tubes[0].pts), "done 0 is straight");
        d.steps[0].parts[0].done = marks;
        d.steps[0].parts[0].from = WireEnd::Start;
        let s = step_scene(&d, &lib, 0, false);
        assert_eq!(s.tubes[0].pts, design_scene(&d, &lib, None).tubes[0].pts);
    }

    #[test]
    fn only_the_present_parts_are_drawn() {
        let (lib, d) = (Library::default_set(), two_steps());
        assert_eq!(step_scene(&d, &lib, 0, false).tubes.len(), 1);
        assert_eq!(step_scene(&d, &lib, 1, false).tubes.len(), 2);
    }

    #[test]
    fn new_parts_keep_their_colour_and_the_others_are_dimmed() {
        let (lib, d) = (Library::default_set(), two_steps());
        let s = step_scene(&d, &lib, 1, false);
        assert_ne!(s.tubes[0].rgb, lib.materials[0].rgb, "the rod is old in step 1");
        assert_eq!(s.tubes[1].rgb, lib.materials[2].rgb, "the coil is new");
        assert_eq!(step_scene(&d, &lib, 0, false).tubes[0].rgb, lib.materials[0].rgb);
    }

    #[test]
    fn exploding_shifts_the_parts_and_adds_an_arrow() {
        let (lib, mut d) = (Library::default_set(), two_steps());
        let flat = step_scene(&d, &lib, 1, true);
        assert_eq!((flat.tubes.len(), flat.beads.len()), (2, 0), "no offsets, no arrows");
        d.steps[1].parts[1].offset = [0.0, -10.0, 0.0];
        let up = step_scene(&d, &lib, 1, true);
        assert_eq!((up.tubes.len(), up.beads.len()), (3, 1));
        for (a, b) in flat.tubes[1].pts.iter().zip(&up.tubes[1].pts) {
            assert!((b[1] - a[1] + 10.0).abs() < 1e-9 && b[0] == a[0] && b[2] == a[2]);
        }
        let anchor = d.parts[1].place.apply([0.0; 3]);
        assert_eq!(up.beads[0].0, anchor);
        // Not exploded, the same step draws no arrow.
        assert_eq!(step_scene(&d, &lib, 1, false).tubes.len(), 2);
    }

    #[test]
    fn auto_explode_separates_the_parts() {
        let mut d = two_steps();
        auto_explode(&mut d, 1);
        let offs: Vec<V3> = d.steps[1].parts.iter().map(|p| p.offset).collect();
        assert_eq!(offs[0], [0.0; 3]);
        assert!(offs[1][1] < -5.0 && offs[1] != offs[0]);
        auto_explode(&mut d, 9); // no such step: nothing happens
    }

    #[test]
    fn a_missing_step_or_design_gives_an_empty_scene() {
        let lib = Library::default_set();
        let s = step_scene(&two_steps(), &lib, 7, true);
        assert!(s.tubes.is_empty() && s.beads.is_empty());
        let empty = Design {
            name: String::new(),
            hold_mm: 3.0,
            parts: vec![],
            steps: vec![],
        };
        let s = step_scene(&empty, &lib, 0, true);
        assert!(s.tubes.is_empty() && s.centre.iter().all(|v| v.is_finite()));
    }
}
