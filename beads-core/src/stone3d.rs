//! Stone Wraps in 3D: the finished piece as a model you can turn round.
//!
//! The same geometry as the front-view drawing, given depth: wire over the
//! front lies on the stone's dome, wire across the back lies flat against its
//! back, frame wires stack round its edge, and the bail folds over its rod to
//! the back. The stone is a domed mesh with a short straight edge and a flat
//! back. Everything is in millimetres: x to the right, y down, z towards you.
//!
//! [`View3d`] turns the model and lists what to draw, farthest first (a
//! painter's algorithm), so the app can draw it with its own 2D tools and the
//! core can make a picture of it.

use super::*;

/// A wire as a tube through 3D points.
#[derive(Clone, Debug)]
pub struct Tube {
    pub pts: Vec<[f64; 3]>,
    pub d: f64,
    pub rgb: [u8; 3],
    /// Which way the stone's surface faces where each point lies on it
    /// (None: not on the stone, e.g. the bail).
    pub faces: Vec<Option<[f64; 3]>>,
}

/// The stone: a mesh whose front dome carries the stone picture.
#[derive(Clone, Debug, Default)]
pub struct StoneMesh {
    pub verts: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    /// Where each vertex is on the stone picture (0-1); only used on the dome.
    pub uv: Vec<[f32; 2]>,
    /// Triangles, and whether each is on the patterned dome.
    pub tris: Vec<([usize; 3], bool)>,
    /// The colour of the back and the edge.
    pub side_rgb: [u8; 3],
    /// Plain triangles from this one on are this colour instead (a ring
    /// mandrel added to the stone's mesh).
    pub other: Option<(usize, [u8; 3])>,
}

/// The finished piece in 3D.
#[derive(Clone, Debug, Default)]
pub struct Scene3d {
    pub stone: StoneMesh,
    pub tubes: Vec<Tube>,
    /// The necklace's centre bead (split bail): centre, radius, colour.
    pub bead: Option<([f64; 3], f64, [u8; 3])>,
    /// More round beads (beaded bangles and cuffs): centre, radius, colour.
    pub beads: Vec<([f64; 3], f64, [u8; 3])>,
    /// The point it turns round.
    pub centre: [f64; 3],
    /// The stone's half-sizes and the height of the middle of its edge: an
    /// egg shape round it says which way the stone faces at any point.
    pub shell: [f64; 4],
    /// A fixed size to fit the view to (an animation keeps one size).
    pub fit_radius: Option<f64>,
    /// No stone to draw around: everything is simply drawn farthest first.
    pub depth_only: bool,
}

/// One thing to draw, in view coordinates (mm, x right, y down).
#[derive(Clone, Debug)]
pub enum Item3d {
    /// A triangle of the stone, with each corner's place on the stone
    /// picture and its brightness. Untextured triangles use `rgb`.
    Tri {
        pts: [(f64, f64); 3],
        uv: [[f32; 2]; 3],
        shade: [f32; 3],
        textured: bool,
        rgb: [u8; 3],
    },
    /// A piece of wire (a few mm of it): dark edge, body and highlight strokes along `pts`.
    Seg {
        pts: Vec<(f64, f64)>,
        d: f64,
        edge: [u8; 3],
        body: [u8; 3],
        light: [u8; 3],
        /// When not empty: the dark edge runs the whole piece, and the body
        /// and highlight follow these points instead, reaching half a wire
        /// into the pieces either side (so whichever is drawn later covers
        /// the join). Used where wires lie side by side (rings).
        ext: Vec<(f64, f64)>,
    },
    /// A round bead.
    Ball { c: (f64, f64), r: f64, rgb: [u8; 3] },
}

/// How the model is turned: round the upright axis (`yaw`), then tipped
/// towards or away from you (`pitch`), in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View3d {
    pub yaw: f64,
    pub pitch: f64,
}

/// A point (or direction) turned into view space: round the vertical by `yaw`, then tipped by `pitch`.
fn view_rotate(view: View3d, v: [f64; 3]) -> [f64; 3] {
    let (cy, sy) = (view.yaw.cos(), view.yaw.sin());
    let (cp, sp) = (view.pitch.cos(), view.pitch.sin());
    let (x, y, z) = (v[0], v[1], v[2]);
    let (x1, z1) = (x * cy + z * sy, -x * sy + z * cy);
    let (y2, z2) = (y * cp - z1 * sp, y * sp + z1 * cp);
    [x1, y2, z2]
}

