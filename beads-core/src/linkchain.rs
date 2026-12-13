//! Chain links made from wire rods, and (later) straps and layered chains
//! built from them.
//!
//! A **rod** is one piece of wire with an eye (loop) at each end and a
//! straight shaft between. One to three small looped **hooks** are bent round
//! the shaft; each hook's own eye is what the neighbouring links hang on. The
//! rod and its hooks together are one [`LinkType`], the link you design.
//!
//! Everything is in millimetres: x runs along the rod, y is across it (the
//! side the eyes and hooks reach out to), z is towards you. A link is made as
//! [`Tube`]s, so it is drawn with the same 3D tools as the rings.

use crate::stone::{Scene3d, Tube};
use crate::wire::{gauge_mm, Metal, WireReport};
use std::f64::consts::TAU;

/// Most hooks on one rod.
pub const MAX_HOOKS: usize = 3;
/// Wire kept back on every piece for holding it while the loops are made, mm.
pub const CUT_EXTRA_MM: f64 = 6.0;

/// One link: a looped rod and the hooks on its shaft.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkType {
    /// The rod wire (AWG) and its metal.
    pub gauge: u32,
    pub metal: Metal,
    /// The rod from the outside of one eye to the outside of the other, mm.
    pub rod_mm: f64,
    /// Outside size of the rod's eyes, mm.
    pub eye_mm: f64,
    /// Hooks bent round the shaft (0 to [`MAX_HOOKS`]).
    pub hooks: usize,
    /// The hook wire and metal.
    pub hook_gauge: u32,
    pub hook_metal: Metal,
    /// From the shaft to the middle of the hook's eye, mm.
    pub hook_reach_mm: f64,
    /// Outside size of the hook's eye, mm.
    pub hook_eye_mm: f64,
}

impl Default for LinkType {
    fn default() -> Self {
        LinkType {
            gauge: 20,
            metal: Metal::Copper,
            rod_mm: 24.0,
            eye_mm: 5.0,
            hooks: 1,
            hook_gauge: 22,
            hook_metal: Metal::Copper,
            hook_reach_mm: 6.0,
            hook_eye_mm: 4.0,
        }
    }
}

/// How much wire each piece of a link needs.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkCuts {
    /// The rod, mm (with the holding allowance).
    pub rod_mm: f64,
    /// Each hook, mm (with the holding allowance).
    pub hook_mm: f64,
}

fn length(p: &[[f64; 3]]) -> f64 {
    p.windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2) + (w[1][2] - w[0][2]).powi(2)).sqrt())
        .sum()
}

/// A full eye of centre-line radius `rc` leaving a straight wire at `(x, y, z)`
/// along `dir` (+1 or -1 in x), curling towards +y; `lift` is how far the end
/// of the turn has climbed in z, so the wire passes beside itself.
fn eye(x: f64, dir: f64, rc: f64, lift: f64) -> Vec<[f64; 3]> {
    let n = 28;
    (0..=n)
        .map(|i| {
            let t = TAU * i as f64 / n as f64;
            [x + dir * rc * t.sin(), rc * (1.0 - t.cos()), lift * i as f64 / n as f64]
        })
        .collect()
}

impl LinkType {
    pub fn set_defaults(&mut self) {
        *self = LinkType::default();
    }

    /// Keeps every setting in its useful range.
    pub fn clamp(&mut self) {
        self.gauge = self.gauge.clamp(14, 24);
        self.hook_gauge = self.hook_gauge.clamp(16, 28);
        self.eye_mm = self.eye_mm.clamp(3.0, 12.0);
        self.hooks = self.hooks.min(MAX_HOOKS);
        self.rod_mm = self.rod_mm.clamp(self.min_rod_mm(), 80.0);
        self.hook_eye_mm = self.hook_eye_mm.clamp(2.5, 10.0);
        self.hook_reach_mm = self.hook_reach_mm.clamp(self.hook_eye_mm / 2.0 + 2.0, 20.0);
    }

    /// The shortest rod with room on its shaft for its hooks (and the eyes
    /// hung on it): its eye, 1 mm and 3 mm for each hook.
    pub fn min_rod_mm(&self) -> f64 {
        self.eye_mm + 1.0 + 3.0 * self.hooks.max(1) as f64
    }

