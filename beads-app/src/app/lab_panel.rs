//! The Wire Lab property panel: the parts, and the picked part's numbers and the designer's own text.
//!
//! Each change is kept for undo once per gesture (dragging a number, typing in a field), so a whole
//! gesture is one undo step. The designer's text is theirs: the program only stores it.

use super::lab_editor::{delete_picked_node, keep_selection_valid};
use super::*;
use beads_core::lab::design::{Design, EndFeature, PartKind};
use beads_core::lab::edit::{add_part, move_part, remove_part, set_material, NewPart};
use beads_core::lab::history::History;
use beads_core::lab::library::Library;

/// Which edit gesture (one widget being dragged or typed in) is going on, so that all of it is one
/// undo step: the design before it is kept when the gesture begins, and not again until it ends.
#[derive(Default)]
pub(super) struct Gesture {
    current: Option<egui::Id>,
}

impl Gesture {
    /// A change by the widget `id`, `before` being the design before this frame's edit.
    pub(super) fn changed(&mut self, id: egui::Id, history: &mut History, before: &Design) {
        if self.current != Some(id) {
            history.record(before);
            self.current = Some(id);
        }
    }

    /// Nothing is being dragged or typed in any more.
    pub(super) fn end(&mut self) {
        self.current = None;
    }
}

/// Removes part `sel` (kept for undo) and returns the pick that is left: a neighbour, or none.
pub(super) fn remove_selected(design: &mut Design, history: &mut History, sel: usize) -> (usize, Option<usize>) {
    if sel < design.parts.len() {
        history.record(design);
        remove_part(design, sel);
    }
    keep_selection_valid(design, sel, None)
}

/// Watches the widgets of one frame: whether any changed, and keeps the design for undo once per gesture.
pub(super) struct Tracker<'a> {
    pub(super) changed: bool,
    pub(super) gesture: &'a mut Gesture,
    pub(super) history: &'a mut History,
    pub(super) before: &'a Design,
}

impl Tracker<'_> {
    pub(super) fn seen(&mut self, r: &egui::Response) {
        if r.changed() {
            self.changed = true;
            self.gesture.changed(r.id, self.history, self.before);
        }
    }

    /// A change made by a click (a choice from a list, a button) rather than a widget's own value.
    pub(super) fn discrete(&mut self, id: egui::Id) {
        self.changed = true;
        self.gesture.changed(id, self.history, self.before);
    }
}

fn num(ui: &mut egui::Ui, v: &mut f64, speed: f64, lo: f64, hi: f64) -> egui::Response {
    ui.add(egui::DragValue::new(v).speed(speed).range(lo..=hi))
}

/// A labelled number.
fn field(ui: &mut egui::Ui, t: &mut Tracker, label: &str, v: &mut f64, speed: f64, lo: f64, hi: f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        t.seen(&num(ui, v, speed, lo, hi));
    });
}

/// The wire's diameter, for the kinds of part that are wire.
fn d_mut(kind: &mut PartKind) -> Option<&mut f64> {
    match kind {
        PartKind::Wire(w) => Some(&mut w.d),
        PartKind::Coil(c) => Some(&mut c.d),
        PartKind::Ring(r) => Some(&mut r.d),
        PartKind::Bead(_) => None,
    }
}

