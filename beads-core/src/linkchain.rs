//! Barbed chain links made from wire, and chains of them.
//!
//! A link is a **rod** of wire with an eye (a loop) at each end and a straight
//! shaft between. Short pieces of thinner wire, the **barbs**, are wound round
//! the shaft in a coil of a few turns, their cut ends standing out sideways
//! like the barbs of barbed wire. Links are joined eye to eye along their
//! length, every other link turned a quarter turn so that the eyes link.
//!
//! Everything is in millimetres. A link is made along x (the rod), with its
//! eyes in the x-y plane; a chain is laid along y, across it is x, and z is
//! out towards you. Links are made as [`Tube`]s, so they are drawn with the
//! same 3D tools as the rings.

use crate::stone::{Scene3d, Tube};
use crate::wire::{gauge_mm, Metal, WireReport};
use std::f64::consts::TAU;

/// Most barb coils on one rod.
pub const MAX_BARBS: usize = 4;
/// Wire kept back on every piece for holding it while it is worked, mm.
pub const CUT_EXTRA_MM: f64 = 6.0;
/// How far a barb leans away from its coil, radians (about 30 degrees).
const TILT: f64 = 0.5;

/// One link: a rod with an eye at each end and coils of barbed wire on its shaft.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkType {
    /// The rod wire (AWG) and its metal.
    pub gauge: u32,
    pub metal: Metal,
    /// The rod from the outside of one eye to the outside of the other, mm.
    pub rod_mm: f64,
    /// Outside size of the rod's eyes, mm.
    pub eye_mm: f64,
    /// Barb coils on the shaft (0 to [`MAX_BARBS`]).
    pub barbs: usize,
    /// The barb wire and metal.
    pub barb_gauge: u32,
    pub barb_metal: Metal,
    /// How far each barb sticks out from its coil, mm.
    pub barb_mm: f64,
    /// Turns of each coil round the shaft (a half turn puts the two barbs on opposite sides).
    pub barb_wraps: f64,
}

impl Default for LinkType {
    fn default() -> Self {
        LinkType {
            gauge: 20,
            metal: Metal::Copper,
            rod_mm: 24.0,
            eye_mm: 4.5,
            barbs: 2,
            barb_gauge: 20,
            barb_metal: Metal::Copper,
            barb_mm: 5.0,
            barb_wraps: 3.5,
        }
    }
}

/// How much wire each piece of a link needs.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkCuts {
    /// The rod, mm (with the holding allowance).
    pub rod_mm: f64,
    /// Each barb coil, mm (with the holding allowance).
    pub barb_mm: f64,
}

fn length(p: &[[f64; 3]]) -> f64 {
    p.windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2) + (w[1][2] - w[0][2]).powi(2)).sqrt())
        .sum()
}

impl LinkType {
    /// Keeps every setting in its useful range.
    pub fn clamp(&mut self) {
        self.gauge = self.gauge.clamp(14, 24);
        self.barb_gauge = self.barb_gauge.clamp(18, 28);
        self.eye_mm = self.eye_mm.clamp(3.0, 12.0);
        self.barbs = self.barbs.min(MAX_BARBS);
        self.barb_mm = self.barb_mm.clamp(1.5, 15.0);
        self.barb_wraps = ((self.barb_wraps * 2.0).round() / 2.0).clamp(1.0, 6.0);
        self.rod_mm = self.rod_mm.clamp(self.min_rod_mm(), 80.0);
    }

    /// The rod's wire, the eye's outside and centre-line radius, mm.
    fn eye_dims(&self) -> (f64, f64, f64) {
        let d = gauge_mm(self.gauge);
        let ro = self.eye_mm / 2.0;
        (d, ro, (ro - d / 2.0).max(d))
    }

    /// The barb wire, and the radius of a coil round the shaft, mm.
    fn barb_dims(&self) -> (f64, f64) {
        let bd = gauge_mm(self.barb_gauge);
        (bd, gauge_mm(self.gauge) / 2.0 + bd / 2.0)
    }

