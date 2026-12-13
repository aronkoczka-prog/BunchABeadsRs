//! A watch strap (a smartwatch's, mostly) made of several chains side by side.
//!
//! Each column is a [`LinkChain`] of the same link; a jump ring through the
//! neighbouring eyes of two columns ties them into one mesh. The rods are
//! made as long as they must be for the strap to be as wide as the watch's
//! lugs. It can be seen lying flat, or bent round a wrist with the watch on
//! top.

use crate::layers::{oval_axes, OvalPath};
use crate::linkchain::{LinkChain, LinkType};
use crate::stone::{Scene3d, Tube};
use crate::wire::{gauge_mm, Metal, WireReport};
use std::f64::consts::TAU;

/// Most columns in a strap.
pub const MAX_COLUMNS: usize = 4;
/// Wire for the ring (a jump ring's cut), kept back for holding, mm.
const RING_EXTRA_MM: f64 = 4.0;
/// Room to slip the hand through, added to the wrist, mm.
const EASE_MM: f64 = 15.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Strap {
    /// The link. Its rod length is worked out from the width.
    pub link: LinkType,
    /// Chains side by side (1 to [`MAX_COLUMNS`]).
    pub columns: usize,
    /// How wide the whole strap is: the watch's lug width, mm.
    pub width_mm: f64,
    /// The jump rings between the columns: wire.
    pub ring_gauge: u32,
    /// The wrist, inches.
    pub wrist_in: f64,
    /// The watch case's length between the lugs, mm (0: no watch).
    pub watch_mm: f64,
}

impl Default for Strap {
    fn default() -> Self {
        Strap {
            link: LinkType::default(),
            columns: 2,
            width_mm: 22.0,
            ring_gauge: 20,
            wrist_in: 7.0,
            watch_mm: 44.0,
        }
    }
}

impl Strap {
    /// The eyes of two columns overlap by this much: the distance between
    /// the holes' middles (a ring goes through both).
    fn eye_gap(&self) -> f64 {
        self.link.eye_mm * 0.9
    }

    /// Every rod's length, mm.
    pub fn rod_mm(&self) -> f64 {
        let c = self.columns as f64;
        let overlap = self.link.eye_mm - self.eye_gap();
        ((self.width_mm + (c - 1.0) * overlap) / c).max(self.link.min_rod_mm())
    }

    /// The link with that rod.
    pub fn used_link(&self) -> LinkType {
        LinkType {
            rod_mm: self.rod_mm(),
            ..self.link.clone()
        }
    }

    /// How wide it really is (the rods can't be shorter than their eyes).
    pub fn width(&self) -> f64 {
        let c = self.columns as f64;
        c * self.rod_mm() - (c - 1.0) * (self.link.eye_mm - self.eye_gap())
    }

    /// The strap's length, clasp to watch, round the back of the wrist, mm.
    pub fn strap_mm(&self) -> f64 {
        (self.wrist_in * 25.4 + EASE_MM - self.watch_mm).max(40.0)
    }

    /// One column.
    pub fn chain(&self) -> LinkChain {
        LinkChain {
            link: self.used_link(),
            length_in: self.strap_mm() / 25.4,
        }
    }

    /// Links in each column.
    pub fn count(&self) -> usize {
        self.chain().count()
    }

    /// Jump rings in all: one between each pair of columns, at each link.
    pub fn rings(&self) -> usize {
        (self.columns - 1) * self.count()
    }

    /// A jump ring's middle-line radius: through the middles of both holes.
    fn ring_r(&self) -> f64 {
        self.eye_gap() / 2.0
    }

    pub fn clamp(&mut self) {
        self.link.clamp();
        self.columns = self.columns.clamp(1, MAX_COLUMNS);
        self.width_mm = self.width_mm.clamp(10.0, 60.0);
        self.ring_gauge = self.ring_gauge.clamp(16, 24);
        self.wrist_in = (self.wrist_in * 8.0).round().clamp(40.0, 72.0) / 8.0;
        self.watch_mm = self.watch_mm.clamp(0.0, 60.0);
    }