    /// Where the hooks sit along the rod (x, mm): evenly between the eyes.
    pub fn hook_x(&self) -> Vec<f64> {
        let (a, b) = (self.eye_mm / 2.0, self.rod_mm - self.eye_mm / 2.0);
        (0..self.hooks)
            .map(|i| a + (b - a) * (i + 1) as f64 / (self.hooks + 1) as f64)
            .collect()
    }

    /// The rod: eye, shaft, eye, as one wire.
    pub fn rod(&self) -> Tube {
        let d = gauge_mm(self.gauge);
        let rc = ((self.eye_mm - d) / 2.0).max(d);
        let (xa, xb) = (self.eye_mm / 2.0, self.rod_mm - self.eye_mm / 2.0);
        let mut a = eye(xa, -1.0, rc, d * 0.9);
        a.reverse();
        let b = eye(xb, 1.0, rc, d * 0.9);
        let mut pts = a;
        pts.extend(b);
        Tube {
            faces: vec![None; pts.len()],
            pts,
            d,
            rgb: self.metal.rgb(),
        }
    }

    /// The hook's sizes: ring radius round the shaft, eye radius, stem, wire.
    fn hook_dims(&self) -> (f64, f64, f64, f64) {
        let d = gauge_mm(self.gauge);
        let hd = gauge_mm(self.hook_gauge);
        let rs = d / 2.0 + hd / 2.0;
        let rc = ((self.hook_eye_mm - hd) / 2.0).max(hd);
        let stem = (self.hook_reach_mm - rs).max(hd);
        (rs, rc, stem, hd)
    }

    /// How far the next link in a chain sits from this one (the middle of
    /// the hook's eye, which the next rod's shaft goes through), mm. The
    /// hooks alternate up and down so the chain lies flat: this is the step
    /// for an even link; an odd one steps the same distance back in z.
    pub fn pitch(&self) -> [f64; 3] {
        let (rs, rc, stem, _) = self.hook_dims();
        [0.0, rs + stem, rs - rc]
    }

    /// One hook bent round the shaft at `x`: a ring closed round the shaft,
    /// then a stem out to the side ending in an eye. The eye sits half a gap
    /// along the next rod, between that rod's own hooks.
    fn hook(&self, x: f64, shift: f64) -> Tube {
        let (rs, rc, stem, hd) = self.hook_dims();
        let mut pts: Vec<[f64; 3]> = Vec::new();
        // The ring, a little over one turn, drifting along the shaft by a wire.
        let n = 28;
        for i in 0..=n {
            let t = TAU * i as f64 / n as f64;
            pts.push([x - hd / 2.0 + hd * i as f64 / n as f64, rs * t.sin(), rs * t.cos()]);
        }
        // The stem leaves the top of the ring along +y, sliding sideways.
        let (y0, z0, xs) = (rs, rs, x + shift);
        pts.push([xs, y0 + stem, z0]);
        // The eye curls down (-z) from the end of the stem, its end passing beside its start.
        let m = 24;
        for i in 1..=m {
            let t = TAU * i as f64 / m as f64;
            pts.push([
                xs + hd * i as f64 / m as f64,
                y0 + stem + rc * t.sin(),
                z0 - rc * (1.0 - t.cos()),
            ]);
        }
        Tube {
            faces: vec![None; pts.len()],
            pts,
            d: hd,
            rgb: self.hook_metal.rgb(),
        }
    }

    /// The whole link at `origin` (the outside of the first eye). `flip`
    /// turns the hooks over (they reach out and curl the other way in z).
    pub fn tubes_flipped(&self, origin: [f64; 3], flip: bool) -> Vec<Tube> {
        let xs = self.hook_x();
        let gap = if xs.is_empty() {
            0.0
        } else {
            (self.rod_mm - self.eye_mm) / (self.hooks + 1) as f64
        };
        let mut v = vec![self.rod()];
        for &x in &xs {
            let mut h = self.hook(x, gap / 2.0);
            if flip {
                for p in &mut h.pts {
                    p[2] = -p[2];
                }
            }
            v.push(h);
        }
        for t in &mut v {
            for p in &mut t.pts {
                for k in 0..3 {
                    p[k] += origin[k];
                }
            }
        }
        v
    }

    /// The whole link at `origin`.
    pub fn tubes(&self, origin: [f64; 3]) -> Vec<Tube> {
        self.tubes_flipped(origin, false)
    }

