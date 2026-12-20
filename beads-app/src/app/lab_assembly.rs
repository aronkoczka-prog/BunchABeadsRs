//! The Összeszerelés mode of the Wire Lab tab: the designer's steps (which parts are there, how far
//! each wire is bent, their own text), each drawn as it stands, or pulled apart with arrows, and the
//! warnings about the geometry. Every change is one undo step per gesture, like the properties panel.

use super::lab_panel::{Gesture, Tracker};
use super::*;
use beads_core::lab::card::WireEnd;
use beads_core::lab::checks::{check_shape, check_steps, describe};
use beads_core::lab::design::{Design, PartKind};
use beads_core::lab::explode::{auto_explode, step_scene};
use beads_core::lab::history::History;
use beads_core::lab::library::Library;
use beads_core::lab::steps::{add_step, move_step, part_state_mut, remove_step, set_present, MAX_STEPS};
use std::f64::consts::TAU;

/// The geometry warnings of a design as lines of names and measured numbers.
pub(super) fn warning_lines(design: &Design, lib: &Library) -> Vec<String> {
    let mut w = check_shape(design, lib);
    w.extend(check_steps(design));
    w.iter().map(|x| describe(x, design)).collect()
}

/// The steps' list with its buttons, and the picked step's text and parts. True if the design changed.
pub(super) fn steps_panel(
    ui: &mut egui::Ui,
    design: &mut Design,
    step: &mut usize,
    history: &mut History,
    gesture: &mut Gesture,
) -> bool {
    *step = (*step).min(design.steps.len().saturating_sub(1));
    if ui.ctx().dragged_id().is_none() && ui.ctx().memory(|m| m.focused().is_none()) {
        gesture.end();
    }
    let before = design.clone();
    let mut t = Tracker {
        changed: false,
        gesture,
        history,
        before: &before,
    };
    let n = design.steps.len();
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(n < MAX_STEPS, egui::Button::new("+ Lépés")).clicked() {
            t.discrete(ui.id().with("add_step"));
            *step = add_step(design);
        }
        if ui.add_enabled(n > 0, egui::Button::new("Törlés")).clicked() {
            t.discrete(ui.id().with("remove_step"));
            remove_step(design, *step);
            *step = (*step).min(design.steps.len().saturating_sub(1));
        }
        if ui.add_enabled(*step > 0, egui::Button::new("↑")).clicked() {
            t.discrete(ui.id().with("step_up"));
            move_step(design, *step, *step - 1);
            *step -= 1;
        }
        if ui.add_enabled(*step + 1 < n, egui::Button::new("↓")).clicked() {
            t.discrete(ui.id().with("step_down"));
            move_step(design, *step, *step + 1);
            *step += 1;
        }
    });
    let names: Vec<String> = design.steps.iter().map(|s| s.name.clone()).collect();
    for (i, name) in names.iter().enumerate() {
        if ui.selectable_label(*step == i, format!("{}. {name}", i + 1)).clicked() {
            *step = i;
        }
    }
    let s = *step;
    if s < design.steps.len() {
        ui.separator();
        ui.label(RichText::new("A lépés neve").small());
        t.seen(&ui.add(egui::TextEdit::singleline(&mut design.steps[s].name).desired_width(f32::INFINITY)));
        ui.label(RichText::new("A te leírásod ehhez a lépéshez").strong());
        t.seen(
            &ui.add(
                egui::TextEdit::multiline(&mut design.steps[s].note)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            ),
        );
        ui.separator();
        ui.label(RichText::new("Alkatrészek ebben a lépésben").strong());
        let info: Vec<(String, bool, usize)> = design
            .parts
            .iter()
            .map(|p| (p.name.clone(), matches!(p.kind, PartKind::Wire(_)), p.marks().len()))
            .collect();
        for (pi, (name, is_wire, marks)) in info.iter().enumerate() {
            let mut present = design.steps[s].parts.iter().any(|p| p.part == pi);
            if ui.checkbox(&mut present, name).changed() {
                t.discrete(ui.id().with(("present", s, pi)));
                set_present(design, s, pi, present);
            }
            let Some(sp) = part_state_mut(design, s, pi) else {
                continue;
            };
            ui.horizontal_wrapped(|ui| {
                if *is_wire {
                    ui.label("kész jelölés:");
                    t.seen(
                        &ui.add(
                            egui::DragValue::new(&mut sp.done)
                                .range(0..=*marks)
                                .clamp_existing_to_range(false),
                        ),
                    );
                    ui.label(format!("/ {marks}, innen:"));
                    egui::ComboBox::from_id_salt(("from", s, pi))
                        .selected_text(if sp.from == WireEnd::Start {
                            "elejétől"
                        } else {
                            "végétől"
                        })
                        .show_ui(ui, |ui| {
                            t.seen(&ui.selectable_value(&mut sp.from, WireEnd::Start, "elejétől"));
                            t.seen(&ui.selectable_value(&mut sp.from, WireEnd::End, "végétől"));
                        });
                }
                ui.label("eltolás (mm):");
                for k in 0..3 {
                    t.seen(
                        &ui.add(
                            egui::DragValue::new(&mut sp.offset[k])
                                .speed(0.5)
                                .range(-10_000.0..=10_000.0),
                        ),
                    );
                }
            });
        }
        if ui.button("Automatikus széthúzás").clicked() {
            t.discrete(ui.id().with(("auto", s)));
            auto_explode(design, s);
        }
    }
    t.changed
}

