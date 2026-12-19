//! The decomposition of a part: the straightened wire with its marks in mm, and the finished
//! part, both numbered the same. This is data to draw; the program writes no instructions.

use super::design::{Design, Mark, MarkKind, Part, PartKind, Placement};
use super::library::Library;
use super::vec3::{add, rotate_about, V3};
use crate::stone::Tube;

/// Which end of the wire the marks are measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireEnd {
    Start,
    End,
}

/// One part, ready to draw. Marks are in mm from the physical end of the cut wire (the hold
/// included); mark `n` and `marker_points` entry `n` are the same place on the finished part.
#[derive(Clone, Debug)]
pub struct Card {
    pub name: String,
    pub note: String,
    pub material_name: String,
    pub wire_d: Option<f64>,
    /// The wire in the part, and what to cut (with the hold at each end), mm.
    pub length_mm: Option<f64>,
    pub cut_mm: Option<f64>,
    pub hold_mm: f64,
    pub marks: Vec<Mark>,
    /// The finished part, placed in the design.
    pub tubes: Vec<Tube>,
    /// Beads: centre, radius, colour.
    pub beads: Vec<([f64; 3], f64, [u8; 3])>,
    /// Where each mark is on the finished part: (mark number, point).
    pub marker_points: Vec<(usize, V3)>,
}

/// A tick on a ruler: every mm, the major ones every 5.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    pub mm: f64,
    pub major: bool,
}

/// Ruler ticks from 0 to `length_mm` (none if the length is not a length).
pub fn ruler_ticks(length_mm: f64) -> Vec<Tick> {
    if !length_mm.is_finite() || length_mm < 0.0 {
        return Vec::new();
    }
    let last = (length_mm.floor() as usize).min(10_000);
    (0..=last)
        .map(|k| Tick {
            mm: k as f64,
            major: k % 5 == 0,
        })
        .collect()
}

/// A point of a part in its own frame, put in the design: turned about x, then y, then z, then moved.
fn place(p: V3, pl: &Placement) -> V3 {
    let mut v = p;
    for (axis, deg) in [
        ([1.0, 0.0, 0.0], pl.rot_deg[0]),
        ([0.0, 1.0, 0.0], pl.rot_deg[1]),
        ([0.0, 0.0, 1.0], pl.rot_deg[2]),
    ] {
        v = rotate_about(v, axis, deg.to_radians());
    }
    add(v, pl.origin)
}

/// The card of part `index`, its marks measured from `end` of the wire. An index that is not a part
/// gives an empty card.
pub fn card(design: &Design, lib: &Library, index: usize, end: WireEnd) -> Card {
    let mut c = Card {
        name: String::new(),
        note: String::new(),
        material_name: String::new(),
        wire_d: None,
        length_mm: None,
        cut_mm: None,
        hold_mm: design.hold_mm,
        marks: Vec::new(),
        tubes: Vec::new(),
        beads: Vec::new(),
        marker_points: Vec::new(),
    };
    let Some(part) = design.parts.get(index) else { return c };
    c.name = part.name.clone();
    c.note = part.note.clone();
    c.wire_d = part.wire_d();
    c.length_mm = part.length();
    c.cut_mm = part.cut_length(design.hold_mm);
    if let Some(m) = part.material() {
        c.material_name = lib.material(m).name.clone();
    }
    match &part.kind {
        PartKind::Bead(b) => c.beads.push((place([0.0; 3], &part.place), b.diameter / 2.0, b.rgb)),
        _ => {
            let line: Vec<V3> = part.centre_line().iter().map(|&p| place(p, &part.place)).collect();
            if line.len() >= 2 {
                let rgb = part.material().map_or([128; 3], |m| lib.material(m).rgb);
                c.tubes.push(Tube {
                    faces: vec![None; line.len()],
                    pts: line,
                    d: part.wire_d().unwrap_or(1.0),
                    rgb,
                });
            }
        }
    }
    c.marks_and_points(part, end);
    c
}