fn feature_editor(ui: &mut egui::Ui, salt: &str, f: &mut EndFeature, t: &mut Tracker) {
    const NAMES: [&str; 3] = ["Sima", "Hurok", "Spirál"];
    let kind = match f {
        EndFeature::Plain => 0,
        EndFeature::Loop { .. } => 1,
        EndFeature::Spiral { .. } => 2,
    };
    let mut pick = kind;
    let id = egui::Id::new(("lab_feature", salt));
    egui::ComboBox::from_id_salt(id)
        .selected_text(NAMES[kind])
        .show_ui(ui, |ui| {
            for (i, name) in NAMES.iter().enumerate() {
                ui.selectable_value(&mut pick, i, *name);
            }
        });
    if pick != kind {
        *f = match pick {
            0 => EndFeature::Plain,
            1 => EndFeature::Loop {
                outer_d: 4.5,
                plane_deg: 0.0,
            },
            _ => EndFeature::Spiral {
                outer_d: 6.0,
                turns: 2.0,
                plane_deg: 0.0,
            },
        };
        t.discrete(id);
    }
    match f {
        EndFeature::Plain => {}
        EndFeature::Loop { outer_d, plane_deg } => {
            field(ui, t, "külső Ø (mm)", outer_d, 0.1, 0.1, 200.0);
            field(ui, t, "a sík szöge (°)", plane_deg, 1.0, -3600.0, 3600.0);
        }
        EndFeature::Spiral {
            outer_d,
            turns,
            plane_deg,
        } => {
            field(ui, t, "külső Ø (mm)", outer_d, 0.1, 0.1, 200.0);
            field(ui, t, "menet", turns, 0.1, 0.0, 20.0);
            field(ui, t, "a sík szöge (°)", plane_deg, 1.0, -3600.0, 3600.0);
        }
    }
}

