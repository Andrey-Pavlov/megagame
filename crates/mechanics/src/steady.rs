//! Steering jets that stop a body from spinning: which of them have to fire.
//! For space ships, satellites, and drones.

use crate::space::V3;

/// Spins slower than this are left alone, radians per second.
const ENOUGH: f64 = 0.004;

/// Spin of a cloud of points (place, speed, mass) about its middle, measured
/// along three axes that stand square to each other.
pub fn spin(points: &[(V3, V3, f64)], axes: [V3; 3]) -> V3 {
    let mass: f64 = points.iter().map(|p| p.2).sum();
    let mut middle = V3::default();
    let mut moved = V3::default();
    for (at, speed, m) in points {
        middle += *at * (*m / mass);
        moved += *speed * (*m / mass);
    }
    let (mut turning, mut inertia) = ([0.0; 3], [1e-9; 3]);
    for (at, speed, m) in points {
        let r = *at - middle;
        let l = r.cross(*speed - moved) * *m;
        for (n, a) in axes.iter().enumerate() {
            turning[n] += l.dot(*a);
            inertia[n] += m * (r.dot(r) - r.dot(*a) * r.dot(*a));
        }
    }
    (0..3).fold(V3::default(), |s, n| s + axes[n] * (turning[n] / inertia[n]))
}

/// Whether a jet at `arm` from the middle that pushes along `push` brakes this spin.
pub fn brakes(spin: V3, arm: V3, push: V3) -> bool {
    let torque = arm.cross(push);
    spin.length() > ENOUGH && torque.dot(spin) < -0.3 * torque.length() * spin.length()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::v3;

    /// A dumbbell that turns once in 60 seconds is measured right, and only the
    /// jets that push against the turning fire.
    #[test]
    fn the_right_jets_fire() {
        let w = std::f64::consts::PI / 30.0;
        let points = [(v3(10.0, 0.0, 0.0), v3(5.0, 0.0, -10.0 * w), 1.0), (v3(-10.0, 0.0, 0.0), v3(5.0, 0.0, 10.0 * w), 1.0)];
        let s = spin(&points, [V3::axis(0), V3::axis(1), V3::axis(2)]);
        assert!((s - v3(0.0, w, 0.0)).length() < 1e-9, "{s:?}");
        let arm = v3(10.0, 0.0, 0.0);
        assert!(brakes(s, arm, v3(0.0, 0.0, 1.0)) && !brakes(s, arm, v3(0.0, 0.0, -1.0)) && !brakes(s * 0.01, arm, v3(0.0, 0.0, 1.0)));
    }
}
