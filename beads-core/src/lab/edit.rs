//! Editing operations on a design: parts and the points of a wire.

use super::bead::BeadPart;
use super::coil::CoilPart;
use super::design::{Design, Node, Part, PartKind, Placement, WirePart};
use super::library::Library;
use super::ring::RingPart;
use super::vec3::V3;

/// The kinds of part that can be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewPart {
    Wire,
    Coil,
    Ring,
    Bead,
}

/// A point kept finite and within 10 000 mm of the origin.
fn tamed(p: V3) -> V3 {
    p.map(|v| {
        if v.is_finite() {
            v.clamp(-10_000.0, 10_000.0)
        } else {
            0.0
        }
    })
}

/// A new part at the end of the design (its index is returned), made of the library's first
/// material and its first wire diameter, named "Drót 1", "Tekercs 2" and so on with the lowest
/// number not yet used.
pub fn add_part(design: &mut Design, lib: &Library, kind: NewPart) -> usize {
    let d = lib.material(0).diameters_mm.first().copied().unwrap_or(1.0);
    let (prefix, kind) = match kind {
        NewPart::Wire => (
            "Drót",
            PartKind::Wire(WirePart::new(d, 0, &[[0.0; 3], [20.0, 0.0, 0.0]])),
        ),
        NewPart::Coil => ("Tekercs", PartKind::Coil(CoilPart::new(d, 0, 3.0, d))),
        NewPart::Ring => (
            "Gyűrű",
            PartKind::Ring(RingPart {
                d,
                material: 0,
                inner_d: 6.0,
            }),
        ),
        NewPart::Bead => (
            "Gyöngy",
            PartKind::Bead(BeadPart {
                diameter: 4.0,
                hole_d: 1.0,
                rgb: [180, 60, 60],
            }),
        ),
    };
    let name = (1..)
        .map(|n| format!("{prefix} {n}"))
        .find(|name| !design.parts.iter().any(|p| &p.name == name))
        .unwrap_or_default();
    design.parts.push(Part {
        name,
        kind,
        note: String::new(),
        place: Placement::default(),
    });
    design.parts.len() - 1
}

/// Gives a part another material (the index kept inside the library). The wire keeps its diameter
/// if the new material is sold in it; if not, it takes that material's first one. A bead has no
/// material, so nothing happens to it.
pub fn set_material(part: &mut Part, lib: &Library, index: usize) {
    let index = index.min(lib.materials.len().saturating_sub(1));
    let (material, d) = match &mut part.kind {
        PartKind::Wire(w) => (&mut w.material, &mut w.d),
        PartKind::Coil(c) => (&mut c.material, &mut c.d),
        PartKind::Ring(r) => (&mut r.material, &mut r.d),
        PartKind::Bead(_) => return,
    };
    *material = index;
    let diameters = &lib.material(index).diameters_mm;
    if !diameters.iter().any(|x| (x - *d).abs() < 1e-9) {
        if let Some(first) = diameters.first() {
            *d = *first;
        }
    }
}

/// Removes part `index`; false if there is no such part.
pub fn remove_part(design: &mut Design, index: usize) -> bool {
    if index >= design.parts.len() {
        return false;
    }
    design.parts.remove(index);
    super::steps::part_removed(design, index);
    true
}

/// Moves part `from` to be part `to`, the others shifting; false if either is not a part.
pub fn move_part(design: &mut Design, from: usize, to: usize) -> bool {
    if from >= design.parts.len() || to >= design.parts.len() {
        return false;
    }
    let part = design.parts.remove(from);
    design.parts.insert(to, part);
    super::steps::part_moved(design, from, to);
    true
}

/// A new point (bend radius 0) as point `index` of the wire; an index past the end adds it at the end.
pub fn insert_node(w: &mut WirePart, index: usize, p: V3) {
    let i = index.min(w.nodes.len());
    w.nodes.insert(
        i,
        Node {
            p: tamed(p),
            radius: 0.0,
        },
    );
}