    /// The shaft's length between the eyes, mm.
    pub fn shaft_mm(&self) -> f64 {
        let (_, ro, rc) = self.eye_dims();
        self.rod_mm - 2.0 * ro - 2.0 * rc
    }

    /// The shortest rod with room for its coils: the eyes, each coil and a little between.
    pub fn min_rod_mm(&self) -> f64 {
        let (_, ro, rc) = self.eye_dims();
        let (bd, _) = self.barb_dims();
        2.0 * ro + 2.0 * rc + 3.0 + self.barbs as f64 * (self.barb_wraps * bd + 2.0)
    }

    /// How far the next link starts along the chain: the eyes interlock, the
    /// middle of one's eye a radius inside the other's.
    pub fn pitch_mm(&self) -> f64 {
        let (_, ro, rc) = self.eye_dims();
        self.rod_mm - 2.0 * ro + rc
    }

    /// Where the next link starts, as a step (along y only).
    pub fn pitch(&self) -> [f64; 3] {
        [0.0, self.pitch_mm(), 0.0]
    }

    /// How wide a link is across the chain: the barbs' tips, or the eyes.
    pub fn width(&self) -> f64 {
        let (_, ro, _) = self.eye_dims();
        let (_, rs) = self.barb_dims();
        if self.barbs == 0 {
            2.0 * ro
        } else {
            (2.0 * (rs + self.barb_mm * TILT.cos())).max(2.0 * ro)
        }
    }

    /// Where the coils sit along the rod (x, mm): evenly between the eyes.
    pub fn barb_x(&self) -> Vec<f64> {
        let (_, ro, rc) = self.eye_dims();
        let (a, b) = (ro + rc, self.rod_mm - ro - rc);
        (0..self.barbs)
            .map(|i| a + (b - a) * (i + 1) as f64 / (self.barbs + 1) as f64)
            .collect()
    }

    /// The rod in its own place (along x, eyes in the x-y plane): eye, shaft, eye, as one wire.
    fn rod(&self) -> Tube {
        let (d, ro, rc) = self.eye_dims();
        let (cl, cr) = (ro, self.rod_mm - ro);
        let n = 28;
        // Each eye leaves the shaft's end at right angles, round a circle centred on the
        // axis, and comes back to the same place, a wire's width to one side.
        let left: Vec<[f64; 3]> = (0..=n)
            .rev()
            .map(|i| {
                let t = TAU * i as f64 / n as f64;
                [cl + rc * t.cos(), rc * t.sin(), d * 0.9 * i as f64 / n as f64]
            })
            .collect();
        let right = (0..=n).map(|i| {
            let t = TAU * i as f64 / n as f64;
            [cr - rc * t.cos(), rc * t.sin(), d * 0.9 * i as f64 / n as f64]
        });
        let mut pts = left;
        pts.extend(right);
        Tube {
            faces: vec![None; pts.len()],
            pts,
            d,
            rgb: self.metal.rgb(),
        }
    }

    /// One barb piece at `x`: a coil round the shaft with both ends standing
    /// out, the first at angle `phi` round the shaft.
    fn barb(&self, x: f64, phi: f64) -> Tube {
        let (bd, rs) = self.barb_dims();
        let turns = self.barb_wraps;
        let len = turns * bd;
        let n = ((turns * 18.0).ceil() as usize).max(8);
        let ang = |u: f64| phi + u;
        let at = |u: f64| {
            [
                x - len / 2.0 + len * u / (TAU * turns),
                rs * ang(u).cos(),
                rs * ang(u).sin(),
            ]
        };
        let mut pts: Vec<[f64; 3]> = Vec::new();
        // The start barb: from its tip in to the coil.
        let (u0, u1) = (0.0, TAU * turns);
        for (u, axial) in [(u0, -1.0), (u1, 1.0)] {
            let p = at(u);
            let (c, s) = (ang(u).cos(), ang(u).sin());
            let tip = [
                p[0] + axial * self.barb_mm * TILT.sin(),
                p[1] + c * self.barb_mm * TILT.cos(),
                p[2] + s * self.barb_mm * TILT.cos(),
            ];
            if axial < 0.0 {
                pts.push(tip);
            }
            if axial < 0.0 {
                for i in 0..=n {
                    pts.push(at(u0 + (u1 - u0) * i as f64 / n as f64));
                }
            } else {
                pts.push(tip);
            }
        }
        Tube {
            faces: vec![None; pts.len()],
            pts,
            d: bd,
            rgb: self.barb_metal.rgb(),
        }
    }

