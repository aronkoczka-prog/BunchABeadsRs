//! The half-finished shape of a wire: the first marks (bends and finished ends) from one end are
//! bent, the rest of the wire is still straight.

use super::card::WireEnd;
use super::vec3::{add, len, scale, sub, unit, V3};
use super::wire::{elems_centre_line, elems_point_at, feature_len, WirePart};

/// The same wire seen from its other end: the points in the other order, the two ends swapped.
pub fn reversed(w: &WirePart) -> WirePart {
    let mut r = w.clone();
    r.nodes.reverse();
    std::mem::swap(&mut r.start, &mut r.end);
    r
}

/// The centre line with the first `done` marks counted from `from` bent and the rest straight,
/// always in the wire's own frame and in its own start-to-end order. `done` past the number of
/// marks gives the finished wire.
pub fn partial_line(w: &WirePart, done: usize, from: WireEnd) -> Vec<V3> {
    match from {
        WireEnd::Start => forward(w, done),
        WireEnd::End => {
            let mut v = forward(&reversed(w), done);
            v.reverse();
            v
        }
    }
}

fn forward(w: &WirePart, done: usize) -> Vec<V3> {
    let (elems, _) = w.layout();
    let marks = w.marks();
    if elems.is_empty() || done >= marks.len() {
        return w.centre_line();
    }
    let total: f64 = elems.iter().map(|e| e.length()).sum();
    let (mut pts, s_cut, tangent): (Vec<V3>, f64, V3);
    if done == 0 {
        // The whole wire straight, from where its tip would be if the end were not bent.
        let nodes: Vec<V3> = w
            .nodes
            .iter()
            .map(|n| n.p)
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .collect();
        let fl = feature_len(&w.start, w.d);
        let first = elems_point_at(&elems, fl).unwrap_or(nodes[0]);
        let ahead = elems_point_at(&elems, fl + 1e-3).unwrap_or(first);
        let u = unit(sub(ahead, first));
        pts = Vec::new();
        s_cut = 0.0;
        tangent = u;
        pts.push(sub(first, scale(u, fl)));
    } else {
        s_cut = marks[done - 1].s_end;
        let mut end = 0.0;
        let mut keep = 0;
        for e in &elems {
            if end + e.length() <= s_cut + 1e-6 {
                end += e.length();
                keep += 1;
            } else {
                break;
            }
        }
        pts = elems_centre_line(&elems[..keep]);
        let here = elems_point_at(&elems, s_cut).unwrap_or([0.0; 3]);
        let ahead = elems_point_at(&elems, (s_cut + 1e-3).min(total)).unwrap_or(here);
        tangent = unit(sub(ahead, here));
        if let Some(&last) = pts.last() {
            // The finished part ends where the bend ends.
            if len(sub(last, here)) > 1e-6 {
                pts.push(here);
            }
        } else {
            pts.push(here);
        }
    }
    let rest = (total - s_cut).max(0.0);
    let start = *pts.last().unwrap_or(&[0.0; 3]);
    let steps = rest.floor() as usize;
    for k in 1..=steps {
        pts.push(add(start, scale(tangent, k as f64)));
    }
    if rest - steps as f64 > 1e-9 {
        pts.push(add(start, scale(tangent, rest)));
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::vec3::cross;
    use crate::lab::wire::EndFeature;

    fn rod() -> WirePart {
        let mut w = WirePart::new(1.0, 0, &[[5.0, 0.0, 0.0], [35.0, 0.0, 0.0]]);
        let eye = EndFeature::Loop {
            outer_d: 4.5,
            plane_deg: 0.0,
        };
        w.start = eye;
        w.end = eye;
        w
    }

    fn zed() -> WirePart {
        WirePart::new(
            1.0,
            0,
            &[[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [20.0, 10.0, 0.0]],
        )
    }

    fn collinear(pts: &[V3]) -> bool {
        let (a, b) = (pts[0], *pts.last().unwrap());
        let d = unit(sub(b, a));
        pts.iter().all(|&p| len(cross(sub(p, a), d)) < 1e-6)
    }

    fn polyline_len(pts: &[V3]) -> f64 {
        pts.windows(2).map(|w| len(sub(w[1], w[0]))).sum()
    }

    #[test]
    fn no_marks_done_is_a_straight_wire_of_the_same_length() {
        for w in [rod(), zed()] {
            let p = partial_line(&w, 0, WireEnd::Start);
            assert!(collinear(&p), "{p:?}");
            assert!(
                (polyline_len(&p) - w.length()).abs() < 1e-3,
                "{} vs {}",
                polyline_len(&p),
                w.length()
            );
        }
    }

    #[test]
    fn all_marks_done_is_the_finished_centre_line() {
        for w in [rod(), zed()] {
            let n = w.marks().len();
            assert_eq!(partial_line(&w, n, WireEnd::Start), w.centre_line());
            assert_eq!(partial_line(&w, 99, WireEnd::End), w.centre_line());
        }
    }

    #[test]
    fn some_marks_done_keeps_the_finished_part_and_straightens_the_rest() {
        let w = zed();
        let p = partial_line(&w, 1, WireEnd::Start);
        assert_eq!(&p[..2], &w.centre_line()[..2]);
        assert_eq!(p[1], [10.0, 0.0, 0.0]);
        // After the first bend the wire still goes the way it had turned, straight on.
        let rest = &p[1..];
        assert!(collinear(rest));
        let end = rest.last().unwrap();
        assert!(len(sub(*end, [10.0, 20.0, 0.0])) < 1e-6, "{end:?}");
        assert!((polyline_len(&p) - w.length()).abs() < 1e-3);
    }

    #[test]
    fn counting_from_the_end() {
        let w = rod();
        let p = partial_line(&w, 1, WireEnd::End);
        let third = p.len() / 3;
        assert!(collinear(&p[..third]), "the start is still straight");
        assert!(p[..third].iter().all(|q| q[1].abs() < 1e-6 && q[2].abs() < 1e-6));
        assert!(
            p[p.len() - 10..].iter().any(|q| len([0.0, q[1], q[2]]) > 1.0),
            "the end eye is bent"
        );
        assert!((polyline_len(&p) - w.length()).abs() < 0.5);
    }

    #[test]
    fn bad_wires_give_finite_points() {
        let one = WirePart::new(1.0, 0, &[[1.0, 2.0, 3.0]]);
        let nan = WirePart::new(1.0, 0, &[[f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]);
        let same = WirePart::new(1.0, 0, &[[1.0; 3], [1.0; 3]]);
        for w in [one, nan, same] {
            for (done, from) in [(0, WireEnd::Start), (1, WireEnd::End), (5, WireEnd::Start)] {
                let p = partial_line(&w, done, from);
                assert!(p.iter().all(|q| q.iter().all(|v| v.is_finite())), "{p:?}");
            }
        }
    }
}