/// Deletes point `index`; false (and nothing changes) if there is no such point or only two are left.
pub fn delete_node(w: &mut WirePart, index: usize) -> bool {
    if index >= w.nodes.len() || w.nodes.len() <= 2 {
        return false;
    }
    w.nodes.remove(index);
    true
}

/// Moves point `index` to `p` (kept finite and within range); a point that does not exist is ignored.
pub fn move_node(w: &mut WirePart, index: usize, p: V3) {
    if let Some(n) = w.nodes.get_mut(index) {
        n.p = tamed(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::design::{Design, PartKind, WirePart};
    use crate::lab::library::Library;
    use crate::lab::samples::barbed_link_steel;

    fn empty() -> Design {
        Design {
            name: String::new(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![],
        }
    }

    fn names(d: &Design) -> Vec<String> {
        d.parts.iter().map(|p| p.name.clone()).collect()
    }

    #[test]
    fn add_part_makes_each_kind_with_unique_names() {
        let (lib, mut d) = (Library::default_set(), empty());
        for kind in [
            NewPart::Wire,
            NewPart::Wire,
            NewPart::Coil,
            NewPart::Ring,
            NewPart::Bead,
        ] {
            add_part(&mut d, &lib, kind);
        }
        assert_eq!(names(&d), vec!["Drót 1", "Drót 2", "Tekercs 1", "Gyűrű 1", "Gyöngy 1"]);
        assert!(matches!(d.parts[2].kind, PartKind::Coil(_)) && matches!(d.parts[4].kind, PartKind::Bead(_)));
        // After one is removed the next takes the number that is free.
        remove_part(&mut d, 0);
        let i = add_part(&mut d, &lib, NewPart::Wire);
        assert_eq!(i, d.parts.len() - 1);
        assert_eq!(d.parts[i].name, "Drót 1");
    }

    #[test]
    fn new_wire_uses_the_first_material() {
        let (lib, mut d) = (Library::default_set(), empty());
        let i = add_part(&mut d, &lib, NewPart::Wire);
        let PartKind::Wire(w) = &d.parts[i].kind else {
            panic!("not a wire")
        };
        assert_eq!(w.d, lib.materials[0].diameters_mm[0]);
        assert_eq!((w.material, w.nodes.len()), (0, 2));
    }

    #[test]
    fn remove_and_move_part() {
        let mut d = barbed_link_steel();
        let before = names(&d);
        assert!(!remove_part(&mut d, 9) && !move_part(&mut d, 0, 9) && !move_part(&mut d, 9, 0));
        assert_eq!(names(&d), before);
        assert!(move_part(&mut d, 0, 2));
        assert_eq!(names(&d), vec![before[1].clone(), before[2].clone(), before[0].clone()]);
        assert!(remove_part(&mut d, 1));
        assert_eq!(d.parts.len(), 2);
    }

    fn wire3() -> WirePart {
        WirePart::new(1.0, 0, &[[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]])
    }

    #[test]
    fn insert_node_in_the_middle_and_at_the_end() {
        let mut w = wire3();
        insert_node(&mut w, 1, [5.0, 1.0, 0.0]);
        assert_eq!(w.nodes.len(), 4);
        assert_eq!(w.nodes[1].p, [5.0, 1.0, 0.0]);
        assert_eq!(w.nodes[1].radius, 0.0);
        insert_node(&mut w, 99, [0.0, 0.0, 7.0]);
        assert_eq!(w.nodes.len(), 5);
        assert_eq!(w.nodes[4].p, [0.0, 0.0, 7.0]);
    }

    #[test]
    fn delete_node_keeps_two() {
        let mut w = wire3();
        assert!(delete_node(&mut w, 1));
        assert_eq!(w.nodes.len(), 2);
        let two = w.clone();
        assert!(!delete_node(&mut w, 0), "a wire keeps at least two points");
        assert_eq!(w, two);
        assert!(!delete_node(&mut wire3(), 9));
    }

    #[test]
    fn move_node_tames_wild_values() {
        let mut w = wire3();
        for bad in [[f64::NAN, 0.0, 0.0], [f64::INFINITY, 1e12, -1e12], [1e12, 1e12, 1e12]] {
            move_node(&mut w, 1, bad);
            assert!(
                w.nodes[1].p.iter().all(|v| v.is_finite() && v.abs() <= 10_000.0),
                "{:?}",
                w.nodes[1].p
            );
        }
        let before = w.clone();
        move_node(&mut w, 9, [1.0, 2.0, 3.0]);
        assert_eq!(w, before);
        move_node(&mut w, 2, [3.0, 4.0, 5.0]);
        assert_eq!(w.nodes[2].p, [3.0, 4.0, 5.0]);
    }

    #[test]
    fn changing_the_material_keeps_a_valid_diameter() {
        let (lib, mut d) = (Library::default_set(), empty());
        add_part(&mut d, &lib, NewPart::Wire);
        let state = |d: &Design| match &d.parts[0].kind {
            PartKind::Wire(w) => (w.material, w.d),
            _ => panic!("not a wire"),
        };
        // Copper is sold in 1.0 too: the diameter stays.
        set_material(&mut d.parts[0], &lib, 1);
        assert_eq!(state(&d), (1, 1.0));
        // Silver has no 1.5: the diameter falls to its first one.
        if let PartKind::Wire(w) = &mut d.parts[0].kind {
            w.d = 1.5;
        }
        set_material(&mut d.parts[0], &lib, 3);
        assert_eq!(state(&d), (3, lib.materials[3].diameters_mm[0]));
        // An index past the library stays inside it.
        set_material(&mut d.parts[0], &lib, 99);
        assert_eq!(state(&d).0, lib.materials.len() - 1);
        // A bead has no material: nothing happens.
        add_part(&mut d, &lib, NewPart::Bead);
        let bead = d.parts[1].clone();
        set_material(&mut d.parts[1], &lib, 2);
        assert_eq!(d.parts[1], bead);
    }

    #[test]
    fn clamp_uses_the_reading_ranges() {
        let lib = Library::default_set();
        let mut d = empty();
        for kind in [NewPart::Coil, NewPart::Ring, NewPart::Wire] {
            add_part(&mut d, &lib, kind);
        }
        if let PartKind::Coil(c) = &mut d.parts[0].kind {
            c.turns = 1e9;
        }
        if let PartKind::Ring(r) = &mut d.parts[1].kind {
            r.inner_d = -3.0;
        }
        if let PartKind::Wire(w) = &mut d.parts[2].kind {
            w.material = 99;
            w.d = f64::NAN;
        }
        for p in &mut d.parts {
            p.clamp(&lib);
        }
        let PartKind::Coil(c) = &d.parts[0].kind else { panic!() };
        let PartKind::Ring(r) = &d.parts[1].kind else { panic!() };
        let PartKind::Wire(w) = &d.parts[2].kind else { panic!() };
        assert!(c.turns <= 100.0 && r.inner_d > 0.0);
        assert!(w.material < lib.materials.len() && w.d.is_finite() && w.d > 0.0);
    }

    #[test]
    fn clamp_agrees_with_read() {
        let lib = Library::default_set();
        let mut d = barbed_link_steel();
        if let PartKind::Wire(w) = &mut d.parts[0].kind {
            w.nodes[0].p = [1e9, f64::NAN, 3.0];
            w.nodes[1].radius = -4.0;
            w.d = 500.0;
        }
        let via_read = Design::read(&d.write(), &lib);
        let mut p = d.parts[0].clone();
        p.clamp(&lib);
        assert_eq!(p, via_read.parts[0]);
    }
}