    /// The link as the chain lays it: starting at `run` along y, with its
    /// eyes flat, or (`turned`) a quarter turn so that they stand on edge.
    pub fn tubes_at(&self, run: f64, turned: bool) -> Vec<Tube> {
        let w = self.width();
        let mut v = vec![self.rod()];
        for (i, x) in self.barb_x().into_iter().enumerate() {
            // Each coil starts a quarter turn on from the last, so the barbs point every way.
            v.push(self.barb(x, i as f64 * TAU / 4.0 + 0.4));
        }
        for t in &mut v {
            for p in &mut t.pts {
                let (across, up) = if turned { (p[2], -p[1]) } else { (p[1], p[2]) };
                *p = [across + w / 2.0, run + p[0], up];
            }
        }
        v
    }

    /// The link on its own, as a picture.
    pub fn scene(&self) -> Scene3d {
        let w = self.width();
        let c = [w / 2.0, self.rod_mm / 2.0, 0.0];
        let r = (w.max(self.rod_mm)) / 2.0 + 4.0;
        Scene3d {
            tubes: self.tubes_at(0.0, false),
            centre: c,
            shell: [r, r, r, 0.0],
            fit_radius: Some(r),
            depth_only: true,
            ..Scene3d::default()
        }
    }

    /// The length of wire each piece needs.
    pub fn cuts(&self) -> LinkCuts {
        let t = self.tubes_at(0.0, false);
        LinkCuts {
            rod_mm: length(&t[0].pts) + CUT_EXTRA_MM,
            barb_mm: t.get(1).map_or(0.0, |b| length(&b.pts) + CUT_EXTRA_MM),
        }
    }

    pub fn write(&self) -> String {
        format!(
            "[LinkType]\n\
             gauge = {}\nmetal = {}\nrod_mm = {}\neye_mm = {}\nbarbs = {}\n\
             barb_gauge = {}\nbarb_metal = {}\nbarb_mm = {}\nbarb_wraps = {}\n",
            self.gauge,
            self.metal.key(),
            self.rod_mm,
            self.eye_mm,
            self.barbs,
            self.barb_gauge,
            self.barb_metal.key(),
            self.barb_mm,
            self.barb_wraps
        )
    }

    /// Sets one value read from a file; bad values leave the setting alone.
    /// Call [`LinkType::clamp`] after the last one.
    pub fn set(&mut self, key: &str, v: &str) {
        let v = v.trim();
        let num = |d: f64| v.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(d);
        let int = |d: u32| v.parse::<u32>().unwrap_or(d);
        match key {
            "gauge" => self.gauge = int(self.gauge),
            "metal" => self.metal = Metal::parse(v).unwrap_or(self.metal),
            "rod_mm" => self.rod_mm = num(self.rod_mm),
            "eye_mm" => self.eye_mm = num(self.eye_mm),
            "barbs" => self.barbs = int(self.barbs as u32) as usize,
            "barb_gauge" => self.barb_gauge = int(self.barb_gauge),
            "barb_metal" => self.barb_metal = Metal::parse(v).unwrap_or(self.barb_metal),
            "barb_mm" => self.barb_mm = num(self.barb_mm),
            "barb_wraps" => self.barb_wraps = num(self.barb_wraps),
            _ => {}
        }
    }

