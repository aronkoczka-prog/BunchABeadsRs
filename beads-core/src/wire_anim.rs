//! "Show me how" on the Wire Links tab: animations of making a wrapped loop
//! or a simple loop, step by step.
//!
//! An animation is a list of steps (grip, bend, roll, wrap, cut...), each with
//! a caption and a length in seconds. `frame(t)` draws the wire as it is at
//! time `t`, in a side view: the bead at the bottom, the wire going up from it,
//! and see-through outlines of the pliers doing the work.
//!
//! Geometry is worked out in millimetres (y down, the bead's centre at 0, 0)
//! and handed out in 300-dpi pixels like the rest of the drawings.

use crate::catalog::PX_PER_MM;
use crate::render::{Fit, Rgba};
use crate::wire::{LoopStyle, Metal, WireDesign, WireStroke};
use crate::wire_parts::{point_at, prefix, FormStep, FormTool, Part, PartKind, SPIRAL_STEM};
use std::f64::consts::{PI, TAU};

/// Radius of the bead in the animation (an 8 mm bead), mm.
const BEAD_R: f64 = 4.0;
/// Spare tail drawn beyond the loop before it is wrapped or cut, mm.
const TAIL: f64 = 10.0;
/// How far round a simple loop goes (a little short of a full circle, so the
/// end sits against the stem).
const SIMPLE_TURN: f64 = 0.93;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Start,
    Grip,
    Bend,
    Trim,
    Place,
    Roll,
    Hook,
    Hold,
    Wrap,
    Cut,
    Tuck,
    Open,
}

/// One step of an animation.
#[derive(Clone, Debug)]
pub struct AnimStep {
    pub caption: String,
    pub secs: f64,
    act: Act,
}

/// A see-through outline of a tool (pliers jaw, cutter blade), in px.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolShape {
    pub points: Vec<(f64, f64)>,
    /// Fill colour with alpha (unmultiplied).
    pub fill: [u8; 4],
    pub stroke: [u8; 3],
}

/// The bead, drawn as a shaded ball, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimBead {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub rgb: [u8; 3],
}

/// Everything to draw at one moment, in this order: wire behind the bead, the
/// bead, the tools, then the wire in front (so the wire always shows over the
/// see-through pliers, as if curling round the jaw).
#[derive(Clone, Debug, Default)]
pub struct AnimFrame {
    pub back: Vec<WireStroke>,
    /// A cabochon picture (Stone Wraps) in this rectangle, px, drawn after `back`.
    pub stone: Option<(f64, f64, f64, f64)>,
    pub bead: Option<AnimBead>,
    pub front: Vec<WireStroke>,
    pub tools: Vec<ToolShape>,
    /// The step being shown.
    pub step: usize,
    /// A frame drawn in 3D instead (rings): the model and the view.
    pub scene: Option<Box<(crate::stone::Scene3d, crate::stone::View3d)>>,
}

/// Making one loop, as an animation.
#[derive(Clone, Debug)]
pub struct LoopAnimation {
    pub style: LoopStyle,
    /// Wire diameter and loop inside diameter, mm.
    d: f64,
    loop_id: f64,
    wraps: u32,
    metal: Metal,
    pub steps: Vec<AnimStep>,
}

/// How far each part of the work has got at one moment.
#[derive(Clone, Copy, Debug, Default)]
struct State {
    /// 0..1: the bend up to a right angle.
    bend: f64,
    /// 0..1: rolling the loop.
    roll: f64,
    /// Simple loop: the spare wire has been cut off.
    trimmed: bool,
    /// 0..1: the next link sliding into the loop.
    hooked: f64,
    /// 0..wraps: turns made round the stem.
    wrap: f64,
    /// Wrapped loop: the spare tail has been cut off.
    cut: bool,
    /// The tool in use, and how far through its step.
    tool: Option<(Act, f64)>,
}

