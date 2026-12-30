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

/// Middle of weighted points, and the turn W that gives them this torque when
/// each gets the push weight * W x (place - middle). Those pushes add up to nothing else.
pub fn twist(points: &[(V3, f64)], torque: V3) -> (V3, V3) {
    let all: f64 = points.iter().map(|p| p.1).sum();
    let middle = points.iter().fold(V3::default(), |s, p| s + p.0 * (p.1 / all.max(1e-12)));
    let mut rows = [V3::default(); 3];
    for (at, w) in points {
        let r = *at - middle;
        for (n, row) in rows.iter_mut().enumerate() {
            *row += (V3::axis(n) * r.dot(r) - r * r.array()[n]) * *w;
        }
    }
    let [a, b, c] = rows;
    let whole = a.dot(b.cross(c));
    // Points in a line cannot be turned about that line.
    if whole <= 1e-9 * (a.x + b.y + c.z).powi(3) {
        return (middle, V3::default());
    }
    (middle, crate::space::v3(torque.dot(b.cross(c)), torque.dot(c.cross(a)), torque.dot(a.cross(b))) * (1.0 / whole))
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

    /// A torque that is handed to four points arrives in full and moves nothing along.
    #[test]
    fn a_torque_is_handed_on_in_full() {
        let points = [(v3(1.0, 0.0, 0.0), 2.0), (v3(0.0, 0.5, 3.0), 1.0), (v3(-2.0, 0.0, 1.0), 3.0), (v3(0.0, 1.0, -1.0), 1.5)];
        let torque = v3(4.0, -2.0, 7.0);
        let (middle, w) = twist(&points, torque);
        let push = points.map(|p| (p.0, w.cross(p.0 - middle) * p.1));
        let sum = push.iter().fold(V3::default(), |s, p| s + p.1);
        let turn = push.iter().fold(V3::default(), |s, p| s + p.0.cross(p.1));
        assert!(sum.length() < 1e-9 && (turn - torque).length() < 1e-9, "{sum:?} {turn:?}");
    }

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
