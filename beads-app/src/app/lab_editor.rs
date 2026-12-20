//! The Wire Lab editor: four views of the design (top, front, side and a turnable 3D one).
//!
//! The flat views each fit the whole design in their pane and can be zoomed (wheel) and moved
//! (right or middle button, or Shift and drag). Everything that has a rule to it (what is under the
//! pointer, how a point moves) is in `beads_core::lab`; this file draws and passes the mouse on.

use super::lab_panel::properties_panel;
use super::*;
use beads_core::lab::design::{Design, PartKind};
use beads_core::lab::edit::{delete_node, insert_node};
use beads_core::lab::history::History;
use beads_core::lab::library::Library;
use beads_core::lab::pick::{drag_node, pick_node, pick_part, pick_segment};
use beads_core::lab::scene::design_scene;
use beads_core::lab::vec3::V3;
use beads_core::lab::view::View;

const INK: Color32 = Color32::from_rgb(29, 27, 24);
const BLUE: Color32 = Color32::from_rgb(45, 106, 159);
const RED: Color32 = Color32::from_rgb(192, 57, 43);
const GRID_MINOR: Color32 = Color32::from_rgb(236, 232, 224);
const GRID_MAJOR: Color32 = Color32::from_rgb(214, 208, 196);
const AXIS: Color32 = Color32::from_rgb(150, 142, 128);

/// How one flat view is zoomed and moved: 1 fits the whole design in the pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LabViewState {
    pub zoom: f32,
    pub pan: Vec2,
}

impl Default for LabViewState {
    fn default() -> Self {
        LabViewState {
            zoom: 1.0,
            pan: Vec2::ZERO,
        }
    }
}

/// What a click does in the flat views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LabTool {
    #[default]
    Select,
    AddPoint,
}

/// The tab's two ways of looking at the design.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LabMode {
    #[default]
    Edit,
    Decompose,
    Assemble,
}

/// Between a flat view's mm and the pane's pixels.
#[derive(Clone, Copy, Debug)]
pub(super) struct PlaneMap {
    pub origin: Pos2,
    pub scale: f32,
}

impl PlaneMap {
    /// The map for `rect`: the design's middle `centre` (mm) at the middle of the pane, its half
    /// size `extent_mm` filling it, then the view's zoom and pan. Always a usable (finite, positive)
    /// scale, whatever the pane or the zoom.
    pub(super) fn new(rect: Rect, st: &LabViewState, centre: (f64, f64), extent_mm: f64) -> PlaneMap {
        let side = (rect.width().min(rect.height()) as f64 - 24.0).max(10.0);
        let fit = side / (2.0 * extent_mm.max(5.0));
        let zoom = if st.zoom.is_finite() {
            st.zoom.clamp(0.05, 200.0)
        } else {
            1.0
        };
        let scale = (fit * zoom as f64).clamp(1e-3, 1e5) as f32;
        let pan = if st.pan.x.is_finite() && st.pan.y.is_finite() {
            st.pan
        } else {
            Vec2::ZERO
        };
        let c = rect.center() + pan;
        PlaneMap {
            origin: Pos2::new(c.x - centre.0 as f32 * scale, c.y - centre.1 as f32 * scale),
            scale,
        }
    }

    pub(super) fn to_screen(&self, uv: (f64, f64)) -> Pos2 {
        Pos2::new(
            self.origin.x + uv.0 as f32 * self.scale,
            self.origin.y + uv.1 as f32 * self.scale,
        )
    }

    pub(super) fn to_mm(&self, p: Pos2) -> (f64, f64) {
        (
            ((p.x - self.origin.x) / self.scale) as f64,
            ((p.y - self.origin.y) / self.scale) as f64,
        )
    }
}