/// Smooth start and finish, for nicer movement.
fn ease(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl LoopAnimation {
    /// The animation for the design's wire and loop settings.
    pub fn new(w: &WireDesign, style: LoopStyle) -> Self {
        let mut a = LoopAnimation {
            style,
            d: w.d_mm(),
            loop_id: w.loop_mm.clamp(1.0, 15.0),
            wraps: w.wraps.clamp(1, 8),
            metal: w.metal,
            steps: Vec::new(),
        };
        let g = a.neck();
        let wire = format!("{} ga ({:.2} mm) {}", w.gauge, a.d, w.metal.in_text());
        let id = fmt_mm(a.loop_id);
        let step = |act, secs: f64, caption: String| AnimStep { caption, secs, act };
        a.steps = match style {
            LoopStyle::Wrapped => vec![
                step(Act::Start, 2.5, format!("A bead on {wire} wire. The wrapped loop is made just above the bead.")),
                step(
                    Act::Grip,
                    2.5,
                    format!("Grip the wire with chain-nose pliers {g:.1} mm above the bead. That space is for the wraps."),
                ),
                step(Act::Bend, 2.5, "Bend the wire over the pliers to a right angle (90°).".into()),
                step(Act::Place, 2.5, format!("Put the round-nose pliers in the bend, where the jaw is {id} mm across.")),
                step(
                    Act::Roll,
                    4.0,
                    "Pull the wire up and over the top jaw, right round, until it crosses the stem.".into(),
                ),
                step(
                    Act::Hook,
                    3.0,
                    "Joining it to another link or the clasp? Hook that on now, before you wrap.".into(),
                ),
                step(Act::Hold, 2.5, "Hold the loop flat across the chain-nose pliers.".into()),
                step(
                    Act::Wrap,
                    1.4 * a.wraps as f64 + 1.0,
                    format!(
                        "Wrap the tail tightly down round the stem: {} turn{}, side by side.",
                        a.wraps,
                        if a.wraps == 1 { "" } else { "s" }
                    ),
                ),
                step(Act::Cut, 2.5, "Cut off the spare tail close to the stem, flat side of the cutters in.".into()),
                step(Act::Tuck, 2.5, "Squeeze the cut end flat against the wraps so it won't snag. Done!".into()),
            ],
            LoopStyle::Simple => vec![
                step(Act::Start, 2.5, format!("A bead on {wire} wire. The simple loop is made right above the bead.")),
                step(Act::Grip, 2.5, format!("Grip the wire with chain-nose pliers {g:.1} mm above the bead.")),
                step(Act::Bend, 2.5, "Bend the wire over the pliers to a right angle (90°).".into()),
                step(
                    Act::Trim,
                    2.5,
                    format!(
                        "Cut the wire {:.0} mm from the bend: just enough to go round once.",
                        a.loop_len() + 0.5
                    ),
                ),
                step(Act::Place, 2.5, format!("Put the round-nose pliers in the bend, where the jaw is {id} mm across.")),
                step(
                    Act::Roll,
                    4.0,
                    "Roll the wire up and round the jaw to curl the loop. It should sit centred over the bead.".into(),
                ),
                step(
                    Act::Open,
                    3.5,
                    "To join it later, twist the loop open sideways (never pull it apart), hook on, and twist it closed."
                        .into(),
                ),
            ],
        };
        a
    }

    fn secs(&self) -> Vec<f64> {
        self.steps.iter().map(|s| s.secs).collect()
    }

    /// Total length, seconds.
    pub fn duration(&self) -> f64 {
        self.secs().iter().sum()
    }

    /// When step `i` starts, seconds.
    pub fn step_start(&self, i: usize) -> f64 {
        step_start(&self.secs(), i)
    }

    /// The step being shown at time `t`.
    pub fn step_at(&self, t: f64) -> usize {
        step_at(&self.secs(), t)
    }

    /// Where "Step >" goes from time `t`: the start of the next step (or the end).
    pub fn next_step_time(&self, t: f64) -> f64 {
        next_step_time(&self.secs(), t)
    }

    /// Where "< Step" goes from time `t`: the start of this step, or of the one
    /// before when already at (or very near) the start.
    pub fn prev_step_time(&self, t: f64) -> f64 {
        prev_step_time(&self.secs(), t)
    }

    // ----- measurements (mm) ---------------------------------------------------

    /// Bare stem between the bead and the bend.
    fn neck(&self) -> f64 {
        match self.style {
            LoopStyle::Wrapped => (self.wraps as f64 + 0.5) * self.d + 0.4,
            LoopStyle::Simple => 1.5 * self.d,
        }
    }
    /// Radius of the loop to the wire's centre line.
    fn r(&self) -> f64 {
        (self.loop_id + self.d) / 2.0
    }
    /// Where the bend is (y), and the loop's centre.
    fn bend_y(&self) -> f64 {
        -BEAD_R - self.neck()
    }
    fn centre(&self) -> (f64, f64) {
        (0.0, self.bend_y() - self.r())
    }
    /// How far round the finished loop goes, in turns.
    fn turn(&self) -> f64 {
        match self.style {
            LoopStyle::Wrapped => 1.0,
            LoopStyle::Simple => SIMPLE_TURN,
        }
    }
    /// Wire in the finished loop.
    fn loop_len(&self) -> f64 {
        TAU * self.r() * self.turn()
    }
    /// Height of wrap number `i` (0 = just under the loop).
    fn wrap_y(&self, i: f64) -> f64 {
        self.bend_y() + (i + 0.75) * self.d
    }

    fn state(&self, t: f64) -> State {
        let mut s = State::default();
        let mut start = 0.0;
        for step in &self.steps {
            let u = if t >= start + step.secs {
                1.0
            } else if t <= start {
                break;
            } else {
                (t - start) / step.secs
            };
            let e = ease(u);
            match step.act {
                Act::Bend => s.bend = e,
                Act::Trim => s.trimmed = u > 0.55,
                Act::Roll => s.roll = e,
                Act::Hook => s.hooked = e,
                Act::Wrap => s.wrap = (u * 1.08).min(1.0) * self.wraps as f64,
                Act::Cut => s.cut = u > 0.55,
                _ => {}
            }
            if u < 1.0 {
                s.tool = Some((step.act, u));
            }
            start += step.secs;
        }
        s
    }

    // ----- drawing -----------------------------------------------------------------

    /// The picture at time `t` (seconds from the start).
    pub fn frame(&self, t: f64) -> AnimFrame {
        let t = t.clamp(0.0, self.duration());
        let s = self.state(t);
        let mut f = AnimFrame {
            step: self.step_at(t),
            ..AnimFrame::default()
        };
        let d = self.d;
        let yb = self.bend_y();
        let rgb = self.metal.rgb();

        // The stem through the bead, up to the bend.
        wire(&mut f.back, &[(0.0, BEAD_R + 5.0), (0.0, yb)], false, d, rgb, 1.0);
        f.bead = Some(AnimBead {
            x: 0.0,
            y: 0.0,
            r: BEAD_R * PX_PER_MM,
            rgb: [118, 62, 156],
        });

        // The wire above the bend: straight while bending, then round the jaw.
        let spare = match self.style {
            LoopStyle::Simple if s.trimmed => 0.0,
            LoopStyle::Simple => 9.0,
            LoopStyle::Wrapped => TAIL,
        };
        if s.wrap <= 0.0 {
            let phi = s.roll * self.turn() * TAU;
            let r = self.r();
            let (cx, cy) = self.centre();
            let mut pts = vec![(0.0, yb)];
            let rest;
            let dir;
            if s.roll <= 0.0 {
                // Straight, turning from up (0°) to sideways (90°).
                let th = s.bend * PI / 2.0;
                rest = self.loop_len() + spare;
                dir = (th.sin(), -th.cos());
            } else {
                let n = ((phi / 0.12).ceil() as usize).max(2);
                for k in 1..=n {
                    let a = phi * k as f64 / n as f64;
                    pts.push((cx + r * a.sin(), cy + r * a.cos()));
                }
                rest = (self.loop_len() - r * phi + spare).max(0.0);
                dir = (phi.cos(), -phi.sin());
            }
            let &(ex, ey) = pts.last().unwrap();
            if rest > 0.0 {
                pts.push((ex + dir.0 * rest, ey + dir.1 * rest));
            }
            wire(&mut f.front, &pts, false, d, rgb, 1.0);
        } else {
            // The finished loop, the wraps so far, and the tail coming off the stem.
            self.full_loop(&mut f.front, rgb);
            let n = self.wraps as f64;
            let done = s.wrap.floor().min(n);
            for i in 0..done as usize {
                self.wrap_turn(&mut f.front, i as f64, rgb);
            }
            if !s.cut {
                let (y, psi) = if s.wrap >= n {
                    (self.wrap_y(n - 1.0) + 0.5 * d, 0.0)
                } else {
                    (self.wrap_y(done), (s.wrap - done) * TAU)
                };
                // Turning round the stem: seen side on, the tail looks shorter
                // as it points towards or away from you, and goes behind the
                // stem for half of each turn.
                let len = TAIL + (3.0 - TAIL) * (s.wrap / n).min(1.0);
                let (c, behind) = (psi.cos(), psi.sin() > 0.0);
                let pts = [(c * d * 0.9, y), (c * (d * 0.9 + len), y + 0.25 * psi.sin())];
                if behind {
                    wire(&mut f.back, &pts, false, d, rgb, 0.8);
                } else {
                    wire(&mut f.front, &pts, false, d, rgb, 1.0);
                }
            }
        }

        // The next link (a jump ring seen edge on), hooked through the top of the loop.
        if s.hooked > 0.0 {
            let (_, cy) = self.centre();
            let y = cy - self.r() - 7.0 * (1.0 - s.hooked);
            let pts: Vec<(f64, f64)> = (0..36)
                .map(|k| {
                    let a = TAU * k as f64 / 36.0;
                    (3.2 * a.cos(), y + 0.9 * a.sin())
                })
                .collect();
            wire(&mut f.front, &pts, true, d, Metal::SterlingSilver.rgb(), 0.85);
        }

        if let Some((act, u)) = s.tool {
            self.tools(&mut f.tools, act, u, &s);
        }
        f
    }

    /// The whole loop, once rolled (wrapped style: a full turn).
    fn full_loop(&self, out: &mut Vec<WireStroke>, rgb: [u8; 3]) {
        let (cx, cy) = self.centre();
        let r = self.r();
        let phi = self.turn() * TAU;
        let n = (phi / 0.12).ceil() as usize;
        let pts: Vec<(f64, f64)> = (0..=n)
            .map(|k| {
                let a = phi * k as f64 / n as f64;
                (cx + r * a.sin(), cy + r * a.cos())
            })
            .collect();
        wire(out, &pts, false, self.d, rgb, 1.0);
    }

    /// One finished turn round the stem, seen from the front: a short slanted bar.
    fn wrap_turn(&self, out: &mut Vec<WireStroke>, i: f64, rgb: [u8; 3]) {
        let d = self.d;
        let y = self.wrap_y(i);
        wire(
            out,
            &[(-1.45 * d, y - 0.45 * d), (1.45 * d, y + 0.45 * d)],
            false,
            d,
            rgb,
            1.0,
        );
    }

    fn tools(&self, out: &mut Vec<ToolShape>, act: Act, u: f64, s: &State) {
        let d = self.d;
        let yb = self.bend_y();
        let (cx, cy) = self.centre();
        let r = self.r();
        // Tools slide in during the first part of their step.
        let slide = 6.0 * (1.0 - ease(u * 4.0));
        match act {
            Act::Grip | Act::Bend => {
                // Chain-nose jaw just under the bend: the wire bends over its top edge.
                out.push(jaw(&[
                    (-1.0 + slide, yb + 0.05),
                    (10.0 + slide, yb + 0.05),
                    (10.0 + slide, yb + 3.2),
                    (-1.0 + slide, yb + 1.3),
                ]));
            }
            Act::Place | Act::Roll => {
                // Round-nose jaw seen end on, inside the loop.
                let jr = self.loop_id / 2.0;
                let pts = (0..32)
                    .map(|k| {
                        let a = TAU * k as f64 / 32.0;
                        (cx + jr * a.cos(), cy - slide + jr * a.sin())
                    })
                    .collect::<Vec<_>>();
                out.push(jaw(&pts));
            }
            Act::Hold | Act::Wrap => {
                // Chain-nose pliers holding the loop flat.
                let top = cy - r - d - 0.4;
                let bottom = yb - 0.5;
                out.push(jaw(&[
                    (-r - d - 0.6 + slide, top),
                    (11.0 + slide, top - 0.6),
                    (11.0 + slide, bottom),
                    (-r - d - 0.6 + slide, bottom),
                ]));
            }
            Act::Trim => {
                // Cutters at the end of what the loop needs.
                let x = self.loop_len() + 0.5;
                cutters(out, x, yb, d, slide);
            }
            Act::Cut => {
                let y = self.wrap_y(self.wraps as f64 - 1.0) + 0.5 * d;
                cutters(out, 1.1 * d + 0.3, y, d, slide);
            }
            Act::Tuck => {
                let top = self.wrap_y(0.0) - d;
                let bottom = self.wrap_y(s.wrap.max(1.0) - 1.0) + d;
                out.push(jaw(&[
                    (-1.6 * d, top),
                    (10.0 + slide, top - 0.8),
                    (10.0 + slide, bottom + 0.8),
                    (-1.6 * d, bottom),
                ]));
            }
            Act::Start | Act::Hook | Act::Open => {}
        }
    }

    /// The area every frame fits in, px (x0, y0, x1, y1).
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let total = self.duration();
        frames_bounds((0..=120).map(|k| self.frame(total * k as f64 / 120.0)))
    }
}

