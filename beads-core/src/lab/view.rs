//! Orthographic views of the design: which two coordinates a view shows, and back.

use super::vec3::V3;

/// A flat view of the design. In each, the first number is the horizontal axis on the picture and
/// the second the vertical one: front shows (x, y), top (x, z), side (z, y).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Front,
    Top,
    Side,
}

impl View {
    /// A point as this view shows it.
    pub fn project(self, p: V3) -> (f64, f64) {
        match self {
            View::Front => (p[0], p[1]),
            View::Top => (p[0], p[2]),
            View::Side => (p[2], p[1]),
        }
    }

    /// `p` with the two coordinates this view shows set from `uv`; the one it hides stays.
    pub fn unproject(self, p: V3, uv: (f64, f64)) -> V3 {
        match self {
            View::Front => [uv.0, uv.1, p[2]],
            View::Top => [uv.0, p[1], uv.1],
            View::Side => [p[0], uv.1, uv.0],
        }
    }

    /// The names of the horizontal and vertical axes.
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            View::Front => ("x", "y"),
            View::Top => ("x", "z"),
            View::Side => ("z", "y"),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            View::Front => "Elölnézet",
            View::Top => "Felülnézet",
            View::Side => "Oldalnézet",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: V3 = [1.0, 2.0, 3.0];

    #[test]
    fn project_axes() {
        assert_eq!(View::Front.project(P), (1.0, 2.0));
        assert_eq!(View::Top.project(P), (1.0, 3.0));
        assert_eq!(View::Side.project(P), (3.0, 2.0));
    }

    #[test]
    fn unproject_keeps_the_hidden_coordinate() {
        assert_eq!(View::Front.unproject(P, (5.0, 6.0)), [5.0, 6.0, 3.0]);
        assert_eq!(View::Top.unproject(P, (5.0, 6.0)), [5.0, 2.0, 6.0]);
        assert_eq!(View::Side.unproject(P, (5.0, 6.0)), [1.0, 6.0, 5.0]);
    }

    #[test]
    fn unproject_round_trips_every_view() {
        for v in [View::Front, View::Top, View::Side] {
            assert_eq!(v.unproject(P, v.project(P)), P);
        }
    }

    #[test]
    fn labels_and_titles() {
        let all = [View::Front, View::Top, View::Side];
        assert_eq!(View::Front.label(), ("x", "y"));
        assert_eq!(View::Top.label(), ("x", "z"));
        assert_eq!(View::Side.label(), ("z", "y"));
        let titles: Vec<&str> = all.iter().map(|v| v.title()).collect();
        assert_eq!(titles, vec!["Elölnézet", "Felülnézet", "Oldalnézet"]);
    }
}