    /// The strap lying flat, along y, as tubes.
    pub fn tubes(&self) -> Vec<Tube> {
        let chain = self.chain();
        let link = &chain.link;
        let d = gauge_mm(link.gauge);
        let jd = gauge_mm(self.ring_gauge);
        let step = link.rod_mm - (link.eye_mm - self.eye_gap());
        let rc = ((link.eye_mm - d) / 2.0).max(d);
        let mut tubes = Vec::new();
        for c in 0..self.columns {
            let dx = c as f64 * step;
            for i in 0..chain.count() {
                let mut o = chain.origin(i);
                o[0] += dx;
                tubes.extend(link.tubes_flipped(o, i % 2 == 1));
            }
        }
        // A ring through the neighbouring eyes of each pair of columns, on each link.
        let r = self.ring_r();
        for c in 0..self.columns.saturating_sub(1) {
            let xm = c as f64 * step + link.rod_mm - link.eye_mm / 2.0 + self.eye_gap() / 2.0;
            for i in 0..chain.count() {
                let o = chain.origin(i);
                let pts: Vec<[f64; 3]> = (0..=24)
                    .map(|k| {
                        let t = TAU * k as f64 / 24.0;
                        [xm + r * t.cos(), o[1] + rc, o[2] + d * 0.45 + r * t.sin()]
                    })
                    .collect();
                tubes.push(Tube {
                    faces: vec![None; pts.len()],
                    pts,
                    d: jd,
                    rgb: link.metal.rgb(),
                });
            }
        }
        tubes
    }

    /// The strap lying flat, as a picture.
    pub fn flat_scene(&self) -> Scene3d {
        let (w, l) = (self.width(), self.chain().scene().fit_radius.unwrap_or(30.0) * 2.0);
        Scene3d {
            tubes: self.tubes(),
            centre: [w / 2.0, l / 2.0 - 3.0, 0.0],
            shell: [w / 2.0, l / 2.0, w / 2.0, 0.0],
            fit_radius: Some((w * w + l * l).sqrt() / 2.0 + 4.0),
            depth_only: true,
            ..Scene3d::default()
        }
    }

    /// The strap on a wrist, with the watch on top.
    pub fn worn_scene(&self) -> Scene3d {
        let strap = self.chain().count() as f64 * self.used_link().pitch()[1];
        let round = strap + self.watch_mm;
        let (a, b) = oval_axes(round);
        let oval = OvalPath::new(a, b);
        let at = |u: f64| oval.at(u);
        let w = self.width();
        let start = self.watch_mm / 2.0;
        let mut tubes = self.tubes();
        for t in &mut tubes {
            for p in &mut t.pts {
                let (pos, out) = at(start + p[1]);
                // Thickness goes out from the wrist, width along the arm (z).
                let h = p[2] + gauge_mm(self.link.gauge);
                *p = [pos[0] + out[0] * h, pos[1] + out[1] * h, p[0] - w / 2.0];
            }
        }
        if self.watch_mm > 0.0 {
            // The watch case: a box outline sitting on the wrist.
            let (hl, hw, y) = (self.watch_mm / 2.0, w / 2.0 + 1.0, -b - 5.0);
            let pts = vec![[-hl, y, -hw], [hl, y, -hw], [hl, y, hw], [-hl, y, hw], [-hl, y, -hw]];
            tubes.push(Tube {
                faces: vec![None; 5],
                pts,
                d: 7.0,
                rgb: [60, 60, 66],
            });
        }
        Scene3d {
            tubes,
            centre: [0.0, 0.0, 0.0],
            shell: [a, b, w, 0.0],
            fit_radius: Some(a.max(b) + w * 0.4 + 12.0),
            depth_only: true,
            ..Scene3d::default()
        }
    }

