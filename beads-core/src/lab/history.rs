//! Undo and redo: the design as it was before each change.

use super::design::Design;

/// How many changes can be undone.
const LIMIT: usize = 100;

/// What can be undone and what can be done again. Each step is a whole copy of the design (the
/// designs are small), so there is nothing to get out of step with.
#[derive(Clone, Debug, Default)]
pub struct History {
    past: Vec<Design>,
    future: Vec<Design>,
}

impl History {
    /// Notes the design **as it was before** a change. A new change forgets what was undone.
    pub fn record(&mut self, before: &Design) {
        self.future.clear();
        self.past.push(before.clone());
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
    }

    /// The state before the last change, if there is one; `current` is kept to redo.
    pub fn undo(&mut self, current: &Design) -> Option<Design> {
        let previous = self.past.pop()?;
        self.future.push(current.clone());
        Some(previous)
    }

    /// The state after the change that was undone, if there is one; `current` is kept to undo.
    pub fn redo(&mut self, current: &Design) -> Option<Design> {
        let next = self.future.pop()?;
        self.past.push(current.clone());
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::design::{Part, PartKind, Placement, WirePart};

    fn named(name: &str) -> Design {
        Design {
            name: name.into(),
            hold_mm: 3.0,
            steps: vec![],
            parts: vec![],
        }
    }

    #[test]
    fn undo_and_redo_walk_the_changes() {
        let mut h = History::default();
        let (a, b, c) = (named("A"), named("B"), named("C"));
        h.record(&a); // A became B
        h.record(&b); // B became C
        assert!(h.can_undo() && !h.can_redo());
        let back = h.undo(&c).unwrap();
        assert_eq!(back.name, "B");
        let back = h.undo(&back).unwrap();
        assert_eq!(back.name, "A");
        assert!(!h.can_undo() && h.can_redo());
        let fwd = h.redo(&back).unwrap();
        assert_eq!(fwd.name, "B");
        assert_eq!(h.redo(&fwd).unwrap().name, "C");
        assert!(h.redo(&c).is_none());
        let _ = a;
    }

    #[test]
    fn recording_clears_the_redo_branch() {
        let mut h = History::default();
        h.record(&named("A"));
        let back = h.undo(&named("B")).unwrap();
        assert!(h.can_redo());
        h.record(&back); // a new change from A
        assert!(!h.can_redo());
        assert!(h.redo(&named("X")).is_none());
    }

    #[test]
    fn undo_on_empty_is_none_and_harmless() {
        let mut h = History::default();
        assert!(h.undo(&named("A")).is_none() && h.redo(&named("A")).is_none());
        assert!(!h.can_undo() && !h.can_redo());
        h.clear();
    }

    #[test]
    fn history_is_limited_to_100() {
        let mut h = History::default();
        for i in 0..101 {
            h.record(&named(&i.to_string()));
        }
        let mut cur = named("now");
        let mut last = String::new();
        let mut steps = 0;
        while let Some(prev) = h.undo(&cur) {
            last = prev.name.clone();
            cur = prev;
            steps += 1;
        }
        assert_eq!(steps, 100);
        assert_eq!(last, "1", "the oldest state fell out");
    }

    #[test]
    fn clear_forgets_everything() {
        let mut h = History::default();
        h.record(&named("A"));
        let _ = h.undo(&named("B"));
        h.clear();
        assert!(!h.can_undo() && !h.can_redo());
    }

    #[test]
    fn undo_restores_the_designers_text() {
        let text = "1. sor\n2 = [x] # nem komment \\ vissza";
        let mut d = named("T");
        d.parts.push(Part {
            name: "W".into(),
            kind: PartKind::Wire(WirePart::new(1.0, 0, &[[0.0; 3], [5.0, 0.0, 0.0]])),
            note: text.into(),
            place: Placement::default(),
        });
        let mut h = History::default();
        h.record(&d);
        d.parts[0].note = "mást írtam".into();
        let back = h.undo(&d).unwrap();
        assert_eq!(back.parts[0].note, text);
        assert_eq!(h.redo(&back).unwrap().parts[0].note, "mást írtam");
    }
}