/// The middle of the design in a view and how far it reaches from there (half the larger side, a
/// little over, at least 5 mm); ((0, 0), 10) for an empty design.
pub(super) fn view_bounds(design: &Design, view: View) -> ((f64, f64), f64) {
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    let mut any = false;
    let mut take = |p: (f64, f64)| {
        if p.0.is_finite() && p.1.is_finite() {
            any = true;
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
    };
    for part in &design.parts {
        match &part.kind {
            PartKind::Bead(b) => {
                let c = view.project(part.place.apply([0.0; 3]));
                let r = b.diameter / 2.0;
                take((c.0 - r, c.1 - r));
                take((c.0 + r, c.1 + r));
            }
            _ => {
                for p in part.centre_line() {
                    take(view.project(part.place.apply(p)));
                }
            }
        }
    }
    if !any {
        return ((0.0, 0.0), 10.0);
    }
    let centre = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    let extent = ((hi.0 - lo.0) / 2.0).max((hi.1 - lo.1) / 2.0) + 2.0;
    (centre, extent.max(5.0))
}

/// The distance between grid lines, mm: the first of 1, 2, 5, 10, 20, 50... that leaves the lines
/// at least 14 pixels apart.
pub(super) fn grid_step(scale_px_per_mm: f32) -> f64 {
    let s = scale_px_per_mm as f64;
    for step in [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0] {
        if step * s >= 14.0 {
            return step;
        }
    }
    1000.0
}

/// One flat view: the grid with its mm, every part (the picked one strong, the others faint), and
/// the picked wire's points as handles (the picked point in red). `sel` and `node` may be out of
/// range; then nothing is picked.
#[allow(clippy::too_many_arguments)]
pub(super) fn paint_plane(
    painter: &egui::Painter,
    rect: Rect,
    view: View,
    map: &PlaneMap,
    design: &Design,
    lib: &Library,
    sel: usize,
    node: Option<usize>,
) {
    painter.rect_filled(rect, 4.0, Color32::WHITE);
    let clip = painter.with_clip_rect(rect);
    let font = |s: f32| egui::FontId::proportional(s);
    // The grid, with the mm on every fifth line.
    let step = grid_step(map.scale);
    let (a, b) = (map.to_mm(rect.left_top()), map.to_mm(rect.right_bottom()));
    for (axis, lo, hi) in [(0, a.0.min(b.0), a.0.max(b.0)), (1, a.1.min(b.1), a.1.max(b.1))] {
        let n0 = (lo / step).floor() as i64;
        let n1 = ((hi / step).ceil() as i64).min(n0 + 400);
        for k in n0..=n1 {
            let v = k as f64 * step;
            let major = k % 5 == 0;
            let (p, q) = if axis == 0 {
                (map.to_screen((v, a.1)), map.to_screen((v, b.1)))
            } else {
                (map.to_screen((a.0, v)), map.to_screen((b.0, v)))
            };
            let (colour, width) = if k == 0 {
                (AXIS, 1.2_f32)
            } else if major {
                (GRID_MAJOR, 1.0_f32)
            } else {
                (GRID_MINOR, 0.5_f32)
            };
            clip.line_segment([p, q], Stroke::new(width, colour));
            if major {
                let at = if axis == 0 {
                    Pos2::new(p.x + 2.0, rect.bottom() - 8.0)
                } else {
                    Pos2::new(rect.left() + 3.0, p.y - 6.0)
                };
                clip.text(at, egui::Align2::LEFT_CENTER, format!("{v:.0}"), font(9.0), AXIS);
            }
        }
    }
    // The parts.
    for (i, part) in design.parts.iter().enumerate() {
        let alpha = if i == sel { 255 } else { 110 };
        match &part.kind {
            PartKind::Bead(b) => {
                let c = map.to_screen(view.project(part.place.apply([0.0; 3])));
                let fill = Color32::from_rgba_unmultiplied(b.rgb[0], b.rgb[1], b.rgb[2], alpha);
                clip.circle(
                    c,
                    (b.diameter / 2.0) as f32 * map.scale,
                    fill,
                    Stroke::new(1.0_f32, INK),
                );
            }
            _ => {
                let pts: Vec<Pos2> = part
                    .centre_line()
                    .iter()
                    .map(|&p| map.to_screen(view.project(part.place.apply(p))))
                    .collect();
                if pts.len() >= 2 {
                    let rgb = part.material().map_or([128; 3], |m| lib.material(m).rgb);
                    let width = (part.wire_d().unwrap_or(1.0) as f32 * map.scale).clamp(1.5, 14.0);
                    let colour = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], alpha);
                    clip.add(egui::Shape::line(pts, Stroke::new(width, colour)));
                }
            }
        }
    }
    // The picked wire's points.
    if let Some(part) = design.parts.get(sel) {
        if let PartKind::Wire(w) = &part.kind {
            for (j, n) in w.nodes.iter().enumerate() {
                let c = map.to_screen(view.project(part.place.apply(n.p)));
                let fill = if node == Some(j) { RED } else { Color32::WHITE };
                clip.circle(c, 5.5, fill, Stroke::new(1.5_f32, BLUE));
                clip.text(
                    c + Vec2::new(8.0, -8.0),
                    egui::Align2::LEFT_CENTER,
                    j.to_string(),
                    font(10.0),
                    BLUE,
                );
            }
        }
    }
    let (h, v) = view.label();
    clip.text(
        rect.left_top() + Vec2::new(8.0, 10.0),
        egui::Align2::LEFT_CENTER,
        format!("{} ({h} →, {v} ↓)", view.title()),
        font(11.0),
        INK,
    );
    clip.text(
        rect.left_bottom() + Vec2::new(8.0, -20.0),
        egui::Align2::LEFT_CENTER,
        format!("rács {step:.0} mm"),
        font(9.0),
        AXIS,
    );
    if let Some(part) = design.parts.get(sel) {
        clip.text(
            rect.right_top() + Vec2::new(-8.0, 10.0),
            egui::Align2::RIGHT_CENTER,
            &part.name,
            font(11.0),
            BLUE,
        );
    }
}