// ----- step timing, shared by every animation ----------------------------------------

fn step_start(secs: &[f64], i: usize) -> f64 {
    secs.iter().take(i).sum()
}

fn step_at(secs: &[f64], t: f64) -> usize {
    let mut start = 0.0;
    for (i, s) in secs.iter().enumerate() {
        if t < start + s {
            return i;
        }
        start += s;
    }
    secs.len().saturating_sub(1)
}

fn next_step_time(secs: &[f64], t: f64) -> f64 {
    let i = step_at(secs, t);
    if i + 1 < secs.len() {
        step_start(secs, i + 1)
    } else {
        secs.iter().sum()
    }
}

fn prev_step_time(secs: &[f64], t: f64) -> f64 {
    let i = step_at(secs, t);
    let start = step_start(secs, i);
    if t - start > 0.4 || i == 0 {
        start
    } else {
        step_start(secs, i - 1)
    }
}

// ----- making a part (Wire Parts) -----------------------------------------------------

/// Making a Wire Parts component, as an animation. The wire is formed along
/// the part's path from its start; the wire not yet formed sticks out straight
/// from the point being bent, until any spare is trimmed off.
#[derive(Clone, Debug)]
pub struct PathAnimation {
    pub kind: PartKind,
    path: Vec<(f64, f64)>,
    total: f64,
    spare: f64,
    /// Most of the unformed wire drawn sticking out, mm (more would just make
    /// the part small in the picture).
    reach: f64,
    /// Bead hook: where the bead sits (px), its radius (px), and how far
    /// along the path it is (mm), so it appears once the wire reaches it.
    bead: Option<((f64, f64), f64, f64)>,
    d: f64,
    metal: Metal,
    pub steps: Vec<FormStep>,
}

