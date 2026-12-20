//! Geometry checks on a design. They state measured facts as warnings; the designer decides.

use super::design::{Design, MarkKind, PartKind};
use super::library::Library;
use super::partial::partial_line;
use super::scene::densify;
use super::steps::is_new_in;
use super::vec3::{cross, dot, len, scale, sub, unit, V3};

#[derive(Clone, Debug, PartialEq)]
pub enum Warning {
    /// Two wires pass through each other (`a == b`: one wire through itself); `gap_mm` is the
    /// least distance between their centre lines.
    Crossing { a: usize, b: usize, gap_mm: f64 },
    /// No tool in the library makes a bend of this radius (mark number `mark_n` of the part).
    NoTool { part: usize, mark_n: usize, radius_mm: f64 },
    /// A coil or ring that is new in `step` cannot be slid onto wire `onto` from either end:
    /// the finished part of the wire is `need_mm` wide, the opening `room_mm`.
    CannotThread {
        step: usize,
        part: usize,
        onto: usize,
        need_mm: f64,
        room_mm: f64,
    },
}

/// How far apart the samples of a centre line are, mm.
const SAMPLE_MM: f64 = 0.5;

struct Sampled {
    part: usize,
    d: f64,
    pts: Vec<V3>,
    /// Length along the wire up to each point.
    at: Vec<f64>,
    lo: V3,
    hi: V3,
}

