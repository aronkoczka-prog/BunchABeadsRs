//! A design: parts placed in space, each with the designer's own note, saved as plain text.
//!
//! The file is `key = value` lines in `[Lab]` and `[Part]` sections. Reading is forgiving: unknown
//! lines are ignored and every number is kept inside a sensible range, so a damaged or hand-edited
//! file never breaks the program.

use super::bead::BeadPart;
use super::card::WireEnd;
use super::coil::CoilPart;
use super::library::Library;
use super::ring::RingPart;
use super::steps::{Step, StepPart, MAX_DONE, MAX_STEPS};
use super::vec3::{add, rotate_about, sub, V3};
pub use super::wire::{EndFeature, Mark, MarkKind, Node, WirePart};
use std::f64::consts::TAU;

/// One part's shape.
#[derive(Clone, Debug, PartialEq)]
pub enum PartKind {
    Wire(WirePart),
    Coil(CoilPart),
    Ring(RingPart),
    Bead(BeadPart),
}

/// Where a part stands in the design: moved by `origin`, turned about x, then y, then z by `rot_deg`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Placement {
    pub origin: V3,
    pub rot_deg: V3,
}

impl Placement {
    /// A point of the part's own frame, put in the design: turned about x, then y, then z, then moved.
    pub fn apply(&self, p: V3) -> V3 {
        let mut v = p;
        for (axis, deg) in [
            ([1.0, 0.0, 0.0], self.rot_deg[0]),
            ([0.0, 1.0, 0.0], self.rot_deg[1]),
            ([0.0, 0.0, 1.0], self.rot_deg[2]),
        ] {
            v = rotate_about(v, axis, deg.to_radians());
        }
        add(v, self.origin)
    }

    /// The other way: a point of the design, in the part's own frame.
    pub fn inverse(&self, p: V3) -> V3 {
        let mut v = sub(p, self.origin);
        for (axis, deg) in [
            ([0.0, 0.0, 1.0], self.rot_deg[2]),
            ([0.0, 1.0, 0.0], self.rot_deg[1]),
            ([1.0, 0.0, 0.0], self.rot_deg[0]),
        ] {
            v = rotate_about(v, axis, -deg.to_radians());
        }
        v
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub kind: PartKind,
    /// The designer's own text for this part. The program never writes or reads into it.
    pub note: String,
    pub place: Placement,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub name: String,
    /// Wire left at each end of every wire part for holding it while it is worked, mm.
    pub hold_mm: f64,
    pub parts: Vec<Part>,
    /// The assembly order the designer made (empty until they make one).
    pub steps: Vec<Step>,
}

impl Part {
    /// Keeps every field in the range reading a file keeps it in (a damaged value is tamed the same
    /// way): the part is run through the saved text and read back.
    pub fn clamp(&mut self, lib: &Library) {
        let one = Design {
            name: String::new(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![self.clone()],
        };
        if let Some(p) = Design::read(&one.write(), lib).parts.into_iter().next() {
            *self = p;
        }
    }
}

impl Part {
    /// The wire in the part, mm (none for a bead).
    pub fn length(&self) -> Option<f64> {
        match &self.kind {
            PartKind::Wire(w) => Some(w.length()),
            PartKind::Coil(c) => Some(c.length()),
            PartKind::Ring(r) => Some(r.length()),
            PartKind::Bead(_) => None,
        }
    }

    /// The wire to cut: its length and the hold at each end.
    pub fn cut_length(&self, hold_mm: f64) -> Option<f64> {
        self.length().map(|l| l + 2.0 * hold_mm)
    }

    /// The wire's diameter, mm (none for a bead).
    pub fn wire_d(&self) -> Option<f64> {
        match &self.kind {
            PartKind::Wire(w) => Some(w.d),
            PartKind::Coil(c) => Some(c.d),
            PartKind::Ring(r) => Some(r.d),
            PartKind::Bead(_) => None,
        }
    }

    /// The material's index in the library (none for a bead).
    pub fn material(&self) -> Option<usize> {
        match &self.kind {
            PartKind::Wire(w) => Some(w.material),
            PartKind::Coil(c) => Some(c.material),
            PartKind::Ring(r) => Some(r.material),
            PartKind::Bead(_) => None,
        }
    }