impl PathAnimation {
    pub fn new(part: &Part, metal: Metal) -> Self {
        let path = part.path();
        let total = crate::wire_parts::path_len(&path);
        let spare = match part.kind {
            PartKind::SpiralHeadPin => SPIRAL_STEM,
            _ => part.spare(),
        };
        let size = |f: fn(&(f64, f64)) -> f64| {
            path.iter().map(f).fold(f64::MIN, f64::max) - path.iter().map(f).fold(f64::MAX, f64::min)
        };
        let reach = (size(|p| p.0).max(size(|p| p.1)) * 0.8).max(8.0);
        let bead = part
            .bead_at()
            .map(|((x, y), s)| ((x * PX_PER_MM, y * PX_PER_MM), part.bead_mm / 2.0 * PX_PER_MM, s));
        PathAnimation {
            kind: part.kind,
            path,
            total,
            spare,
            reach,
            bead,
            d: part.d(),
            metal,
            steps: part.steps(),
        }
    }

    fn secs(&self) -> Vec<f64> {
        self.steps.iter().map(|s| s.secs).collect()
    }

    /// The wire formed so far (mm along the path), whether the spare has been
    /// cut off, the tool in use and how far through its step.
    fn state(&self, t: f64) -> (f64, bool, Option<(FormTool, f64)>) {
        let (mut s, mut trimmed, mut tool) = (0.0, false, None);
        let mut start = 0.0;
        let mut from = 0.0;
        for step in &self.steps {
            if t <= start {
                break;
            }
            let u = ((t - start) / step.secs).min(1.0);
            s = from + (step.until - from) * ease(u);
            if step.trim && u > 0.55 {
                trimmed = true;
            }
            if u < 1.0 && step.tool != FormTool::None {
                tool = Some((step.tool, u));
            }
            from = step.until;
            start += step.secs;
        }
        (s, trimmed, tool)
    }