/// The parts' list with its buttons, and the picked part's properties. True if the design changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn properties_panel(
    ui: &mut egui::Ui,
    design: &mut Design,
    lib: &Library,
    sel: &mut usize,
    node: &mut Option<usize>,
    history: &mut History,
    gesture: &mut Gesture,
    status: &mut String,
) -> bool {
    (*sel, *node) = keep_selection_valid(design, *sel, *node);
    // A gesture is over when nothing is being dragged or typed in.
    if ui.ctx().dragged_id().is_none() && ui.ctx().memory(|m| m.focused().is_none()) {
        gesture.end();
    }
    let before = design.clone();
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for (label, kind) in [
            ("+ Drót", NewPart::Wire),
            ("+ Tekercs", NewPart::Coil),
            ("+ Gyűrű", NewPart::Ring),
            ("+ Gyöngy", NewPart::Bead),
        ] {
            if ui.button(label).clicked() {
                history.record(design);
                *sel = add_part(design, lib, kind);
                *node = None;
                changed = true;
            }
        }
    });
    let names: Vec<String> = design.parts.iter().map(|p| p.name.clone()).collect();
    for (i, name) in names.iter().enumerate() {
        if ui.selectable_label(*sel == i, name).clicked() {
            *sel = i;
            *node = None;
        }
    }
    if names.is_empty() {
        ui.label(RichText::new("(a terv üres: adj hozzá alkatrészt)").weak());
        return changed;
    }
    ui.horizontal(|ui| {
        if ui.button("Törlés").clicked() {
            (*sel, *node) = remove_selected(design, history, *sel);
            changed = true;
        }
        if ui.button("▲").clicked() && *sel > 0 {
            history.record(design);
            move_part(design, *sel, *sel - 1);
            *sel -= 1;
            changed = true;
        }
        if ui.button("▼").clicked() && *sel + 1 < design.parts.len() {
            history.record(design);
            move_part(design, *sel, *sel + 1);
            *sel += 1;
            changed = true;
        }
    });
    if design.parts.is_empty() {
        return changed;
    }
    ui.separator();
    let i = *sel;
    let mut delete: Option<usize> = None;
    let edited = {
        let mut t = Tracker {
            changed: false,
            gesture,
            history,
            before: &before,
        };
        let part = &mut design.parts[i];
        ui.label(RichText::new("Név").small());
        t.seen(&ui.add(egui::TextEdit::singleline(&mut part.name).desired_width(f32::INFINITY)));
        if let Some(mut m) = part.material() {
            let id = egui::Id::new("lab_material");
            let was = m;
            egui::ComboBox::from_id_salt(id)
                .selected_text(&lib.material(m).name)
                .show_ui(ui, |ui| {
                    for (k, mat) in lib.materials.iter().enumerate() {
                        ui.selectable_value(&mut m, k, &mat.name);
                    }
                });
            if m != was {
                set_material(part, lib, m);
                t.discrete(id);
            }
            ui.horizontal(|ui| {
                ui.label("Átmérő (mm)");
                if let Some(d) = d_mut(&mut part.kind) {
                    t.seen(&num(ui, d, 0.05, 0.05, 20.0));
                }
                for x in &lib.material(m).diameters_mm {
                    if ui
                        .small_button(format!("{x}"))
                        .on_hover_text("ennek az anyagnak ez az átmérője van")
                        .clicked()
                    {
                        if let Some(d) = d_mut(&mut part.kind) {
                            *d = *x;
                        }
                        t.discrete(egui::Id::new(("lab_diameter", i)));
                    }
                }
            });
        }
        ui.label("Elhelyezés: eltolás (mm), majd elforgatás (°)");
        ui.horizontal(|ui| {
            for k in 0..3 {
                t.seen(&num(ui, &mut part.place.origin[k], 0.1, -10_000.0, 10_000.0));
            }
        });
        ui.horizontal(|ui| {
            for k in 0..3 {
                t.seen(&num(ui, &mut part.place.rot_deg[k], 1.0, -3600.0, 3600.0));
            }
        });
        ui.separator();
        match &mut part.kind {
            PartKind::Wire(w) => {
                ui.label(RichText::new("Pontok (x, y, z, hajlítási sugár)").strong());
                let bends = w.bends();
                egui::Grid::new("lab_nodes").show(ui, |ui| {
                    for j in 0..w.nodes.len() {
                        if ui.selectable_label(*node == Some(j), j.to_string()).clicked() {
                            *node = Some(j);
                        }
                        for k in 0..3 {
                            t.seen(&num(ui, &mut w.nodes[j].p[k], 0.1, -10_000.0, 10_000.0));
                        }
                        t.seen(&num(ui, &mut w.nodes[j].radius, 0.05, 0.0, 1000.0));
                        match bends.iter().find(|b| b.node == j) {
                            Some(b) if (b.radius - b.requested).abs() > 0.005 => {
                                ui.label(format!("(tényleges {:.2})", b.radius));
                            }
                            _ => {
                                ui.label("");
                            }
                        }
                        if ui.small_button("✕").clicked() {
                            delete = Some(j);
                        }
                        ui.end_row();
                    }
                });
                if let Some(n) = node.and_then(|j| w.nodes.get(j)) {
                    let tools = lib.tools_for_radius(n.radius);
                    let list = if tools.is_empty() {
                        "(ehhez a sugárhoz nincs fogó a könyvtárban)".to_string()
                    } else {
                        tools
                            .iter()
                            .map(|&k| lib.tools[k].name.clone())
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    ui.label(RichText::new(format!("A kijelölt pont sugarához: {list}")).small());
                }
                ui.label("Kezdő végzés");
                feature_editor(ui, "start", &mut w.start, &mut t);
                ui.label("Záró végzés");
                feature_editor(ui, "end", &mut w.end, &mut t);
            }
            PartKind::Coil(c) => {
                field(ui, &mut t, "Menet", &mut c.turns, 0.1, 0.0, 100.0);
                field(
                    ui,
                    &mut t,
                    "Belső Ø (amire tekered, mm)",
                    &mut c.mandrel_d,
                    0.1,
                    0.0,
                    100.0,
                );
                field(ui, &mut t, "Menetköz (mm)", &mut c.pitch, 0.05, 0.05, 50.0);
                field(ui, &mut t, "Az A tüske hossza (mm)", &mut c.tail_a, 0.1, 0.0, 200.0);
                field(ui, &mut t, "A B tüske hossza (mm)", &mut c.tail_b, 0.1, 0.0, 200.0);
                field(ui, &mut t, "Dőlés (°)", &mut c.lean_deg, 0.5, 0.0, 85.0);
                field(ui, &mut t, "Kezdőszög (°)", &mut c.phase_deg, 1.0, -3600.0, 3600.0);
                ui.label("Az A tüske vége");
                feature_editor(ui, "end_a", &mut c.end_a, &mut t);
                ui.label("A B tüske vége");
                feature_editor(ui, "end_b", &mut c.end_b, &mut t);
            }
            PartKind::Ring(r) => field(ui, &mut t, "Belső Ø (mm)", &mut r.inner_d, 0.1, 0.1, 500.0),
            PartKind::Bead(b) => {
                field(ui, &mut t, "Átmérő (mm)", &mut b.diameter, 0.1, 0.1, 1000.0);
                field(ui, &mut t, "Furat (mm)", &mut b.hole_d, 0.05, 0.0, 1000.0);
                ui.horizontal(|ui| {
                    ui.label("Szín");
                    t.seen(&ui.color_edit_button_srgb(&mut b.rgb));
                });
            }
        }
        ui.separator();
        ui.label(RichText::new("A te leírásod ehhez az alkatrészhez").strong());
        t.seen(
            &ui.add(
                egui::TextEdit::multiline(&mut part.note)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            ),
        );
        t.changed
    };
    if edited {
        design.parts[i].clamp(lib);
    }
    if let Some(j) = delete {
        match delete_picked_node(design, history, i, j) {
            Ok(()) => {
                *node = None;
                changed = true;
            }
            Err(why) => *status = why.to_string(),
        }
    }
    changed || edited
}