fn sample(design: &Design) -> Vec<Sampled> {
    let mut out = Vec::new();
    for (i, p) in design.parts.iter().enumerate() {
        if matches!(p.kind, PartKind::Bead(_)) {
            continue;
        }
        let line: Vec<V3> = p.centre_line().iter().map(|&q| p.place.apply(q)).collect();
        let pts = densify(&line, SAMPLE_MM);
        if pts.len() < 2 || pts.iter().any(|q| q.iter().any(|v| !v.is_finite())) {
            continue;
        }
        let mut at = vec![0.0];
        for w in pts.windows(2) {
            at.push(at.last().copied().unwrap_or(0.0) + len(sub(w[1], w[0])));
        }
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for q in &pts {
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
        out.push(Sampled {
            part: i,
            d: p.wire_d().unwrap_or(1.0),
            pts,
            at,
            lo,
            hi,
        });
    }
    out
}

/// The warnings about the finished shape: wires through each other or themselves, and bends no
/// tool of the library can make.
pub fn check_shape(design: &Design, lib: &Library) -> Vec<Warning> {
    let mut out = Vec::new();
    let s = sample(design);
    for (x, a) in s.iter().enumerate() {
        // The wire through itself: samples more than four wire thicknesses apart along it.
        let limit = 0.9 * a.d;
        let mut gap = f64::MAX;
        for i in 0..a.pts.len() {
            for j in i + 1..a.pts.len() {
                if a.at[j] - a.at[i] > 4.0 * a.d.max(SAMPLE_MM) {
                    gap = gap.min(len(sub(a.pts[i], a.pts[j])));
                }
            }
        }
        if gap < limit {
            out.push(Warning::Crossing {
                a: a.part,
                b: a.part,
                gap_mm: gap,
            });
        }
        for b in &s[x + 1..] {
            let limit = 0.9 * (a.d + b.d) / 2.0;
            // Boxes further apart than that cannot touch.
            if (0..3).any(|k| a.lo[k] - limit > b.hi[k] || b.lo[k] - limit > a.hi[k]) {
                continue;
            }
            let mut gap = f64::MAX;
            for p in &a.pts {
                for q in &b.pts {
                    gap = gap.min(len(sub(*p, *q)));
                }
            }
            if gap < limit {
                out.push(Warning::Crossing {
                    a: a.part,
                    b: b.part,
                    gap_mm: gap,
                });
            }
        }
    }
    for (i, p) in design.parts.iter().enumerate() {
        for m in p.marks() {
            if let MarkKind::Bend { radius, .. } = m.kind {
                if lib.tools_for_radius(radius).is_empty() {
                    out.push(Warning::NoTool {
                        part: i,
                        mark_n: m.n,
                        radius_mm: radius,
                    });
                }
            }
        }
    }
    out
}

/// Where a coil or ring opens: the centre, the axis, the clear width and the half length along the axis.
struct Opening {
    centre: V3,
    axis: V3,
    room: f64,
    half: f64,
}

fn opening(design: &Design, part: usize) -> Option<Opening> {
    let p = design.parts.get(part)?;
    let centre = p.place.apply([0.0; 3]);
    let axis_of = |local: V3| unit(sub(p.place.apply(local), centre));
    match &p.kind {
        PartKind::Coil(c) => Some(Opening {
            centre,
            axis: axis_of([1.0, 0.0, 0.0]),
            room: c.mandrel_d,
            half: c.turns.max(0.0) * c.pitch / 2.0 + c.d / 2.0,
        }),
        PartKind::Ring(r) => Some(Opening {
            centre,
            axis: axis_of([0.0, 0.0, 1.0]),
            room: r.inner_d,
            half: r.d / 2.0,
        }),
        _ => None,
    }
}

/// The warnings about the order of the steps: a coil or ring that is new in a step has to go onto
/// a wire that was already there, sliding on from one of its ends over everything the wire has
/// finished up to the place it ends up at. The wire is taken as the step before left it.
pub fn check_steps(design: &Design) -> Vec<Warning> {
    let mut out = Vec::new();
    for i in 1..design.steps.len() {
        for sp in &design.steps[i].parts {
            if !is_new_in(design, i, sp.part) {
                continue;
            }
            let Some(o) = opening(design, sp.part) else { continue };
            for sb in &design.steps[i - 1].parts {
                if !design.steps[i].parts.iter().any(|q| q.part == sb.part) {
                    continue;
                }
                let Some(b) = design.parts.get(sb.part) else { continue };
                let PartKind::Wire(w) = &b.kind else { continue };
                let line: Vec<V3> = partial_line(w, sb.done, sb.from)
                    .iter()
                    .map(|&q| b.place.apply(q))
                    .collect();
                let pts = densify(&line, SAMPLE_MM);
                let through = pts.iter().position(|q| {
                    let v = sub(*q, o.centre);
                    let axial = dot(v, o.axis);
                    let radial = len(sub(v, scale(o.axis, axial)));
                    axial.abs() <= o.half && radial < o.room / 2.0 + w.d / 2.0
                });
                let Some(k) = through else { continue };
                // The wire's direction where the part sits, and how wide each end's stretch is about it.
                let t = unit(sub(pts[(k + 1).min(pts.len() - 1)], pts[k.saturating_sub(1)]));
                let width =
                    |range: &[V3]| 2.0 * range.iter().map(|q| len(cross(sub(*q, pts[k]), t))).fold(0.0, f64::max) + w.d;
                let need = width(&pts[..=k]).min(width(&pts[k..]));
                if need > o.room + 1e-6 {
                    out.push(Warning::CannotThread {
                        step: i,
                        part: sp.part,
                        onto: sb.part,
                        need_mm: need,
                        room_mm: o.room,
                    });
                }
                break;
            }
        }
    }
    out
}

/// A warning as one line of names and measured numbers, never an instruction.
pub fn describe(w: &Warning, design: &Design) -> String {
    let name = |i: usize| design.parts.get(i).map_or("?".to_string(), |p| p.name.clone());
    match *w {
        Warning::Crossing { a, b, gap_mm } if a == b => {
            format!("{}: a drót áthalad önmagán (a középvonalak {gap_mm:.2} mm-re vannak)", name(a))
        }
        Warning::Crossing { a, b, gap_mm } => format!(
            "{} és {}: a drótok áthaladnak egymáson (a középvonalak {gap_mm:.2} mm-re vannak)",
            name(a),
            name(b)
        ),
        Warning::NoTool { part, mark_n, radius_mm } => format!(
            "{}, {mark_n}. jelölés: a {radius_mm:.1} mm sugarú hajlításhoz nincs szerszám a könyvtárban",
            name(part)
        ),
        Warning::CannotThread {
            step,
            part,
            onto,
            need_mm,
            room_mm,
        } => format!(
            "{}. lépés: {} nem húzható rá {}-ra egyik végéről sem ({need_mm:.1} mm széles a kész rész, {room_mm:.1} mm a nyílás)",
            step + 1,
            name(part),
            name(onto)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::card::WireEnd;
    use crate::lab::design::{Part, Placement, WirePart};
    use crate::lab::edit::{add_part, NewPart};
    use crate::lab::samples::barbed_link_steel;
    use crate::lab::steps::{add_step, part_state_mut, set_present, Step};

    fn wire_part(name: &str, pts: &[V3], origin: V3) -> Part {
        Part {
            name: name.into(),
            kind: PartKind::Wire(WirePart::new(1.0, 0, pts)),
            note: String::new(),
            place: Placement {
                origin,
                rot_deg: [0.0; 3],
            },
        }
    }

    fn design_of(parts: Vec<Part>) -> Design {
        Design {
            name: String::new(),
            hold_mm: 3.0,
            parts,
            steps: vec![],
        }
    }

    #[test]
    fn the_barbed_sample_has_no_crossings_and_a_tool_for_every_bend() {
        let w = check_shape(&barbed_link_steel(), &Library::default_set());
        assert!(w.is_empty(), "{w:?}");
    }

    #[test]
    fn two_wires_through_each_other_are_reported() {
        let lib = Library::default_set();
        let a = wire_part("A", &[[-10.0, 0.0, 0.0], [10.0, 0.0, 0.0]], [0.0; 3]);
        let b = wire_part("B", &[[0.0, -10.0, 0.0], [0.0, 10.0, 0.0]], [0.0; 3]);
        let w = check_shape(&design_of(vec![a.clone(), b.clone()]), &lib);
        assert_eq!(w.len(), 1, "{w:?}");
        match w[0] {
            Warning::Crossing { a: 0, b: 1, gap_mm } => assert!(gap_mm < 0.5, "{gap_mm}"),
            ref other => panic!("{other:?}"),
        }
        let mut b3 = b;
        b3.place.origin = [0.0, 0.0, 3.0];
        assert!(check_shape(&design_of(vec![a, b3]), &lib).is_empty());
    }

    #[test]
    fn a_wire_that_crosses_itself_is_reported_once() {
        let lib = Library::default_set();
        let w = wire_part(
            "Hurok",
            &[
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
                [0.0, -5.0, 0.0],
            ],
            [0.0; 3],
        );
        let found = check_shape(&design_of(vec![w]), &lib);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(matches!(found[0], Warning::Crossing { a: 0, b: 0, .. }));
    }

    #[test]
    fn a_bend_with_no_tool_is_reported() {
        let lib = Library::default_set();
        let bent = |r: f64| {
            let mut w = WirePart::new(1.0, 0, &[[0.0; 3], [40.0, 0.0, 0.0], [40.0, 40.0, 0.0]]);
            w.nodes[1].radius = r;
            Part {
                name: "Ív".into(),
                kind: PartKind::Wire(w),
                note: String::new(),
                place: Placement::default(),
            }
        };
        let w = check_shape(&design_of(vec![bent(15.0)]), &lib);
        assert_eq!(
            w,
            vec![Warning::NoTool {
                part: 0,
                mark_n: 1,
                radius_mm: 15.0
            }]
        );
        assert!(check_shape(&design_of(vec![bent(0.0)]), &lib).is_empty());
        assert!(check_shape(&design_of(vec![bent(3.0)]), &lib).is_empty());
    }

    /// The barbed sample with the rod in step 0 (`done0` marks done) and the rod and the first coil
    /// in step 1 (`done1` marks done).
    fn rod_then_coil(done0: usize, done1: usize) -> Design {
        let mut d = barbed_link_steel();
        d.steps = vec![Step::default()];
        set_present(&mut d, 0, 0, true);
        add_step(&mut d);
        set_present(&mut d, 1, 1, true);
        for (st, n) in [(0, done0), (1, done1)] {
            part_state_mut(&mut d, st, 0).unwrap().done = n;
            part_state_mut(&mut d, st, 0).unwrap().from = WireEnd::Start;
        }
        d
    }

    #[test]
    fn a_coil_threads_on_a_rod_with_one_end_still_straight() {
        assert!(check_steps(&rod_then_coil(1, 1)).is_empty());
    }

    #[test]
    fn a_coil_cannot_thread_on_a_rod_with_both_eyes_closed() {
        let w = check_steps(&rod_then_coil(2, 2));
        assert_eq!(w.len(), 1, "{w:?}");
        match w[0] {
            Warning::CannotThread {
                step: 1,
                part: 1,
                onto: 0,
                need_mm,
                room_mm,
            } => assert!(need_mm > room_mm),
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_second_eye_may_be_bent_after_the_coil_is_on() {
        let mut d = rod_then_coil(1, 1);
        add_step(&mut d);
        part_state_mut(&mut d, 2, 0).unwrap().done = 2;
        assert!(check_steps(&d).is_empty());
    }

    /// A 30 mm rod with an eye at each end, and a ring (inner 3 mm, an eye is about 4.75 mm across) turned to lie across it at
    /// `x`, `y` mm from the rod; step 0 holds the rod (`done` marks), step 1 adds the ring.
    fn rod_and_ring(done: usize, at: V3) -> Design {
        let mut rod = WirePart::new(1.0, 0, &[[0.0; 3], [30.0, 0.0, 0.0]]);
        let eye = crate::lab::wire::EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        rod.start = eye;
        rod.end = eye;
        let mut d = design_of(vec![Part {
            name: "Rúd".into(),
            kind: PartKind::Wire(rod),
            note: String::new(),
            place: Placement::default(),
        }]);
        let i = add_part(&mut d, &Library::default_set(), NewPart::Ring);
        if let PartKind::Ring(r) = &mut d.parts[i].kind {
            r.inner_d = 3.0;
        }
        d.parts[i].place = Placement {
            origin: at,
            rot_deg: [0.0, 90.0, 0.0],
        };
        d.steps = vec![Step::default()];
        set_present(&mut d, 0, 0, true);
        add_step(&mut d);
        set_present(&mut d, 1, i, true);
        for st in 0..2 {
            part_state_mut(&mut d, st, 0).unwrap().done = done;
        }
        d
    }

    #[test]
    fn a_ring_beside_a_wire_is_no_problem() {
        assert!(check_steps(&rod_and_ring(2, [15.0, 30.0, 0.0])).is_empty());
    }

    #[test]
    fn a_ring_on_a_closed_eye_is_reported_but_on_a_straight_rod_is_not() {
        assert!(check_steps(&rod_and_ring(0, [15.0, 0.0, 0.0])).is_empty());
        let w = check_steps(&rod_and_ring(2, [15.0, 0.0, 0.0]));
        assert_eq!(w.len(), 1, "{w:?}");
    }

    #[test]
    fn describe_names_the_parts_and_the_numbers() {
        let d = barbed_link_steel();
        let lines = [
            describe(
                &Warning::Crossing {
                    a: 0,
                    b: 1,
                    gap_mm: 0.25,
                },
                &d,
            ),
            describe(
                &Warning::Crossing {
                    a: 1,
                    b: 1,
                    gap_mm: 0.25,
                },
                &d,
            ),
            describe(
                &Warning::NoTool {
                    part: 0,
                    mark_n: 2,
                    radius_mm: 15.0,
                },
                &d,
            ),
            describe(
                &Warning::CannotThread {
                    step: 1,
                    part: 1,
                    onto: 0,
                    need_mm: 4.5,
                    room_mm: 1.0,
                },
                &d,
            ),
        ];
        assert!(
            lines[0].contains(&d.parts[0].name) && lines[0].contains(&d.parts[1].name) && lines[0].contains("0.25")
        );
        assert!(lines[2].contains("15.0") && lines[3].contains("4.5") && lines[3].contains("2. lépés"));
        assert!(lines.iter().all(|l| !l.contains("hajlítsd") && !l.contains("húzd rá")));
    }
}
