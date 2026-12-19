//! The Chain Links tab: design a chain link made of a looped wire rod and
//! the barbs wound round its shaft, and see it as a chain, a watch strap or
//! layered chains on one clasp.

use super::*;
use beads_core::layers::{Layer, LayerKind, Layered, MAX_LAYERS};
use beads_core::linkchain::{LinkChain, LinkType, MAX_BARBS};
use beads_core::strap::{Strap, MAX_COLUMNS};
use beads_core::wire::{Metal, GAUGE_CHOICES};

/// How the chain is first turned: from above, a little to one side.
pub(super) const LINKS_VIEW: View3d = View3d { yaw: 0.35, pitch: -1.0 };

/// What is being made on the tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LinksMode {
    #[default]
    Chain,
    Strap,
    Layers,
}

fn metal_box(ui: &mut egui::Ui, id: &str, m: &mut Metal) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(m.label())
        .width(150.0)
        .show_ui(ui, |ui| {
            for x in Metal::ALL {
                ui.selectable_value(m, x, x.label());
            }
        });
}

fn gauge_box(ui: &mut egui::Ui, id: &str, g: &mut u32, lo: u32, hi: u32) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(format!("{g} ga"))
        .width(70.0)
        .show_ui(ui, |ui| {
            for x in GAUGE_CHOICES.into_iter().filter(|x| (lo..=hi).contains(x)) {
                ui.selectable_value(g, x, format!("{x} ga"));
            }
        });
}

/// The rod and barb settings, shared by the chain, the strap and every layer.
/// `idp` keeps the boxes of several links apart.
fn link_controls(ui: &mut egui::Ui, l: &mut LinkType, idp: &str) {
    ui.label(RichText::new("The rod").strong());
    ui.horizontal(|ui| {
        gauge_box(ui, &format!("{idp}link_gauge"), &mut l.gauge, 14, 24);
        metal_box(ui, &format!("{idp}link_metal"), &mut l.metal);
    });
    ui.add(egui::Slider::new(&mut l.rod_mm, 6.0..=80.0).text("Length (mm)"))
        .on_hover_text(
            "From the outside of one eye to the outside of the other. Links hook into each other eye to eye.",
        );
    ui.add(egui::Slider::new(&mut l.eye_mm, 3.0..=12.0).text("Eye (mm)"));
    ui.separator();
    ui.label(RichText::new("The barbs").strong());
    ui.add(egui::Slider::new(&mut l.barbs, 0..=MAX_BARBS).text("Barb coils on the rod"))
        .on_hover_text("Each is a short piece of wire wound round the shaft, its two ends standing out.");
    ui.horizontal(|ui| {
        gauge_box(ui, &format!("{idp}barb_gauge"), &mut l.barb_gauge, 18, 28);
        metal_box(ui, &format!("{idp}barb_metal"), &mut l.barb_metal);
    });
    ui.add(egui::Slider::new(&mut l.barb_mm, 1.5..=15.0).text("Barb length (mm)"))
        .on_hover_text("How far each end sticks out from the coil.");
    ui.add(
        egui::Slider::new(&mut l.barb_wraps, 1.0..=6.0)
            .step_by(0.5)
            .text("Turns in a coil"),
    )
    .on_hover_text("A half turn more puts the two ends on opposite sides.");
    l.clamp();
}