#[cfg(test)]
mod tests {
    use super::*;
    use beads_core::lab::edit::{add_part, NewPart};
    use beads_core::lab::samples::barbed_link_steel;

    #[test]
    fn a_text_edit_is_one_undo_step_and_restores_the_text() {
        let mut d = barbed_link_steel();
        let text = "1. sor\n2 = [x]";
        d.parts[0].note = text.into();
        let mut h = History::default();
        let mut g = Gesture::default();
        let id = egui::Id::new("note");
        // Typing: the note changes frame after frame while the gesture stays on the same widget.
        for typed in ["a", "ab\nc", "ab\nc = [y]"] {
            let before = d.clone();
            d.parts[0].note = typed.into();
            g.changed(id, &mut h, &before);
        }
        assert_eq!(h.undo(&d).unwrap().parts[0].note, text);
        assert!(!h.can_undo(), "the whole typing is one step");
        // When the gesture has ended the next edit is a step of its own.
        g.end();
        let before = d.clone();
        d.parts[0].note = "újra".into();
        g.changed(id, &mut h, &before);
        assert!(h.can_undo());
    }

    #[test]
    fn removing_the_selected_part_selects_a_neighbour() {
        let mut d = barbed_link_steel();
        let mut h = History::default();
        assert_eq!(remove_selected(&mut d, &mut h, 2), (1, None));
        assert_eq!(d.parts.len(), 2);
        assert_eq!(remove_selected(&mut d, &mut h, 0), (0, None));
        assert_eq!(remove_selected(&mut d, &mut h, 0), (0, None));
        assert!(d.parts.is_empty());
        // Nothing left to remove: nothing is recorded.
        assert_eq!(remove_selected(&mut d, &mut h, 0), (0, None));
        assert!(h.undo(&d).is_some() && h.undo(&d).is_some() && h.undo(&d).is_some() && h.undo(&d).is_none());
    }

    #[test]
    fn property_panel_draws_for_every_kind() {
        let lib = Library::default_set();
        let mut base = barbed_link_steel();
        for kind in [NewPart::Wire, NewPart::Coil, NewPart::Ring, NewPart::Bead] {
            add_part(&mut base, &lib, kind);
        }
        let empty = Design {
            name: String::new(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![],
        };
        for design in [base, empty] {
            for pick in 0..=design.parts.len() + 1 {
                let mut design = design.clone();
                let ctx = egui::Context::default();
                let (mut sel, mut node) = (pick, Some(1usize));
                let (mut history, mut gesture, mut status) = (History::default(), Gesture::default(), String::new());
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        properties_panel(
                            ui,
                            &mut design,
                            &lib,
                            &mut sel,
                            &mut node,
                            &mut history,
                            &mut gesture,
                            &mut status,
                        );
                    });
                });
                assert!(
                    design.parts.is_empty() || sel < design.parts.len(),
                    "pick {pick} -> {sel}"
                );
            }
        }
    }
}
