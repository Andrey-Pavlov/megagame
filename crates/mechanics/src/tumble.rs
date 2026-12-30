//! A round body, such as a bullet, that moves and turns freely in 3D while a
//! material pushes on it. The push comes from `solid`, so nothing is scripted.

use crate::{flight::{from_curve, Flyer, GRAVITY}, math::PI, solid::Body, space::{side, v3, V3}};

#[derive(Clone, Copy, Debug)]
pub struct Tumbler {
    pub at: V3,
    pub speed: V3,
    /// Where the tip points.
    pub axis: V3,
    /// Turning speed around each direction, radians per second.
    pub turn: V3,
}

impl Tumbler {
    pub fn energy(&self, body: &Body) -> f64 {
        0.5 * body.mass * self.speed.dot(self.speed)
            + 0.5 * body.turn_inertia * self.turn.dot(self.turn)
    }

    pub fn tip(&self, body: &Body) -> V3 {
        self.at + self.axis * (body.length * 0.5)
    }

    /// Cosine of the angle between where it points and where it goes.
    pub fn straightness(&self) -> f64 {
        self.axis.dot(self.speed.unit())
    }

    /// Spin holds the point forward, so the standard drag curve applies.
    pub fn fly_straight(&mut self, f: &Flyer, air: f64, dt: f64) {
        let v = self.speed.length();
        let front = PI * f.radius * f.radius;
        let old = self.speed.unit();
        self.speed -= self.speed * (0.5 * air * v * from_curve(f.drag, v) * front / f.mass * dt);
        self.speed.y -= GRAVITY * dt;
        self.at += self.speed * dt;
        // The axis follows the path and keeps its small wobble.
        self.axis = (self.axis + self.speed.unit() - old).unit();
    }

    /// Pushed by a material for one time step. `share` is the part of this step
    /// spent in the material, so thin sheets count exactly. True: it stopped.
    pub fn push(&mut self, body: &Body, density: f64, toughness: f64, share: f64, dt: f64) -> bool {
        let v = self.speed.length();
        if v <= 0.0 {
            return true;
        }
        let along = self.speed.dot(self.axis);
        let sideways = self.speed - self.axis * along;
        let across = sideways.length();
        let e = if across > 1e-9 { sideways * (1.0 / across) } else { side(self.axis) };
        let n = self.axis.cross(e);
        let p = body.push(density, toughness, along, across, self.turn.dot(n));
        let change = (self.axis * p.along + e * p.across) * (share * dt / body.mass);
        // A push can stop a body, never throw it back.
        if (self.speed + change).dot(self.speed) <= 0.0 {
            self.speed = v3(0.0, 0.0, 0.0);
            self.turn = v3(0.0, 0.0, 0.0);
            return true;
        }
        self.speed += change;
        self.turn += n * (p.torque * share * dt / body.turn_inertia);
        false
    }

    pub fn drift(&mut self, dt: f64) {
        self.speed.y -= GRAVITY * dt;
        self.at += self.speed * dt;
        self.axis = (self.axis + self.turn.cross(self.axis) * dt).unit();
    }

    /// Half the width and half the height of the opening it needs, and the
    /// direction of the larger one.
    pub fn opening(&self, body: &Body) -> (f64, f64, V3) {
        let way = self.speed.unit();
        let c = self.axis.dot(way);
        let lean = self.axis - way * c;
        let s = lean.length();
        let long = (body.radius * c.abs() + body.length * 0.5 * s).min(body.length * 0.5);
        let e = if s > 1e-6 { lean * (1.0 / s) } else { side(way) };
        (long.max(body.radius), body.radius, e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bullet() -> Body {
        Body::new(&[(0.0, 0.0031), (0.0139, 0.004), (0.023, 0.0017), (0.0268, 0.0003)], 0.0079)
    }

    /// Pushing through a soft material never creates energy, and a bullet that
    /// arrives slightly tilted turns over by itself.
    #[test]
    fn tumbles_and_only_loses_energy() {
        let b = bullet();
        let tilt = v3(1.0, 0.01, 0.0).unit();
        let mut t = Tumbler { at: V3::default(), speed: v3(700.0, 0.0, 0.0), axis: tilt, turn: V3::default() };
        let (mut last, mut sideways) = (t.energy(&b), false);
        for _ in 0..2000 {
            if t.push(&b, 1040.0, 150e3, 1.0, 1e-6) {
                break;
            }
            t.drift(1e-6);
            let e = t.energy(&b);
            assert!(e <= last * (1.0 + 1e-4), "{e} {last}");
            last = e;
            sideways |= t.straightness() < 0.2;
        }
        assert!(sideways);
    }

    /// It behaves the same whichever way it is fired.
    #[test]
    fn direction_does_not_matter() {
        let b = bullet();
        let run = |way: V3, lean: V3| {
            let mut t = Tumbler { at: V3::default(), speed: way * 700.0, axis: (way + lean * 0.02).unit(), turn: V3::default() };
            for _ in 0..500 {
                t.push(&b, 2000.0, 1e7, 1.0, 1e-6);
                t.at += t.speed * 1e-6;
                t.axis = (t.axis + t.turn.cross(t.axis) * 1e-6).unit();
            }
            (t.at.length(), t.speed.length())
        };
        let a = run(v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0));
        let c = run(v3(0.0, 0.6, -0.8), v3(1.0, 0.0, 0.0));
        assert!((a.0 - c.0).abs() < 1e-6 && (a.1 - c.1).abs() < 1e-3, "{a:?} {c:?}");
    }
}