/// A scene in a pane of `size`, turned by dragging and zoomed like the other 3D views.
pub(super) fn scene_pane(ui: &mut egui::Ui, size: Vec2, scene: &Scene3d, view: &mut View3d, zoom: &mut Zoom3d) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::drag());
    let panned = zoom.handle(ui, &resp);
    if resp.dragged() && !panned {
        let d = resp.drag_delta();
        view.yaw = (view.yaw + d.x as f64 * 0.01) % TAU;
        view.pitch = (view.pitch + d.y as f64 * 0.01).clamp(-1.5, 1.5);
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::WHITE);
    paint_scene(&painter, rect, scene, *view, None, *zoom);
}

impl BeadApp {
    pub(super) fn lab_assembly(&mut self, ui: &mut egui::Ui) {
        self.lab_history_keys(ui);
        if self.lab_checks.as_ref().map(|c| c.0) != Some(self.lab_rev) {
            self.lab_checks = Some((self.lab_rev, warning_lines(&self.lab_design, &self.lab_lib)));
        }
        let avail = ui.available_size();
        let panel_w = 340.0_f32;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(panel_w);
                ui.set_max_height(avail.y);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if steps_panel(
                        ui,
                        &mut self.lab_design,
                        &mut self.lab_step,
                        &mut self.lab_history,
                        &mut self.lab_gesture,
                    ) {
                        self.lab_rev += 1;
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.checkbox(&mut self.lab_exploded, "Robbantott rajz (nyilakkal)");
                let scene = step_scene(&self.lab_design, &self.lab_lib, self.lab_step, self.lab_exploded);
                let size = Vec2::new((avail.x - panel_w - 24.0).max(200.0), (avail.y - 150.0).max(200.0));
                scene_pane(ui, size, &scene, &mut self.lab_view, &mut self.lab_zoom);
                ui.label(RichText::new("Figyelmeztetések (mért adatok, nem tiltások)").strong());
                egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                    let lines = self.lab_checks.as_ref().map_or(&[][..], |c| &c.1[..]);
                    if lines.is_empty() {
                        ui.label("Nincs.");
                    }
                    for l in lines {
                        ui.label(l);
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beads_core::lab::samples::barbed_link_steel;
    use beads_core::lab::steps::{part_state_mut, Step};

    /// The sample with step 0: the rod (`d0` marks done); step 1: rod (`d1`) and the first coil.
    fn rod_then_coil(d0: usize, d1: usize) -> Design {
        let mut d = barbed_link_steel();
        d.steps = vec![Step::default()];
        set_present(&mut d, 0, 0, true);
        add_step(&mut d);
        set_present(&mut d, 1, 1, true);
        part_state_mut(&mut d, 0, 0).unwrap().done = d0;
        part_state_mut(&mut d, 1, 0).unwrap().done = d1;
        d
    }

    #[test]
    fn the_assembly_tab_draws_for_every_state() {
        let lib = Library::default_set();
        let empty = Design {
            name: String::new(),
            hold_mm: 3.0,
            parts: vec![],
            steps: vec![],
        };
        let mut no_steps = barbed_link_steel();
        no_steps.steps.clear();
        let mut one_empty = barbed_link_steel();
        one_empty.steps = vec![Step::default()];
        let mut three = rod_then_coil(1, 1);
        add_step(&mut three);
        for design in [empty, no_steps, one_empty, three] {
            for pick in [0usize, 1, 2, 9] {
                for exploded in [false, true] {
                    let mut design = design.clone();
                    let ctx = egui::Context::default();
                    let (mut step, mut history, mut gesture) = (pick, History::default(), Gesture::default());
                    let (mut view, mut zoom) = (View3d { yaw: 0.5, pitch: -0.6 }, Zoom3d::FIT);
                    let _ = ctx.run(egui::RawInput::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            steps_panel(ui, &mut design, &mut step, &mut history, &mut gesture);
                            assert!(step < design.steps.len().max(1), "the step is kept valid");
                            let scene = step_scene(&design, &lib, step, exploded);
                            scene_pane(ui, Vec2::new(300.0, 200.0), &scene, &mut view, &mut zoom);
                        });
                    });
                }
            }
        }
    }