    /// The picture at time `t`.
    pub fn frame(&self, t: f64) -> AnimFrame {
        let secs = self.secs();
        let t = t.clamp(0.0, secs.iter().sum());
        let (s, trimmed, tool) = self.state(t);
        let mut f = AnimFrame {
            step: step_at(&secs, t),
            ..AnimFrame::default()
        };
        let d = self.d;
        let mut pts = prefix(&self.path, s);
        let rest = ((self.total - s).max(0.0) + if trimmed { 0.0 } else { self.spare }).min(self.reach);
        if rest > 1e-6 {
            let (p, dir) = point_at(&self.path, s);
            pts.push((p.0 + dir.0 * rest, p.1 + dir.1 * rest));
        }
        // With a bead on, the wire goes behind it.
        let bead = self.bead.filter(|b| s >= b.2);
        let list = if bead.is_some() { &mut f.back } else { &mut f.front };
        wire(list, &pts, false, d, self.metal.rgb(), 1.0);
        if let Some(((x, y), r, _)) = bead {
            f.bead = Some(AnimBead {
                x,
                y,
                r,
                rgb: [118, 62, 156],
            });
        }

        if let Some((tool, u)) = tool {
            let slide = 6.0 * (1.0 - ease(u * 4.0));
            match tool {
                FormTool::RoundNose => {
                    // At the centre of the curve being made, the size of that curve.
                    let at = (s + 0.4).clamp(0.7, (self.total - 0.7).max(0.7));
                    let (a, _) = point_at(&self.path, at - 0.6);
                    let (b, _) = point_at(&self.path, at);
                    let (c, _) = point_at(&self.path, at + 0.6);
                    if let Some((cx, cy, r)) = circle(a, b, c) {
                        if r < 25.0 {
                            let jr = (r - d / 2.0).max(0.4);
                            let pts: Vec<(f64, f64)> = (0..32)
                                .map(|k| {
                                    let a = TAU * k as f64 / 32.0;
                                    (cx + jr * a.cos(), cy - slide + jr * a.sin())
                                })
                                .collect();
                            f.tools.push(jaw(&pts));
                        }
                    }
                }
                FormTool::ChainNose => {
                    // Gripping the few millimetres just made (a spiral: all of it).
                    let from = if self.kind == PartKind::SpiralHeadPin {
                        0.0
                    } else {
                        (s - 4.0).max(0.0)
                    };
                    let all = prefix(&self.path, s.max(0.5));
                    let skip = prefix(&self.path, from).len().saturating_sub(1).min(all.len() - 1);
                    let done = &all[skip..];
                    let x0 = done.iter().map(|p| p.0).fold(f64::MAX, f64::min) - d - 0.4;
                    let x1 = done.iter().map(|p| p.0).fold(f64::MIN, f64::max) + d + 0.4;
                    let y0 = done.iter().map(|p| p.1).fold(f64::MAX, f64::min) - d - 0.4;
                    let y1 = done.iter().map(|p| p.1).fold(f64::MIN, f64::max) + d + 0.4;
                    let (x0, x1) = (x0 - slide, x1.max(x0 + 3.0) - slide);
                    f.tools.push(jaw(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]));
                }
                FormTool::Cutters => {
                    let (p, _) = point_at(&self.path, self.total);
                    cutters(&mut f.tools, p.0, p.1, d, slide);
                }
                FormTool::None => {}
            }
        }
        f
    }

    /// The finished part (the last frame), for drawings of it.
    pub fn finished(&self) -> AnimFrame {
        self.frame(f64::MAX)
    }

    /// The area every frame fits in, px.
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let total: f64 = self.secs().iter().sum();
        frames_bounds((0..=120).map(|k| self.frame(total * k as f64 / 120.0)))
    }
}

/// The circle through three points: (centre x, centre y, radius), or None
/// when they are in a straight line.
fn circle(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Option<(f64, f64, f64)> {
    let dd = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if dd.abs() < 1e-9 {
        return None;
    }
    let (a2, b2, c2) = (a.0 * a.0 + a.1 * a.1, b.0 * b.0 + b.1 * b.1, c.0 * c.0 + c.1 * c.1);
    let ux = (a2 * (b.1 - c.1) + b2 * (c.1 - a.1) + c2 * (a.1 - b.1)) / dd;
    let uy = (a2 * (c.0 - b.0) + b2 * (a.0 - c.0) + c2 * (b.0 - a.0)) / dd;
    Some((ux, uy, (a.0 - ux).hypot(a.1 - uy)))
}

/// Bounds of a run of frames, px.
pub(crate) fn frames_bounds(frames: impl Iterator<Item = AnimFrame>) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut add = |x: f64, y: f64, pad: f64| {
        b = (b.0.min(x - pad), b.1.min(y - pad), b.2.max(x + pad), b.3.max(y + pad));
    };
    for f in frames {
        for st in f.back.iter().chain(&f.front) {
            for &(x, y) in &st.points {
                add(x, y, st.width / 2.0);
            }
        }
        for tl in &f.tools {
            for &(x, y) in &tl.points {
                add(x, y, 0.0);
            }
        }
        if let Some(bd) = f.bead {
            add(bd.x, bd.y, bd.r);
        }
        if let Some(r) = f.stone {
            add(r.0, r.1, 0.0);
            add(r.2, r.3, 0.0);
        }
    }
    b
}

/// Any Show Me How animation: a loop, or a part.
#[derive(Clone, Debug)]
pub enum Anim {
    Loop(LoopAnimation),
    Part(PathAnimation),
    Stone(crate::stone::StoneAnimation),
    Ring(crate::ring::RingAnimation),
    Links(crate::linkanim::LinksAnimation),
}