    pub fn marks(&self) -> Vec<Mark> {
        match &self.kind {
            PartKind::Wire(w) => w.marks(),
            PartKind::Coil(c) => c.marks(),
            PartKind::Ring(r) => r.marks(),
            PartKind::Bead(_) => Vec::new(),
        }
    }

    /// The marks, each with the point at the middle of it (the part's own frame), from one
    /// layout rather than one per mark.
    pub fn marks_with_points(&self) -> Vec<(Mark, V3)> {
        match &self.kind {
            PartKind::Wire(w) => w.marks_with_points(),
            PartKind::Coil(c) => c.marks_with_points(),
            PartKind::Ring(_) | PartKind::Bead(_) => Vec::new(),
        }
    }

    /// The centre line in the part's own frame (empty for a bead).
    pub fn centre_line(&self) -> Vec<V3> {
        match &self.kind {
            PartKind::Wire(w) => w.centre_line(),
            PartKind::Coil(c) => c.centre_line(),
            PartKind::Ring(r) => r.centre_line(),
            PartKind::Bead(_) => Vec::new(),
        }
    }

    /// The point `s` mm along the wire, in the part's own frame.
    pub fn point_at(&self, s: f64) -> V3 {
        match &self.kind {
            PartKind::Wire(w) => w.point_at(s),
            PartKind::Coil(c) => c.point_at(s),
            PartKind::Ring(r) => {
                let a = if r.length() > 0.0 {
                    TAU * (s / r.length()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let rad = (r.inner_d + r.d) / 2.0;
                [rad * a.cos(), rad * a.sin(), 0.0]
            }
            PartKind::Bead(_) => [0.0; 3],
        }
    }
}

// ---------------------------------------------------------------- saving

/// Text on one line: backslash, line feed and carriage return are written as escapes.
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn v3_text(v: V3) -> String {
    format!("{} {} {}", v[0], v[1], v[2])
}

fn feature_text(f: &EndFeature) -> String {
    match *f {
        EndFeature::Plain => "plain".into(),
        EndFeature::Loop { outer_d, plane_deg } => format!("loop {outer_d} {plane_deg}"),
        EndFeature::Spiral {
            outer_d,
            turns,
            plane_deg,
        } => format!("spiral {outer_d} {turns} {plane_deg}"),
    }
}

/// A number from text, or `default` when it is missing or not finite; then kept in `lo..=hi`.
fn num(s: Option<&str>, default: f64, lo: f64, hi: f64) -> f64 {
    s.and_then(|t| t.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
        .clamp(lo, hi)
}

fn feature_parse(s: Option<&str>) -> EndFeature {
    let t: Vec<&str> = s.unwrap_or("").split_whitespace().collect();
    let at = |i: usize| t.get(i).copied();
    match t.first().copied() {
        Some("loop") => EndFeature::Loop {
            outer_d: num(at(1), 4.0, 0.1, 200.0),
            plane_deg: num(at(2), 0.0, -3600.0, 3600.0),
        },
        Some("spiral") => EndFeature::Spiral {
            outer_d: num(at(1), 4.0, 0.1, 200.0),
            turns: num(at(2), 1.5, 0.0, 20.0),
            plane_deg: num(at(3), 0.0, -3600.0, 3600.0),
        },
        _ => EndFeature::Plain,
    }
}

fn v3_parse(s: Option<&str>, limit: f64) -> V3 {
    let t: Vec<&str> = s.unwrap_or("").split_whitespace().collect();
    [
        num(t.first().copied(), 0.0, -limit, limit),
        num(t.get(1).copied(), 0.0, -limit, limit),
        num(t.get(2).copied(), 0.0, -limit, limit),
    ]
}

/// Puts a step that was being read on the list (up to the limit).
fn finish_step(steps: &mut Vec<Step>, step: &mut Option<Step>) {
    if let Some(s) = step.take() {
        if steps.len() < MAX_STEPS {
            steps.push(s);
        }
    }
}

/// `<index> <done> <s|e> <x> <y> <z>`
fn step_part_parse(v: &str) -> Option<StepPart> {
    let t: Vec<&str> = v.split_whitespace().collect();
    let part = t.first()?.parse::<usize>().ok()?;
    Some(StepPart {
        part,
        done: num(t.get(1).copied(), 0.0, 0.0, MAX_DONE as f64) as usize,
        from: if t.get(2) == Some(&"e") {
            WireEnd::End
        } else {
            WireEnd::Start
        },
        offset: v3_parse(Some(&t.get(3..).unwrap_or(&[]).join(" ")), 10_000.0),
    })
}

/// The most nodes in one wire, and parts in one design, that are read from a file.
const MAX_NODES: usize = 2000;
const MAX_PARTS: usize = 200;

fn build_part(pairs: &[(String, String)], lib: &Library) -> Option<Part> {
    let get = |key: &str| pairs.iter().rev().find(|p| p.0 == key).map(|p| p.1.as_str());
    let material = |s: Option<&str>| {
        s.and_then(|t| t.trim().parse::<usize>().ok())
            .unwrap_or(0)
            .min(lib.materials.len().saturating_sub(1))
    };
    let d = num(get("d"), 1.0, 0.05, 20.0);
    let kind = match get("kind")?.trim() {
        "wire" => {
            let nodes = pairs
                .iter()
                .filter(|p| p.0 == "node")
                .take(MAX_NODES)
                .map(|p| {
                    let t: Vec<&str> = p.1.split_whitespace().collect();
                    let v = v3_parse(Some(&t.iter().take(3).copied().collect::<Vec<_>>().join(" ")), 10_000.0);
                    Node {
                        p: v,
                        radius: num(t.get(3).copied(), 0.0, 0.0, 1000.0),
                    }
                })
                .collect();
            PartKind::Wire(WirePart {
                d,
                material: material(get("material")),
                nodes,
                start: feature_parse(get("start")),
                end: feature_parse(get("end")),
            })
        }
        "coil" => {
            let mut c = CoilPart::new(
                d,
                material(get("material")),
                num(get("turns"), 3.0, 0.0, 100.0),
                num(get("mandrel_d"), 1.0, 0.0, 100.0),
            );
            c.pitch = num(get("pitch"), d, 0.05, 50.0);
            c.tail_a = num(get("tail_a"), 4.0, 0.0, 200.0);
            c.tail_b = num(get("tail_b"), 4.0, 0.0, 200.0);
            c.lean_deg = num(get("lean_deg"), 28.6, 0.0, 85.0);
            c.phase_deg = num(get("phase_deg"), 0.0, -3600.0, 3600.0);
            c.end_a = feature_parse(get("end_a"));
            c.end_b = feature_parse(get("end_b"));
            PartKind::Coil(c)
        }
        "ring" => PartKind::Ring(RingPart {
            d,
            material: material(get("material")),
            inner_d: num(get("inner_d"), 5.0, 0.1, 500.0),
        }),
        "bead" => {
            let c: Vec<u8> = get("rgb")
                .unwrap_or("")
                .split_whitespace()
                .filter_map(|x| x.parse().ok())
                .collect();
            let mut b = BeadPart {
                diameter: num(get("diameter"), 4.0, 0.1, 1000.0),
                hole_d: num(get("hole_d"), 1.0, 0.0, 1000.0),
                rgb: if c.len() == 3 {
                    [c[0], c[1], c[2]]
                } else {
                    [128, 128, 128]
                },
            };
            b.clamp();
            PartKind::Bead(b)
        }
        _ => return None,
    };
    Some(Part {
        name: unesc(get("name").unwrap_or("")),
        kind,
        note: unesc(get("note").unwrap_or("")),
        place: Placement {
            origin: v3_parse(get("origin"), 10_000.0),
            rot_deg: v3_parse(get("rot"), 3600.0),
        },
    })
}

impl Design {
    pub fn write(&self) -> String {
        let mut t = format!("[Lab]\nname = {}\nhold_mm = {}\n", esc(&self.name), self.hold_mm);
        for p in &self.parts {
            let kind = match &p.kind {
                PartKind::Wire(_) => "wire",
                PartKind::Coil(_) => "coil",
                PartKind::Ring(_) => "ring",
                PartKind::Bead(_) => "bead",
            };
            t += &format!(
                "[Part]\nkind = {kind}\nname = {}\nnote = {}\norigin = {}\nrot = {}\n",
                esc(&p.name),
                esc(&p.note),
                v3_text(p.place.origin),
                v3_text(p.place.rot_deg)
            );
            match &p.kind {
                PartKind::Wire(w) => {
                    t += &format!(
                        "material = {}\nd = {}\nstart = {}\nend = {}\n",
                        w.material,
                        w.d,
                        feature_text(&w.start),
                        feature_text(&w.end)
                    );
                    for n in &w.nodes {
                        t += &format!("node = {} {}\n", v3_text(n.p), n.radius);
                    }
                }
                PartKind::Coil(c) => {
                    t += &format!(
                        "material = {}\nd = {}\nturns = {}\nmandrel_d = {}\npitch = {}\ntail_a = {}\ntail_b = {}\nlean_deg = {}\nphase_deg = {}\nend_a = {}\nend_b = {}\n",
                        c.material,
                        c.d,
                        c.turns,
                        c.mandrel_d,
                        c.pitch,
                        c.tail_a,
                        c.tail_b,
                        c.lean_deg,
                        c.phase_deg,
                        feature_text(&c.end_a),
                        feature_text(&c.end_b)
                    );
                }
                PartKind::Ring(r) => t += &format!("material = {}\nd = {}\ninner_d = {}\n", r.material, r.d, r.inner_d),
                PartKind::Bead(b) => {
                    t += &format!(
                        "diameter = {}\nhole_d = {}\nrgb = {} {} {}\n",
                        b.diameter, b.hole_d, b.rgb[0], b.rgb[1], b.rgb[2]
                    )
                }
            }
        }
        for st in &self.steps {
            t += &format!(
                "[Step]
name = {}
note = {}
",
                esc(&st.name),
                esc(&st.note)
            );
            for p in &st.parts {
                let from = match p.from {
                    WireEnd::Start => "s",
                    WireEnd::End => "e",
                };
                t += &format!(
                    "part = {} {} {from} {}
",
                    p.part,
                    p.done,
                    v3_text(p.offset)
                );
            }
        }
        t
    }

    /// Reads what [`Design::write`] made. `lib` keeps material indexes inside the library.
    pub fn read(text: &str, lib: &Library) -> Design {
        // A file saved with a byte order mark (older Notepad) starts with an invisible character.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut design = Design {
            name: String::new(),
            hold_mm: 3.0,
            parts: Vec::new(),
            steps: Vec::new(),
        };
        let mut section = 0; // 1: [Lab], 2: [Part], 3: [Step]
        let mut step: Option<Step> = None;
        let mut pairs: Vec<(String, String)> = Vec::new();
        let flush = |pairs: &mut Vec<(String, String)>, parts: &mut Vec<Part>| {
            if !pairs.is_empty() && parts.len() < MAX_PARTS {
                parts.extend(build_part(pairs, lib));
            }
            pairs.clear();
        };
        for line in text.split('\n') {
            let raw = line.trim_end_matches('\r');
            match raw.trim() {
                "[Lab]" => {
                    flush(&mut pairs, &mut design.parts);
                    finish_step(&mut design.steps, &mut step);
                    section = 1;
                    continue;
                }
                "[Part]" => {
                    flush(&mut pairs, &mut design.parts);
                    finish_step(&mut design.steps, &mut step);
                    section = 2;
                    continue;
                }
                "[Step]" => {
                    flush(&mut pairs, &mut design.parts);
                    finish_step(&mut design.steps, &mut step);
                    step = Some(Step::default());
                    section = 3;
                    continue;
                }
                s if s.starts_with('[') => {
                    flush(&mut pairs, &mut design.parts);
                    finish_step(&mut design.steps, &mut step);
                    section = 0;
                    continue;
                }
                _ => {}
            }
            let Some((k, v)) = raw.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.strip_prefix(' ').unwrap_or(v));
            match (section, k) {
                (1, "name") => design.name = unesc(v),
                (1, "hold_mm") => design.hold_mm = num(Some(v), 3.0, 0.0, 50.0),
                (2, _) => pairs.push((k.to_string(), v.to_string())),
                (3, "name") => step.iter_mut().for_each(|s| s.name = unesc(v)),
                (3, "note") => step.iter_mut().for_each(|s| s.note = unesc(v)),
                (3, "part") => {
                    if let Some(s) = step.as_mut() {
                        s.parts.extend(step_part_parse(v));
                    }
                }
                _ => {}
            }
        }
        flush(&mut pairs, &mut design.parts);
        finish_step(&mut design.steps, &mut step);
        super::steps::tame(&mut design);
        design
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::library::Library;

    fn rod() -> WirePart {
        let mut w = WirePart::new(1.0, 0, &[[0.0, 0.0, 0.0], [14.0, 0.0, 0.0], [14.0, 10.0, 0.0]]);
        w.nodes[1].radius = 2.0;
        w.start = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        w.end = EndFeature::Spiral {
            outer_d: 6.0,
            turns: 1.5,
            plane_deg: 90.0,
        };
        w
    }

    fn sample() -> Design {
        let mut coil = CoilPart::new(1.0, 1, 3.5, 1.0);
        coil.end_a = EndFeature::Spiral {
            outer_d: 3.0,
            turns: 1.5,
            plane_deg: 0.0,
        };
        Design {
            name: "Minta".into(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![
                Part {
                    name: "Rúd".into(),
                    kind: PartKind::Wire(rod()),
                    note: "Előbb a bal hurok.".into(),
                    place: Placement {
                        origin: [1.0, 2.0, 3.0],
                        rot_deg: [0.0, 90.0, 0.0],
                    },
                },
                Part {
                    name: "Tekercs".into(),
                    kind: PartKind::Coil(coil),
                    note: String::new(),
                    place: Placement::default(),
                },
                Part {
                    name: "Gyűrű".into(),
                    kind: PartKind::Ring(RingPart {
                        d: 1.0,
                        material: 0,
                        inner_d: 6.0,
                    }),
                    note: String::new(),
                    place: Placement::default(),
                },
                Part {
                    name: "Gyöngy".into(),
                    kind: PartKind::Bead(BeadPart {
                        diameter: 4.0,
                        hole_d: 1.5,
                        rgb: [200, 30, 40],
                    }),
                    note: String::new(),
                    place: Placement::default(),
                },
            ],
        }
    }

    #[test]
    fn placement_inverse_round_trips() {
        let pl = Placement {
            origin: [1.0, 2.0, 3.0],
            rot_deg: [30.0, -45.0, 70.0],
        };
        for p in [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [-3.0, 4.0, 5.0],
            [100.0, -50.0, 25.0],
            [0.5, 0.5, -0.5],
        ] {
            let back = pl.inverse(pl.apply(p));
            assert!((0..3).all(|i| (back[i] - p[i]).abs() < 1e-9), "{p:?} -> {back:?}");
        }
    }

    #[test]
    fn placement_apply_matches_the_old_place() {
        let pl = Placement {
            origin: [1.0, 2.0, 3.0],
            rot_deg: [0.0, 0.0, 90.0],
        };
        let q = pl.apply([10.0, 0.0, 0.0]);
        assert!((0..3).all(|i| (q[i] - [1.0, 12.0, 3.0][i]).abs() < 1e-9), "{q:?}");
    }

    #[test]
    fn marks_with_points_agrees_with_point_at() {
        let mut d = sample();
        d.parts.push(crate::lab::samples::barbed_link_steel().parts[0].clone());
        for p in &d.parts {
            let both = p.marks_with_points();
            assert_eq!(both.iter().map(|b| b.0).collect::<Vec<_>>(), p.marks());
            for (m, at) in both {
                let want = p.point_at((m.s + m.s_end) / 2.0);
                assert!(
                    (0..3).all(|i| (at[i] - want[i]).abs() < 1e-9),
                    "{}: mark {} {at:?} vs {want:?}",
                    p.name,
                    m.n
                );
            }
        }
    }

    #[test]
    fn read_ignores_a_byte_order_mark() {
        let lib = Library::default_set();
        let d = sample();
        let with_bom = format!("\u{feff}{}", d.write());
        assert_eq!(Design::read(&with_bom, &lib), d);
    }

    #[test]
    fn design_round_trips() {
        let lib = Library::default_set();
        let d = sample();
        assert_eq!(Design::read(&d.write(), &lib), d);
    }

    #[test]
    fn note_with_special_characters_round_trips() {
        let lib = Library::default_set();
        let mut d = sample();
        d.parts[0].note = "  1. sor\n2. sor = [x] # kommentnek tűnik \\ vissza\r\n[Part]\n  ".into();
        d.parts[1].note = "=".into();
        let back = Design::read(&d.write(), &lib);
        assert_eq!(back.parts[0].note, d.parts[0].note);
        assert_eq!(back.parts[1].note, d.parts[1].note);
        assert_eq!(back, d);
    }

    #[test]
    fn wild_values_are_tamed() {
        let lib = Library::default_set();
        let text = "[Lab]\nname = X\nhold_mm = -5\n\
                    [Part]\nkind = wire\nname = W\nd = -3\nmaterial = 999\n\
                    node = NaN 0 0 0\nnode = 1e12 0 0 -2\nnode = 5 5 5 0\nstart = loop -4 0\n\
                    [Part]\nkind = coil\nturns = 1e9\nmandrel_d = -1\ntail_a = NaN\n\
                    [Part]\nkind = ring\ninner_d = -9\n\
                    [Part]\nkind = bead\ndiameter = NaN\nhole_d = 1e9\n";
        let d = Design::read(text, &lib);
        assert!(d.hold_mm >= 0.0 && d.hold_mm.is_finite());
        assert_eq!(d.parts.len(), 4);
        for p in &d.parts {
            match &p.kind {
                PartKind::Wire(w) => {
                    assert!(w.d.is_finite() && w.d > 0.0 && w.material < lib.materials.len());
                    assert!(w
                        .nodes
                        .iter()
                        .all(|n| n.p.iter().all(|v| v.is_finite() && v.abs() <= 10_000.0) && n.radius >= 0.0));
                    assert!(w.length().is_finite());
                }
                PartKind::Coil(c) => {
                    assert!(c.turns <= 100.0 && c.mandrel_d >= 0.0 && c.tail_a.is_finite());
                    assert!(c.length().is_finite());
                }
                PartKind::Ring(r) => assert!(r.inner_d > 0.0 && r.length().is_finite()),
                PartKind::Bead(b) => {
                    assert!(b.diameter.is_finite() && b.diameter > 0.0 && b.hole_d <= 0.9 * b.diameter)
                }
            }
        }
    }

    #[test]
    fn part_length_and_cut_length() {
        let straight = Part {
            name: "S".into(),
            kind: PartKind::Wire(WirePart::new(1.0, 0, &[[0.0; 3], [30.0, 0.0, 0.0]])),
            note: String::new(),
            place: Placement::default(),
        };
        assert_eq!(straight.length(), Some(30.0));
        assert_eq!(straight.cut_length(3.0), Some(36.0));
        assert_eq!(straight.wire_d(), Some(1.0));
        let bead = &sample().parts[3];
        assert_eq!(bead.length(), None);
        assert_eq!(bead.cut_length(3.0), None);
        assert_eq!(bead.wire_d(), None);
        assert!(bead.centre_line().is_empty() && bead.marks().is_empty());
    }

    #[test]
    fn unknown_lines_are_ignored() {
        let lib = Library::default_set();
        let d = sample();
        let noisy: String = d
            .write()
            .lines()
            .flat_map(|l| {
                [
                    l.to_string(),
                    "mystery = 1".to_string(),
                    String::new(),
                    "???".to_string(),
                ]
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(Design::read(&noisy, &lib), d);
        assert_eq!(Design::read("", &lib).parts.len(), 0);
    }
}
