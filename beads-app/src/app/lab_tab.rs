//! The Wire Lab tab (preview): a design taken apart, part by part. Each part shows its wire
//! straightened with the marks in mm, and beside it the finished part with the same numbers.
//! This is the Szétbontás mode of the Wire Lab tab; the designer's own note is shown here but never
//! written by the program (it is written in the editor's panel).

use super::*;
use beads_core::lab::card::{card, ruler_ticks, Card, WireEnd};
use beads_core::lab::design::{Design, Mark, MarkKind};
use beads_core::lab::history::History;
use beads_core::lab::library::Library;
use beads_core::lab::scene::scene_from;

const INK: Color32 = Color32::from_rgb(29, 27, 24);
const WIRE: Color32 = Color32::from_rgb(181, 101, 29);
const RED: Color32 = Color32::from_rgb(192, 57, 43);
const BLUE: Color32 = Color32::from_rgb(45, 106, 159);
const GREEN: Color32 = Color32::from_rgb(91, 138, 60);

/// A length in mm with one decimal and a decimal comma.
fn mm(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn mark_colour(kind: &MarkKind) -> Color32 {
    match kind {
        MarkKind::Bend { .. } => RED,
        MarkKind::Eye { .. } | MarkKind::Spiral { .. } | MarkKind::Coil { .. } => BLUE,
        MarkKind::Tail => GREEN,
    }
}

fn mark_name(kind: &MarkKind) -> &'static str {
    match kind {
        MarkKind::Bend { .. } => "Hajlítás",
        MarkKind::Eye { .. } => "Hurok",
        MarkKind::Spiral { .. } => "Spirál",
        MarkKind::Coil { .. } => "Tekercs",
        MarkKind::Tail => "Tüske",
    }
}

/// The numbers of a mark, as data (no instructions).
fn mark_data(m: &Mark) -> String {
    match m.kind {
        MarkKind::Bend {
            angle_deg,
            roll_deg,
            radius,
        } => {
            format!("szög {angle_deg:.0}°, forgás {roll_deg:.0}°, sugár {}", mm(radius))
        }
        MarkKind::Eye { outer_d } => format!("külső Ø {}", mm(outer_d)),
        MarkKind::Spiral { outer_d, turns } => format!("külső Ø {}, {turns} menet", mm(outer_d)),
        MarkKind::Coil { turns } => format!("{turns} menet"),
        MarkKind::Tail => String::new(),
    }
}

/// A numbered disc.
fn disc(painter: &egui::Painter, at: Pos2, n: usize, colour: Color32) {
    painter.circle_filled(at, 10.0, colour);
    painter.text(
        at,
        egui::Align2::CENTER_CENTER,
        n.to_string(),
        egui::FontId::proportional(12.0),
        Color32::WHITE,
    );
}