pub(crate) fn norm3(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// The stone's shape in 3D: outline, edge height, dome height.
pub(crate) struct Body {
    outline: Vec<(f64, f64)>,
    edge: f64,
    top: f64,
    reach: f64,
}

impl Body {
    pub(crate) fn new(w: &StoneWrap) -> Self {
        let t = w.thick_mm.clamp(1.0, 20.0);
        let (sw, sh) = (w.width_mm.clamp(8.0, 80.0), w.height_mm.clamp(8.0, 80.0));
        Body {
            outline: w.outline(180),
            edge: (0.3 * t).max(0.8).min(t * 0.6),
            top: t,
            reach: sw.min(sh) / 2.0 * 0.9,
        }
    }
    /// Height of the dome at (x, y), or None outside the stone.
    pub(crate) fn dome(&self, x: f64, y: f64) -> Option<f64> {
        if !inside(&self.outline, (x, y)) {
            return None;
        }
        let t = (edge_dist(&self.outline, (x, y)) / self.reach).clamp(0.0, 1.0);
        let u = 1.0 - t;
        Some(self.edge + (self.top - self.edge) * (1.0 - u * u).max(0.0).sqrt())
    }
    /// The outward direction of the outline nearest (x, y), flat.
    fn outward(&self, x: f64, y: f64) -> [f64; 3] {
        let n = self.outline.len();
        let mut best = (f64::MAX, [1.0, 0.0, 0.0]);
        for i in 0..n {
            let (a, b) = (self.outline[i], self.outline[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = (dx * dx + dy * dy).max(1e-12);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / l2).clamp(0.0, 1.0);
            let d = (x - a.0 - t * dx).hypot(y - a.1 - t * dy);
            if d < best.0 {
                // The outline runs top, left, bottom, right: out is (-dy, dx).
                best = (d, norm3([-dy, dx, 0.0]));
            }
        }
        best.1
    }

    /// Which way the stone's surface faces where a wire point lies on it:
    /// the dome's slope on the front, straight back on the back, out at the
    /// edge. None for points away from the stone (the bundle, bail, spirals).
    pub(crate) fn facing(&self, p: [f64; 3]) -> Option<[f64; 3]> {
        let (x, y, z) = (p[0], p[1], p[2]);
        let near = edge_dist(&self.outline, (x, y));
        let inside = inside(&self.outline, (x, y));
        if !inside && near > 3.0 {
            return None;
        }
        let out = self.outward(x, y);
        if inside && z >= self.edge * 0.75 {
            let e = 0.3;
            let h = |x: f64, y: f64| self.dome(x, y).unwrap_or(self.edge);
            return Some(norm3([
                -(h(x + e, y) - h(x - e, y)) / (2.0 * e),
                -(h(x, y + e) - h(x, y - e)) / (2.0 * e),
                1.0,
            ]));
        }
        if inside && z <= self.edge * 0.25 {
            let k = (1.0 - near / 1.2).clamp(0.0, 1.0);
            return Some(norm3([out[0] * k, out[1] * k, -(1.0 - k)]));
        }
        // At the edge: out, tipped forwards or back by how far in front of or
        // behind the middle of the edge it is.
        let tip = (z - self.edge / 2.0) / (self.edge / 2.0).max(0.5);
        Some(norm3([out[0], out[1], tip.clamp(-1.5, 1.5)]))
    }

    /// A wire of radius `r` lying over the front at (x, y).
    fn front(&self, x: f64, y: f64, r: f64) -> f64 {
        self.dome(x, y).map_or(self.edge / 2.0 + r, |z| z + r)
    }
    /// A wire of radius `r` lying across the back at (x, y): flat on the
    /// back, rising to the middle of the edge where it goes round it.
    fn back(&self, x: f64, y: f64, r: f64) -> f64 {
        if !inside(&self.outline, (x, y)) {
            return self.edge / 2.0;
        }
        let d = edge_dist(&self.outline, (x, y));
        let k = (1.0 - d / 1.2).clamp(0.0, 1.0);
        -r + (self.edge / 2.0 + r) * k
    }
}

pub(super) fn inside(poly: &[(f64, f64)], p: (f64, f64)) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
    }
    c
}

pub(super) fn edge_dist(poly: &[(f64, f64)], p: (f64, f64)) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 {
                (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
        })
        .fold(f64::MAX, f64::min)
}

