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

/// A new step at the end: a copy of the last step's parts (the first step is empty), named
/// "Lépés N" with the lowest N not yet used. Returns its index. At `MAX_STEPS` nothing is added (the
/// file would not keep more) and the last step's index is returned.
pub fn add_step(design: &mut Design) -> usize {
    if design.steps.len() >= MAX_STEPS {
        return design.steps.len() - 1;
    }
    let name = (1..)
        .map(|n| format!("Lépés {n}"))
        .find(|name| !design.steps.iter().any(|s| &s.name == name))
        .unwrap_or_default();
    let parts = design.steps.last().map(|s| s.parts.clone()).unwrap_or_default();
    design.steps.push(Step {
        name,
        note: String::new(),
        parts,
    });
    design.steps.len() - 1
}

/// Removes step `i`; false if there is no such step.
pub fn remove_step(design: &mut Design, i: usize) -> bool {
    if i >= design.steps.len() {
        return false;
    }
    design.steps.remove(i);
    true
}

/// Moves step `from` to be step `to`, the others shifting; false if either is not a step.
pub fn move_step(design: &mut Design, from: usize, to: usize) -> bool {
    if from >= design.steps.len() || to >= design.steps.len() {
        return false;
    }
    let s = design.steps.remove(from);
    design.steps.insert(to, s);
    true
}

/// Puts a part in a step (nothing done, from the start, not shifted) or takes it out. A step or part
/// that does not exist is ignored.
pub fn set_present(design: &mut Design, step: usize, part: usize, present: bool) {
    if part >= design.parts.len() {
        return;
    }
    let Some(s) = design.steps.get_mut(step) else { return };
    let at = s.parts.iter().position(|p| p.part == part);
    match (present, at) {
        (true, None) => s.parts.push(StepPart {
            part,
            done: 0,
            from: WireEnd::Start,
            offset: [0.0; 3],
        }),
        (false, Some(i)) => {
            s.parts.remove(i);
        }
        _ => {}
    }
}

/// The part's state in a step, if it is in it.
pub fn part_state_mut(design: &mut Design, step: usize, part: usize) -> Option<&mut StepPart> {
    design.steps.get_mut(step)?.parts.iter_mut().find(|p| p.part == part)
}

fn present_in(design: &Design, step: usize, part: usize) -> bool {
    design
        .steps
        .get(step)
        .is_some_and(|s| s.parts.iter().any(|p| p.part == part))
}

/// Whether the part is in `step` but not in the step before it (every part is new in step 0).
pub fn is_new_in(design: &Design, step: usize, part: usize) -> bool {
    present_in(design, step, part) && (step == 0 || !present_in(design, step - 1, part))
}

/// Part `removed` is gone and the parts after it moved up one: the steps follow.
pub(crate) fn part_removed(design: &mut Design, removed: usize) {
    for s in &mut design.steps {
        s.parts.retain(|p| p.part != removed);
        for p in &mut s.parts {
            if p.part > removed {
                p.part -= 1;
            }
        }
    }
}

/// Part `from` became part `to` and the ones between shifted: the steps follow.
pub(crate) fn part_moved(design: &mut Design, from: usize, to: usize) {
    let map = |i: usize| {
        if i == from {
            to
        } else if from < to && i > from && i <= to {
            i - 1
        } else if to < from && i >= to && i < from {
            i + 1
        } else {
            i
        }
    };
    for s in &mut design.steps {
        for p in &mut s.parts {
            p.part = map(p.part);
        }
    }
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
    use crate::lab::edit::{move_part, remove_part};
    use crate::lab::library::Library;
    use crate::lab::samples::barbed_link_steel;
    use crate::lab::steps::*;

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

    fn three_part_steps() -> Design {
        let mut d = barbed_link_steel();
        d.steps = vec![Step::default(), Step::default()];
        for (st, ps) in [(0, vec![0, 1]), (1, vec![0, 1, 2])] {
            for p in ps {
                set_present(&mut d, st, p, true);
            }
        }
        d
    }

    fn held(d: &Design, step: usize) -> Vec<usize> {
        d.steps[step].parts.iter().map(|p| p.part).collect()
    }

    #[test]
    fn removing_a_part_removes_it_from_the_steps_and_shifts_the_rest() {
        let mut d = three_part_steps();
        assert!(remove_part(&mut d, 1));
        assert_eq!(held(&d, 0), vec![0]);
        assert_eq!(held(&d, 1), vec![0, 1]);
    }

    #[test]
    fn moving_a_part_keeps_the_steps_on_the_same_part() {
        let mut d = three_part_steps();
        let name = d.parts[0].name.clone();
        assert!(move_part(&mut d, 0, 2));
        assert_eq!(d.parts[2].name, name);
        assert_eq!(held(&d, 1), vec![2, 0, 1]);
        assert!(move_part(&mut d, 2, 0));
        assert_eq!(held(&d, 1), vec![0, 1, 2]);
    }

    #[test]
    fn add_step_copies_the_last_one_and_numbers_the_name() {
        let mut d = three_part_steps();
        d.steps[0].name = "Lépés 1".into();
        let i = add_step(&mut d);
        assert_eq!((i, d.steps[i].name.as_str()), (2, "Lépés 2"));
        assert_eq!(d.steps[2].parts, d.steps[1].parts);
        let mut empty = barbed_link_steel();
        assert!(empty.steps.is_empty() && add_step(&mut empty) == 0 && empty.steps[0].parts.is_empty());
    }

    #[test]
    fn steps_stop_at_the_limit_a_file_keeps() {
        let mut d = barbed_link_steel();
        for _ in 0..MAX_STEPS + 5 {
            add_step(&mut d);
        }
        assert_eq!(d.steps.len(), MAX_STEPS);
        assert_eq!(Design::read(&d.write(), &Library::default_set()).steps.len(), MAX_STEPS);
        assert_eq!(add_step(&mut d), MAX_STEPS - 1);
    }

    #[test]
    fn move_step_and_remove_step_report_bad_indexes() {
        let mut d = three_part_steps();
        let before = d.clone();
        assert!(!remove_step(&mut d, 9) && !move_step(&mut d, 0, 9) && !move_step(&mut d, 9, 0));
        assert_eq!(d, before);
        assert!(move_step(&mut d, 0, 1) && held(&d, 0) == vec![0, 1, 2]);
        assert!(remove_step(&mut d, 0) && d.steps.len() == 1);
    }

    #[test]
    fn set_present_toggles_and_ignores_bad_indexes() {
        let mut d = three_part_steps();
        set_present(&mut d, 0, 2, true);
        assert_eq!(held(&d, 0), vec![0, 1, 2]);
        set_present(&mut d, 0, 2, true);
        assert_eq!(held(&d, 0), vec![0, 1, 2], "no duplicate");
        set_present(&mut d, 0, 2, false);
        assert_eq!(held(&d, 0), vec![0, 1]);
        let before = d.clone();
        set_present(&mut d, 9, 0, true);
        set_present(&mut d, 0, 9, true);
        assert_eq!(d, before);
        assert!(part_state_mut(&mut d, 0, 1).is_some() && part_state_mut(&mut d, 0, 2).is_none());
    }

    #[test]
    fn is_new_in_is_true_only_where_a_part_first_appears() {
        let d = three_part_steps();
        assert!(is_new_in(&d, 0, 0) && is_new_in(&d, 0, 1) && !is_new_in(&d, 0, 2));
        assert!(!is_new_in(&d, 1, 0) && !is_new_in(&d, 1, 1) && is_new_in(&d, 1, 2));
        assert!(!is_new_in(&d, 5, 0));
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
