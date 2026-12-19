//! Layered necklaces and bracelets: several chains, each its own length (and
//! link, and metal), held together by one clasp.
//!
//! A necklace's layers hang from the two sides of the neck as chains do (a
//! catenary), the longest lowest, and meet at the clasp. A bracelet's layers
//! are loops round the wrist, the longest the loosest. Each layer is a
//! [`LinkChain`]; the picture bends it along its path.

use crate::linkchain::{LinkChain, LinkType};
use crate::stone::{Scene3d, Tube};
use crate::wire::{gauge_mm, Metal, WireReport};
use std::f64::consts::{PI, TAU};

/// Most layers.
pub const MAX_LAYERS: usize = 4;

/// A closed oval (as a wrist is), walked by arc length from its top, clockwise.
pub struct OvalPath {
    /// (distance from the top, point, outward direction) round the oval.
    table: Vec<(f64, [f64; 2], [f64; 2])>,
}

/// An oval's half width and depth, mm, for a perimeter `round` (1.3:1, as a cuff's).
pub fn oval_axes(round: f64) -> (f64, f64) {
    let b = round / (PI * (3.0 * 2.3 - (4.9f64 * 4.3).sqrt()));
    (1.3 * b, b)
}

impl OvalPath {
    pub fn new(a: f64, b: f64) -> OvalPath {
        let n = 720;
        let mut table = Vec::with_capacity(n + 1);
        let (mut s, mut prev) = (0.0, [0.0, -b]);
        for i in 0..=n {
            let th = TAU * i as f64 / n as f64;
            let p = [a * th.sin(), -b * th.cos()];
            s += ((p[0] - prev[0]).powi(2) + (p[1] - prev[1]).powi(2)).sqrt();
            prev = p;
            let nn = [p[0] / (a * a), p[1] / (b * b)];
            let nl = (nn[0] * nn[0] + nn[1] * nn[1]).sqrt().max(1e-9);
            table.push((s, p, [nn[0] / nl, nn[1] / nl]));
        }
        OvalPath { table }
    }

    pub fn total(&self) -> f64 {
        self.table.last().map_or(0.0, |t| t.0)
    }

    /// The point and outward direction at distance `u` round from the top.
    pub fn at(&self, u: f64) -> ([f64; 2], [f64; 2]) {
        let n = self.table.len() - 1;
        let u = u.rem_euclid(self.total());
        let k = self.table.partition_point(|t| t.0 < u).clamp(1, n);
        let (p0, p1) = (&self.table[k - 1], &self.table[k]);
        let f = if p1.0 > p0.0 { (u - p0.0) / (p1.0 - p0.0) } else { 0.0 };
        let l = |x: f64, y: f64| x + (y - x) * f;
        let nn = [l(p0.2[0], p1.2[0]), l(p0.2[1], p1.2[1])];
        let nl = (nn[0] * nn[0] + nn[1] * nn[1]).sqrt().max(1e-9);
        ([l(p0.1[0], p1.1[0]), l(p0.1[1], p1.1[1])], [nn[0] / nl, nn[1] / nl])
    }
}

/// A chain hanging from two points `chord` apart on the same level: a catenary
/// of length `len`, walked by distance from the left end.
pub struct Hang {
    chord: f64,
    len: f64,
    a: f64,
}

impl Hang {
    pub fn new(chord: f64, len: f64) -> Hang {
        let len = len.max(chord * 1.001);
        // 2a sinh(chord / 2a) falls as a grows: find the a that gives `len`.
        let (mut lo, mut hi) = (chord * 1e-3, chord * 1e4);
        for _ in 0..80 {
            let a = (lo * hi).sqrt();
            if 2.0 * a * (chord / (2.0 * a)).sinh() > len {
                lo = a;
            } else {
                hi = a;
            }
        }
        Hang {
            chord,
            len,
            a: (lo * hi).sqrt(),
        }
    }

    /// How far the lowest point hangs below the ends, mm.
    pub fn sag(&self) -> f64 {
        self.a * ((self.chord / (2.0 * self.a)).cosh() - 1.0)
    }

