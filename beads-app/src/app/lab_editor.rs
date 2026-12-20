//! The Wire Lab editor: four views of the design (top, front, side and a turnable 3D one).
//!
//! The flat views each fit the whole design in their pane and can be zoomed (wheel) and moved
//! (right or middle button, or Shift and drag). Everything that has a rule to it (what is under the
//! pointer, how a point moves) is in `beads_core::lab`; this file draws and passes the mouse on.

use super::*;
use beads_core::lab::design::{Design, PartKind};
use beads_core::lab::library::Library;
use beads_core::lab::scene::design_scene;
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

impl BeadApp {
    /// The editor: the four views, with the parts' list beside them.
    pub(super) fn lab_editor(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        let panel_w = 340.0_f32;
        let views_w = (avail.x - panel_w - 16.0).max(200.0);
        self.lab_sel = self.lab_sel.min(self.lab_design.parts.len().saturating_sub(1));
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
                    plane_input(ui, &resp, rect, &mut self.lab_views[i]);
                    let (centre, extent) = view_bounds(&self.lab_design, view);
                    let map = PlaneMap::new(rect, &self.lab_views[i], centre, extent);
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
                ui.label(RichText::new("Alkatrészek").strong());
                for (i, p) in self.lab_design.parts.iter().enumerate() {
                    ui.selectable_value(&mut self.lab_sel, i, &p.name);
                }
                if self.lab_design.parts.is_empty() {
                    ui.label(RichText::new("(a terv üres)").weak());
                }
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
            parts: vec![],
        };
        assert_eq!(view_bounds(&empty, View::Front), ((0.0, 0.0), 10.0));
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