impl BeadApp {
    pub(super) fn links_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut copy_text = false;
        let (mut show_me, mut save_image, mut print, mut save_as, mut open) = (false, false, false, false, false);
        let full = ui.available_size();
        let mode = self.links_mode;
        let report = match mode {
            LinksMode::Chain => self.links.report(),
            LinksMode::Strap => self.strap.report(),
            LinksMode::Layers => self.layered.report(),
        };
        let mut text = report.text();
        let mut pdf_lines = report.summary.clone();
        pdf_lines.push(String::new());
        pdf_lines.extend(report.items.iter().map(|(c, n)| format!("{c:>3}  {n}")));
        pdf_lines.push(String::new());
        pdf_lines.extend(report.cut_list.iter().cloned());
        if !self.inventory.is_empty() {
            let costs = self.inventory.cost(&report.items);
            let cur = &self.settings.currency;
            let total: f64 = costs.iter().map(|l| l.cost()).sum();
            text += &format!("\nCost: {cur}{total:.2}\n");
            pdf_lines.push(format!("Cost: {cur}{total:.2}"));
            for l in costs.iter().filter(|l| l.to_buy > 0) {
                text += &format!("  Buy {} x {}\n", l.to_buy, inventory::base_name(&l.name));
                pdf_lines.push(format!("Buy {} x {}", l.to_buy, inventory::base_name(&l.name)));
            }
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(330.0);
                ui.set_max_height(full.y);
                egui::ScrollArea::vertical()
                    .id_salt("links_left")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Chain links").strong().size(16.0));
                        ui.label(
                            RichText::new(
                                "A rod of wire with an eye at each end, and short pieces of wire wound round its \
                                 shaft with their ends standing out like barbs. Links hook into each other eye to eye.",
                            )
                            .small(),
                        );
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.links_mode, LinksMode::Chain, "Chain");
                            ui.selectable_value(&mut self.links_mode, LinksMode::Strap, "Watch strap");
                            ui.selectable_value(&mut self.links_mode, LinksMode::Layers, "Layers");
                        });
                        match mode {
                            LinksMode::Chain => {
                                ui.add(egui::Slider::new(&mut self.links.length_in, 1.0..=40.0).text("Length (in)"));
                                ui.separator();
                                link_controls(ui, &mut self.links.link, "");
                                if ui.button("Back to the usual settings").clicked() {
                                    self.links = LinkChain::default();
                                }
                            }
                            LinksMode::Strap => {
                                let st = &mut self.strap;
                                ui.add(egui::Slider::new(&mut st.width_mm, 10.0..=40.0).text("Lug width (mm)"))
                                    .on_hover_text("How wide the watch's lugs are: 20 or 22 mm for most smartwatches.");
                                ui.add(egui::Slider::new(&mut st.columns, 1..=MAX_COLUMNS).text("Chains side by side"));
                                ui.add(egui::Slider::new(&mut st.wrist_in, 5.0..=9.0).text("Wrist (in)"));
                                ui.add(egui::Slider::new(&mut st.watch_mm, 0.0..=60.0).text("Watch case (mm)"))
                                    .on_hover_text("The watch's length between its lugs; 0 for none.");
                                ui.horizontal(|ui| {
                                    ui.label("Jump rings:");
                                    gauge_box(ui, "strap_ring_gauge", &mut st.ring_gauge, 16, 24);
                                });
                                st.link.clamp();
                                st.clamp();
                                if st.too_narrow() {
                                    ui.colored_label(
                                        Color32::from_rgb(190, 60, 30),
                                        format!(
                                            "Too narrow for these links: the chains can't be closer, so it comes out \
                                             {:.0} mm wide. Use fewer chains, shorter barbs or a smaller eye.",
                                            st.width()
                                        ),
                                    );
                                } else if st.columns > 1 {
                                    ui.label(
                                        RichText::new(format!("The chains are {:.1} mm apart.", st.spacing_mm()))
                                            .small(),
                                    );
                                }
                                ui.separator();
                                link_controls(ui, &mut self.strap.link, "strap_");
                                if ui.button("Back to the usual settings").clicked() {
                                    self.strap = Strap::default();
                                }
                            }
                            LinksMode::Layers => {
                                let ly = &mut self.layered;
                                let mut kind = ly.kind;
                                ui.horizontal(|ui| {
                                    for k in LayerKind::ALL {
                                        ui.selectable_value(&mut kind, k, k.label());
                                    }
                                });
                                ly.set_kind(kind);
                                if ly.kind == LayerKind::Necklace {
                                    ui.add(
                                        egui::Slider::new(&mut ly.neck_mm, 60.0..=200.0).text("Clasp sides apart (mm)"),
                                    )
                                    .on_hover_text("How far apart the chains hang from, at the sides of the neck.");
                                }
                                ui.horizontal(|ui| {
                                    ui.label("Jump rings:");
                                    gauge_box(ui, "layers_ring_gauge", &mut ly.ring_gauge, 16, 24);
                                });
                                ui.horizontal(|ui| {
                                    if ui
                                        .add_enabled(ly.layers.len() < MAX_LAYERS, egui::Button::new("Add a layer"))
                                        .clicked()
                                    {
                                        let last = ly.layers.last().map_or(16.0, |l| l.length_in);
                                        let metal = ly.layers.last().map_or(Metal::Copper, |l| l.link.metal);
                                        ly.layers.push(Layer::new(last + 2.0, metal));
                                    }
                                    if ui
                                        .add_enabled(ly.layers.len() > 1, egui::Button::new("Remove the last"))
                                        .clicked()
                                    {
                                        ly.layers.pop();
                                    }
                                });
                                let (lo, hi) = if ly.kind == LayerKind::Necklace {
                                    (10.0, 40.0)
                                } else {
                                    (5.0, 12.0)
                                };
                                for (i, layer) in ly.layers.iter_mut().enumerate() {
                                    egui::CollapsingHeader::new(format!(
                                        "Layer {} - {:.1} in, {}",
                                        i + 1,
                                        layer.length_in,
                                        layer.link.metal.label()
                                    ))
                                    .id_salt(format!("layer_{i}"))
                                    .default_open(i == 0)
                                    .show(ui, |ui| {
                                        ui.add(egui::Slider::new(&mut layer.length_in, lo..=hi).text("Length (in)"));
                                        link_controls(ui, &mut layer.link, &format!("l{i}_"));
                                    });
                                }
                                ly.clamp();
                                if ui.button("Back to the usual settings").clicked() {
                                    let kind = ly.kind;
                                    *ly = Layered::default();
                                    ly.set_kind(kind);
                                }
                            }
                        }
                        ui.separator();
                        ui.add(
                            egui::TextEdit::multiline(&mut text.as_str())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(colour_button("Show Me How…", AUTO_GOLD))
                        .on_hover_text("Watch it being made, step by step")
                        .clicked()
                    {
                        show_me = true;
                    }
                    save_image |= ui.add(colour_button("Save Image", FILE_TAN)).clicked();
                    print |= ui
                        .button("Save PDF…")
                        .on_hover_text("A sheet to print: the picture, the materials and the cuts")
                        .clicked();
                    open |= ui.add(colour_button("Open…", FILE_TAN)).clicked();
                    save_as |= ui.add(colour_button("Save As…", FILE_TAN)).clicked();
                    if ui.button("Copy List to Clipboard").clicked() {
                        copy_text = true;
                        self.status = "List copied.".into();
                    }
                    if ui.button("Reset View").clicked() {
                        self.links_view = LINKS_VIEW;
                        self.links_zoom = Zoom3d::FIT;
                    }
                    zoom_row(ui, &mut self.links_zoom);
                    if mode == LinksMode::Strap {
                        ui.selectable_value(&mut self.links_worn, false, "Flat");
                        ui.selectable_value(&mut self.links_worn, true, "On the wrist");
                    }
                });
                ui.label(
                    RichText::new("Drag the picture to turn it round; the mouse wheel zooms, right-drag moves it.")
                        .small(),
                );
                let key = match mode {
                    LinksMode::Chain => format!("chain {:?}", self.links),
                    LinksMode::Strap => format!("strap {:?} {}", self.strap, self.links_worn),
                    LinksMode::Layers => format!("layers {:?}", self.layered),
                };
                if self.links_cache.as_ref().map(|c| &c.0) != Some(&key) {
                    let scene = match (mode, self.links_worn) {
                        (LinksMode::Chain, _) => self.links.scene(),
                        (LinksMode::Strap, false) => self.strap.flat_scene(),
                        (LinksMode::Strap, true) => self.strap.worn_scene(),
                        (LinksMode::Layers, _) => self.layered.scene(),
                    };
                    self.links_cache = Some((key, scene));
                }
                let size = Vec2::new(ui.available_width(), ui.available_height().max(200.0));
                let (resp, painter) = ui.allocate_painter(size, Sense::drag());
                painter.rect_filled(resp.rect, 6.0, Color32::WHITE);
                let panned = self.links_zoom.handle(ui, &resp);
                if resp.dragged() && !panned {
                    let d = resp.drag_delta();
                    self.links_view.yaw = (self.links_view.yaw + d.x as f64 * 0.01) % TAU;
                    self.links_view.pitch = (self.links_view.pitch + d.y as f64 * 0.01).clamp(-1.5, 1.5);
                }
                if let Some((_, scene)) = &self.links_cache {
                    paint_scene(&painter, resp.rect, scene, self.links_view, None, self.links_zoom);
                }
            });
        });
        if copy_text {
            ctx.copy_text(text);
        }
        if show_me {
            self.anim_source = AnimSource::Links;
            self.anim_zoom = Zoom3d::FIT;
            self.anim_open = true;
            self.anim_t = 0.0;
            self.anim_playing = true;
        }
        if save_image {
            self.links_save_image();
        }
        if print {
            self.links_print(&pdf_lines);
        }
        if save_as {
            self.links_save_as();
        }
        if open {
            let dir = self.bookmarks_dir(false);
            if let Some(path) = platform::pick_file(
                &ctx,
                Pick::LinkDesign,
                Filter("Chain Links design", &["txt"]),
                dir.as_deref(),
            ) {
                self.open_links(&path);
            }
        }
        self.save_links_autosave(&ctx);
    }

    fn links_name(&self) -> &'static str {
        match self.links_mode {
            LinksMode::Chain => "Link chain",
            LinksMode::Strap => "Watch strap",
            LinksMode::Layers => "Layered chains",
        }
    }

    /// The whole tab as a design file's text.
    pub(super) fn links_text(&self) -> String {
        let mode = match self.links_mode {
            LinksMode::Chain => "chain",
            LinksMode::Strap => "strap",
            LinksMode::Layers => "layers",
        };
        format!(
            "[LinksMode]\nmode = {mode}\nworn = {}\n#chain\n{}#strap\n{}#layers\n{}",
            self.links_worn,
            self.links.write(),
            self.strap.write(),
            self.layered.write()
        )
    }

    /// Reads a design file's text into the tab; false if it isn't one.
    pub(super) fn apply_links_text(&mut self, text: &str) -> bool {
        if !text.contains("[LinksMode]") {
            return false;
        }
        let mut parts: [String; 4] = Default::default();
        let mut into = 0;
        for line in text.lines() {
            match line.trim() {
                "#chain" => into = 1,
                "#strap" => into = 2,
                "#layers" => into = 3,
                _ => {
                    parts[into].push_str(line);
                    parts[into].push('\n');
                }
            }
        }
        for line in parts[0].lines() {
            match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
                Some(("mode", "strap")) => self.links_mode = LinksMode::Strap,
                Some(("mode", "layers")) => self.links_mode = LinksMode::Layers,
                Some(("mode", _)) => self.links_mode = LinksMode::Chain,
                Some(("worn", v)) => self.links_worn = v == "true",
                _ => {}
            }
        }
        self.links = LinkChain::read(&parts[1]);
        self.strap = Strap::read(&parts[2]);
        self.layered = Layered::read(&parts[3]);
        self.links_cache = None;
        true
    }

    /// Keeps the design in its file between runs (not while a slider is being dragged).
    fn save_links_autosave(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let text = self.links_text();
        if text == self.links_saved {
            return;
        }
        if let Some(dir) = self.links_path.parent() {
            let _ = platform::create_dir_all(dir);
        }
        if let Err(e) = platform::write(&self.links_path, &text) {
            self.status = format!("Could not save {}: {e}", self.links_path.display());
        }
        self.links_saved = text;
    }

    pub(super) fn open_links(&mut self, path: &Path) {
        let text = match platform::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("Could not open {}: {e}", path.display());
                return;
            }
        };
        self.status = if self.apply_links_text(&text) {
            self.tab = Tab::Links;
            format!("Opened {}", path.display())
        } else {
            format!("{} isn't a Chain Links design.", path.display())
        };
    }

    fn links_save_as(&mut self) {
        let dir = self.bookmarks_dir(true);
        let Some(path) = platform::save_file("ChainLinks.txt", Filter("Chain Links design", &["txt"]), dir.as_deref())
        else {
            return;
        };
        self.status = match platform::write(&path, self.links_text()) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        };
    }

    /// The picture as it is turned now, `size` pixels square.
    fn links_picture(&self, size: u32) -> Option<Rgba> {
        let (_, scene) = self.links_cache.as_ref()?;
        let blank = Rgba::filled(1, 1, [0, 0, 0, 0]);
        Some(render3d(scene, self.links_view, &blank, size, [255, 255, 255]))
    }

    fn links_save_image(&mut self) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let name = format!("{}.png", self.links_name().replace(' ', ""));
        let Some(path) = platform::save_file(&name, Filter("PNG image", &["png"]), start.as_deref()) else {
            return;
        };
        let Some(img) = self.links_picture(1600) else {
            return;
        };
        self.status = match encode_png(&img).and_then(|png| platform::write(&path, png)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save image: {e}"),
        };
    }

    fn links_print(&mut self, lines: &[String]) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let name = self.links_name();
        let Some(path) = platform::save_file(
            &format!("{name}.pdf"),
            Filter("PDF document", &["pdf"]),
            start.as_deref(),
        ) else {
            return;
        };
        let Some(canvas) = self.links_picture(1800) else {
            return;
        };
        let rgb: Vec<u8> = canvas.pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut jpeg = Vec::new();
        if let Err(e) = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode(
            &rgb,
            canvas.width,
            canvas.height,
            image::ExtendedColorType::Rgb8,
        ) {
            self.status = format!("Could not make the picture: {e}");
            return;
        }
        let date = chrono::Local::now().format("%d %b %Y").to_string();
        let subtitle = format!("Chain Links  -  {name}  -  {date}");
        let pdf = beads_core::pdf::design_sheet(name, &subtitle, &jpeg, canvas.width, canvas.height, lines);
        match platform::write(&path, pdf) {
            Ok(()) if platform::IS_WEB => self.status = format!("Downloaded {name}.pdf - open it to print."),
            Ok(()) => {
                self.status = format!("Saved {} - opening it to print", path.display());
                if let Err(e) = platform::open_with_system(&path) {
                    self.status = format!("Saved {} (couldn't open it: {e})", path.display());
                }
            }
            Err(e) => self.status = format!("Could not save {}: {e}", path.display()),
        }
    }
}