    /// What to buy, cut and do.
    pub fn report(&self) -> WireReport {
        let chain = self.chain();
        let (n, cols) = (chain.count(), self.columns);
        let (l, cuts) = (&chain.link, chain.link.cuts());
        let jd = gauge_mm(self.ring_gauge);
        let ring_cut = TAU * self.ring_r() + RING_EXTRA_MM;
        let ring_od = 2.0 * self.ring_r() + jd;
        let mut r = WireReport::default();
        let name = |g: u32, m: Metal| format!("Wire {}ga {} half-hard (inches)", g, m.key());
        let mut wire: Vec<(String, f64)> = Vec::new();
        let mut add = |k: String, mm: f64| match wire.iter_mut().find(|w| w.0 == k) {
            Some(w) => w.1 += mm,
            None => wire.push((k, mm)),
        };
        add(name(l.gauge, l.metal), cuts.rod_mm * (n * cols) as f64);
        if l.hooks > 0 {
            add(
                name(l.hook_gauge, l.hook_metal),
                cuts.hook_mm * (l.hooks * n * cols) as f64,
            );
        }
        let total: f64 = wire.iter().map(|w| w.1).sum();
        for (k, mm) in wire {
            r.items.push((((mm / 25.4).ceil() as usize).max(1), k));
        }
        if self.rings() > 0 {
            r.items.push((
                self.rings(),
                format!(
                    "JumpRing {:.0}mm {}ga {}",
                    ring_od.round(),
                    self.ring_gauge,
                    l.metal.key()
                ),
            ));
        }
        r.items.push((1, "Clasp (strap)".into()));
        r.length_inches = self.strap_mm() / 25.4;
        r.wire_inches = total / 25.4;
        r.summary = vec![
            format!(
                "Watch strap, {cols} chains of {n} links: {:.0} mm wide, {:.1} in long (watch {:.0} mm, wrist {} in).",
                self.width(),
                r.length_inches,
                self.watch_mm,
                self.wrist_in
            ),
            format!(
                "{} rods ({:.0} mm each) and {} hooks.",
                n * cols,
                l.rod_mm,
                l.hooks * n * cols
            ),
            format!("{} jump rings joining the chains.", self.rings()),
        ];
        let mut cut_list = vec![format!(
            "{} x rod {}ga {}: cut {:.0} mm",
            n * cols,
            l.gauge,
            l.metal.key(),
            cuts.rod_mm
        )];
        if l.hooks > 0 {
            cut_list.push(format!(
                "{} x hook {}ga {}: cut {:.0} mm",
                l.hooks * n * cols,
                l.hook_gauge,
                l.metal.key(),
                cuts.hook_mm
            ));
        }
        if self.rings() > 0 {
            cut_list.push(format!(
                "{} x jump ring {}ga {}: cut {:.0} mm (or buy them ready made)",
                self.rings(),
                self.ring_gauge,
                l.metal.key(),
                ring_cut
            ));
        }
        r.cut_list = cut_list;
        r.steps = vec![
            format!(
                "Make an eye at each end of the {} rods, {:.0} mm from end to end.",
                n * cols,
                l.rod_mm
            ),
            format!(
                "Bend the hooks round the shafts and make their eyes {:.0} mm out.",
                l.hook_reach_mm
            ),
            format!("Make {cols} chains of {n} rods, each hung on the one before."),
            "Join the chains side by side with a jump ring through each pair of neighbouring eyes.".into(),
            "Fit the clasp at the back and the ends to the watch's lug bars.".into(),
        ];
        r
    }

    pub fn write(&self) -> String {
        format!(
            "[Strap]\ncolumns = {}\nwidth_mm = {}\nring_gauge = {}\nwrist_in = {}\nwatch_mm = {}\n{}",
            self.columns,
            self.width_mm,
            self.ring_gauge,
            self.wrist_in,
            self.watch_mm,
            self.link.write()
        )
    }