    /// Reads a `[LinkType]` section written by [`LinkType::write`].
    pub fn read(text: &str) -> LinkType {
        let mut l = LinkType::default();
        let mut on = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                on = line.eq_ignore_ascii_case("[LinkType]");
            } else if on && !line.starts_with(';') {
                if let Some((k, v)) = line.split_once('=') {
                    l.set(k.trim(), v);
                }
            }
        }
        l.clamp();
        l
    }
}

/// Most links in one chain.
pub const MAX_LINKS: usize = 400;

/// A single row of the same link, joined eye to eye.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkChain {
    pub link: LinkType,
    /// The length wanted, inches.
    pub length_in: f64,
}

impl Default for LinkChain {
    fn default() -> Self {
        LinkChain {
            link: LinkType::default(),
            length_in: 7.0,
        }
    }
}

impl LinkChain {
    /// How many links make the length.
    pub fn count(&self) -> usize {
        ((self.length_in * 25.4 / self.link.pitch_mm().max(1.0)).round() as usize).clamp(1, MAX_LINKS)
    }

    /// The finished length, inches.
    pub fn length_inches(&self) -> f64 {
        self.count() as f64 * self.link.pitch_mm() / 25.4
    }

    /// Where link `i` starts along the chain (y, mm).
    pub fn run(&self, i: usize) -> f64 {
        i as f64 * self.link.pitch_mm()
    }

    pub fn tubes(&self) -> Vec<Tube> {
        (0..self.count())
            .flat_map(|i| self.link.tubes_at(self.run(i), i % 2 == 1))
            .collect()
    }

    /// The chain as one 3D picture, lying along y.
    pub fn scene(&self) -> Scene3d {
        let (w, l) = (self.link.width(), self.run(self.count() - 1) + self.link.rod_mm);
        Scene3d {
            tubes: self.tubes(),
            centre: [w / 2.0, l / 2.0, 0.0],
            shell: [w / 2.0, l / 2.0, w / 2.0, 0.0],
            fit_radius: Some((w * w + l * l).sqrt() / 2.0 + 4.0),
            depth_only: true,
            ..Scene3d::default()
        }
    }

    /// What to buy, cut and do.
    pub fn report(&self) -> WireReport {
        let n = self.count();
        let (l, cuts) = (&self.link, self.link.cuts());
        let mut r = WireReport::default();
        let name = |g: u32, m: Metal| format!("Wire {}ga {} half-hard (inches)", g, m.key());
        let mut wire: Vec<(String, f64)> = Vec::new();
        let mut add = |k: String, mm: f64| match wire.iter_mut().find(|w| w.0 == k) {
            Some(w) => w.1 += mm,
            None => wire.push((k, mm)),
        };
        add(name(l.gauge, l.metal), cuts.rod_mm * n as f64);
        if l.barbs > 0 {
            add(name(l.barb_gauge, l.barb_metal), cuts.barb_mm * (l.barbs * n) as f64);
        }
        let total: f64 = wire.iter().map(|w| w.1).sum();
        for (k, mm) in wire {
            r.items.push((((mm / 25.4).ceil() as usize).max(1), k));
        }
        r.length_inches = self.length_inches();
        r.wire_inches = total / 25.4;
        r.summary = vec![
            format!(
                "Chain of {n} links, about {:.1} inches long and {:.0} mm wide.",
                r.length_inches,
                l.width()
            ),
            format!(
                "{n} rods ({:.0} mm each, with an eye at each end) and {} barb coils.",
                cuts.rod_mm,
                l.barbs * n
            ),
        ];
        r.cut_list = vec![format!(
            "{n} x rod {}ga {}: cut {:.0} mm",
            l.gauge,
            l.metal.key(),
            cuts.rod_mm
        )];
        if l.barbs > 0 {
            r.cut_list.push(format!(
                "{} x barb {}ga {}: cut {:.0} mm",
                l.barbs * n,
                l.barb_gauge,
                l.barb_metal.key(),
                cuts.barb_mm
            ));
        }
        r.steps = barb_steps(l);
        r
    }

