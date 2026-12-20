//! Assembly steps: which parts are present at each stage, how far each wire is bent, the
//! designer's own text. A step names its parts by index into the design's parts.

use super::card::WireEnd;
use super::design::Design;
use super::vec3::V3;

/// The most steps in a design (and in a file that is read).
pub const MAX_STEPS: usize = 200;
/// The most marks that "done" can name.
pub const MAX_DONE: usize = 1000;

/// One part in a step. `done` is how many marks (bends and finished ends) of a wire are bent,
/// counted from the end `from`; the rest of the wire is straight. Coils, rings and beads are
/// present or not. `offset` is the shift, in mm, in the exploded drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct StepPart {
    pub part: usize,
    pub done: usize,
    pub from: WireEnd,
    pub offset: V3,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Step {
    pub name: String,
    /// The designer's own text; the program never writes it.
    pub note: String,
    pub parts: Vec<StepPart>,
}

/// Keeps what was read inside the design: steps past the limit, parts that do not exist and a part
/// named twice in one step are dropped.
pub(crate) fn tame(design: &mut Design) {
    design.steps.truncate(MAX_STEPS);
    let n = design.parts.len();
    for s in &mut design.steps {
        let mut seen = Vec::new();
        s.parts.retain(|p| {
            let keep = p.part < n && !seen.contains(&p.part);
            if keep {
                seen.push(p.part);
            }
            keep
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::lab::card::WireEnd;
    use crate::lab::design::Design;
    use crate::lab::library::Library;
    use crate::lab::samples::barbed_link_steel;
    use crate::lab::steps::{Step, StepPart, MAX_STEPS};

    fn with_steps() -> Design {
        let mut d = barbed_link_steel();
        d.steps = vec![
            Step {
                name: "A=1\nmásik".into(),
                note: "a = b\nsor \\ árvíztűrő".into(),
                parts: vec![
                    StepPart {
                        part: 0,
                        done: 2,
                        from: WireEnd::End,
                        offset: [0.0, -8.0, 0.0],
                    },
                    StepPart {
                        part: 1,
                        done: 0,
                        from: WireEnd::Start,
                        offset: [0.0; 3],
                    },
                ],
            },
            Step::default(),
        ];
        d
    }

    #[test]
    fn a_design_with_steps_survives_write_and_read() {
        let d = with_steps();
        assert_eq!(Design::read(&d.write(), &Library::default_set()), d);
    }

    #[test]
    fn an_old_file_without_steps_has_none() {
        let text = barbed_link_steel().write();
        assert!(!text.contains("[Step]"));
        assert!(Design::read(&text, &Library::default_set()).steps.is_empty());
    }

    #[test]
    fn reading_tames_the_steps() {
        let mut text = barbed_link_steel().write();
        text += "[Step]\nname = x\npart = 99 5 s 0 0 0\npart = 0 99999 e 1e9 NaN 0\npart = 0 3 s 1 1 1\n";
        let d = Design::read(&text, &Library::default_set());
        let parts = &d.steps[0].parts;
        assert_eq!(parts.len(), 1, "{parts:?}");
        assert!(parts[0].done <= 1000 && parts[0].offset.iter().all(|v| v.is_finite() && v.abs() <= 10_000.0));
        assert_eq!(parts[0].from, WireEnd::End, "the first mention of a part wins");
        let many = barbed_link_steel().write() + &"[Step]\nname = s\n".repeat(MAX_STEPS + 5);
        assert_eq!(Design::read(&many, &Library::default_set()).steps.len(), MAX_STEPS);
    }
}