    pub fn read(text: &str) -> Strap {
        let mut s = Strap {
            link: LinkType::read(text),
            ..Strap::default()
        };
        let mut on = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                on = line.eq_ignore_ascii_case("[Strap]");
            } else if on {
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim();
                    let num = |d: f64| v.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(d);
                    match k.trim() {
                        "columns" => s.columns = v.parse().unwrap_or(s.columns),
                        "width_mm" => s.width_mm = num(s.width_mm),
                        "ring_gauge" => s.ring_gauge = v.parse().unwrap_or(s.ring_gauge),
                        "wrist_in" => s.wrist_in = num(s.wrist_in),
                        "watch_mm" => s.watch_mm = num(s.watch_mm),
                        _ => {}
                    }
                }
            }
        }
        s.clamp();
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strap_is_as_wide_as_the_lugs() {
        for columns in 1..=MAX_COLUMNS {
            for width in [18.0, 20.0, 22.0, 24.0] {
                let s = Strap {
                    columns,
                    width_mm: width,
                    ..Strap::default()
                };
                // The rods can't be shorter than their eyes and hooks allow, so a narrow
                // strap of many columns comes out as wide as they make it.
                let want = (width + (columns as f64 - 1.0) * (s.link.eye_mm - s.eye_gap())) / columns as f64;
                if want >= s.link.min_rod_mm() {
                    assert!(
                        (s.width() - width).abs() < 0.01,
                        "{columns} columns {width} mm: {}",
                        s.width()
                    );
                } else {
                    assert!(s.width() > width);
                }
                let width = s.width();
                let xs: Vec<f64> = s.tubes().iter().flat_map(|t| t.pts.iter().map(|p| p[0])).collect();
                let (lo, hi) = (
                    xs.iter().cloned().fold(f64::MAX, f64::min),
                    xs.iter().cloned().fold(f64::MIN, f64::max),
                );
                // The hooks' eyes lean over the rod's ends by a little, the rings by half a wire.
                assert!(hi - lo < width + 4.0 && hi - lo > width - 2.0, "spans {}", hi - lo);
            }
        }
    }

    #[test]
    fn rings_tie_the_columns() {
        let s = Strap {
            columns: 3,
            ..Strap::default()
        };
        assert_eq!(s.rings(), 2 * s.count());
        let rings = s.tubes().len() - 3 * s.count() * (1 + s.link.hooks);
        assert_eq!(rings, s.rings());
        assert!(s
            .report()
            .items
            .iter()
            .any(|i| i.1.starts_with("JumpRing") && i.0 == s.rings()));
        assert!(!Strap {
            columns: 1,
            ..Strap::default()
        }
        .report()
        .items
        .iter()
        .any(|i| i.1.starts_with("JumpRing")));
    }

    #[test]
    fn strap_goes_round_the_wrist() {
        let s = Strap::default();
        let scene = s.worn_scene();
        // The finished piece fits round a wrist: nothing is further out than the oval and the watch.
        let r = scene.fit_radius.unwrap();
        assert!(scene
            .tubes
            .iter()
            .flat_map(|t| t.pts.iter())
            .all(|p| p[0].abs() < r && p[1].abs() < r));
        // It is longer than the wrist is round, less the watch's gap.
        let strap = s.count() as f64 * s.used_link().pitch()[1];
        assert!((strap + s.watch_mm - s.wrist_in * 25.4 - EASE_MM).abs() < s.used_link().pitch()[1]);
        // With a watch the last tube is its case; without, there is none.
        let none = Strap {
            watch_mm: 0.0,
            ..Strap::default()
        }
        .worn_scene();
        assert_eq!(scene.tubes.last().map(|t| t.d), Some(7.0));
        assert_ne!(none.tubes.last().map(|t| t.d), Some(7.0));
        // The default strap is as wide as asked.
        assert!((s.width() - s.width_mm).abs() < 0.01);
    }

    #[test]
    fn saves_and_loads() {
        let mut s = Strap {
            columns: 3,
            width_mm: 20.0,
            wrist_in: 6.5,
            watch_mm: 40.0,
            ..Strap::default()
        };
        s.link.hooks = 2;
        s.clamp();
        assert_eq!(Strap::read(&s.write()), s);
        let wild = Strap::read("[Strap]\ncolumns = 99\nwidth_mm = 1\nwrist_in = 99\n");
        assert!(wild.columns == MAX_COLUMNS && wild.width_mm == 10.0 && wild.wrist_in == 9.0);
    }
}