impl Anim {
    fn secs(&self) -> Vec<f64> {
        match self {
            Anim::Loop(a) => a.secs(),
            Anim::Part(a) => a.secs(),
            Anim::Stone(a) => a.secs.clone(),
            Anim::Ring(a) => a.secs(),
            Anim::Links(a) => a.secs(),
        }
    }
    /// The step captions, in order.
    pub fn captions(&self) -> Vec<String> {
        match self {
            Anim::Loop(a) => a.steps.iter().map(|s| s.caption.clone()).collect(),
            Anim::Part(a) => a.steps.iter().map(|s| s.caption.clone()).collect(),
            Anim::Stone(a) => a.captions.clone(),
            Anim::Ring(a) => a.captions.clone(),
            Anim::Links(a) => a.captions.clone(),
        }
    }
    pub fn duration(&self) -> f64 {
        self.secs().iter().sum()
    }
    pub fn step_start(&self, i: usize) -> f64 {
        step_start(&self.secs(), i)
    }
    pub fn step_at(&self, t: f64) -> usize {
        step_at(&self.secs(), t)
    }
    pub fn next_step_time(&self, t: f64) -> f64 {
        next_step_time(&self.secs(), t)
    }
    pub fn prev_step_time(&self, t: f64) -> f64 {
        prev_step_time(&self.secs(), t)
    }
    pub fn frame(&self, t: f64) -> AnimFrame {
        match self {
            Anim::Loop(a) => a.frame(t),
            Anim::Part(a) => a.frame(t),
            Anim::Stone(a) => a.frame(t),
            Anim::Ring(a) => a.frame(t),
            Anim::Links(a) => a.frame(t),
        }
    }
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        match self {
            Anim::Loop(a) => a.bounds(),
            Anim::Part(a) => a.bounds(),
            Anim::Stone(a) => a.bounds(),
            Anim::Ring(a) => a.bounds(),
            Anim::Links(a) => a.bounds(),
        }
    }
}

/// Draws one frame of an animation into `canvas`, as the Show Me How window
/// does: wire behind, the stone picture, the bead, the see-through tools, wire
/// in front.
pub fn paint_frame(canvas: &mut Rgba, f: &AnimFrame, stone: Option<&Rgba>, fit: Fit) {
    crate::wire::draw_strokes(canvas, &f.back, fit);
    if let (Some(r), Some(img)) = (f.stone, stone) {
        crate::stone::blit(canvas, img, r, fit);
    }
    if let Some(b) = f.bead {
        crate::stone::disc(canvas, b, fit);
    }
    for t in &f.tools {
        let pts: Vec<(f64, f64)> = t.points.iter().map(|&(x, y)| fit.apply(x, y)).collect();
        fill_polygon(canvas, &pts, t.fill);
        let outline = WireStroke {
            points: t.points.clone(),
            closed: true,
            width: 1.0 / fit.scale.max(1e-6),
            rgb: t.stroke,
        };
        crate::wire::draw_strokes(canvas, std::slice::from_ref(&outline), fit);
    }
    crate::wire::draw_strokes(canvas, &f.front, fit);
}

/// Fills a polygon (canvas pixels) with a see-through colour.
fn fill_polygon(canvas: &mut Rgba, pts: &[(f64, f64)], rgba: [u8; 4]) {
    if pts.len() < 3 {
        return;
    }
    let (w, h) = (canvas.width as i64, canvas.height as i64);
    let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0) as i64;
    let y1 = pts
        .iter()
        .map(|p| p.1)
        .fold(f64::MIN, f64::max)
        .ceil()
        .min(h as f64 - 1.0) as i64;
    let a = rgba[3] as u32;
    for y in y0..=y1 {
        let yc = y as f64 + 0.5;
        let mut xs: Vec<f64> = Vec::new();
        for i in 0..pts.len() {
            let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
            if (p.1 <= yc) != (q.1 <= yc) {
                xs.push(p.0 + (yc - p.1) / (q.1 - p.1) * (q.0 - p.0));
            }
        }
        xs.sort_by(f64::total_cmp);
        for pair in xs.chunks_exact(2) {
            let (xa, xb) = ((pair[0].round() as i64).max(0), (pair[1].round() as i64).min(w));
            for x in xa..xb {
                let i = ((y * w + x) * 4) as usize;
                for (c, &v) in rgba.iter().take(3).enumerate() {
                    let d = canvas.pixels[i + c] as u32;
                    canvas.pixels[i + c] = ((v as u32 * a + d * (255 - a)) / 255) as u8;
                }
            }
        }
    }
}

/// How to make an animated GIF of an animation.
#[derive(Clone, Copy, Debug)]
pub struct GifOptions {
    /// Picture width, px; its height follows the animation's shape.
    pub width: u32,
    /// Frames each second, and how fast the animation runs (1 = as in the window).
    pub fps: f64,
    pub speed: f64,
    /// Room under the picture for the caption, px.
    pub band: u32,
    pub background: [u8; 3],
    /// Seconds the finished piece stays up before it starts again.
    pub hold_end: f64,
}