/// The straightened wire: a line with a ruler in mm from the wire's end, the marks above it
/// numbered and their places below, and the hold (the wire left to hold it, trimmed at the end)
/// shaded at both ends.
fn paint_strip(painter: &egui::Painter, area: Rect, c: &Card) {
    painter.rect_filled(area, 6.0, Color32::WHITE);
    let font = |s: f32| egui::FontId::proportional(s);
    let Some(cut) = c.cut_mm.filter(|v| *v > 0.0) else {
        painter.text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            "Nincs drót ennél az alkatrésznél",
            font(13.0),
            INK,
        );
        return;
    };
    let pad = 28.0;
    let x0 = area.left() + pad;
    let k = ((area.width() - 2.0 * pad) as f64 / cut) as f32; // pixels to the mm
    let x = |mm: f64| x0 + mm as f32 * k;
    let y = area.center().y;
    painter.text(
        Pos2::new(area.left() + 10.0, area.top() + 14.0),
        egui::Align2::LEFT_CENTER,
        format!("Kiegyenesítve: {} mm (a ráhagyással együtt)", mm(cut)),
        font(12.0),
        INK,
    );
    // The hold at each end.
    let hold = Color32::from_rgba_unmultiplied(192, 57, 43, 40);
    for (a, b) in [(0.0, c.hold_mm), (cut - c.hold_mm, cut)] {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x(a), y - 16.0), Pos2::new(x(b), y + 16.0)),
            0.0,
            hold,
        );
    }
    painter.line_segment([Pos2::new(x(0.0), y), Pos2::new(x(cut), y)], Stroke::new(8.0_f32, WIRE));
    // The ruler.
    let ry = y + 30.0;
    painter.line_segment(
        [Pos2::new(x(0.0), ry), Pos2::new(x(cut), ry)],
        Stroke::new(1.0_f32, INK),
    );
    for t in ruler_ticks(cut) {
        if k < 3.0 && !t.major {
            continue;
        }
        let h = if t.major { 9.0 } else { 5.0 };
        painter.line_segment(
            [Pos2::new(x(t.mm), ry), Pos2::new(x(t.mm), ry + h)],
            Stroke::new(1.0_f32, INK),
        );
        if t.major {
            painter.text(
                Pos2::new(x(t.mm), ry + 20.0),
                egui::Align2::CENTER_CENTER,
                format!("{:.0}", t.mm),
                font(10.0),
                INK,
            );
        }
    }
    painter.text(
        Pos2::new(x(cut) + 4.0, ry),
        egui::Align2::LEFT_CENTER,
        "mm",
        font(10.0),
        INK,
    );
    // The marks: a bar for a stretch, a numbered disc, and where it is.
    for m in &c.marks {
        let col = mark_colour(&m.kind);
        let mid = (m.s + m.s_end) / 2.0;
        if m.s_end - m.s > 0.05 {
            let bar = Rect::from_min_max(Pos2::new(x(m.s), y - 14.0), Pos2::new(x(m.s_end), y - 8.0));
            painter.rect_filled(
                bar,
                0.0,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110),
            );
        }
        painter.line_segment(
            [Pos2::new(x(mid), y - 24.0), Pos2::new(x(mid), ry)],
            Stroke::new(1.0_f32, col),
        );
        disc(painter, Pos2::new(x(mid), y - 36.0), m.n, col);
        let place = if m.s_end - m.s > 0.05 {
            format!("{}–{}", mm(m.s), mm(m.s_end))
        } else {
            mm(m.s)
        };
        painter.text(
            Pos2::new(x(mid), ry + 38.0),
            egui::Align2::CENTER_CENTER,
            place,
            font(11.0),
            col,
        );
    }
}

/// Reads a saved design into `design`, forgetting what could be undone (it was about another
/// design). Text that is not a Wire Lab design changes nothing and returns false.
pub(super) fn apply_lab_text(design: &mut Design, history: &mut History, text: &str, lib: &Library) -> bool {
    if !text.contains("[Lab]") {
        return false;
    }
    *design = Design::read(text, lib);
    history.clear();
    true
}

/// Whether the program-wide keys (Ctrl+Z undoing the necklace design, Ctrl+S saving it, Ctrl+O...) are
/// live on a tab. Not on Wire Lab: it handles its own Ctrl+Z, Ctrl+Y and Delete.
pub(super) fn global_shortcuts_active(tab: Tab) -> bool {
    tab != Tab::WireLab
}

/// What a card was made for: how many changes the design has had, the part, and the wire end.
pub(super) type CardKey = (u64, usize, WireEnd);

/// The card for `key`, made (by `make`) only when `key` differs from the last one asked for.
pub(super) fn cached_card(cache: &mut Option<(CardKey, Card)>, key: CardKey, make: impl FnOnce() -> Card) -> &Card {
    if cache.as_ref().map(|c| c.0) != Some(key) {
        *cache = Some((key, make()));
    }
    &cache.as_ref().expect("a card was just made").1
}