/// Points every `step` mm along a path (and its corners).
pub(crate) fn resample(p: &[(f64, f64)], step: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for k in 0..p.len() {
        if k == 0 {
            out.push(p[0]);
            continue;
        }
        let (a, b) = (p[k - 1], p[k]);
        let l = (b.0 - a.0).hypot(b.1 - a.1);
        let n = (l / step).ceil().max(1.0) as usize;
        for q in 1..=n {
            let t = q as f64 / n as f64;
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    out
}

/// Turns of wire round a bundle: centre `c`, along `t`, the bundle's cross
/// section reaching `ra` along `u` and `rb` along `v`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn coil3(
    c: [f64; 3],
    t: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
    ra: f64,
    rb: f64,
    d: f64,
    turns: u32,
) -> Vec<[f64; 3]> {
    let turns = turns.max(1) as f64;
    let n = (turns * 28.0) as usize;
    (0..=n)
        .map(|k| {
            let f = k as f64 / n as f64;
            let a = f * turns * TAU;
            let along = (f - 0.5) * turns * d * 1.1;
            let (ca, sa) = (a.cos() * ra, a.sin() * rb);
            [
                c[0] + t[0] * along + u[0] * ca + v[0] * sa,
                c[1] + t[1] * along + u[1] * ca + v[1] * sa,
                c[2] + t[2] * along + u[2] * ca + v[2] * sa,
            ]
        })
        .collect()
}

impl StoneWrap {
    /// The finished piece as a 3D model.
    pub fn scene3d(&self, metal: Metal) -> Scene3d {
        if self.is_tree() {
            return self.tree_scene(metal);
        }
        if self.is_drilled() {
            return self.brio_scene(metal);
        }
        let geo = self.geo();
        let body = Body::new(self);
        let (n, df, db, sp) = (self.n(), self.df(), self.db(), self.sp());
        let rgb = metal.rgb();
        let (rf, rbd) = (df / 2.0, db / 2.0);
        let mut tubes: Vec<Tube> = Vec::new();
        let mut tube = |pts: Vec<[f64; 3]>, d: f64| {
            if pts.len() > 1 {
                tubes.push(Tube {
                    pts,
                    d,
                    rgb,
                    faces: vec![],
                });
            }
        };
        let em = body.edge / 2.0;
        // Where each wire starts at the top, in 3D (for its ends).
        let mut starts: Vec<f64> = vec![em; n];

        match self.style {
            WrapStyle::Frame => {
                // The wires stack round the edge, front to back.
                let path = resample(&geo.wires[0], 0.6);
                for (i, start) in starts.iter_mut().enumerate() {
                    let z = em + (i as f64 - (n as f64 - 1.0) / 2.0) * sp;
                    *start = z;
                    tube(path.iter().map(|&(x, y)| [x, y, z]).collect(), df);
                }
                // Bindings: turns round the band of wires.
                let hz = (n as f64 - 1.0) / 2.0 * sp + rf + rbd;
                let mid = &geo.wires[0];
                let pm = path_len(&geo.mid);
                for &s in &geo.bind_s {
                    let s = s * path_len(mid) / pm;
                    let (p, t) = point_at(mid, s);
                    let out = [-t.1, t.0, 0.0];
                    tube(
                        coil3(
                            [p.0, p.1, em],
                            [t.0, t.1, 0.0],
                            out,
                            [0.0, 0.0, 1.0],
                            rf + rbd,
                            hz,
                            db,
                            self.wraps,
                        ),
                        db,
                    );
                }
                // Prongs: the front wire lifted over the front, the back wire over the back.
                let (zf, zb) = (starts[n - 1], starts[0]);
                for &s in &geo.prong_s {
                    let s = s * path_len(mid) / pm;
                    let (p, t) = point_at(mid, s);
                    let inw = (t.1, -t.0);
                    let (w, depth) = (0.75, 1.9);
                    let mut u = vec![(p.0 - t.0 * w, p.1 - t.1 * w)];
                    let tip = (p.0 + inw.0 * depth, p.1 + inw.1 * depth);
                    for k in 0..=12 {
                        let a = PI * k as f64 / 12.0;
                        u.push((
                            tip.0 - t.0 * w * a.cos() + inw.0 * w * a.sin(),
                            tip.1 - t.1 * w * a.cos() + inw.1 * w * a.sin(),
                        ));
                    }
                    u.push((p.0 + t.0 * w, p.1 + t.1 * w));
                    let u = resample(&u, 0.4);
                    tube(
                        u.iter().map(|&(x, y)| [x, y, body.front(x, y, rf).max(zf)]).collect(),
                        df,
                    );
                    tube(
                        u.iter().map(|&(x, y)| [x, y, body.back(x, y, rf).min(zb)]).collect(),
                        df,
                    );
                }
            }
            WrapStyle::Cage | WrapStyle::Freeform | WrapStyle::Briolette | WrapStyle::Drop | WrapStyle::Tree => {
                for (i, (w, hid)) in geo.wires.iter().zip(&geo.hidden).enumerate() {
                    let edge_wire = self.style == WrapStyle::Cage && i == 0;
                    // Split the wire at its back crossings, so each piece keeps its side.
                    let total = path_len(w);
                    let mut cuts = vec![0.0, total];
                    for &(a, b) in hid {
                        cuts.extend([a, b]);
                    }
                    cuts.sort_by(f64::total_cmp);
                    let mut pts: Vec<[f64; 3]> = Vec::new();
                    for c in cuts.windows(2) {
                        if c[1] - c[0] < 1e-6 {
                            continue;
                        }
                        let m = (c[0] + c[1]) / 2.0;
                        let behind = hid.iter().any(|&(a, b)| m >= a && m <= b);
                        for (x, y) in resample(&sub_path(w, c[0], c[1]), 0.5) {
                            let z = if behind {
                                body.back(x, y, rf)
                            } else if edge_wire {
                                em
                            } else {
                                body.front(x, y, rf)
                            };
                            pts.push([x, y, z]);
                        }
                    }
                    tube(pts, df);
                }
                if self.style == WrapStyle::Cage {
                    // The binding where the wires cross, under the stone.
                    if let Some(&s) = geo.bind_s.first() {
                        let (p, _) = point_at(&geo.wires[0], s * path_len(&geo.wires[0]) / path_len(&geo.mid));
                        tube(
                            coil3(
                                [p.0, p.1, em],
                                [0.0, 1.0, 0.0],
                                [1.0, 0.0, 0.0],
                                [0.0, 0.0, 1.0],
                                df * 1.4,
                                df * 1.4,
                                db,
                                self.wraps,
                            ),
                            db,
                        );
                    }
                    // Belts: across the front over the dome, back across the back.
                    for (y, wl, xs) in &geo.belts {
                        let line = resample(&[(-wl - rbd, *y), (wl + rbd, *y)], 0.5);
                        tube(line.iter().map(|&(x, y)| [x, y, body.front(x, y, rbd)]).collect(), db);
                        tube(line.iter().map(|&(x, y)| [x, y, body.back(x, y, rbd)]).collect(), db);
                        for &x in xs {
                            let z = body.front(x, *y, rf);
                            tube(
                                coil3(
                                    [x, *y, z],
                                    [1.0, 0.0, 0.0],
                                    [0.0, 1.0, 0.0],
                                    [0.0, 0.0, 1.0],
                                    rf + rbd,
                                    rf + rbd,
                                    db,
                                    2,
                                ),
                                db,
                            );
                        }
                    }
                }
                // Freeform: the spiral on the front, and its tail's turns round a wire.
                if let Some((path, anchor, t)) = &geo.deco {
                    let p = resample(path, 0.4);
                    tube(p.iter().map(|&(x, y)| [x, y, body.front(x, y, rf)]).collect(), df);
                    let z = body.front(anchor.0, anchor.1, rf);
                    tube(
                        coil3(
                            [anchor.0, anchor.1, z],
                            [t.0, t.1, 0.0],
                            [-t.1, t.0, 0.0],
                            [0.0, 0.0, 1.0],
                            df,
                            df,
                            df,
                            2,
                        ),
                        df,
                    );
                }
            }
        }

        // Ends above the stone: into the bundle, then the bail or a spiral.
        let (y0, y1, half) = geo.bundle;
        let (bead_r, cord_y) = self.bail_cord(y1);
        let rb = (self.bail_mm.clamp(2.0, 12.0) + df) / 2.0;
        let cz = em - rb;
        for (i, start, end) in &geo.ends {
            let z0 = starts[*i];
            let path = resample(&end.path, 0.4);
            let first = path_len(&end.path[..2.min(end.path.len())]).max(1e-9);
            let mut s = 0.0;
            let mut pts: Vec<[f64; 3]> = Vec::new();
            for (k, &(x, y)) in path.iter().enumerate() {
                if k > 0 {
                    s += (x - path[k - 1].0).hypot(y - path[k - 1].1);
                }
                if end.bail && y < cord_y {
                    break;
                }
                let f = (s / first).min(1.0);
                pts.push([x, y, z0 + (em - z0) * f]);
            }
            if end.bail {
                // Up to the rod, over it, and down the back behind the way it came.
                let x = pts.last().map_or(0.0, |p| p[0]);
                pts.push([x, cord_y, em]);
                for k in 1..=20 {
                    let a = PI * k as f64 / 20.0;
                    pts.push([x, cord_y - rb * a.sin(), cz + rb * a.cos()]);
                }
                // Down the back the way it came, closing in on the bundle, to just
                // above the top binding; then twice round the bundle, and trimmed.
                // The two ends wrap one above the other.
                let zb = em - 2.0 * rb;
                let touch = em - df;
                let side = if *start { -1.0 } else { 1.0 };
                let wrap_y = y1 - 0.5 - df * 1.2 * if *start { 0.0 } else { 2.2 };
                let back: Vec<(f64, f64)> = path
                    .iter()
                    .rev()
                    .filter(|p| p.1 >= cord_y && p.1 <= wrap_y)
                    .copied()
                    .collect();
                let nb = back.len().max(2) as f64 - 1.0;
                for (k, &(x, y)) in back.iter().enumerate() {
                    let f = k as f64 / nb;
                    pts.push([x, y, zb + (touch - zb) * f]);
                }
                // Round the bundle (half-width `half`, a wire thick), starting at the back.
                let (ra, rz) = (half + rf, df);
                let steps = 56;
                for k in 0..=steps {
                    let f = k as f64 / steps as f64;
                    let a = -PI / 2.0 + side * f * 2.0 * TAU;
                    pts.push([ra * a.cos(), wrap_y - f * 2.0 * df * 1.1, em + rz * a.sin()]);
                }
            }
            tube(pts, df);
        }
        // The binding round the bundle.
        let turns = self.wraps.max(1);
        let yc = (y0 + y1) / 2.0;
        tube(
            coil3(
                [0.0, yc, em],
                [0.0, -1.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                half + rbd,
                rf + rbd,
                db,
                turns,
            ),
            db,
        );
        // The necklace through the bail, and its centre bead.
        let reach = (half + 7.0).max(bead_r + 7.0);
        tubes.push(Tube {
            faces: vec![],
            pts: vec![[-reach, cord_y, cz], [reach, cord_y, cz]],
            d: 1.5,
            rgb: [150, 146, 140],
        });
        let bead = (bead_r > 0.0).then_some(([0.0, cord_y, cz], bead_r, [40, 38, 44]));

        // Which way the stone faces under each point of wire.
        for t in &mut tubes {
            t.faces = t.pts.iter().map(|p| body.facing(*p)).collect();
        }
        let stone = self.stone_mesh(&body);
        let (sh, top) = (self.height_mm.clamp(8.0, 80.0), cord_y - rb);
        let sw = self.width_mm.clamp(8.0, 80.0);
        Scene3d {
            stone,
            tubes,
            bead,
            centre: [0.0, (top + sh / 2.0) / 2.0, body.top / 3.0],
            shell: [sw / 2.0, sh / 2.0, body.top / 2.0, em],
            ..Scene3d::default()
        }
    }

    /// The stone: dome rings from the edge to the middle, the straight edge, and the flat back.
    pub(crate) fn stone_mesh(&self, body: &Body) -> StoneMesh {
        let (w, h) = (self.width_mm.clamp(8.0, 80.0), self.height_mm.clamp(8.0, 80.0));
        let ring = resample_closed(
            &{
                let mut o = body.outline.clone();
                o.push(o[0]);
                o
            },
            96,
        );
        let m = ring.len();
        let rings = 12;
        let mut mesh = StoneMesh::default();
        let uv_of = |x: f64, y: f64| -> [f32; 2] {
            // A little in from the edge, where the picture fades out.
            [(0.5 + x / w * 0.97) as f32, (0.5 + y / h * 0.97) as f32]
        };
        let normal_at = |x: f64, y: f64| -> [f64; 3] {
            let e = 0.3;
            let z = |x: f64, y: f64| body.dome(x, y).unwrap_or(body.edge);
            norm3([
                -(z(x + e, y) - z(x - e, y)) / (2.0 * e),
                -(z(x, y + e) - z(x, y - e)) / (2.0 * e),
                1.0,
            ])
        };
        // Dome: ring r at fraction (1 - r/rings) of the way out.
        let mut idx = vec![vec![0usize; m]; rings];
        for (r, row) in idx.iter_mut().enumerate() {
            let k = 1.0 - r as f64 / rings as f64;
            for (j, &(x, y)) in ring.iter().enumerate() {
                let (x, y) = (x * k, y * k);
                let z = if r == 0 {
                    body.edge
                } else {
                    body.dome(x, y).unwrap_or(body.edge)
                };
                row[j] = mesh.verts.len();
                mesh.verts.push([x, y, z]);
                mesh.normals.push(normal_at(x, y));
                mesh.uv.push(uv_of(x, y));
            }
        }
        let tip = mesh.verts.len();
        mesh.verts.push([0.0, 0.0, body.dome(0.0, 0.0).unwrap_or(body.top)]);
        mesh.normals.push([0.0, 0.0, 1.0]);
        mesh.uv.push(uv_of(0.0, 0.0));
        for r in 0..rings {
            for j in 0..m {
                let j2 = (j + 1) % m;
                if r + 1 < rings {
                    let (a, b, c, d) = (idx[r][j], idx[r][j2], idx[r + 1][j], idx[r + 1][j2]);
                    mesh.tris.push(([a, c, b], true));
                    mesh.tris.push(([b, c, d], true));
                } else {
                    mesh.tris.push(([idx[r][j], tip, idx[r][j2]], true));
                }
            }
        }
        // The edge: straight up from the back to where the dome starts.
        let base = mesh.verts.len();
        for (j, &(x, y)) in ring.iter().enumerate() {
            let (a, b) = (ring[(j + m - 1) % m], ring[(j + 1) % m]);
            let out = norm3([-(b.1 - a.1), b.0 - a.0, 0.0]);
            for z in [0.0, body.edge] {
                mesh.verts.push([x, y, z]);
                mesh.normals.push(out);
                mesh.uv.push([0.5, 0.5]);
            }
        }
        for j in 0..m {
            let j2 = (j + 1) % m;
            let (a0, a1, b0, b1) = (base + 2 * j, base + 2 * j + 1, base + 2 * j2, base + 2 * j2 + 1);
            mesh.tris.push(([a0, b0, a1], false));
            mesh.tris.push(([a1, b0, b1], false));
        }
        // The flat back, in rings too (small pieces sort well against the wire on it).
        let mut bidx = vec![vec![0usize; m]; rings];
        for (r, row) in bidx.iter_mut().enumerate() {
            let k = 1.0 - r as f64 / rings as f64;
            for (j, &(x, y)) in ring.iter().enumerate() {
                row[j] = mesh.verts.len();
                mesh.verts.push([x * k, y * k, 0.0]);
                mesh.normals.push([0.0, 0.0, -1.0]);
                mesh.uv.push([0.5, 0.5]);
            }
        }
        let mid = mesh.verts.len();
        mesh.verts.push([0.0, 0.0, 0.0]);
        mesh.normals.push([0.0, 0.0, -1.0]);
        mesh.uv.push([0.5, 0.5]);
        for r in 0..rings {
            for j in 0..m {
                let j2 = (j + 1) % m;
                if r + 1 < rings {
                    let (a, b, c, d) = (bidx[r][j], bidx[r][j2], bidx[r + 1][j], bidx[r + 1][j2]);
                    mesh.tris.push(([a, b, c], false));
                    mesh.tris.push(([b, d, c], false));
                } else {
                    mesh.tris.push(([bidx[r][j], bidx[r][j2], mid], false));
                }
            }
        }
        // Make every triangle face outwards (by its normal).
        for (t, _) in &mut mesh.tris {
            let (a, b, c) = (mesh.verts[t[0]], mesh.verts[t[1]], mesh.verts[t[2]]);
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let want = mesh.normals[t[0]];
            if n[0] * want[0] + n[1] * want[1] + n[2] * want[2] < 0.0 {
                t.swap(1, 2);
            }
        }
        // The side colour: the stone picture's average colour, a little darker.
        let pic = self.stone_picture();
        let (mut sum, mut cnt) = ([0.0f64; 3], 0.0);
        for px in pic.pixels.chunks(4) {
            if px[3] > 200 {
                for c in 0..3 {
                    sum[c] += px[c] as f64;
                }
                cnt += 1.0;
            }
        }
        mesh.side_rgb = if cnt > 0.0 {
            sum.map(|v| (v / cnt * 0.85) as u8)
        } else {
            [128, 128, 128]
        };
        mesh
    }
}

impl Scene3d {
    /// Where a point of the model falls in this view: (x right, y down) in mm from the turning point,
    /// the same place [`Scene3d::items`] draws it.
    pub fn project(&self, view: View3d, p: [f64; 3]) -> (f64, f64) {
        let c = self.centre;
        let v = view_rotate(view, [p[0] - c[0], p[1] - c[1], p[2] - c[2]]);
        (v[0], v[1])
    }

    /// Everything to draw from this view, farthest first, in mm (x right,
    /// y down) with the turning point at 0, 0.
    pub fn items(&self, view: View3d) -> Vec<Item3d> {
        let c = self.centre;
        // Turn a point (or direction) into view space.
        let rot = |v: [f64; 3]| view_rotate(view, v);
        let at = |p: [f64; 3]| rot([p[0] - c[0], p[1] - c[1], p[2] - c[2]]);
        // Light from the top left, in front: fixed to the viewer.
        let light = norm3([-0.45, -0.6, 0.65]);
        // The stone is round-backed, so: wire on the side of it facing away is
        // drawn first, then the stone, then the wire on the side facing you.
        // Which side a point is on comes from the egg shape round the stone.
        let [ea, eb, ec, ez] = self.shell;
        let facing = |p: [f64; 3]| -> bool {
            let n = rot([p[0] / (ea * ea), p[1] / (eb * eb), (p[2] - ez) / (ec * ec)]);
            n[2] >= 0.0
        };
        let mut behind: Vec<(f64, Item3d)> = Vec::new();
        let mut items: Vec<(f64, Item3d)> = Vec::new();
        let mut front: Vec<(f64, Item3d)> = Vec::new();

        let sm = &self.stone;
        let vs: Vec<[f64; 3]> = sm.verts.iter().map(|&v| at(v)).collect();
        let shade: Vec<f32> = sm
            .normals
            .iter()
            .map(|&nv| {
                let n = rot(nv);
                let d = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
                (0.45 + 0.6 * d) as f32
            })
            .collect();
        for (ti, &(t, textured)) in sm.tris.iter().enumerate() {
            let (a, b, cc) = (vs[t[0]], vs[t[1]], vs[t[2]]);
            // Facing away: hidden. (The view-space normal's z is this cross product.)
            let cross = (b[0] - a[0]) * (cc[1] - a[1]) - (b[1] - a[1]) * (cc[0] - a[0]);
            if cross <= 0.0 {
                continue;
            }
            let depth = (a[2] + b[2] + cc[2]) / 3.0;
            items.push((
                depth,
                Item3d::Tri {
                    pts: [(a[0], a[1]), (b[0], b[1]), (cc[0], cc[1])],
                    uv: [sm.uv[t[0]], sm.uv[t[1]], sm.uv[t[2]]],
                    shade: [shade[t[0]], shade[t[1]], shade[t[2]]],
                    textured,
                    rgb: match sm.other {
                        Some((from, rgb)) if ti >= from => rgb,
                        _ => sm.side_rgb,
                    },
                },
            ));
        }
        for tb in &self.tubes {
            let ps: Vec<[f64; 3]> = tb.pts.iter().map(|&p| at(p)).collect();
            if ps.len() < 2 {
                continue;
            }
            // Which side of the stone each little segment is on (towards you or
            // away), from which way the stone faces under it.
            let side: Vec<bool> = (1..ps.len())
                .map(|k| {
                    let (fa, fb) = (
                        tb.faces.get(k - 1).copied().flatten(),
                        tb.faces.get(k).copied().flatten(),
                    );
                    match (fa, fb) {
                        (Some(a), Some(b)) => rot(norm3([a[0] + b[0], a[1] + b[1], a[2] + b[2]]))[2] >= 0.0,
                        (Some(n), None) | (None, Some(n)) => rot(n)[2] >= 0.0,
                        (None, None) => {
                            let (a, b) = (tb.pts[k - 1], tb.pts[k]);
                            facing([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0])
                        }
                    }
                })
                .collect();
            // Pieces of a few mm, never on both sides at once: short enough to sort
            // well against what they pass over, long enough to look smooth.
            // Thin wire in tight turns is cut finer, so its turns sort well.
            let piece = if self.depth_only {
                (tb.d * 0.8).max(0.5)
            } else if tb.d < 0.6 {
                (tb.d * 3.0).max(1.0)
            } else {
                4.0
            };
            let mut k0 = 0;
            while k0 + 1 < ps.len() {
                let towards = side[k0];
                let mut k1 = k0 + 1;
                let mut len = 0.0;
                loop {
                    let (p, q) = (ps[k1 - 1], ps[k1]);
                    len += ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt();
                    // Thin wire in tight turns is cut finer, so its turns sort well.
                    if len >= piece
                        || k1 + 1 == ps.len()
                        || side[k1] != towards
                    {
                        break;
                    }
                    k1 += 1;
                }
                let (a, b) = (ps[k0], ps[k1]);
                let chunk: Vec<(f64, f64)> = ps[k0..=k1].iter().map(|p| (p[0], p[1])).collect();
                let ext: Vec<(f64, f64)> = if self.depth_only {
                    let flat = |p: [f64; 3]| (p[0], p[1]);
                    let dist = |p: [f64; 3], q: [f64; 3]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
                    let (mut i0, mut i1) = (k0, k1);
                    while i0 > 0 && dist(ps[i0], ps[k0]) < tb.d / 2.0 {
                        i0 -= 1;
                    }
                    while i1 + 1 < ps.len() && dist(ps[i1], ps[k1]) < tb.d / 2.0 {
                        i1 += 1;
                    }
                    ps[i0..=i1].iter().map(|&p| flat(p)).collect()
                } else {
                    Vec::new()
                };
                let depth = ps[k0..=k1].iter().map(|p| p[2]).sum::<f64>() / (k1 - k0 + 1) as f64 + 0.3;
                k0 = k1;
                let dir = norm3([b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
                // A round wire is brightest where it faces the light.
                let along = dir[0] * light[0] + dir[1] * light[1] + dir[2] * light[2];
                let k_light = 0.5 + 0.55 * (1.0 - along * along).max(0.0).sqrt();
                let tone = |f: f64| tb.rgb.map(|v| (v as f64 * f).min(255.0) as u8);
                let pale = tb
                    .rgb
                    .map(|v| (v as f64 + (255.0 - v as f64) * 0.6 * k_light).min(255.0) as u8);
                // Wire sits on top of what it touches (the 0.3 above).
                let list = if self.depth_only {
                    &mut items
                } else if towards {
                    &mut front
                } else {
                    &mut behind
                };
                list.push((
                    depth,
                    Item3d::Seg {
                        pts: chunk,
                        d: tb.d,
                        edge: tone(0.55 * k_light),
                        body: tone(k_light),
                        light: pale,
                        ext,
                    },
                ));
            }
        }
        for &(p, r, rgb) in self.bead.iter().chain(self.beads.iter()) {
            let q = at(p);
            let list = if self.depth_only {
                &mut items
            } else if facing(p) {
                &mut front
            } else {
                &mut behind
            };
            list.push((
                q[2],
                Item3d::Ball {
                    c: (q[0], q[1]),
                    r,
                    rgb,
                },
            ));
        }
        for list in [&mut behind, &mut items, &mut front] {
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        behind.into_iter().chain(items).chain(front).map(|x| x.1).collect()
    }

    /// The model's size from any angle: a box round the turning point, mm.
    pub fn radius(&self) -> f64 {
        if let Some(r) = self.fit_radius {
            return r;
        }
        let c = self.centre;
        let far = |p: &[f64; 3]| ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2)).sqrt();
        let a = self.stone.verts.iter().map(far).fold(0.0, f64::max);
        let b = self
            .tubes
            .iter()
            .flat_map(|t| t.pts.iter())
            .map(far)
            .fold(0.0, f64::max);
        let c = self
            .bead
            .iter()
            .chain(self.beads.iter())
            .map(|(p, r, _)| far(p) + r)
            .fold(0.0, f64::max);
        a.max(b).max(c) + 1.0
    }
}

/// The part of a wire piece its dark edge is drawn along: half a wire short
/// at each end (the rounded ends of the edge then meet those of its neighbours).
pub fn seg_edge(pts: &[(f64, f64)], d: f64) -> Vec<(f64, f64)> {
    let total = path_len(pts);
    if total <= d {
        return vec![];
    }
    sub_path(pts, d / 2.0, total - d / 2.0)
}

/// Draws a view of the model into a picture, `size` pixels square, on `bg`
/// (for checking, and for saving the 3D view).
pub fn render3d(scene: &Scene3d, view: View3d, stone: &Rgba, size: u32, bg: [u8; 3]) -> Rgba {
    let mut canvas = Rgba::filled(size, size, [bg[0], bg[1], bg[2], 255]);
    let r = scene.radius();
    let scale = size as f64 / (2.0 * r);
    let px = |p: (f64, f64)| (p.0 * scale + size as f64 / 2.0, p.1 * scale + size as f64 / 2.0);
    let fit = Fit {
        scale,
        off_x: size as f64 / 2.0,
        off_y: size as f64 / 2.0,
    };
    for item in scene.items(view) {
        match item {
            Item3d::Tri {
                pts,
                uv,
                shade,
                textured,
                rgb,
            } => {
                let p = pts.map(px);
                let (x0, x1) = (
                    p.iter().map(|q| q.0).fold(f64::MAX, f64::min),
                    p.iter().map(|q| q.0).fold(f64::MIN, f64::max),
                );
                let (y0, y1) = (
                    p.iter().map(|q| q.1).fold(f64::MAX, f64::min),
                    p.iter().map(|q| q.1).fold(f64::MIN, f64::max),
                );
                let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
                if area.abs() < 1e-9 {
                    continue;
                }
                for y in (y0.floor().max(0.0) as i64)..(y1.ceil().min(size as f64) as i64) {
                    for x in (x0.floor().max(0.0) as i64)..(x1.ceil().min(size as f64) as i64) {
                        let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                        let w0 = ((p[1].0 - fx) * (p[2].1 - fy) - (p[1].1 - fy) * (p[2].0 - fx)) / area;
                        let w1 = ((p[2].0 - fx) * (p[0].1 - fy) - (p[2].1 - fy) * (p[0].0 - fx)) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                            continue;
                        }
                        let sh = (shade[0] as f64 * w0 + shade[1] as f64 * w1 + shade[2] as f64 * w2).min(1.25);
                        let base = if textured {
                            let u = uv[0][0] as f64 * w0 + uv[1][0] as f64 * w1 + uv[2][0] as f64 * w2;
                            let v = uv[0][1] as f64 * w0 + uv[1][1] as f64 * w1 + uv[2][1] as f64 * w2;
                            let (tx, ty) = (
                                ((u * stone.width as f64) as i64).clamp(0, stone.width as i64 - 1),
                                ((v * stone.height as f64) as i64).clamp(0, stone.height as i64 - 1),
                            );
                            let i = ((ty * stone.width as i64 + tx) * 4) as usize;
                            if stone.pixels[i + 3] < 128 {
                                rgb
                            } else {
                                [stone.pixels[i], stone.pixels[i + 1], stone.pixels[i + 2]]
                            }
                        } else {
                            rgb
                        };
                        let i = ((y * size as i64 + x) * 4) as usize;
                        for (dst, &b) in canvas.pixels[i..i + 3].iter_mut().zip(&base) {
                            *dst = (b as f64 * sh).min(255.0) as u8;
                        }
                    }
                }
            }
            Item3d::Seg {
                pts,
                d,
                edge,
                body,
                light,
                ext,
            } => {
                // Round ends meet without a seam: the dark edge stops half a wire
                // short at each end, so it never crosses the piece before it
                // (or, with `ext`, the body reaches over the join instead).
                let px_pts = |p: &[(f64, f64)], dy: f64| -> Vec<(f64, f64)> {
                    p.iter().map(|q| (q.0 * PX_PER_MM, (q.1 + dy) * PX_PER_MM)).collect()
                };
                let fit_px = Fit {
                    scale: scale / PX_PER_MM,
                    ..fit
                };
                let s = |points: Vec<(f64, f64)>, w: f64, rgb: [u8; 3]| WireStroke {
                    points,
                    closed: false,
                    width: w * PX_PER_MM,
                    rgb,
                };
                let (trimmed, along) = if ext.is_empty() {
                    (seg_edge(&pts, d), &pts)
                } else {
                    (pts.clone(), &ext)
                };
                let mut strokes = Vec::new();
                if trimmed.len() > 1 {
                    strokes.push(s(px_pts(&trimmed, 0.0), d, edge));
                }
                strokes.push(s(px_pts(along, 0.0), d * 0.72, body));
                strokes.push(s(px_pts(along, -d * 0.16), d * 0.24, light));
                crate::wire::draw_strokes(&mut canvas, &strokes, fit_px);
            }
            Item3d::Ball { c, r, rgb } => {
                let fit_px = Fit {
                    scale: scale / PX_PER_MM,
                    ..fit
                };
                disc(
                    &mut canvas,
                    AnimBead {
                        x: c.0 * PX_PER_MM,
                        y: c.1 * PX_PER_MM,
                        r: r * PX_PER_MM,
                        rgb,
                    },
                    fit_px,
                );
            }
        }
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_matches_the_view_rotation() {
        let scene = Scene3d {
            centre: [1.0, 2.0, 3.0],
            ..Scene3d::default()
        };
        let straight = View3d { yaw: 0.0, pitch: 0.0 };
        let (x, y) = scene.project(straight, [4.0, 6.0, 9.0]);
        assert!((x - 3.0).abs() < 1e-9 && (y - 4.0).abs() < 1e-9, "{x} {y}");
        // Turned a quarter about the vertical: a point along x lies straight behind the centre,
        // and one along z sits to the side by its distance.
        let side = View3d { yaw: PI / 2.0, pitch: 0.0 };
        let (x, _) = scene.project(side, [2.0, 2.0, 3.0]);
        assert!(x.abs() < 1e-9, "{x}");
        let (x, _) = scene.project(side, [1.0, 2.0, 5.0]);
        assert!((x - 2.0).abs() < 1e-9, "{x}");
    }

    #[test]
    fn every_style_turns_round() {
        for style in WrapStyle::ALL {
            let w = StoneWrap {
                style,
                ..StoneWrap::default()
            };
            let s = w.scene3d(Metal::Copper);
            assert!(!s.tubes.is_empty() && (style.stoneless() || !s.stone.tris.is_empty()));
            // Front, side and back all draw something, and every view fits the box.
            let r = s.radius();
            for yaw in [0.0, PI / 2.0, PI, 4.0] {
                let items = s.items(View3d { yaw, pitch: 0.3 });
                assert!(items.len() > 100, "{style:?} {yaw}");
                for it in &items {
                    if let Item3d::Seg { pts, .. } = it {
                        assert!(pts.iter().all(|a| a.0.abs() <= r + 1.0 && a.1.abs() <= r + 1.0));
                    }
                }
            }
        }
    }

    /// Draws `scene` from `view` twice into a small grid of labels (0 empty,
    /// 1 stone, 2 wire): once in the program's order, once by depth per pixel
    /// (the reference). Returns how many wire pixels the program's drawing
    /// loses that the reference shows.
    fn lost_wire(scene: &Scene3d, view: View3d) -> usize {
        const S: usize = 200;
        let rot = {
            let (cy, sy, cp, sp) = (view.yaw.cos(), view.yaw.sin(), view.pitch.cos(), view.pitch.sin());
            let c = scene.centre;
            move |v: [f64; 3]| {
                let (x, y, z) = (v[0] - c[0], v[1] - c[1], v[2] - c[2]);
                let (x1, z1) = (x * cy + z * sy, -x * sy + z * cy);
                [x1, y * cp - z1 * sp, y * sp + z1 * cp]
            }
        };
        let scale = S as f64 / (2.0 * scene.radius());
        let to = |p: [f64; 3]| {
            let q = rot(p);
            [
                q[0] * scale + S as f64 / 2.0,
                q[1] * scale + S as f64 / 2.0,
                q[2] * scale,
            ]
        };
        let tri = |lab: &mut [u8], dep: &mut [f64], p: [[f64; 3]; 3], l: u8, z_test: bool| {
            let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
            if area.abs() < 1e-12 {
                return;
            }
            let lo = |k: usize| p.iter().map(|q| q[k]).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
            let hi = |k: usize| (p.iter().map(|q| q[k]).fold(f64::MIN, f64::max).ceil() as usize).min(S);
            for y in lo(1)..hi(1) {
                for x in lo(0)..hi(0) {
                    let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                    let w0 = ((p[1][0] - fx) * (p[2][1] - fy) - (p[1][1] - fy) * (p[2][0] - fx)) / area;
                    let w1 = ((p[2][0] - fx) * (p[0][1] - fy) - (p[2][1] - fy) * (p[0][0] - fx)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2];
                    let i = y * S + x;
                    if !z_test || z > dep[i] {
                        dep[i] = z;
                        lab[i] = l;
                    }
                }
            }
        };
        let seg = |lab: &mut [u8], dep: &mut [f64], a: [f64; 3], b: [f64; 3], r: f64, z_test: bool| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dy * dy;
            let x0 = (a[0].min(b[0]) - r).floor().max(0.0) as usize;
            let x1 = ((a[0].max(b[0]) + r).ceil() as usize).min(S);
            let y0 = (a[1].min(b[1]) - r).floor().max(0.0) as usize;
            let y1 = ((a[1].max(b[1]) + r).ceil() as usize).min(S);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let t = if l2 > 0.0 {
                        (((px - a[0]) * dx + (py - a[1]) * dy) / l2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let d = (px - a[0] - t * dx).hypot(py - a[1] - t * dy);
                    if d > r {
                        continue;
                    }
                    let z = a[2] + (b[2] - a[2]) * t + (r * r - d * d).sqrt();
                    let i = y * S + x;
                    if !z_test || z > dep[i] {
                        dep[i] = z;
                        lab[i] = 2;
                    }
                }
            }
        };
        let m = &scene.stone;
        let (mut zl, mut zd) = (vec![0u8; S * S], vec![f64::MIN; S * S]);
        for (t, _) in &m.tris {
            tri(
                &mut zl,
                &mut zd,
                [to(m.verts[t[0]]), to(m.verts[t[1]]), to(m.verts[t[2]])],
                1,
                true,
            );
        }
        let mut solo = zl.clone();
        for tb in &scene.tubes {
            for k in 1..tb.pts.len() {
                seg(
                    &mut zl,
                    &mut zd,
                    to(tb.pts[k - 1]),
                    to(tb.pts[k]),
                    tb.d / 2.0 * scale,
                    true,
                );
            }
        }
        let (mut pl, mut pd) = (vec![0u8; S * S], vec![0.0; S * S]);
        let tp = |p: (f64, f64)| [p.0 * scale + S as f64 / 2.0, p.1 * scale + S as f64 / 2.0, 0.0];
        for it in scene.items(view) {
            match it {
                Item3d::Tri { pts, .. } => tri(&mut pl, &mut pd, pts.map(tp), 1, false),
                Item3d::Seg { pts, d, .. } => {
                    for k in 1..pts.len() {
                        seg(&mut pl, &mut pd, tp(pts[k - 1]), tp(pts[k]), d / 2.0 * scale, false);
                    }
                }
                Item3d::Ball { .. } => {}
            }
        }
        // Pixels at the stone's outline don't count: a wire going round the
        // edge there is half hidden whichever way it's drawn.
        let plain = solo.clone();
        for (i, v) in plain.iter().enumerate() {
            let (x, y) = (i % S, i / S);
            let edge = [(1i64, 0i64), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2)]
                .iter()
                .any(|&(dx, dy)| {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    xx >= 0
                        && yy >= 0
                        && (xx as usize) < S
                        && (yy as usize) < S
                        && plain[yy as usize * S + xx as usize] != *v
                });
            if edge {
                solo[i] = 9;
            }
        }
        (0..S * S).filter(|&i| zl[i] == 2 && pl[i] == 1 && solo[i] != 9).count()
    }

    #[test]
    fn no_view_loses_wire() {
        // Turned all the way round and tipped both ways, the drawing shows the
        // wire the depth-per-pixel reference shows (to within a few pixels).
        for style in WrapStyle::ALL {
            let w = StoneWrap {
                style,
                frame_wires: 2,
                ..StoneWrap::default()
            };
            let s = w.scene3d(Metal::Copper);
            for pitch in [-0.5, -0.25, 0.0, 0.25, 0.5] {
                for k in 0..36 {
                    let view = View3d {
                        yaw: k as f64 * TAU / 36.0,
                        pitch,
                    };
                    let lost = lost_wire(&s, view);
                    assert!(lost <= 4, "{style:?} {view:?}: {lost} wire pixels lost");
                }
            }
        }
    }

    #[test]
    fn wire_on_the_back_faces_back() {
        // Every point of wire lying across the back knows it faces back, so from
        // any view where the back is towards you it is drawn over the stone.
        for style in [WrapStyle::Cage, WrapStyle::Freeform] {
            let w = StoneWrap {
                style,
                ..StoneWrap::default()
            };
            let s = w.scene3d(Metal::Copper);
            let body = Body::new(&w);
            for t in &s.tubes {
                assert_eq!(t.faces.len(), t.pts.len());
                for (p, f) in t.pts.iter().zip(&t.faces) {
                    if inside(&body.outline, (p[0], p[1])) && edge_dist(&body.outline, (p[0], p[1])) > 2.0 && p[2] < 0.0
                    {
                        assert!(f.is_some_and(|n| n[2] < -0.9), "{style:?} {p:?} {f:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn wire_lies_on_the_stone() {
        // Freeform: front wire on the dome, back wire behind the back.
        let w = StoneWrap {
            style: WrapStyle::Freeform,
            ..StoneWrap::default()
        };
        let s = w.scene3d(Metal::Copper);
        let body = Body::new(&w);
        let mut front = 0;
        let mut back = 0;
        for p in s.tubes.iter().flat_map(|t| t.pts.iter()) {
            if let Some(z) = body.dome(p[0], p[1]) {
                if p[2] > z {
                    front += 1;
                } else if p[2] < 0.0 {
                    back += 1;
                }
            }
        }
        assert!(front > 100 && back > 50, "{front} {back}");
        // From the front the dome hides the back of the stone: no back triangles drawn.
        let items = s.items(View3d::default());
        let tris = items.iter().filter(|i| matches!(i, Item3d::Tri { .. })).count();
        assert!(tris < s.stone.tris.len());
    }
}