/// The wheel zooms about the pointer; the right or middle button, or Shift and drag, moves the view.
/// True when this input moved it (so the same drag is not also something else).
fn plane_input(ui: &egui::Ui, resp: &egui::Response, rect: Rect, st: &mut LabViewState) -> bool {
    if resp.hovered() {
        let (scroll, pinch, pos) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
        let f = (scroll * 0.0015).exp() * pinch;
        if (f - 1.0).abs() > 1e-4 {
            let k = st.zoom.clamp(0.05, 200.0);
            let k2 = (k * f).clamp(0.05, 200.0);
            let p = pos.map_or(Vec2::ZERO, |p| p - rect.center());
            st.pan = p - (p - st.pan) * (k2 / k);
            st.zoom = k2;
        }
    }
    let pan = resp.dragged_by(egui::PointerButton::Secondary)
        || resp.dragged_by(egui::PointerButton::Middle)
        || (resp.dragged() && ui.input(|i| i.modifiers.shift));
    if pan {
        st.pan += resp.drag_delta();
    }
    pan
}

/// A drag of one wire point. The design as it was is kept for undo once, when the drag starts, so
/// the whole drag is one undo step.
pub(super) struct DragSession {
    part: usize,
    node: usize,
    view: View,
    /// The fit of the dragged view when the drag began. The view keeps it for the whole drag: if it
    /// refitted to the design as the point moved, the ground would move under the pointer and the
    /// point would not follow it.
    bounds: ((f64, f64), f64),
}

impl DragSession {
    pub(super) fn start(design: &Design, history: &mut History, part: usize, node: usize, view: View) -> DragSession {
        let bounds = view_bounds(design, view);
        history.record(design);
        DragSession {
            part,
            node,
            view,
            bounds,
        }
    }

    /// The centre and reach the dragged view was fitted to at the start.
    pub(super) fn bounds(&self) -> ((f64, f64), f64) {
        self.bounds
    }

    /// The point follows the pointer to `uv` (the view's two coordinates, mm).
    pub(super) fn to(&self, design: &mut Design, uv: (f64, f64)) {
        if let Some(p) = design.parts.get_mut(self.part) {
            drag_node(p, self.node, self.view, uv);
        }
    }
}

/// One frame of a drag: the pointer's place in the pane (pixels) becomes mm through the map the drag
/// began with, and the point goes there. A pointer held still holds the point still.
pub(super) fn drag_step(design: &mut Design, session: &DragSession, rect: Rect, st: &LabViewState, pointer: Pos2) {
    let (centre, extent) = session.bounds();
    let map = PlaneMap::new(rect, st, centre, extent);
    session.to(design, map.to_mm(pointer));
}