    /// The point (x across, y down) and the direction of the chain at distance `u` along.
    pub fn at(&self, u: f64) -> ([f64; 2], [f64; 2]) {
        let s = u.clamp(0.0, self.len) - self.len / 2.0;
        let x = self.a * (s / self.a).asinh();
        let slope = -(x / self.a).sinh();
        let y = self.sag() - self.a * ((x / self.a).cosh() - 1.0);
        let l = (1.0 + slope * slope).sqrt();
        ([x, y], [1.0 / l, slope / l])
    }
}

/// One layer: a chain of its own link and length.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub link: LinkType,
    pub length_in: f64,
}

impl Layer {
    pub fn new(length_in: f64, metal: Metal) -> Layer {
        Layer {
            link: LinkType {
                gauge: 22,
                metal,
                rod_mm: 16.0,
                eye_mm: 3.5,
                barbs: 2,
                barb_gauge: 24,
                barb_metal: metal,
                barb_mm: 3.0,
                barb_wraps: 2.5,
            },
            length_in,
        }
    }

    pub fn chain(&self) -> LinkChain {
        LinkChain {
            link: self.link.clone(),
            length_in: self.length_in,
        }
    }

    /// The chain's length as made (whole links), mm.
    pub fn mm(&self) -> f64 {
        let c = self.chain();
        c.count() as f64 * c.link.pitch_mm()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayerKind {
    #[default]
    Necklace,
    Bracelet,
}

impl LayerKind {
    pub const ALL: [LayerKind; 2] = [LayerKind::Necklace, LayerKind::Bracelet];
    pub fn label(self) -> &'static str {
        match self {
            LayerKind::Necklace => "Necklace",
            LayerKind::Bracelet => "Bracelet",
        }
    }
    fn key(self) -> &'static str {
        match self {
            LayerKind::Necklace => "necklace",
            LayerKind::Bracelet => "bracelet",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layered {
    pub kind: LayerKind,
    pub layers: Vec<Layer>,
    /// A necklace: how far apart the clasp's two sides hang at the neck, mm.
    pub neck_mm: f64,
    /// The jump rings joining each layer's end to the clasp.
    pub ring_gauge: u32,
}

impl Default for Layered {
    fn default() -> Self {
        Layered {
            kind: LayerKind::Necklace,
            layers: vec![
                Layer::new(16.0, Metal::Copper),
                Layer::new(18.0, Metal::Brass),
                Layer::new(21.0, Metal::SterlingSilver),
            ],
            neck_mm: 110.0,
            ring_gauge: 20,
        }
    }
}

impl Layered {
    /// Switches between a necklace and a bracelet, with lengths to suit.
    pub fn set_kind(&mut self, kind: LayerKind) {
        if kind == self.kind {
            return;
        }
        self.kind = kind;
        let lens: &[f64] = if kind == LayerKind::Bracelet {
            &[7.0, 8.0, 9.0, 10.0]
        } else {
            &[16.0, 18.0, 21.0, 24.0]
        };
        for (l, &len) in self.layers.iter_mut().zip(lens) {
            l.length_in = len;
        }
    }

    pub fn clamp(&mut self) {
        self.layers.truncate(MAX_LAYERS);
        if self.layers.is_empty() {
            self.layers.push(Layer::new(16.0, Metal::Copper));
        }
        self.neck_mm = self.neck_mm.clamp(60.0, 200.0);
        self.ring_gauge = self.ring_gauge.clamp(16, 24);
        let (lo, hi) = match self.kind {
            LayerKind::Necklace => ((self.neck_mm * 1.1 / 25.4).max(10.0), 40.0),
            LayerKind::Bracelet => (5.0, 12.0),
        };
        for l in &mut self.layers {
            l.link.clamp();
            l.length_in = ((l.length_in * 4.0).round() / 4.0).clamp(lo.ceil(), hi);
        }
    }

    /// How far apart the layers lie, front to back, mm: the widest rod and a little.
    fn gap(&self) -> f64 {
        // Wide enough that one layer's barbs don't reach into the next.
        self.layers.iter().map(|l| l.link.width()).fold(0.0, f64::max) * 0.6 + 1.0
    }

    /// The finished picture's tubes: every layer along its path, and the clasp bars.
    pub fn tubes(&self) -> Vec<Tube> {
        let mut out = Vec::new();
        let gap = self.gap();
        let mut starts: Vec<[f64; 3]> = Vec::new();
        let mut ends: Vec<[f64; 3]> = Vec::new();
        for (k, layer) in self.layers.iter().enumerate() {
            let chain = layer.chain();
            let (len, w) = (layer.mm(), layer.link.width());
            let z0 = k as f64 * gap;
            // Where a point of the flat chain goes: along the path, across it, and out.
            let place: Box<dyn Fn([f64; 3]) -> [f64; 3]> = match self.kind {
                LayerKind::Necklace => {
                    let hang = Hang::new(self.neck_mm, len);
                    Box::new(move |p| {
                        let (pos, t) = hang.at(p[1]);
                        let side = [-t[1], t[0]];
                        let x = p[0] - w / 2.0;
                        [pos[0] + side[0] * x, pos[1] + side[1] * x, z0 + p[2]]
                    })
                }
                LayerKind::Bracelet => {
                    let (a, b) = oval_axes(len);
                    let oval = OvalPath::new(a, b);
                    Box::new(move |p| {
                        let (pos, out) = oval.at(p[1]);
                        [pos[0] + out[0] * p[2], pos[1] + out[1] * p[2], z0 + p[0] - w / 2.0]
                    })
                }
            };
            for t in chain.tubes() {
                let pts: Vec<[f64; 3]> = t.pts.iter().map(|&p| place(p)).collect();
                out.push(Tube {
                    faces: vec![None; pts.len()],
                    pts,
                    d: t.d,
                    rgb: t.rgb,
                });
            }
            starts.push(place([w / 2.0, 0.0, 0.0]));
            ends.push(place([w / 2.0, len, 0.0]));
        }
        // The clasp: a bar each layer's end hangs on (a necklace's two sides;
        // a bracelet's one, where the ends meet).
        let rgb = self.layers[0].link.metal.rgb();
        let bars: Vec<&Vec<[f64; 3]>> = match self.kind {
            LayerKind::Necklace => vec![&starts, &ends],
            LayerKind::Bracelet => vec![&starts],
        };
        for bar in bars {
            let mut pts = bar.clone();
            if pts.len() == 1 {
                let p = pts[0];
                pts = vec![[p[0], p[1], p[2] - 3.0], [p[0], p[1], p[2] + 3.0]];
            }
            out.push(Tube {
                faces: vec![None; pts.len()],
                pts,
                d: 2.2,
                rgb,
            });
        }
        out
    }

    /// The finished piece as a picture.
    pub fn scene(&self) -> Scene3d {
        let gap = self.gap();
        let depth = (self.layers.len() - 1) as f64 * gap;
        let (centre, reach) = match self.kind {
            LayerKind::Necklace => {
                let sag = self
                    .layers
                    .iter()
                    .map(|l| Hang::new(self.neck_mm, l.mm()).sag())
                    .fold(0.0, f64::max);
                (
                    [0.0, sag / 2.0, depth / 2.0],
                    (self.neck_mm / 2.0).max(sag / 2.0) + 25.0,
                )
            }
            LayerKind::Bracelet => {
                let big = self.layers.iter().map(|l| oval_axes(l.mm()).0).fold(0.0, f64::max);
                ([0.0, 0.0, depth / 2.0], big + 20.0)
            }
        };
        Scene3d {
            tubes: self.tubes(),
            centre,
            shell: [reach, reach, reach, 0.0],
            fit_radius: Some(reach),
            depth_only: true,
            ..Scene3d::default()
        }
    }

    /// What to buy, cut and do.
    pub fn report(&self) -> WireReport {
        let mut r = WireReport::default();
        let name = |g: u32, m: Metal| format!("Wire {}ga {} half-hard (inches)", g, m.key());
        let mut wire: Vec<(String, f64)> = Vec::new();
        let mut add = |k: String, mm: f64| match wire.iter_mut().find(|w| w.0 == k) {
            Some(w) => w.1 += mm,
            None => wire.push((k, mm)),
        };
        let jd = gauge_mm(self.ring_gauge);
        let mut total_links = 0;
        for (k, layer) in self.layers.iter().enumerate() {
            let (c, l) = (layer.chain(), &layer.link);
            let (n, cuts) = (c.count(), l.cuts());
            total_links += n;
            add(name(l.gauge, l.metal), cuts.rod_mm * n as f64);
            if l.barbs > 0 {
                add(name(l.barb_gauge, l.barb_metal), cuts.barb_mm * (l.barbs * n) as f64);
            }
            r.summary.push(format!(
                "Layer {}: {} links, {:.1} in, rods {:.0} mm of {}ga {}.",
                k + 1,
                n,
                layer.mm() / 25.4,
                l.rod_mm,
                l.gauge,
                l.metal.key()
            ));
            r.cut_list.push(format!(
                "Layer {}: {} x rod {}ga {}: cut {:.0} mm",
                k + 1,
                n,
                l.gauge,
                l.metal.key(),
                cuts.rod_mm
            ));
            if l.barbs > 0 {
                r.cut_list.push(format!(
                    "Layer {}: {} x barb {}ga {}: cut {:.0} mm",
                    k + 1,
                    l.barbs * n,
                    l.barb_gauge,
                    l.barb_metal.key(),
                    cuts.barb_mm
                ));
            }
        }
        let total: f64 = wire.iter().map(|w| w.1).sum();
        for (k, mm) in wire {
            r.items.push((((mm / 25.4).ceil() as usize).max(1), k));
        }
        // Each layer's two ends go to the clasp.
        let rings = self.layers.len() * 2;
        r.items.push((
            rings,
            format!(
                "JumpRing {:.0}mm {}ga {}",
                (4.0 + jd * 2.0).round(),
                self.ring_gauge,
                self.layers[0].link.metal.key()
            ),
        ));
        r.items.push((1, format!("Clasp ({} strands)", self.layers.len())));
        r.length_inches = self.layers.iter().map(|l| l.mm()).fold(0.0, f64::max) / 25.4;
        r.wire_inches = total / 25.4;
        r.summary.insert(
            0,
            format!(
                "Layered {}, {} layers ({} links) on one clasp.",
                self.kind.label().to_lowercase(),
                self.layers.len(),
                total_links
            ),
        );
        r.steps = vec![
            "Make the rods and barbs for each layer (see the cut list), one layer at a time.".into(),
            "Hang each layer's rods on one another, as a chain, to its length.".into(),
            format!(
                "Join each layer's two ends to the clasp's {} rings with jump rings.",
                self.layers.len()
            ),
            match self.kind {
                LayerKind::Necklace => "Check how they hang: the shortest layer sits closest to the neck.".into(),
                LayerKind::Bracelet => "Try it on: the longest layer is the loosest.".into(),
            },
        ];
        r
    }

    pub fn write(&self) -> String {
        let mut t = format!(
            "[Layers]\nkind = {}\nneck_mm = {}\nring_gauge = {}\ncount = {}\n",
            self.kind.key(),
            self.neck_mm,
            self.ring_gauge,
            self.layers.len()
        );
        for (i, l) in self.layers.iter().enumerate() {
            t += &format!("[Layer{}]\nlength = {}\n", i + 1, l.length_in);
            t += &l
                .link
                .write()
                .replacen("[LinkType]", &format!("[LayerLink{}]", i + 1), 1);
        }
        t
    }

    pub fn read(text: &str) -> Layered {
        let mut s = Layered::default();
        let mut count = s.layers.len();
        let mut section = String::new();
        let mut lens: Vec<Option<f64>> = Vec::new();
        let mut links: Vec<String> = Vec::new();
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line.to_lowercase();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            if section == "[layers]" {
                match k {
                    "kind" => {
                        if let Some(x) = LayerKind::ALL.into_iter().find(|x| x.key() == v.to_lowercase()) {
                            s.kind = x;
                        }
                    }
                    "neck_mm" => s.neck_mm = v.parse().unwrap_or(s.neck_mm),
                    "ring_gauge" => s.ring_gauge = v.parse().unwrap_or(s.ring_gauge),
                    "count" => count = v.parse::<usize>().unwrap_or(count).clamp(1, MAX_LAYERS),
                    _ => {}
                }
            } else if let Some(i) = section
                .strip_prefix("[layer")
                .and_then(|x| x.strip_suffix(']'))
                .and_then(|x| x.parse::<usize>().ok())
            {
                if k == "length" && i >= 1 {
                    lens.resize(lens.len().max(i), None);
                    lens[i - 1] = v.parse().ok();
                }
            } else if let Some(i) = section
                .strip_prefix("[layerlink")
                .and_then(|x| x.strip_suffix(']'))
                .and_then(|x| x.parse::<usize>().ok())
            {
                if i >= 1 {
                    links.resize(links.len().max(i), String::new());
                    links[i - 1] += &format!("{k} = {v}\n");
                }
            }
        }
        let base = Layered::default();
        s.layers = (0..count)
            .map(|i| {
                let mut l = base
                    .layers
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| Layer::new(18.0, Metal::Copper));
                if let Some(Some(len)) = lens.get(i) {
                    l.length_in = *len;
                }
                if let Some(txt) = links.get(i) {
                    l.link = LinkType::read(&format!("[LinkType]\n{txt}"));
                }
                l
            })
            .collect();
        s.clamp();
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hanging_chain_has_its_length_and_ends() {
        for (chord, len) in [(110.0, 400.0), (110.0, 120.0), (80.0, 700.0)] {
            let h = Hang::new(chord, len);
            let (a, b) = (h.at(0.0).0, h.at(len).0);
            assert!(
                (a[0] + chord / 2.0).abs() < 0.01 && (b[0] - chord / 2.0).abs() < 0.01,
                "ends {a:?} {b:?}"
            );
            assert!(a[1].abs() < 0.01 && b[1].abs() < 0.01);
            // Walking it in small steps adds up to its length.
            let mut s = 0.0;
            let mut prev = h.at(0.0).0;
            for i in 1..=2000 {
                let p = h.at(len * i as f64 / 2000.0).0;
                s += ((p[0] - prev[0]).powi(2) + (p[1] - prev[1]).powi(2)).sqrt();
                prev = p;
            }
            assert!((s - len.max(chord * 1.001)).abs() < len * 0.002, "walked {s} of {len}");
        }
    }

    #[test]
    fn longer_layers_hang_lower() {
        let l = Layered::default();
        let sags: Vec<f64> = l.layers.iter().map(|x| Hang::new(l.neck_mm, x.mm()).sag()).collect();
        assert!(sags.windows(2).all(|w| w[0] < w[1]), "{sags:?}");
    }

    #[test]
    fn every_kind_makes_layers_and_a_clasp() {
        for kind in LayerKind::ALL {
            for n in 1..=MAX_LAYERS {
                let mut l = Layered::default();
                l.set_kind(kind);
                l.layers.truncate(n);
                l.clamp();
                let tubes = l.tubes();
                let chains: usize = l.layers.iter().map(|x| x.chain().tubes().len()).sum();
                let bars = if kind == LayerKind::Necklace { 2 } else { 1 };
                assert_eq!(tubes.len(), chains + bars);
                assert!(tubes
                    .iter()
                    .flat_map(|t| t.pts.iter())
                    .all(|p| p.iter().all(|v| v.is_finite())));
                let r = l.report();
                assert!(r.items.iter().any(|i| i.1.starts_with("Clasp")) && r.steps.len() == 4);
                assert!(l.scene().fit_radius.unwrap() > 20.0);
            }
        }
    }

    #[test]
    fn layers_meet_at_the_clasp() {
        let l = Layered::default();
        let t = l.tubes();
        // The necklace's bar runs through every layer's start.
        let bar = &t[t.len() - 2];
        assert_eq!(bar.pts.len(), l.layers.len());
        assert!(
            bar.pts
                .iter()
                .all(|p| (p[0] + l.neck_mm / 2.0).abs() < 0.01 && p[1].abs() < 0.01),
            "{:?}",
            bar.pts
        );
    }

    #[test]
    fn saves_and_loads() {
        let mut l = Layered::default();
        l.layers[1].link.barbs = 3;
        l.layers[1].link.metal = Metal::Bronze;
        l.layers.push(Layer::new(24.0, Metal::Copper));
        l.neck_mm = 120.0;
        l.clamp();
        assert_eq!(Layered::read(&l.write()), l);
        let mut b = Layered::default();
        b.set_kind(LayerKind::Bracelet);
        b.clamp();
        assert_eq!(Layered::read(&b.write()), b);
        let wild = Layered::read("[Layers]\ncount = 99\nneck_mm = 5\n");
        assert!(wild.layers.len() == MAX_LAYERS && wild.neck_mm == 60.0);
    }
}