impl Anim {
    /// The animation as an animated GIF. `caption` writes step `n`'s words
    /// into the band at the bottom of each frame (the app has the font).
    pub fn gif(&self, o: &GifOptions, stone: Option<&Rgba>, mut caption: impl FnMut(&mut Rgba, usize)) -> Vec<u8> {
        let (bx0, by0, bx1, by1) = self.bounds();
        let width = o.width.clamp(120, 1600);
        let aspect = ((by1 - by0) / (bx1 - bx0).max(1.0)).clamp(0.5, 1.8);
        let pic_h = (width as f64 * aspect).round() as u32;
        let height = pic_h + o.band;
        let Some(fit) = Fit::for_box((bx0, by0, bx1, by1), width as f64, pic_h as f64, 8.0) else {
            return Vec::new();
        };
        let bg = [o.background[0], o.background[1], o.background[2], 255];
        let draw = |t: f64, caption: &mut dyn FnMut(&mut Rgba, usize)| {
            let f = self.frame(t);
            let mut c = Rgba::filled(width, height, bg);
            match &f.scene {
                // A 3D frame: drawn square, in the middle of the picture.
                Some(sc) => {
                    let side = width.min(pic_h);
                    let empty = Rgba::filled(1, 1, [128, 128, 128, 255]);
                    let img = crate::stone::render3d(&sc.0, sc.1, stone.unwrap_or(&empty), side, o.background);
                    let (ox, oy) = ((width - side) / 2, (pic_h - side) / 2);
                    for y in 0..side {
                        let src = (y * side * 4) as usize;
                        let dst = (((y + oy) * width + ox) * 4) as usize;
                        c.pixels[dst..dst + (side * 4) as usize]
                            .copy_from_slice(&img.pixels[src..src + (side * 4) as usize]);
                    }
                }
                None => paint_frame(&mut c, &f, stone, fit),
            }
            // The band under the picture: clear it again, then the words.
            for p in c.pixels[(pic_h * width * 4) as usize..].chunks_exact_mut(4) {
                p.copy_from_slice(&bg);
            }
            caption(&mut c, f.step);
            c
        };
        let total = self.duration();
        let fps = o.fps.clamp(2.0, 30.0);
        let step = o.speed.clamp(0.25, 4.0) / fps;
        let n = (total / step).ceil() as usize;
        let samples: Vec<Rgba> = (0..=12).map(|k| draw(total * k as f64 / 12.0, &mut caption)).collect();
        let mut g = crate::gif::GifWriter::new(width, height, &samples);
        let delay = (100.0 / fps).round() as u32;
        for k in 0..=n {
            let t = (k as f64 * step).min(total);
            let img = draw(t, &mut caption);
            let d = if k == n {
                delay + (o.hold_end * 100.0) as u32
            } else {
                delay
            };
            g.frame(&img, d);
        }
        g.finish()
    }
}

/// A see-through steel jaw from mm points.
fn jaw(pts_mm: &[(f64, f64)]) -> ToolShape {
    ToolShape {
        points: pts_mm.iter().map(|&(x, y)| (x * PX_PER_MM, y * PX_PER_MM)).collect(),
        fill: [120, 124, 134, 150],
        stroke: [70, 74, 84],
    }
}

/// Side cutters closing on the wire at (x, y) from the right: one blade
/// above the wire and one below, their tips meeting at the cut.
fn cutters(out: &mut Vec<ToolShape>, x: f64, y: f64, d: f64, slide: f64) {
    let gap = d / 2.0 + 0.1;
    let x = x + slide;
    out.push(jaw(&[(x, y - gap), (x + 6.0, y - gap - 2.6), (x + 7.5, y - gap - 0.9)]));
    out.push(jaw(&[(x, y + gap), (x + 7.5, y + gap + 0.9), (x + 6.0, y + gap + 2.6)]));
}

/// A shaded wire along mm points: dark edge, body, highlight (as in the
/// Wire Links drawing). `k` darkens it (wire behind the stem).
pub(crate) fn wire(out: &mut Vec<WireStroke>, pts_mm: &[(f64, f64)], closed: bool, d_mm: f64, rgb: [u8; 3], k: f64) {
    let px = |dy: f64| -> Vec<(f64, f64)> {
        pts_mm
            .iter()
            .map(|&(x, y)| (x * PX_PER_MM, (y + dy) * PX_PER_MM))
            .collect()
    };
    let shade = |f: f64| rgb.map(|c| (c as f64 * f * k).min(255.0) as u8);
    let light = rgb.map(|c| ((c as f64 + (255.0 - c as f64) * 0.65) * k).min(255.0) as u8);
    let d = d_mm * PX_PER_MM;
    out.push(WireStroke {
        points: px(0.0),
        closed,
        width: d,
        rgb: shade(0.55),
    });
    out.push(WireStroke {
        points: px(0.0),
        closed,
        width: d * 0.72,
        rgb: shade(1.0),
    });
    out.push(WireStroke {
        points: px(-d_mm * 0.16),
        closed,
        width: d * 0.24,
        rgb: light,
    });
}