/// A new point on wire `part` where the pointer is: into the segment under it (its depth following
/// the segment), or, with none there, at the end of the wire (in the end point's depth). The index
/// of the new point, or none (and nothing recorded) if the part is not a wire.
pub(super) fn add_point_at(
    design: &mut Design,
    history: &mut History,
    part: usize,
    view: View,
    uv: (f64, f64),
    tol: f64,
) -> Option<usize> {
    let p = design.parts.get(part)?;
    let PartKind::Wire(w) = &p.kind else { return None };
    let world: Vec<V3> = w.nodes.iter().map(|n| p.place.apply(n.p)).collect();
    let (index, base) = match pick_segment(p, view, uv, tol) {
        Some(i) => {
            let (a, b) = (world[i - 1], world[i]);
            let (pa, pb) = (view.project(a), view.project(b));
            let ab = (pb.0 - pa.0, pb.1 - pa.1);
            let len2 = ab.0 * ab.0 + ab.1 * ab.1;
            let t = if len2 > 0.0 {
                (((uv.0 - pa.0) * ab.0 + (uv.1 - pa.1) * ab.1) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (
                i,
                [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ],
            )
        }
        None => (world.len(), *world.last()?),
    };
    let local = p.place.inverse(view.unproject(base, uv));
    history.record(design);
    if let PartKind::Wire(w) = &mut design.parts[part].kind {
        insert_node(w, index, local);
    }
    Some(index)
}

/// Deletes the point; the reason in words if it cannot be (and then nothing changes or is recorded).
pub(super) fn delete_picked_node(
    design: &mut Design,
    history: &mut History,
    part: usize,
    node: usize,
) -> Result<(), &'static str> {
    let Some(p) = design.parts.get(part) else {
        return Err("Nincs ilyen alkatrész.");
    };
    let PartKind::Wire(w) = &p.kind else {
        return Err("Csak a drót pontját lehet törölni.");
    };
    if node >= w.nodes.len() {
        return Err("Nincs kijelölt pont.");
    }
    if w.nodes.len() <= 2 {
        return Err("A drótnak legalább két pontja marad.");
    }
    history.record(design);
    if let PartKind::Wire(w) = &mut design.parts[part].kind {
        delete_node(w, node);
    }
    Ok(())
}

/// What a click picks: a point of the part already picked comes first, then the part under the
/// pointer (and its point); empty paper keeps the part and drops the point.
pub(super) fn click_select(
    design: &Design,
    sel: usize,
    view: View,
    uv: (f64, f64),
    tol: f64,
) -> (usize, Option<usize>) {
    if let Some(part) = design.parts.get(sel) {
        if let Some(n) = pick_node(part, view, uv, tol) {
            return (sel, Some(n));
        }
    }
    match pick_part(design, view, uv, tol) {
        Some(i) => (i, design.parts.get(i).and_then(|p| pick_node(p, view, uv, tol))),
        None => (sel, None),
    }
}

/// The pick kept to a part and a point that exist ((0, none) for an empty design).
pub(super) fn keep_selection_valid(design: &Design, sel: usize, node: Option<usize>) -> (usize, Option<usize>) {
    if design.parts.is_empty() {
        return (0, None);
    }
    let sel = sel.min(design.parts.len() - 1);
    let node = match (&design.parts[sel].kind, node) {
        (PartKind::Wire(w), Some(n)) if n < w.nodes.len() => Some(n),
        _ => None,
    };
    (sel, node)
}

/// Undoes the last change; the new pick, or none if there was nothing to undo.
pub(super) fn do_undo(
    design: &mut Design,
    history: &mut History,
    sel: usize,
    node: Option<usize>,
) -> Option<(usize, Option<usize>)> {
    let before = history.undo(design)?;
    *design = before;
    Some(keep_selection_valid(design, sel, node))
}

/// Does again what was undone; the new pick, or none if there was nothing to redo.
pub(super) fn do_redo(
    design: &mut Design,
    history: &mut History,
    sel: usize,
    node: Option<usize>,
) -> Option<(usize, Option<usize>)> {
    let after = history.redo(design)?;
    *design = after;
    Some(keep_selection_valid(design, sel, node))
}

impl BeadApp {
    /// Undo and redo from the buttons and the keys.
    pub(super) fn lab_undo(&mut self) {
        if let Some((s, n)) = do_undo(&mut self.lab_design, &mut self.lab_history, self.lab_sel, self.lab_node) {
            (self.lab_sel, self.lab_node, self.lab_drag) = (s, n, None);
            self.lab_rev += 1;
        }
    }

    pub(super) fn lab_redo(&mut self) {
        if let Some((s, n)) = do_redo(&mut self.lab_design, &mut self.lab_history, self.lab_sel, self.lab_node) {
            (self.lab_sel, self.lab_node, self.lab_drag) = (s, n, None);
            self.lab_rev += 1;
        }
    }

    /// Keeps the picked part's numbers in range after a change.
    fn lab_clamp_picked(&mut self) {
        if let Some(p) = self.lab_design.parts.get_mut(self.lab_sel) {
            p.clamp(&self.lab_lib);
        }
        self.lab_rev += 1;
    }

    /// The editor: the four views, with the parts' list beside them.
    /// Ctrl+Z undoes, Ctrl+Shift+Z and Ctrl+Y redo, unless a text box has the keyboard.
    pub(super) fn lab_history_keys(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        let redo_keys = |i: &mut egui::InputState| {
            i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
        };
        if ui.input_mut(redo_keys) {
            self.lab_redo();
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
            self.lab_undo();
        }
    }

    pub(super) fn lab_editor(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let panel_w = 340.0_f32;
        let views_w = (avail.x - panel_w - 16.0).max(200.0);
        (self.lab_sel, self.lab_node) = keep_selection_valid(&self.lab_design, self.lab_sel, self.lab_node);
        if !ui.ctx().wants_keyboard_input() {
            self.lab_history_keys(ui);
            if ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
                if let Some(n) = self.lab_node {
                    match delete_picked_node(&mut self.lab_design, &mut self.lab_history, self.lab_sel, n) {
                        Ok(()) => {
                            self.lab_node = None;
                            self.lab_rev += 1;
                        }
                        Err(why) => self.status = why.to_string(),
                    }
                }
            }
        }
        let picked = (!self.lab_design.parts.is_empty()).then_some(self.lab_sel);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                let (outer, _) = ui.allocate_exact_size(Vec2::new(views_w, avail.y.max(200.0)), Sense::hover());
                let gap = 6.0;
                let (cw, ch) = ((outer.width() - gap) / 2.0, (outer.height() - gap) / 2.0);
                let cell = |col: f32, row: f32| {
                    Rect::from_min_size(
                        outer.min + Vec2::new(col * (cw + gap), row * (ch + gap)),
                        Vec2::new(cw, ch),
                    )
                };
                let flat = [
                    (View::Top, cell(0.0, 0.0)),
                    (View::Front, cell(1.0, 0.0)),
                    (View::Side, cell(0.0, 1.0)),
                ];
                for (i, (view, rect)) in flat.into_iter().enumerate() {
                    let resp = ui.interact(rect, ui.id().with(("lab_plane", i)), Sense::click_and_drag());
                    let moved_view = plane_input(ui, &resp, rect, &mut self.lab_views[i]);
                    // While a point is dragged in this view the view keeps the fit it had when the drag began.
                    let (centre, extent) = match &self.lab_drag {
                        Some(s) if s.view == view => s.bounds(),
                        _ => view_bounds(&self.lab_design, view),
                    };
                    let map = PlaneMap::new(rect, &self.lab_views[i], centre, extent);
                    let tol = 8.0 / map.scale as f64; // 8 pixels, in mm
                    let uv = resp.interact_pointer_pos().map(|p| map.to_mm(p));
                    if resp.drag_started_by(egui::PointerButton::Primary) && !moved_view {
                        // The point is picked where the button went down, not where the pointer had got to
                        // when egui noticed it was a drag.
                        let down = ui.input(|i| i.pointer.press_origin()).map(|p| map.to_mm(p));
                        if let (Some(uv), Some(part)) = (down, self.lab_design.parts.get(self.lab_sel)) {
                            if let Some(n) = pick_node(part, view, uv, tol) {
                                self.lab_node = Some(n);
                                self.lab_drag = Some(DragSession::start(
                                    &self.lab_design,
                                    &mut self.lab_history,
                                    self.lab_sel,
                                    n,
                                    view,
                                ));
                            }
                        }
                    }
                    if let (Some(session), Some(pointer)) = (&self.lab_drag, resp.interact_pointer_pos()) {
                        if resp.dragged_by(egui::PointerButton::Primary) && !moved_view && session.view == view {
                            drag_step(&mut self.lab_design, session, rect, &self.lab_views[i], pointer);
                            self.lab_rev += 1;
                        }
                    }
                    if resp.drag_stopped() && self.lab_drag.take().is_some() {
                        self.lab_clamp_picked();
                    }
                    if let (true, Some(uv)) = (resp.clicked(), uv) {
                        match self.lab_tool {
                            LabTool::Select => {
                                (self.lab_sel, self.lab_node) =
                                    click_select(&self.lab_design, self.lab_sel, view, uv, tol);
                            }
                            LabTool::AddPoint => {
                                if let Some(i) = add_point_at(
                                    &mut self.lab_design,
                                    &mut self.lab_history,
                                    self.lab_sel,
                                    view,
                                    uv,
                                    tol,
                                ) {
                                    self.lab_node = Some(i);
                                    self.lab_clamp_picked();
                                    self.lab_rev += 1;
                                }
                            }
                        }
                    }
                    let painter = ui.painter_at(rect);
                    paint_plane(
                        &painter,
                        rect,
                        view,
                        &map,
                        &self.lab_design,
                        &self.lab_lib,
                        self.lab_sel,
                        self.lab_node,
                    );
                }
                // The 3D view, turned by dragging.
                let rect = cell(1.0, 1.0);
                let resp = ui.interact(rect, ui.id().with("lab_3d"), Sense::drag());
                let panned = self.lab_zoom.handle(ui, &resp);
                if resp.dragged() && !panned {
                    let d = resp.drag_delta();
                    self.lab_view.yaw = (self.lab_view.yaw + d.x as f64 * 0.01) % TAU;
                    self.lab_view.pitch = (self.lab_view.pitch + d.y as f64 * 0.01).clamp(-1.5, 1.5);
                }
                let scene = design_scene(&self.lab_design, &self.lab_lib, picked);
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4.0, Color32::WHITE);
                paint_scene(&painter, rect, &scene, self.lab_view, None, self.lab_zoom);
                painter.text(
                    rect.left_top() + Vec2::new(8.0, 10.0),
                    egui::Align2::LEFT_CENTER,
                    "3D előnézet (húzd a forgatáshoz)",
                    egui::FontId::proportional(11.0),
                    INK,
                );
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(panel_w);
                ui.horizontal(|ui| {
                    ui.label("Kattintás:");
                    ui.selectable_value(&mut self.lab_tool, LabTool::Select, "kijelöl");
                    ui.selectable_value(&mut self.lab_tool, LabTool::AddPoint, "pontot vesz fel");
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let changed = properties_panel(
                        ui,
                        &mut self.lab_design,
                        &self.lab_lib,
                        &mut self.lab_sel,
                        &mut self.lab_node,
                        &mut self.lab_history,
                        &mut self.lab_gesture,
                        &mut self.status,
                    );
                    if changed {
                        self.lab_rev += 1;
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

    #[test]
    fn every_view_draws_for_every_selection() {
        let lib = Library::default_set();
        let empty = Design {
            name: String::new(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![],
        };
        for design in [barbed_link_steel(), empty] {
            let ctx = egui::Context::default();
            for view in [View::Top, View::Front, View::Side] {
                for sel in 0..=design.parts.len() + 1 {
                    for node in [None, Some(0), Some(99)] {
                        let _ = ctx.run(egui::RawInput::default(), |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(400.0, 300.0), Sense::hover());
                                let (centre, extent) = view_bounds(&design, view);
                                let map = PlaneMap::new(rect, &LabViewState::default(), centre, extent);
                                assert!(map.scale.is_finite() && map.scale > 0.0);
                                paint_plane(&ui.painter_at(rect), rect, view, &map, &design, &lib, sel, node);
                            });
                        });
                    }
                }
            }
        }
    }

    #[test]
    fn view_scale_is_finite_for_tiny_and_huge_panes() {
        for (w, h) in [(0.0, 0.0), (1.0, 1.0), (1e6, 1e6), (5.0, 1e6)] {
            for zoom in [0.0f32, 1e-9, 1.0, 1e9] {
                let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
                let st = LabViewState {
                    zoom,
                    pan: Vec2::new(10.0, -10.0),
                };
                let m = PlaneMap::new(rect, &st, (3.0, 4.0), 20.0);
                assert!(m.scale.is_finite() && m.scale > 0.0, "{w}x{h} zoom {zoom}: {}", m.scale);
                assert!(m.origin.x.is_finite() && m.origin.y.is_finite());
            }
        }
    }

    #[test]
    fn screen_and_mm_round_trip() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(400.0, 300.0));
        for zoom in [0.5f32, 1.0, 3.0] {
            let m = PlaneMap::new(
                rect,
                &LabViewState {
                    zoom,
                    pan: Vec2::new(12.0, -7.0),
                },
                (3.0, 4.0),
                20.0,
            );
            for uv in [(0.0, 0.0), (7.0, -2.0), (-15.5, 30.25)] {
                let back = m.to_mm(m.to_screen(uv));
                assert!(
                    (back.0 - uv.0).abs() < 1e-3 && (back.1 - uv.1).abs() < 1e-3,
                    "{uv:?} -> {back:?}"
                );
            }
        }
        // The middle of the fitted design lands in the middle of the pane (no pan).
        let m = PlaneMap::new(rect, &LabViewState::default(), (3.0, 4.0), 20.0);
        let mid = m.to_screen((3.0, 4.0));
        assert!((mid.x - rect.center().x).abs() < 1e-3 && (mid.y - rect.center().y).abs() < 1e-3);
    }

    #[test]
    fn view_bounds_cover_the_design() {
        let d = barbed_link_steel();
        for view in [View::Top, View::Front, View::Side] {
            let (c, extent) = view_bounds(&d, view);
            assert!(extent >= 5.0 && c.0.is_finite() && c.1.is_finite());
            for part in &d.parts {
                for p in part.centre_line() {
                    let (u, v) = view.project(part.place.apply(p));
                    assert!(
                        (u - c.0).abs() <= extent + 1e-9 && (v - c.1).abs() <= extent + 1e-9,
                        "{view:?} {u} {v}"
                    );
                }
            }
        }
        let empty = Design {
            name: String::new(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![],
        };
        assert_eq!(view_bounds(&empty, View::Front), ((0.0, 0.0), 10.0));
    }

    fn rod_nodes(d: &Design) -> Vec<[f64; 3]> {
        match &d.parts[0].kind {
            PartKind::Wire(w) => w.nodes.iter().map(|n| n.p).collect(),
            _ => panic!("part 0 is not a wire"),
        }
    }

    #[test]
    fn a_held_pointer_does_not_make_the_dragged_point_run_away() {
        let mut d = barbed_link_steel();
        let mut h = History::default();
        let session = DragSession::start(&d, &mut h, 0, 1, View::Front);
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(400.0, 300.0));
        let st = LabViewState::default();
        // The pointer sits near the right edge of the pane and is held still for several frames.
        let pointer = Pos2::new(rect.right() - 10.0, rect.center().y);
        let mut seen = Vec::new();
        for _ in 0..8 {
            drag_step(&mut d, &session, rect, &st, pointer);
            seen.push(rod_nodes(&d)[1]);
        }
        assert!(
            seen.windows(2).all(|w| w[0] == w[1]),
            "the point moved on its own: {seen:?}"
        );
        // And where the pointer is, the point is.
        let (centre, extent) = view_bounds(&barbed_link_steel(), View::Front);
        let uv = PlaneMap::new(rect, &st, centre, extent).to_mm(pointer);
        assert!(
            (seen[0][0] - uv.0).abs() < 1e-3 && (seen[0][1] - uv.1).abs() < 1e-3,
            "{:?} vs {uv:?}",
            seen[0]
        );
    }

    #[test]
    fn drag_records_one_undo_step() {
        let mut d = barbed_link_steel();
        let original = d.clone();
        let mut h = History::default();
        let session = DragSession::start(&d, &mut h, 0, 1, View::Front);
        for uv in [(1.0, 1.0), (2.0, 2.0), (3.0, 3.0)] {
            session.to(&mut d, uv);
        }
        assert_eq!(rod_nodes(&d)[1], [3.0, 3.0, 0.0]);
        assert_eq!(h.undo(&d).unwrap(), original);
        assert!(!h.can_undo(), "one drag is one undo step");
    }

    #[test]
    fn add_point_appends_or_inserts() {
        let mut d = barbed_link_steel();
        let mut h = History::default();
        // Near the middle of the rod: the point goes into that segment, its depth following it.
        assert_eq!(add_point_at(&mut d, &mut h, 0, View::Front, (11.0, 0.2), 1.0), Some(1));
        let n = rod_nodes(&d);
        assert_eq!(n.len(), 3);
        assert!((n[1][0] - 11.0).abs() < 1e-9 && (n[1][1] - 0.2).abs() < 1e-9 && n[1][2].abs() < 1e-9);
        // Far from the wire: a point is added at the end, in the end point's depth.
        assert_eq!(add_point_at(&mut d, &mut h, 0, View::Front, (50.0, 40.0), 1.0), Some(3));
        let n = rod_nodes(&d);
        assert_eq!((n.len(), n[3]), (4, [50.0, 40.0, 0.0]));
        // A coil has no points: nothing changes and nothing is recorded.
        let before = d.clone();
        let mut other = History::default();
        assert_eq!(add_point_at(&mut d, &mut other, 1, View::Front, (0.0, 0.0), 1.0), None);
        assert_eq!(d, before);
        assert!(!other.can_undo());
        // Each of the two points was one undo step.
        assert!(h.undo(&d).is_some() && h.undo(&d).is_some() && h.undo(&d).is_none());
    }

    #[test]
    fn delete_refused_at_two_points_sets_a_message() {
        let mut d = barbed_link_steel();
        let before = d.clone();
        let mut h = History::default();
        assert!(!delete_picked_node(&mut d, &mut h, 0, 0).unwrap_err().is_empty());
        assert_eq!(d, before);
        assert!(!h.can_undo());
        assert!(
            delete_picked_node(&mut d, &mut h, 1, 0).is_err(),
            "a coil has no point to delete"
        );
        assert!(delete_picked_node(&mut d, &mut h, 0, 9).is_err());
        add_point_at(&mut d, &mut History::default(), 0, View::Front, (11.0, 0.0), 1.0);
        let mut h2 = History::default();
        assert!(delete_picked_node(&mut d, &mut h2, 0, 1).is_ok());
        assert_eq!(rod_nodes(&d).len(), 2);
        assert!(h2.can_undo());
    }

    fn valid(d: &Design, sel: usize, node: Option<usize>) -> bool {
        if d.parts.is_empty() {
            return sel == 0 && node.is_none();
        }
        sel < d.parts.len()
            && match (&d.parts[sel].kind, node) {
                (_, None) => true,
                (PartKind::Wire(w), Some(n)) => n < w.nodes.len(),
                _ => false,
            }
    }

    #[test]
    fn undo_after_a_part_removed_keeps_the_selection_valid() {
        let mut d = barbed_link_steel();
        let mut h = History::default();
        h.record(&d);
        beads_core::lab::edit::remove_part(&mut d, 0);
        // Part 0 is now a coil: it has no points to be picked.
        assert_eq!(keep_selection_valid(&d, 0, Some(1)), (0, None));
        let (s, n) = do_undo(&mut d, &mut h, 0, None).unwrap();
        assert_eq!(d.parts.len(), 3);
        assert!(valid(&d, s, n));
        let (s, n) = do_redo(&mut d, &mut h, 2, Some(7)).unwrap();
        assert_eq!(d.parts.len(), 2);
        assert!(valid(&d, s, n), "{s} {n:?}");
        assert!(do_redo(&mut d, &mut h, s, n).is_none() && do_undo(&mut d, &mut History::default(), 0, None).is_none());
        let empty = Design {
            name: String::new(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![],
        };
        assert_eq!(keep_selection_valid(&empty, 5, Some(3)), (0, None));
    }

    #[test]
    fn clicking_selects_the_part_then_its_point() {
        let d = barbed_link_steel();
        // The rod's first point is at (4, 0): a click there picks the rod and that point.
        assert_eq!(click_select(&d, 1, View::Front, (4.0, 0.0), 0.6), (0, Some(0)));
        assert_eq!(click_select(&d, 0, View::Front, (4.0, 0.0), 0.6), (0, Some(0)));
        // Empty paper keeps the part and drops the point.
        assert_eq!(click_select(&d, 0, View::Front, (80.0, 80.0), 0.6), (0, None));
        // A coil's own wire picks the coil, which has no points.
        let coil = &d.parts[1];
        let line = coil.centre_line();
        let (u, v) = View::Front.project(coil.place.apply(line[line.len() / 2]));
        assert_eq!(click_select(&d, 0, View::Front, (u, v), 0.1), (1, None));
    }

    #[test]
    fn grid_step_keeps_lines_apart() {
        for scale in [0.01f32, 0.5, 1.0, 4.0, 40.0, 1000.0] {
            let step = grid_step(scale);
            assert!(
                step > 0.0 && (step * scale as f64 >= 14.0 || step >= 1000.0),
                "scale {scale} step {step}"
            );
        }
    }
}