    pub fn write(&self) -> String {
        format!("[LinkChain]\nlength = {}\n{}", self.length_in, self.link.write())
    }

    pub fn read(text: &str) -> LinkChain {
        let mut c = LinkChain {
            link: LinkType::read(text),
            ..LinkChain::default()
        };
        let mut on = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                on = line.eq_ignore_ascii_case("[LinkChain]");
            } else if on {
                if let Some(("length", v)) = line.split_once('=').map(|(k, v)| (k.trim(), v)) {
                    c.length_in = v
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                        .unwrap_or(c.length_in)
                        .clamp(1.0, 40.0);
                }
            }
        }
        c
    }
}

/// How to make the links, in words.
pub fn barb_steps(l: &LinkType) -> Vec<String> {
    let mut s = vec![format!(
        "Make an eye at each end of every rod, {:.0} mm from end to end.",
        l.rod_mm
    )];
    if l.barbs > 0 {
        s.push(format!(
            "Wind each barb: {} turns of {}ga wire round the shaft, leaving {:.0} mm ends standing out.",
            l.barb_wraps, l.barb_gauge, l.barb_mm
        ));
    }
    s.push("Hook an eye of the next rod through the last link's eye before closing it.".into());
    s.push("Turn every other link a quarter turn, so the eyes link; keep going to the length.".into());
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_has_rod_and_barbs() {
        for barbs in 0..=MAX_BARBS {
            let mut l = LinkType {
                barbs,
                ..LinkType::default()
            };
            l.clamp();
            let t = l.tubes_at(0.0, false);
            assert_eq!(t.len(), 1 + barbs);
            assert!(t.iter().all(|t| t.pts.len() > 10));
            // The rod spans its length along y from the outside of one eye to the other.
            let ys: Vec<f64> = t[0].pts.iter().map(|p| p[1]).collect();
            let (lo, hi) = (
                ys.iter().cloned().fold(f64::MAX, f64::min),
                ys.iter().cloned().fold(f64::MIN, f64::max),
            );
            let outside = hi - lo + t[0].d;
            assert!((outside - l.rod_mm).abs() < 0.3, "rod spans {outside}");
        }
    }

    #[test]
    fn barbs_are_coils_with_two_ends_standing_out() {
        let l = LinkType {
            barbs: 1,
            ..LinkType::default()
        };
        let t = l.tubes_at(0.0, false);
        let b = &t[1];
        let across = |p: &[f64; 3]| ((p[0] - l.width() / 2.0).powi(2) + p[2].powi(2)).sqrt();
        let (first, last) = (b.pts[0], *b.pts.last().unwrap());
        // Both ends are well out from the shaft, further than the coil is.
        assert!(
            across(&first) > 3.0 && across(&last) > 3.0,
            "{} {}",
            across(&first),
            across(&last)
        );
        // The middle of the piece is the coil, hugging the shaft.
        let mid = b.pts[b.pts.len() / 2];
        assert!(across(&mid) < 1.5, "coil radius {}", across(&mid));
        // Half a turn more puts the ends on opposite sides.
        let dir = |p: &[f64; 3]| (p[0] - l.width() / 2.0, p[2]);
        let (a, z) = (dir(&first), dir(&last));
        assert!(a.0 * z.0 + a.1 * z.1 < 0.0, "{a:?} {z:?}");
    }

    #[test]
    fn barbs_sit_on_the_shaft_in_order() {
        let mut l = LinkType {
            barbs: 3,
            ..LinkType::default()
        };
        l.clamp();
        let x = l.barb_x();
        assert!(x.windows(2).all(|w| w[0] < w[1]));
        assert!(x[0] > l.eye_mm && x[2] < l.rod_mm - l.eye_mm);
        // No coil runs into the next, or into an eye.
        let (bd, _) = l.barb_dims();
        let half = l.barb_wraps * bd / 2.0;
        assert!(x.windows(2).all(|w| w[1] - w[0] > 2.0 * half));
    }

    #[test]
    fn links_interlock_eye_to_eye() {
        let l = LinkType::default();
        let (_, ro, rc) = l.eye_dims();
        // The next link's left eye is centred a radius into this link's right eye.
        let right_centre = l.rod_mm - ro;
        let next_left_centre = l.pitch_mm() + ro;
        assert!((next_left_centre - right_centre - rc).abs() < 1e-9);
        // So a chain is shorter than the rods laid end to end.
        assert!(l.pitch_mm() < l.rod_mm);
    }

    #[test]
    fn wire_needed_grows_with_the_rod_and_barbs() {
        let a = LinkType::default().cuts();
        let b = LinkType {
            rod_mm: 40.0,
            barb_wraps: 4.0,
            ..LinkType::default()
        }
        .cuts();
        assert!(b.rod_mm > a.rod_mm && b.barb_mm > a.barb_mm && a.barb_mm > CUT_EXTRA_MM);
    }

    #[test]
    fn saves_and_loads() {
        let mut l = LinkType {
            rod_mm: 31.0,
            barbs: 3,
            metal: Metal::Brass,
            barb_metal: Metal::SterlingSilver,
            barb_wraps: 3.5,
            ..LinkType::default()
        };
        l.clamp();
        assert_eq!(LinkType::read(&l.write()), l);
        // Wild values are tamed.
        let wild = LinkType::read("[LinkType]\nrod_mm = 9000\nbarbs = 99\ngauge = 2\n");
        assert!(wild.rod_mm <= 80.0 && wild.barbs == MAX_BARBS && wild.gauge == 14);
    }

    #[test]
    fn chain_runs_along_its_rods() {
        let c = LinkChain {
            length_in: 4.0,
            ..LinkChain::default()
        };
        let n = c.count();
        assert!(n > 3 && (c.length_inches() - 4.0).abs() < 0.3);
        assert_eq!(c.tubes().len(), n * (1 + c.link.barbs));
        // Every other link stands its eyes on edge: its rod's z reach is bigger than its y reach.
        let (a, b) = (c.link.tubes_at(0.0, false), c.link.tubes_at(0.0, true));
        let reach = |t: &Tube, k: usize| {
            let v: Vec<f64> = t.pts.iter().map(|p| p[k]).collect();
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!(reach(&a[0], 0) > reach(&a[0], 2) * 2.0 && reach(&b[0], 2) > reach(&b[0], 0) * 2.0);
        // The chain's picture is as long as the chain.
        assert!(c.scene().fit_radius.unwrap() > c.length_inches() * 25.4 / 2.0 * 0.9);
    }

    #[test]
    fn chain_report_counts_wire_and_saves() {
        // Barbs of a different wire are bought separately...
        let c = LinkChain {
            length_in: 6.0,
            link: LinkType {
                barbs: 2,
                barb_gauge: 24,
                ..LinkType::default()
            },
        };
        let r = c.report();
        assert_eq!(r.items.len(), 2);
        // ...and of the same wire as the rod, together.
        let same = LinkChain {
            length_in: 6.0,
            link: LinkType {
                barbs: 2,
                ..LinkType::default()
            },
        };
        assert_eq!(same.report().items.len(), 1);
        assert!(r.items.iter().all(|i| i.0 > 0 && i.1.starts_with("Wire ")));
        assert!(r.wire_inches > r.length_inches && r.steps.len() == 4);
        assert_eq!(LinkChain::read(&c.write()), c);
        assert_eq!(c.scene().tubes.len(), c.tubes().len());
    }
}
