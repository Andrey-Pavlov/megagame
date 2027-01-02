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
        let had = self.energy(body);
        self.speed += change;
        self.turn += n * (p.torque * share * dt / body.turn_inertia);
        self.keep_within(body, had);
        false
    }

    /// How much of its front is in a material that it comes into at a slant: what only
    /// scrapes along is braked by what it scrapes, not by all of it. `deep` is how far its
    /// point is under the surface, `thick` how much material there is.
    pub fn sunk(&self, body: &Body, facing: V3, deep: f64, thick: f64) -> f64 {
        let steep = self.speed.unit().dot(facing).abs();
        let along = (1.0 - steep * steep).max(0.0).sqrt();
        let scrapes = ((along - 0.8) / 0.2).clamp(0.0, 1.0);
        1.0 - scrapes * (1.0 - (deep / (2.0 * body.radius).min(thick).max(1e-6)).clamp(0.0, 1.0))
    }

    /// A surface pushes back while the body has not sunk in all the way: only its
    /// lower side is pressed. Shallow hits come off again, steep ones go in.
    /// `deep` is how far it has sunk in, `thick` how much material there is.
    #[allow(clippy::too_many_arguments)]
    pub fn throw_back(&mut self, body: &Body, toughness: f64, facing: V3, deep: f64, thick: f64, most: f64, share: f64, dt: f64) {
        let full = 2.0 * body.radius;
        let v = self.speed.length();
        let outward = self.speed.dot(facing);
        if deep <= 0.0 || deep >= full || v <= 0.0 || outward >= most {
            return;
        }
        let upright = self.axis.dot(facing).abs();
        let flank = body.length * full * (1.0 - upright * upright).max(0.0).sqrt() + PI * body.radius * body.radius * upright;
        let s = deep / full;
        // A thin sheet tears around the edge before it can push harder.
        let tears = 2.0 * (body.length + full) * thick * toughness * 0.25;
        let graze = 1.0 - (outward / v) * (outward / v);
        let force = (toughness * flank * 4.0 * s * (1.0 - s)).min(tears) * graze * share;
        let gain = (force * dt / body.mass).min(most - outward);
        // Never more energy than before: what turns outward comes from the rest.
        let (before, had) = (v, self.energy(body));
        self.speed += facing * gain;
        let now = self.speed.length();
        if now > before {
            self.speed = self.speed * (before / now);
        }
        // It is pressed mostly near the leading end, which starts it tumbling.
        let arm = self.speed.unit() * (body.length * 0.08);
        self.turn += arm.cross(facing * (gain * body.mass)) * (1.0 / body.turn_inertia);
        self.keep_within(body, had);
    }

    /// It comes off a surface that faces this way, on the side from which it came: that
    /// springs back and gives it at least `most` metres per second outward. `closing` is
    /// how fast it came in, which says how hard it was pressed and so what it rubbed off.
    pub fn bounce_off(&mut self, body: &Body, facing: V3, closing: f64, most: f64) {
        const RUBS: f64 = 0.4;
        /// Share of its way that it loses when it lies right across it: then it catches on
        /// every bump instead of sliding over them.
        const CATCHES: f64 = 0.35;
        let (v, outward, had) = (self.speed.length(), self.speed.dot(facing), self.energy(body));
        if v <= 0.0 {
            return;
        }
        let along = self.speed - facing * outward;
        let l = along.length();
        let out = outward.max(most.min(0.5 * v));
        // Rubbing ends as soon as it rolls: that takes two sevenths at most.
        let slides = (v * v - out * out).max(0.0).sqrt().min(l);
        let c = self.axis.dot(along * (1.0 / l.max(1e-9)));
        let left = (slides - (RUBS * (closing.max(0.0) + out)).min(slides * 2.0 / 7.0)) * (1.0 - CATCHES * (1.0 - c * c).max(0.0));
        self.speed = along * (left / l.max(1e-9)) + facing * out;
        self.keep_within(body, had);
    }

    /// The last push went through a point this far from its middle, which turns it.
    pub fn off_centre(&mut self, body: &Body, by: V3, was: V3) {
        let had = self.energy(body);
        self.turn += by.cross((self.speed - was) * body.mass) * (1.0 / body.turn_inertia);
        self.keep_within(body, had);
    }

    /// Whatever makes it spin costs it speed: together never more than it had.
    fn keep_within(&mut self, body: &Body, had: f64) {
        let has = self.energy(body);
        if has > had {
            let less = (had / has).sqrt();
            self.speed = self.speed * less;
            self.turn = self.turn * less;
        }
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