    /// The link as a 3D picture of its own.
    pub fn scene(&self) -> Scene3d {
        let c = [self.rod_mm / 2.0, self.hook_reach_mm / 2.0, 0.0];
        Scene3d {
            tubes: self.tubes([0.0; 3]),
            centre: c,
            shell: [self.rod_mm / 2.0, self.rod_mm / 2.0, self.rod_mm / 2.0, 0.0],
            fit_radius: Some(self.rod_mm / 2.0 + 6.0),
            depth_only: true,
            ..Scene3d::default()
        }
    }

    /// The length of wire each piece needs.
    pub fn cuts(&self) -> LinkCuts {
        let t = self.tubes([0.0; 3]);
        LinkCuts {
            rod_mm: length(&t[0].pts) + CUT_EXTRA_MM,
            hook_mm: t.get(1).map_or(0.0, |h| length(&h.pts) + CUT_EXTRA_MM),
        }
    }

    pub fn write(&self) -> String {
        format!(
            "[LinkType]\n\
             gauge = {}\nmetal = {}\nrod_mm = {}\neye_mm = {}\nhooks = {}\n\
             hook_gauge = {}\nhook_metal = {}\nhook_reach_mm = {}\nhook_eye_mm = {}\n",
            self.gauge,
            self.metal.key(),
            self.rod_mm,
            self.eye_mm,
            self.hooks,
            self.hook_gauge,
            self.hook_metal.key(),
            self.hook_reach_mm,
            self.hook_eye_mm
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
            "hooks" => self.hooks = int(self.hooks as u32) as usize,
            "hook_gauge" => self.hook_gauge = int(self.hook_gauge),
            "hook_metal" => self.hook_metal = Metal::parse(v).unwrap_or(self.hook_metal),
            "hook_reach_mm" => self.hook_reach_mm = num(self.hook_reach_mm),
            "hook_eye_mm" => self.hook_eye_mm = num(self.hook_eye_mm),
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

/// A single row of the same link, each hung on the one before: the hooks of
/// one rod go on the next rod's shaft.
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
        let step = self.link.pitch()[1].max(1.0);
        ((self.length_in * 25.4 / step).round() as usize).clamp(1, MAX_LINKS)
    }

    /// The finished length, inches.
    pub fn length_inches(&self) -> f64 {
        self.count() as f64 * self.link.pitch()[1] / 25.4
    }

    /// Where link `i` starts (mm).
    pub fn origin(&self, i: usize) -> [f64; 3] {
        let p = self.link.pitch();
        [0.0, p[1] * i as f64, if i % 2 == 1 { p[2] } else { 0.0 }]
    }

    pub fn tubes(&self) -> Vec<Tube> {
        (0..self.count())
            .flat_map(|i| self.link.tubes_flipped(self.origin(i), i % 2 == 1))
            .collect()
    }

    /// The chain as one 3D picture, lying along y.
    pub fn scene(&self) -> Scene3d {
        let end = self.origin(self.count() - 1);
        let (w, l) = (
            self.link.rod_mm,
            end[1] + self.link.hook_reach_mm + self.link.rod_mm.min(10.0),
        );
        Scene3d {
            tubes: self.tubes(),
            centre: [w / 2.0, l / 2.0 - 3.0, 0.0],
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
        if l.hooks > 0 {
            add(name(l.hook_gauge, l.hook_metal), cuts.hook_mm * (l.hooks * n) as f64);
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
                r.length_inches, l.rod_mm
            ),
            format!(
                "{n} rods ({:.0} mm each, with an eye at each end) and {} hooks.",
                cuts.rod_mm,
                l.hooks * n
            ),
        ];
        r.cut_list = vec![format!(
            "{n} x rod {}ga {}: cut {:.0} mm",
            l.gauge,
            l.metal.key(),
            cuts.rod_mm
        )];
        if l.hooks > 0 {
            r.cut_list.push(format!(
                "{} x hook {}ga {}: cut {:.0} mm",
                l.hooks * n,
                l.hook_gauge,
                l.hook_metal.key(),
                cuts.hook_mm
            ));
        }
        r.steps = vec![
            format!(
                "Make an eye at each end of every rod, {:.0} mm from end to end.",
                l.rod_mm
            ),
            format!(
                "Make the hooks: bend each round the rod's shaft, then make its eye {:.0} mm out.",
                l.hook_reach_mm
            ),
            "Hang the hooks of the first rod on the shaft of a second rod before closing its eyes, then close them."
                .into(),
            "Repeat, each rod hung on the one before, until the chain is long enough.".into(),
        ];
        r
    }

    pub fn write(&self) -> String {
        format!(
            "[LinkChain]
length = {}
{}",
            self.length_in,
            self.link.write()
        )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_has_rod_and_hooks() {
        for hooks in 0..=MAX_HOOKS {
            let l = LinkType {
                hooks,
                ..LinkType::default()
            };
            let t = l.tubes([0.0; 3]);
            assert_eq!(t.len(), 1 + hooks);
            assert!(t.iter().all(|t| t.pts.len() > 20));
            // The rod spans its length from the outside of one eye to the other.
            let xs: Vec<f64> = t[0].pts.iter().map(|p| p[0]).collect();
            let (lo, hi) = (
                xs.iter().cloned().fold(f64::MAX, f64::min),
                xs.iter().cloned().fold(f64::MIN, f64::max),
            );
            // (the points are the wire's centre line, so add one wire's thickness)
            let outside = hi - lo + t[0].d;
            assert!((outside - l.rod_mm).abs() < 0.2, "rod spans {outside}");
        }
    }

    #[test]
    fn hooks_sit_on_the_shaft_in_order() {
        let l = LinkType {
            hooks: 3,
            ..LinkType::default()
        };
        let x = l.hook_x();
        assert!(x.windows(2).all(|w| w[0] < w[1]));
        assert!(x[0] > l.eye_mm && x[2] < l.rod_mm - l.eye_mm);
    }

    #[test]
    fn wire_needed_grows_with_the_rod() {
        let a = LinkType::default().cuts();
        let b = LinkType {
            rod_mm: 40.0,
            ..LinkType::default()
        }
        .cuts();
        assert!(b.rod_mm > a.rod_mm && a.hook_mm > CUT_EXTRA_MM);
    }

    #[test]
    fn saves_and_loads() {
        let mut l = LinkType {
            rod_mm: 31.0,
            hooks: 2,
            metal: Metal::Brass,
            hook_metal: Metal::SterlingSilver,
            ..LinkType::default()
        };
        l.clamp();
        assert_eq!(LinkType::read(&l.write()), l);
        // Wild values are tamed.
        let wild = LinkType::read("[LinkType]\nrod_mm = 9000\nhooks = 99\ngauge = 2\n");
        assert!(wild.rod_mm <= 80.0 && wild.hooks == MAX_HOOKS && wild.gauge == 14);
    }

    #[test]
    fn scene_has_every_tube() {
        let l = LinkType::default();
        assert_eq!(l.scene().tubes.len(), 1 + l.hooks);
    }

    #[test]
    fn chain_hangs_each_link_on_the_last() {
        let c = LinkChain {
            length_in: 4.0,
            ..LinkChain::default()
        };
        let n = c.count();
        assert!(n > 3 && (c.length_inches() - 4.0).abs() < 0.3);
        assert_eq!(c.tubes().len(), n * (1 + c.link.hooks));
        // The next rod's shaft goes through the hook's eye: the eye's middle is on its shaft.
        let (a, b) = (
            c.link.tubes_flipped(c.origin(0), false),
            c.link.tubes_flipped(c.origin(1), true),
        );
        let eye: Vec<[f64; 3]> = a[1].pts[a[1].pts.len() - 24..].to_vec();
        let mid = |k: usize| {
            (eye.iter().map(|p| p[k]).fold(f64::MAX, f64::min) + eye.iter().map(|p| p[k]).fold(f64::MIN, f64::max))
                / 2.0
        };
        let shaft_z = b[0].pts.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
        assert!(
            (mid(1) - b[0].pts[b[0].pts.len() / 2][1]).abs() < 0.1,
            "eye y {} vs shaft",
            mid(1)
        );
        assert!(shaft_z >= -2.0 && (mid(2) - c.origin(1)[2]).abs() < 0.6);
    }

    #[test]
    fn chain_report_counts_wire_and_saves() {
        let c = LinkChain {
            length_in: 6.0,
            link: LinkType {
                hook_gauge: 22,
                hooks: 2,
                ..LinkType::default()
            },
        };
        let r = c.report();
        assert_eq!(r.items.len(), 2);
        assert!(r.items.iter().all(|i| i.0 > 0 && i.1.starts_with("Wire ")));
        assert!(r.wire_inches > r.length_inches && r.steps.len() == 4);
        assert_eq!(LinkChain::read(&c.write()), c);
        assert_eq!(c.scene().tubes.len(), c.tubes().len());
    }
}