impl Card {
    fn marks_and_points(&mut self, part: &Part, end: WireEnd) {
        let cut = self.cut_mm.unwrap_or(0.0);
        let hold = self.hold_mm;
        let mut rows: Vec<(Mark, V3)> = part
            .marks()
            .into_iter()
            .map(|m| {
                let point = place(part.point_at((m.s + m.s_end) / 2.0), &part.place);
                let (a, b) = (m.s + hold, m.s_end + hold);
                let m = match end {
                    WireEnd::Start => Mark { s: a, s_end: b, ..m },
                    WireEnd::End => Mark {
                        s: cut - b,
                        s_end: cut - a,
                        ..m
                    },
                };
                (m, point)
            })
            .collect();
        if end == WireEnd::End {
            // Seen from the other end the bends come in the opposite order, and each is turned
            // from the one before it by what it was turned from the one after it. The first is 0.
            let rolls: Vec<f64> = rows
                .iter()
                .filter_map(|r| match r.0.kind {
                    MarkKind::Bend { roll_deg, .. } => Some(roll_deg),
                    _ => None,
                })
                .collect();
            let k = rolls.len();
            let mut i = 0;
            rows.sort_by(|a, b| a.0.s.total_cmp(&b.0.s));
            for r in rows.iter_mut() {
                if let MarkKind::Bend { angle_deg, radius, .. } = r.0.kind {
                    let roll_deg = if i == 0 { 0.0 } else { rolls[k - i] };
                    r.0.kind = MarkKind::Bend {
                        angle_deg,
                        roll_deg,
                        radius,
                    };
                    i += 1;
                }
            }
        }
        rows.sort_by(|a, b| a.0.s.total_cmp(&b.0.s));
        for (i, (m, p)) in rows.into_iter().enumerate() {
            self.marks.push(Mark { n: i + 1, ..m });
            self.marker_points.push((i + 1, p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::bead::BeadPart;
    use crate::lab::design::{Design, EndFeature, Part, PartKind, Placement, WirePart};
    use crate::lab::library::Library;
    use crate::lab::vec3::{dot, len, sub, V3};

    fn design_with(w: WirePart) -> Design {
        Design {
            name: "T".into(),
            hold_mm: 3.0,
            parts: vec![Part {
                name: "W".into(),
                kind: PartKind::Wire(w),
                note: "szöveg".into(),
                place: Placement::default(),
            }],
        }
    }

    fn zigzag() -> WirePart {
        WirePart::new(
            1.0,
            0,
            &[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [20.0, 10.0, 0.0]],
        )
    }

    #[test]
    fn marks_include_the_hold_offset() {
        let lib = Library::default_set();
        let w = WirePart::new(1.0, 0, &[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 20.0, 0.0]]);
        let c = card(&design_with(w), &lib, 0, WireEnd::Start);
        assert_eq!(c.marks.len(), 1);
        assert!((c.marks[0].s - 13.0).abs() < 1e-9);
        assert_eq!(c.length_mm, Some(30.0));
        assert_eq!(c.cut_mm, Some(36.0));
        assert_eq!(
            (c.name.as_str(), c.note.as_str(), c.material_name.as_str()),
            ("W", "szöveg", "Acél")
        );
    }

    #[test]
    fn end_flip_mirrors_and_renumbers() {
        let lib = Library::default_set();
        let d = design_with(zigzag());
        let a = card(&d, &lib, 0, WireEnd::Start);
        let b = card(&d, &lib, 0, WireEnd::End);
        assert_eq!(a.marks.iter().map(|m| m.s).collect::<Vec<_>>(), vec![13.0, 23.0]);
        // Cut 36: a mark 13 from the start is 23 from the end, and the order turns round.
        assert_eq!(
            b.marks.iter().map(|m| (m.n, m.s)).collect::<Vec<_>>(),
            vec![(1, 13.0), (2, 23.0)]
        );
        // The zigzag's two bends turn opposite ways, so which is which shows in the roll's sign.
        let roll = |m: &Mark| match m.kind {
            MarkKind::Bend { roll_deg, .. } => roll_deg,
            _ => 0.0,
        };
        assert!(roll(&a.marks[1]).abs() > 170.0 && roll(&b.marks[0]).abs() < 1e-9 && roll(&b.marks[1]).abs() > 170.0);
        // The marker points follow the physical marks, not the numbers.
        let ya = a.marker_points[0].1;
        let yb = b.marker_points[1].1;
        assert!(len(sub(ya, yb)) < 1e-9, "{ya:?} {yb:?}");
    }

    #[test]
    fn roll_sign_is_pinned_from_both_ends() {
        let lib = Library::default_set();
        // Three bends: the second turns the plane a quarter one way, the third a quarter the other.
        let w = WirePart::new(
            1.0,
            0,
            &[
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [10.0, 10.0, 10.0],
                [0.0, 10.0, 10.0],
            ],
        );
        let d = design_with(w);
        let rolls = |end| {
            card(&d, &lib, 0, end)
                .marks
                .iter()
                .map(|m| match m.kind {
                    MarkKind::Bend { roll_deg, .. } => roll_deg,
                    _ => f64::NAN,
                })
                .collect::<Vec<_>>()
        };
        let same =
            |got: Vec<f64>, want: [f64; 3]| got.len() == 3 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6);
        let (start, end) = (rolls(WireEnd::Start), rolls(WireEnd::End));
        assert!(same(start.clone(), [0.0, 90.0, -90.0]), "start {start:?}");
        assert!(same(end.clone(), [0.0, -90.0, 90.0]), "end {end:?}");
    }

    #[test]
    fn bead_card_has_no_wire_numbers() {
        let lib = Library::default_set();
        let d = Design {
            name: "T".into(),
            hold_mm: 3.0,
            parts: vec![Part {
                name: "B".into(),
                kind: PartKind::Bead(BeadPart {
                    diameter: 4.0,
                    hole_d: 1.0,
                    rgb: [1, 2, 3],
                }),
                note: String::new(),
                place: Placement {
                    origin: [5.0, 0.0, 0.0],
                    rot_deg: [0.0; 3],
                },
            }],
        };
        let c = card(&d, &lib, 0, WireEnd::End);
        assert_eq!((c.length_mm, c.cut_mm, c.wire_d), (None, None, None));
        assert!(c.marks.is_empty() && c.tubes.is_empty() && c.marker_points.is_empty());
        assert_eq!(c.beads, vec![([5.0, 0.0, 0.0], 2.0, [1, 2, 3])]);
    }

    #[test]
    fn invalid_index_gives_an_empty_card() {
        let lib = Library::default_set();
        let c = card(&design_with(zigzag()), &lib, 99, WireEnd::Start);
        assert!(c.name.is_empty() && c.marks.is_empty() && c.tubes.is_empty() && c.length_mm.is_none());
        assert_eq!(c.hold_mm, 3.0);
    }

    #[test]
    fn ruler_ticks_every_mm_major_every_5() {
        let t = ruler_ticks(12.0);
        assert_eq!(t.len(), 13);
        assert_eq!(
            t.iter().filter(|x| x.major).map(|x| x.mm).collect::<Vec<_>>(),
            vec![0.0, 5.0, 10.0]
        );
        assert_eq!(ruler_ticks(0.0).len(), 1);
        assert!(ruler_ticks(f64::NAN).is_empty() && ruler_ticks(-3.0).is_empty());
    }

    #[test]
    fn zero_length_wire_card_works() {
        let lib = Library::default_set();
        let d = design_with(WirePart::new(1.0, 0, &[[1.0, 2.0, 3.0]]));
        for end in [WireEnd::Start, WireEnd::End] {
            let c = card(&d, &lib, 0, end);
            assert_eq!(c.length_mm, Some(0.0));
            assert_eq!(c.cut_mm, Some(6.0));
            assert!(c.marks.is_empty());
        }
    }

    fn distance_to_line(p: V3, line: &[V3]) -> f64 {
        line.windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                let ab = sub(b, a);
                let t = if dot(ab, ab) > 0.0 {
                    (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                len(sub(p, [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t]))
            })
            .fold(f64::MAX, f64::min)
    }

    #[test]
    fn marker_points_lie_on_the_finished_part() {
        let lib = Library::default_set();
        let mut w = zigzag();
        w.nodes[1].radius = 2.0;
        w.start = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        w.end = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        let d = design_with(w);
        let c = card(&d, &lib, 0, WireEnd::Start);
        assert_eq!(c.marker_points.len(), c.marks.len());
        let line = &c.tubes[0].pts;
        for (n, p) in &c.marker_points {
            assert!(distance_to_line(*p, line) < 0.05, "mark {n} off the part");
        }
        assert_eq!(c.tubes[0].d, 1.0);
        assert_eq!(c.tubes[0].rgb, lib.materials[0].rgb);
    }

    #[test]
    fn placement_moves_and_turns_the_finished_part() {
        let lib = Library::default_set();
        let mut d = design_with(WirePart::new(1.0, 0, &[[0.0; 3], [10.0, 0.0, 0.0]]));
        d.parts[0].place = Placement {
            origin: [1.0, 2.0, 3.0],
            rot_deg: [0.0, 0.0, 90.0],
        };
        let c = card(&d, &lib, 0, WireEnd::Start);
        let pts = &c.tubes[0].pts;
        // Turned a quarter about z (x becomes y), then moved.
        assert!(len(sub(pts[0], [1.0, 2.0, 3.0])) < 1e-9);
        assert!(len(sub(*pts.last().unwrap(), [1.0, 12.0, 3.0])) < 1e-9);
    }
}
