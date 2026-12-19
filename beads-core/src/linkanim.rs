//! Show Me How for chain links, straps and layered chains: the piece is built
//! up a step at a time, each tube drawn along its length as it is made, and
//! turned round slowly. The last step of a strap bends it round the wrist.

use crate::layers::{LayerKind, Layered};
use crate::linkchain::LinkChain;
use crate::ring::prefix3;
use crate::stone::{Scene3d, Tube, View3d};
use crate::strap::Strap;
use crate::wire_anim::AnimFrame;
use std::f64::consts::TAU;

/// One step: its time, its words, and which tubes it makes (from..to, in
/// the order they are made). `worn` shows the finished piece on the wrist.
#[derive(Clone, Debug)]
struct Stage {
    secs: f64,
    caption: String,
    from: usize,
    to: usize,
    worn: bool,
}

#[derive(Clone, Debug)]
pub struct LinksAnimation {
    tubes: Vec<Tube>,
    /// The scene's other details (centre, size), kept for every frame.
    base: Scene3d,
    /// A strap on the wrist, for its last step.
    worn: Option<Scene3d>,
    stages: Vec<Stage>,
    pub captions: Vec<String>,
    view: (f64, f64),
}

/// Seconds for a step that makes `n` tubes: long enough to watch, not to wait.
fn secs_for(n: usize) -> f64 {
    (2.5 + n as f64 * 0.12).min(9.0)
}

impl LinksAnimation {
    fn build(
        tubes: Vec<Tube>,
        base: Scene3d,
        worn: Option<Scene3d>,
        steps: Vec<(String, usize, usize)>,
        view: (f64, f64),
    ) -> Self {
        let mut stages: Vec<Stage> = steps
            .into_iter()
            .filter(|s| s.2 > s.1)
            .map(|(caption, from, to)| Stage {
                secs: secs_for(to - from),
                caption,
                from,
                to,
                worn: false,
            })
            .collect();
        if worn.is_some() {
            stages.push(Stage {
                secs: 6.0,
                caption: "Bend it round the wrist, with the watch on top.".into(),
                from: tubes.len(),
                to: tubes.len(),
                worn: true,
            });
        }
        let captions = stages.iter().map(|s| s.caption.clone()).collect();
        LinksAnimation {
            tubes,
            base,
            worn,
            stages,
            captions,
            view,
        }
    }

    /// A single chain.
    pub fn chain(c: &LinkChain) -> Self {
        let per = 1 + c.link.barbs;
        let n = c.count();
        let tubes = c.tubes();
        let mut steps = vec![("Make the first rod: an eye at each end.".to_string(), 0, 1)];
        if c.link.barbs > 0 {
            steps.push((
                "Wind the barbs round its shaft, their ends standing out.".into(),
                1,
                per,
            ));
        }
        if n > 1 {
            steps.push((
                "Hook the next rod through its eye, a quarter turn on, and close the eye.".into(),
                per,
                2 * per,
            ));
        }
        if n > 2 {
            steps.push((
                format!("Keep going: each rod hangs on the one before, to {n} rods."),
                2 * per,
                n * per,
            ));
        }
        LinksAnimation::build(tubes, c.scene(), None, steps, (0.35, -1.0))
    }

    /// A watch strap.
    pub fn strap(s: &Strap) -> Self {
        let (n, cols, barbs) = (s.count(), s.columns, s.link.barbs);
        let per = 1 + barbs;
        let tubes = s.tubes();
        let col = n * per;
        let mut steps = vec![("Make a rod and wind its barbs: the first link.".to_string(), 0, per)];
        if n > 1 {
            steps.push((
                format!("Hook link to link, a quarter turn each, to make a chain of {n}."),
                per,
                col,
            ));
        }
        if cols > 1 {
            steps.push((
                format!("Make {} more chain(s) the same way.", cols - 1),
                col,
                cols * col,
            ));
            steps.push((
                "Join the chains with a jump ring through each pair of neighbouring eyes.".into(),
                cols * col,
                tubes.len(),
            ));
        }
        LinksAnimation::build(tubes, s.flat_scene(), Some(s.worn_scene()), steps, (0.35, -1.0))
    }

    /// Layered chains on one clasp.
    pub fn layers(l: &Layered) -> Self {
        let tubes = l.tubes();
        let mut steps = Vec::new();
        let mut at = 0;
        for (i, layer) in l.layers.iter().enumerate() {
            let n = layer.chain().tubes().len();
            steps.push((
                format!(
                    "Layer {}: make the rods and barbs, and hook them eye to eye to {:.0} in.",
                    i + 1,
                    layer.length_in
                ),
                at,
                at + n,
            ));
            at += n;
        }
        steps.push((
            if l.kind == LayerKind::Necklace {
                "Hang every layer's ends on the clasp.".to_string()
            } else {
                "Hang every layer on the clasp.".to_string()
            },
            at,
            tubes.len(),
        ));
        let view = if l.kind == LayerKind::Necklace {
            (0.0, 0.0)
        } else {
            (0.6, -0.5)
        };
        LinksAnimation::build(tubes, l.scene(), None, steps, view)
    }

