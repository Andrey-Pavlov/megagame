//! Anything thrown or shot through air: slowed by drag, pulled down by gravity.

use crate::math::{sin_cos, PI};

pub const GRAVITY: f64 = 9.81;

/// Measured values that change with speed: (speed, value), speed rising.
pub fn from_curve(curve: &[(f64, f64)], speed: f64) -> f64 {
    let n = curve.iter().position(|p| p.0 > speed).unwrap_or(curve.len());
    if n == 0 || n == curve.len() {
        return curve[n.min(curve.len() - 1)].1;
    }
    let (a, b) = (curve[n - 1], curve[n]);
    a.1 + (b.1 - a.1) * (speed - a.0) / (b.0 - a.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

/// What flies: its drag curve, radius and mass.
pub struct Flyer<'a> {
    pub drag: &'a [(f64, f64)],
    pub radius: f64,
    pub mass: f64,
}

impl Mover {
    pub fn speed(&self) -> f64 {
        (self.vx * self.vx + self.vy * self.vy).sqrt()
    }

    pub fn fly(&mut self, f: &Flyer, air_density: f64, dt: f64) {
        let v = self.speed();
        let front = PI * f.radius * f.radius;
        let slow = 0.5 * air_density * v * from_curve(f.drag, v) * front / f.mass * dt;
        self.vx -= self.vx * slow;
        self.vy -= self.vy * slow + GRAVITY * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
    }
}

/// The upward angle that hits a point at the same height this far away.
pub fn aim(f: &Flyer, air_density: f64, speed: f64, distance: f64, dt: f64) -> f64 {
    let mut angle = 0.0;
    for _ in 0..12 {
        let (s, c) = sin_cos(angle);
        let mut m = Mover { x: -distance, y: 0.0, vx: speed * c, vy: speed * s };
        while m.x + m.vx * dt < 0.0 && m.vx > 1.0 {
            m.fly(f, air_density, dt);
        }
        angle -= (m.y - m.x / m.vx * m.vy) / distance;
    }
    angle
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without air, aim matches the school formula for a thrown object.
    #[test]
    fn aim_matches_school_physics() {
        let f = Flyer { drag: &[(0.0, 0.0)], radius: 0.01, mass: 1.0 };
        let angle = aim(&f, 0.0, 100.0, 500.0, 1e-3);
        let expected = 0.5 * (500.0 * GRAVITY / 1e4).asin();
        assert!((angle - expected).abs() < 1e-3, "{angle} {expected}");
    }
}