fn fmt_mm(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches(".0").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anim(style: LoopStyle) -> LoopAnimation {
        LoopAnimation::new(&WireDesign::default(), style)
    }

    #[test]
    fn animated_gif_of_a_loop() {
        let a = Anim::Loop(anim(LoopStyle::Wrapped));
        let o = GifOptions {
            width: 200,
            fps: 4.0,
            speed: 2.0,
            band: 20,
            background: [255, 255, 255],
            hold_end: 1.5,
        };
        let mut steps = Vec::new();
        let g = a.gif(&o, None, |c, n| {
            steps.push(n);
            let end = c.pixels.len() - 4;
            c.pixels[end..].copy_from_slice(&[0, 0, 0, 255]);
        });
        assert_eq!(&g[..6], b"GIF89a");
        assert_eq!(u16::from_le_bytes([g[6], g[7]]), 200);
        assert!(g.len() > 2000 && g.len() < 2_000_000, "{}", g.len());
        // Every step's caption was written.
        assert_eq!(*steps.iter().max().unwrap(), a.captions().len() - 1);
        if let Ok(dir) = std::env::var("GIF_OUT") {
            std::fs::write(format!("{dir}/loop.gif"), &g).unwrap();
        }
    }

    #[test]
    fn steps_and_timing() {
        let a = anim(LoopStyle::Wrapped);
        assert_eq!(a.steps.len(), 10);
        assert!(a.steps[7].caption.contains("3 turns"));
        assert!(a.steps[0].caption.contains("20 ga (0.81 mm) copper"));
        let total = a.duration();
        assert!((a.step_start(a.steps.len()) - total).abs() < 1e-9);
        assert_eq!(a.step_at(0.0), 0);
        assert_eq!(a.step_at(total), a.steps.len() - 1);
        assert_eq!(a.step_at(a.step_start(4) + 0.01), 4);
        // Stepping forward and back.
        let t = a.step_start(4) + 1.0;
        assert_eq!(a.next_step_time(t), a.step_start(5));
        assert_eq!(a.prev_step_time(t), a.step_start(4));
        assert_eq!(a.prev_step_time(a.step_start(4) + 0.1), a.step_start(3));
        assert_eq!(a.prev_step_time(0.0), 0.0);
        let s = anim(LoopStyle::Simple);
        assert_eq!(s.steps.len(), 7);
        assert!(s.steps.iter().any(|x| x.caption.contains("sideways")));
    }

    /// The highest point of the wire in front, mm.
    fn top(f: &AnimFrame) -> f64 {
        f.front
            .iter()
            .flat_map(|s| s.points.iter())
            .map(|p| p.1 / PX_PER_MM)
            .fold(f64::MAX, f64::min)
    }

    #[test]
    fn wire_moves_through_the_steps() {
        let a = anim(LoopStyle::Wrapped);
        let at = |i: usize, frac: f64| a.step_start(i) + a.steps[i].secs * frac;
        // Before the bend the wire points straight up; after it, sideways.
        let up = a.frame(at(1, 0.5));
        assert!(top(&up) < a.bend_y() - 10.0);
        let side = a.frame(at(3, 0.5));
        assert!(top(&side) > a.bend_y() - 1.0, "flat after the bend");
        // After rolling (before the next link is hooked on), the loop rises a
        // loop's height above the bend.
        let rolled = a.frame(a.step_start(5));
        let want = a.bend_y() - 2.0 * a.r() - a.d / 2.0;
        assert!((top(&rolled) - want).abs() < 0.3, "{} vs {want}", top(&rolled));
        // Wraps appear one by one, and the tail is gone after the cut.
        let wrapping = a.frame(at(7, 0.5));
        let done = a.frame(at(9, 0.9));
        assert!(done.front.len() > wrapping.front.len() - 6);
        assert!(done.back.len() == 3, "only the stem behind once the tail is cut");
        assert!(done.tools.len() == 1);
        assert!(a.frame(a.duration()).tools.is_empty());
        // Every frame fits the bounds.
        let b = a.bounds();
        for k in 0..50 {
            let f = a.frame(a.duration() * k as f64 / 50.0);
            for st in f.front.iter().chain(&f.back) {
                assert!(st
                    .points
                    .iter()
                    .all(|&(x, y)| x >= b.0 && x <= b.2 && y >= b.1 && y <= b.3));
            }
        }
    }

    #[test]
    fn parts_are_formed_step_by_step() {
        for kind in PartKind::ALL {
            let part = Part::new(kind, 20, kind.default_size(), 2.5);
            let a = Anim::Part(PathAnimation::new(&part, Metal::Copper));
            let total = a.duration();
            // The wire is the same length all through (until trimmed), and the
            // finished frame is exactly the part.
            let len = |f: &AnimFrame| {
                let p = &f.front.first().or(f.back.first()).unwrap().points;
                p.windows(2)
                    .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
                    .sum::<f64>()
                    / PX_PER_MM
            };
            let pa = PathAnimation::new(&part, Metal::Copper);
            // Formed wire plus as much unformed wire as is shown.
            let start = len(&a.frame(0.0));
            let first = (part.path_len() + pa.spare).min(pa.reach);
            assert!((start - first).abs() < 0.05, "{kind:?} {start}");
            let end = len(&a.frame(total));
            let want = part.path_len()
                + if kind == PartKind::SpiralHeadPin {
                    SPIRAL_STEM.min(pa.reach)
                } else {
                    0.0
                };
            assert!((end - want).abs() < 0.05, "{kind:?} {end} {want}");
            assert!(a.frame(total).tools.is_empty());
            // Some step shows a tool.
            assert!(
                (0..40).any(|k| !a.frame(total * k as f64 / 40.0).tools.is_empty()),
                "{kind:?}"
            );
            let b = a.bounds();
            assert!(b.2 > b.0 && b.3 > b.1);
        }
        // The round-nose jaw is the size of the loop being made.
        let part = Part::new(PartKind::Figure8, 20, 3.0, 1.0);
        let a = PathAnimation::new(&part, Metal::Copper);
        let t = a.secs()[0] + a.secs()[1] * 0.5;
        let f = a.frame(t);
        let jaw = &f.tools[0].points;
        let xs: Vec<f64> = jaw.iter().map(|p| p.0 / PX_PER_MM).collect();
        let w = xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
        assert!((w - 3.0).abs() < 0.2, "{w}");
    }

    #[test]
    fn simple_loop_is_trimmed_before_rolling() {
        let a = anim(LoopStyle::Simple);
        let at = |i: usize, frac: f64| a.step_start(i) + a.steps[i].secs * frac;
        let len = |f: &AnimFrame| {
            let p = &f.front[0].points;
            p.windows(2)
                .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
                .sum::<f64>()
                / PX_PER_MM
        };
        let before = len(&a.frame(at(3, 0.2)));
        let after = len(&a.frame(at(3, 0.9)));
        assert!((after - a.loop_len()).abs() < 0.05, "{after}");
        assert!(before > after + 8.0);
        // Rolled: the same length of wire, now curled into the loop.
        let rolled = len(&a.frame(at(6, 0.5)));
        assert!((rolled - a.loop_len()).abs() < 0.1, "{rolled}");
    }
}
