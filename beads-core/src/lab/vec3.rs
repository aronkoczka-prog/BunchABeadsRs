//! Small 3D vector helpers.

/// A point or direction, millimetres.
pub type V3 = [f64; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// The direction of `a`; a zero (or not finite) vector stays zero.
pub fn unit(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-12 && l.is_finite() {
        scale(a, 1.0 / l)
    } else {
        [0.0; 3]
    }
}

/// `v` turned by `angle` radians about `axis` (right-hand rule); the axis need not be a unit vector.
pub fn rotate_about(v: V3, axis: V3, angle: f64) -> V3 {
    let k = unit(axis);
    let (s, c) = angle.sin_cos();
    add(add(scale(v, c), scale(cross(k, v), s)), scale(k, dot(k, v) * (1.0 - c)))
}

/// The angle from `a` to `b` about `axis`, in `(-pi, pi]`; positive by the right-hand rule.
pub fn signed_angle(a: V3, b: V3, axis: V3) -> f64 {
    dot(cross(a, b), unit(axis)).atan2(dot(a, b))
}

/// A unit vector perpendicular to `a` (always the same one for the same `a`).
pub fn any_perpendicular(a: V3) -> V3 {
    let helper = if a[0].abs() <= a[1].abs() && a[0].abs() <= a[2].abs() {
        [1.0, 0.0, 0.0]
    } else if a[1].abs() <= a[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    unit(cross(a, helper))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    fn close(a: V3, b: V3) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn cross_of_axes() {
        assert!(close(cross([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]));
    }

    #[test]
    fn rotate_quarter_turn_about_z() {
        assert!(close(rotate_about([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], FRAC_PI_2), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn signed_angle_sign() {
        let z = [0.0, 0.0, 1.0];
        assert!((signed_angle([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], z) - FRAC_PI_2).abs() < 1e-9);
        assert!((signed_angle([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], z) + FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn perpendicular_is_unit_and_orthogonal() {
        for a in [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0, 1.0]] {
            let p = any_perpendicular(a);
            assert!((len(p) - 1.0).abs() < 1e-9);
            assert!(dot(p, a).abs() < 1e-9);
        }
    }

    #[test]
    fn unit_of_zero_stays_zero() {
        assert_eq!(unit([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
    }
}