impl BeadApp {
    /// Opens a saved design.
    pub(super) fn open_lab(&mut self, path: &Path) {
        let text = match platform::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("Could not open {}: {e}", path.display());
                return;
            }
        };
        self.status = if apply_lab_text(&mut self.lab_design, &mut self.lab_history, &text, &self.lab_lib) {
            self.lab_sel = 0;
            self.lab_rev += 1;
            self.tab = Tab::WireLab;
            format!("Opened {}", path.display())
        } else {
            format!("{} isn't a Wire Lab design.", path.display())
        };
    }

    fn lab_save_as(&mut self) {
        let dir = self.bookmarks_dir(true);
        let Some(path) = platform::save_file("WireLab.txt", Filter("Wire Lab design", &["txt"]), dir.as_deref()) else {
            return;
        };
        self.status = match platform::write(&path, self.lab_design.write()) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        };
    }

    /// Keeps the design in its file between runs (not while the pointer is down, so not mid-drag).
    fn save_lab_autosave(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let text = self.lab_design.write();
        if text == self.lab_saved {
            return;
        }
        if let Some(dir) = self.lab_path.parent() {
            let _ = platform::create_dir_all(dir);
        }
        if let Err(e) = platform::write(&self.lab_path, &text) {
            self.status = format!("Could not save {}: {e}", self.lab_path.display());
        }
        self.lab_saved = text;
    }

    pub(super) fn lab_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let (mut open, mut save_as) = (false, false);
        ui.horizontal(|ui| {
            open |= ui.add(colour_button("Open…", FILE_TAN)).clicked();
            save_as |= ui.add(colour_button("Save As…", FILE_TAN)).clicked();
            ui.separator();
            if ui
                .add_enabled(self.lab_history.can_undo(), egui::Button::new("Vissza"))
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                self.lab_undo();
            }
            if ui
                .add_enabled(self.lab_history.can_redo(), egui::Button::new("Újra"))
                .on_hover_text("Ctrl+Y")
                .clicked()
            {
                self.lab_redo();
            }
            ui.separator();
            ui.selectable_value(&mut self.lab_mode, lab_editor::LabMode::Edit, "Szerkesztő");
            ui.selectable_value(&mut self.lab_mode, lab_editor::LabMode::Decompose, "Szétbontás");
            ui.selectable_value(&mut self.lab_mode, lab_editor::LabMode::Assemble, "Összeszerelés");
            ui.label(RichText::new("A terv magától mentődik (LabDesign.txt).").small());
        });
        if open {
            let dir = self.bookmarks_dir(false);
            if let Some(path) = platform::pick_file(
                &ctx,
                Pick::LabDesign,
                Filter("Wire Lab design", &["txt"]),
                dir.as_deref(),
            ) {
                self.open_lab(&path);
            }
        }
        if save_as {
            self.lab_save_as();
        }
        self.save_lab_autosave(&ctx);
        match self.lab_mode {
            lab_editor::LabMode::Edit => {
                self.lab_editor(ui);
                return;
            }
            lab_editor::LabMode::Assemble => {
                self.lab_assembly(ui);
                return;
            }
            lab_editor::LabMode::Decompose => {}
        }
        let key = (self.lab_rev, self.lab_sel, self.lab_end);
        let c = cached_card(&mut self.lab_card, key, || {
            card(&self.lab_design, &self.lab_lib, key.1, key.2)
        })
        .clone();
        let full = ui.available_size();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(250.0);
                ui.set_max_height(full.y);
                ui.label(RichText::new("Wire Lab (előnézet)").strong().size(16.0));
                ui.label(
                    RichText::new(
                        "Egy terv alkatrészekre bontva: mindegyiknél a kiegyenesített drót mm-ben, mellette a kész alkatrész, \
                         ugyanazokkal a számokkal. A Szerkesztő módban megrajzolt terv alkatrészei jelennek meg itt.",
                    )
                    .small(),
                );
                ui.separator();
                ui.label(RichText::new(&self.lab_design.name).strong());
                for (i, p) in self.lab_design.parts.iter().enumerate() {
                    ui.selectable_value(&mut self.lab_sel, i, &p.name);
                }
                ui.separator();
                ui.label("A mm-eket mérd a drót:");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.lab_end, WireEnd::Start, "elejétől");
                    ui.selectable_value(&mut self.lab_end, WireEnd::End, "végétől");
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.label(RichText::new(&c.name).strong().size(16.0));
                let info = match (c.wire_d, c.length_mm, c.cut_mm) {
                    (Some(d), Some(len), Some(cut)) => format!(
                        "{} · Ø{} mm · a drót {} mm · vágd: {} mm (ráhagyás {} mm mindkét végén)",
                        c.material_name,
                        mm(d),
                        mm(len),
                        mm(cut),
                        mm(c.hold_mm)
                    ),
                    _ => "Gyöngy: nincs vágandó drót.".to_string(),
                };
                ui.label(info);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Reset View").clicked() {
                        self.lab_view = View3d { yaw: 0.5, pitch: -0.6 };
                        self.lab_zoom = Zoom3d::FIT;
                    }
                    zoom_row(ui, &mut self.lab_zoom);
                });
                let height = 300.0;
                let scene = scene_from(c.tubes.clone(), c.beads.clone());
                ui.columns(2, |cols| {
                    // The straightened wire.
                    let (rect, _) = cols[0].allocate_exact_size(Vec2::new(cols[0].available_width(), height), Sense::hover());
                    paint_strip(&cols[0].painter_at(rect), rect, &c);
                    // The finished part, turned by dragging, with the same numbers on it.
                    let (resp, painter) = cols[1].allocate_painter(Vec2::new(cols[1].available_width(), height), Sense::drag());
                    painter.rect_filled(resp.rect, 6.0, Color32::WHITE);
                    let panned = self.lab_zoom.handle(&cols[1], &resp);
                    if resp.dragged() && !panned {
                        let d = resp.drag_delta();
                        self.lab_view.yaw = (self.lab_view.yaw + d.x as f64 * 0.01) % TAU;
                        self.lab_view.pitch = (self.lab_view.pitch + d.y as f64 * 0.01).clamp(-1.5, 1.5);
                    }
                    paint_scene(&painter, resp.rect, &scene, self.lab_view, None, self.lab_zoom);
                    // The marks' places, through the same scale as the picture.
                    let area = resp.rect;
                    let scale =
                        (area.width().min(area.height()) as f64 - 20.0).max(10.0) / (2.0 * scene.radius()) * self.lab_zoom.k as f64;
                    let centre = area.center() + self.lab_zoom.pan;
                    let clipped = painter.with_clip_rect(area);
                    for (n, p) in &c.marker_points {
                        let (px, py) = scene.project(self.lab_view, *p);
                        let at = Pos2::new(centre.x + (px * scale) as f32, centre.y + (py * scale) as f32);
                        let kind = c.marks.iter().find(|m| m.n == *n).map(|m| mark_colour(&m.kind)).unwrap_or(INK);
                        disc(&clipped, at, *n, kind);
                    }
                });
                ui.add_space(6.0);
                if c.marks.is_empty() {
                    ui.label("Ennél az alkatrésznél nincs jelölt pont.");
                } else {
                    egui::Grid::new("lab_marks").striped(true).show(ui, |ui| {
                        ui.label(RichText::new("#").strong());
                        ui.label(RichText::new("Hol (mm)").strong());
                        ui.label(RichText::new("Mi").strong());
                        ui.label(RichText::new("Adat").strong());
                        ui.end_row();
                        for m in &c.marks {
                            ui.label(m.n.to_string());
                            ui.label(if m.s_end - m.s > 0.05 { format!("{}–{}", mm(m.s), mm(m.s_end)) } else { mm(m.s) });
                            ui.label(mark_name(&m.kind));
                            ui.label(mark_data(m));
                            ui.end_row();
                        }
                    });
                }
                ui.add_space(6.0);
                if !c.marks.is_empty() {
                    ui.label(
                        RichText::new(
                            "Forgás: az előző hajlítás síkjától számítva, a drót mentén nézve; a jobbkéz-szabály szerint \
                             pozitív (a hüvelykujj a drót haladási irányába mutat, az ujjak a pozitív forgás felé).",
                        )
                        .small(),
                    );
                }
                ui.label(RichText::new("A te leírásod ehhez az alkatrészhez:").small());
                if c.note.is_empty() {
                    ui.label(RichText::new("(üres; Szerkesztő módban a jobb oldali panelen írhatod meg)").weak());
                } else {
                    ui.label(&c.note);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beads_core::lab::design::{Design, Part, PartKind, Placement, WirePart};
    use beads_core::lab::history::History;
    use beads_core::lab::library::Library;
    use beads_core::lab::samples::barbed_link_steel;

    #[test]
    fn the_global_shortcuts_are_off_on_the_lab_tab() {
        // The lab handles Ctrl+Z, Ctrl+Y and Delete itself; the program-wide table (which undoes the
        // necklace design, saves it, opens one...) must leave them alone there.
        assert!(!global_shortcuts_active(Tab::WireLab));
        for (tab, _) in TABS {
            if tab != Tab::WireLab {
                assert!(global_shortcuts_active(tab));
            }
        }
    }

    #[test]
    fn the_card_is_recomputed_only_when_the_design_changes() {
        let (lib, design) = (Library::default_set(), barbed_link_steel());
        let mut cache = None;
        let made = std::cell::Cell::new(0);
        let get = |cache: &mut Option<(CardKey, Card)>, key: CardKey| {
            let name = cached_card(cache, key, || {
                made.set(made.get() + 1);
                card(&design, &lib, key.1, key.2)
            })
            .name
            .clone();
            name
        };
        assert_eq!(get(&mut cache, (1, 0, WireEnd::Start)), "Rúd");
        assert_eq!(get(&mut cache, (1, 0, WireEnd::Start)), "Rúd");
        assert_eq!(get(&mut cache, (1, 0, WireEnd::Start)), "Rúd");
        assert_eq!(made.get(), 1, "the same design, part and end: no new card");
        assert_eq!(get(&mut cache, (2, 0, WireEnd::Start)), "Rúd");
        assert_eq!(get(&mut cache, (2, 1, WireEnd::Start)), "Tüske-tekercs 1");
        assert_eq!(get(&mut cache, (2, 1, WireEnd::End)), "Tüske-tekercs 1");
        assert_eq!(made.get(), 4, "a changed design, part or wire end makes a new card");
    }

    #[test]
    fn opening_a_file_replaces_the_design_and_clears_history() {
        let lib = Library::default_set();
        let mut design = barbed_link_steel();
        let mut history = History::default();
        history.record(&design);
        assert!(history.can_undo());
        let other = Design {
            name: "Másik".into(),
            hold_mm: 2.0,
            steps: vec![],
            parts: vec![],
        };
        assert!(apply_lab_text(&mut design, &mut history, &other.write(), &lib));
        assert_eq!(design, other);
        assert!(!history.can_undo() && !history.can_redo());
        // Something that is not a design leaves the design and its history as they were.
        let before = design.clone();
        history.record(&design);
        assert!(!apply_lab_text(&mut design, &mut history, "ez nem terv", &lib));
        assert!(!apply_lab_text(&mut design, &mut history, "", &lib));
        assert_eq!(design, before);
        assert!(history.can_undo());
    }

    /// Draws a part's card (the straightened wire, the finished part and the numbers on it) into
    /// a headless egui, as the tab does.
    fn draw(c: &Card) {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(400.0, 300.0), Sense::hover());
                paint_strip(&ui.painter_at(rect), rect, c);
                let scene = scene_from(c.tubes.clone(), c.beads.clone());
                paint_scene(
                    &ui.painter_at(rect),
                    rect,
                    &scene,
                    View3d { yaw: 0.5, pitch: -0.6 },
                    None,
                    Zoom3d::FIT,
                );
                for (n, p) in &c.marker_points {
                    let (x, y) = scene.project(View3d { yaw: 0.5, pitch: -0.6 }, *p);
                    assert!(x.is_finite() && y.is_finite(), "mark {n}");
                }
            });
        });
    }

    #[test]
    fn every_part_of_the_sample_draws_from_both_ends() {
        let (lib, d) = (Library::default_set(), barbed_link_steel());
        for i in 0..d.parts.len() {
            for end in [WireEnd::Start, WireEnd::End] {
                let c = card(&d, &lib, i, end);
                assert!(scene_from(c.tubes.clone(), c.beads.clone()).radius().is_finite());
                draw(&c);
            }
        }
    }

    #[test]
    fn empty_and_odd_cards_draw_without_panicking() {
        let lib = Library::default_set();
        let empty = Design {
            name: "T".into(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![Part {
                name: "Üres".into(),
                kind: PartKind::Wire(WirePart::new(1.0, 0, &[])),
                note: String::new(),
                place: Placement::default(),
            }],
        };
        for i in [0, 5] {
            draw(&card(&empty, &lib, i, WireEnd::Start));
        }
    }
}