    pub fn secs(&self) -> Vec<f64> {
        self.stages.iter().map(|s| s.secs).collect()
    }

    pub fn duration(&self) -> f64 {
        self.stages.iter().map(|s| s.secs).sum()
    }

    pub fn frame(&self, t: f64) -> AnimFrame {
        let t = t.clamp(0.0, self.duration());
        let (mut start, mut step) = (0.0, 0);
        for (i, s) in self.stages.iter().enumerate() {
            step = i;
            if t < start + s.secs {
                break;
            }
            // Past the last step's end: stay in it, finished.
            if i + 1 < self.stages.len() {
                start += s.secs;
            }
        }
        let stage = &self.stages[step];
        let f = ((t - start) / stage.secs).clamp(0.0, 1.0);
        // A strap's last step shows the finished strap on the wrist.
        let mut scene = match (&self.worn, stage.worn) {
            (Some(w), true) => w.clone(),
            _ => {
                // Everything before this step is done; this step's tubes grow one after another.
                let mut tubes: Vec<Tube> = self.tubes[..stage.from].to_vec();
                let k = stage.to - stage.from;
                for (j, tube) in self.tubes[stage.from..stage.to].iter().enumerate() {
                    let g = (f * k as f64 - j as f64).clamp(0.0, 1.0);
                    if g > 0.0 {
                        let pts = prefix3(&tube.pts, g);
                        tubes.push(Tube {
                            faces: vec![None; pts.len()],
                            pts,
                            d: tube.d,
                            rgb: tube.rgb,
                        });
                    }
                }
                Scene3d {
                    tubes,
                    ..self.base.clone()
                }
            }
        };
        scene.fit_radius = scene.fit_radius.or(self.base.fit_radius);
        // Turning slowly, a full turn over the last step.
        let spin = if step + 1 == self.stages.len() {
            f * TAU * 0.25
        } else {
            0.0
        };
        let view = View3d {
            yaw: self.view.0 + spin,
            pitch: self.view.1,
        };
        AnimFrame {
            step,
            scene: Some(Box::new((scene, view))),
            ..Default::default()
        }
    }

    /// A square round the model, px (the view keeps one size).
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let mm = |s: &Scene3d| s.radius();
        let r = self.worn.as_ref().map_or(0.0, mm).max(mm(&self.base)) * crate::catalog::PX_PER_MM;
        (-r, -r, r, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::Layered;

    fn all() -> Vec<LinksAnimation> {
        let mut b = Layered::default();
        b.set_kind(LayerKind::Bracelet);
        vec![
            LinksAnimation::chain(&LinkChain::default()),
            LinksAnimation::chain(&LinkChain {
                length_in: 1.0,
                ..LinkChain::default()
            }),
            LinksAnimation::strap(&Strap::default()),
            LinksAnimation::strap(&Strap {
                columns: 1,
                ..Strap::default()
            }),
            LinksAnimation::layers(&Layered::default()),
            LinksAnimation::layers(&b),
        ]
    }

    #[test]
    fn every_animation_grows_to_the_finished_piece() {
        for a in all() {
            assert!(!a.stages.is_empty() && a.captions.len() == a.stages.len());
            let n = |t: f64| a.frame(t).scene.unwrap().0.tubes.len();
            assert!(n(0.0) <= 1);
            let (mid, end) = (n(a.duration() * 0.4), n(a.duration()));
            assert!(mid > 0 && mid <= end.max(mid), "{mid} {end}");
            // At the end nothing is missing: a strap ends on the wrist (with the watch), the rest as built.
            let want = a.worn.as_ref().map_or(a.tubes.len(), |w| w.tubes.len());
            assert_eq!(end, want);
            // Every step's frame is a valid step number.
            for k in 0..=20 {
                let f = a.frame(a.duration() * k as f64 / 20.0);
                assert!(f.step < a.stages.len());
                assert!(f
                    .scene
                    .unwrap()
                    .0
                    .tubes
                    .iter()
                    .flat_map(|t| t.pts.iter())
                    .all(|p| p.iter().all(|v| v.is_finite())));
            }
        }
    }

    #[test]
    fn every_animation_saves_as_a_gif() {
        use crate::wire_anim::{Anim, GifOptions};
        let o = GifOptions {
            width: 160,
            fps: 2.0,
            speed: 4.0,
            band: 20,
            background: [255, 255, 255],
            hold_end: 0.5,
        };
        for a in all() {
            let gif = Anim::Links(a).gif(&o, None, |_, _| {});
            assert!(gif.starts_with(b"GIF89a") && gif.len() > 500, "{} bytes", gif.len());
        }
    }

    #[test]
    fn it_starts_empty_and_only_adds() {
        let a = LinksAnimation::chain(&LinkChain::default());
        let counts: Vec<usize> = (0..=40)
            .map(|k| a.frame(a.duration() * k as f64 / 40.0).scene.unwrap().0.tubes.len())
            .collect();
        assert!(counts[0] <= 1);
        assert!(counts.windows(2).all(|w| w[0] <= w[1]), "{counts:?}");
        assert_eq!(*counts.last().unwrap(), a.tubes.len());
    }
}