    #[test]
    fn looking_at_a_step_does_not_change_it_or_the_undo_history() {
        // The step says 7 marks done on a wire that has 2 (the wire was edited since).
        let mut d = rod_then_coil(7, 7);
        let before = d.clone();
        let (mut step, mut history, mut gesture) = (1, History::default(), Gesture::default());
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(
                        !steps_panel(ui, &mut d, &mut step, &mut history, &mut gesture),
                        "nothing was edited"
                    );
                });
            });
        }
        assert_eq!(d, before);
        assert!(!history.can_undo());
    }

    #[test]
    fn each_kind_of_step_edit_is_undone_in_one_step() {
        let mut d = rod_then_coil(1, 1);
        let before = d.clone();
        let (mut h, mut g) = (History::default(), Gesture::default());
        // A click on a checkbox, a number being dragged and a note being typed, one gesture each.
        for (id, edit) in [
            (
                "present",
                Box::new(|d: &mut Design| set_present(d, 1, 2, true)) as Box<dyn Fn(&mut Design)>,
            ),
            (
                "done",
                Box::new(|d: &mut Design| part_state_mut(d, 1, 0).unwrap().done = 2),
            ),
            ("note", Box::new(|d: &mut Design| d.steps[1].note.push('x'))),
        ] {
            let snapshot = d.clone();
            let mut t = Tracker {
                changed: false,
                gesture: &mut g,
                history: &mut h,
                before: &snapshot,
            };
            t.discrete(egui::Id::new(id));
            edit(&mut d);
            g.end();
            assert_ne!(d, snapshot, "{id}");
        }
        for _ in 0..3 {
            d = h.undo(&d).expect("one undo step per edit");
        }
        assert_eq!(d, before);
        assert!(h.undo(&d).is_none());
    }

    #[test]
    fn a_typing_session_in_the_step_note_is_one_undo_step() {
        let mut d = rod_then_coil(1, 1);
        let before = d.clone();
        let (mut h, mut g) = (History::default(), Gesture::default());
        for c in ['a', 'b', 'c'] {
            let snapshot = d.clone();
            let mut t = Tracker {
                changed: false,
                gesture: &mut g,
                history: &mut h,
                before: &snapshot,
            };
            t.discrete(egui::Id::new("note"));
            d.steps[1].note.push(c);
        }
        assert_eq!(d.steps[1].note, "abc");
        d = h.undo(&d).unwrap();
        assert_eq!(d, before);
        assert!(h.undo(&d).is_none());
    }

    #[test]
    fn the_assembly_tab_shows_a_threading_warning() {
        let lib = Library::default_set();
        assert!(warning_lines(&rod_then_coil(1, 1), &lib).is_empty());
        let closed = warning_lines(&rod_then_coil(2, 2), &lib);
        assert_eq!(closed.len(), 1, "{closed:?}");
        let d = rod_then_coil(2, 2);
        assert!(
            closed[0].contains(&d.parts[1].name) && closed[0].contains("2. lépés"),
            "{closed:?}"
        );
    }
}
