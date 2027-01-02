//! Steps that nobody plays back. A foot on the ground stays where it is, and the
//! body moves over it. When the body gets too far away from it, the foot has to
//! come along: it lifts, swings as quickly as its leg can, and lands where the body
//! will need it. So pushes make somebody stagger, turning on the spot takes small
//! steps, and who has a bad leg limps, without a movement for any of it.

use crate::space::{v3, V3, ZERO};

#[derive(Clone, Copy, Debug)]
pub struct Gait {
    /// Over the ground, pushes included.
    pub speed: V3,
    pub ahead: V3,
    /// Half the distance between the feet, and how far one stands before the other
    /// when nothing moves.
    pub wide: f64,
    pub apart: f64,
    /// What each leg can still do, 0 to 1.
    pub legs: [f64; 2],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Steps {
    /// Where the feet are, seen from above: the point under the ankle. And how high they
    /// are lifted.
    pub at: [V3; 2],
    pub high: [f64; 2],
    /// Where the toes point, seen from above.
    pub toes: [V3; 2],
    from: [(V3, V3); 2],
    /// How far the heel had come up, and the ankle with it, when the foot left the ground.
    left: [(f64, f64); 2],
    /// Seconds of the swing so far and in all; none when it stands.
    swing: [Option<(f64, f64)>; 2],
    begun: bool,
}

/// How long a swing takes, walking and running at full speed (s). Measured legs take
/// nearly the same time at any speed: who runs takes longer steps, not quicker ones.
const SWING: (f64, f64) = (0.38, 0.45);
/// Metres that the body moves over a foot on the ground, per m/s, and at most.
const OVER: (f64, f64) = (0.62, 0.94);
/// A foot lands at most this far ahead of the hip (m): there the leg is straight.
const LANDS: f64 = 0.34;
/// When standing, a foot may be this far from its place (m).
const SLACK: f64 = 0.13;
/// From the ankle to the ball of the foot and to the heel, and how high the ankle is (m).
const BALL: f64 = 0.12;
const HEEL: f64 = 0.055;
pub const ANKLE: f64 = 0.08;

impl Steps {
    /// Puts the feet under the body again, after falling or flying.
    pub fn forget(&mut self) {
        self.begun = false;
    }

    /// The feet know where they are.
    pub fn ready(&self) -> bool {
        self.begun
    }

    pub fn stands(&self, k: usize) -> bool {
        self.swing[k].is_none()
    }

    /// How much of a swing is done, if the foot is in the air.
    pub fn swings(&self, k: usize) -> Option<f64> {
        self.swing[k].map(|(t, whole)| (t / whole).min(1.0))
    }

    /// At this speed: how far the body moves over a foot on the ground (m), and how long
    /// a healthy leg swings (s).
    pub fn round(quick: f64) -> (f64, f64) {
        ((quick * OVER.0).min(OVER.1), SWING.0 + (SWING.1 - SWING.0) * (quick / 5.0).min(1.0))
    }

    pub fn step(&mut self, middle: V3, g: &Gait, dt: f64) {
        let flat = |v: V3| v3(v.x, 0.0, v.z);
        let (middle, speed) = (flat(middle), flat(g.speed));
        let right = v3(-g.ahead.z, 0.0, g.ahead.x);
        let quick = speed.length();
        let calm = (1.0 - quick).max(0.0);
        let run = ((quick - 1.8) / 1.5).clamp(0.0, 1.0);
        // Who runs puts one foot nearly in front of the other.
        let wide = g.wide * (1.0 - 0.35 * run);
        let side = |k: usize| if k == 0 { -1.0 } else { 1.0 };
        let home = |k: usize| middle + right * (side(k) * wide) - g.ahead * (side(k) * g.apart * calm);
        // Toes point a little outwards.
        let points = |k: usize| (g.ahead + right * (side(k) * 0.12 * (1.0 - 0.6 * run))).unit();
        if !self.begun || (0..2).any(|k| (self.at[k] - middle).length() > 1.3) {
            *self = Steps { at: [home(0), home(1)], toes: [points(0), points(1)], begun: true, ..Default::default() };
        }
        // So far ahead of the body a foot lands, and so far behind it leaves.
        let (over, swing) = Steps::round(quick);
        let front = (over * 0.42).min(LANDS);
        let way = if quick > 1e-6 { speed * (1.0 / quick) } else { ZERO };
        for k in 0..2 {
            let Some((t, whole)) = self.swing[k] else { continue };
            // Too long without any foot on the ground: down with the one that is further.
            let left = whole - t;
            let hurry = self.swing[1 - k].is_some_and(|(t, whole)| whole - t > left) && left > 0.6 * (swing - over / quick.max(0.1)).max(0.0);
            let t = t + dt * if hurry { 2.0 } else { 1.0 };
            let to = home(k) + speed * (whole - t).max(0.0) + way * front;
            let p = (t / whole).min(1.0);
            // At a run the foot is torn off the ground, or it would stay far behind.
            let smooth = p * p * (3.0 - 2.0 * p) * (1.0 - 0.28 * run) + p * (2.0 - p) * 0.28 * run;
            self.at[k] = self.from[k].0 + (to - self.from[k].0) * smooth;
            let toes = self.from[k].1 * (1.0 - p) + points(k) * p;
            self.toes[k] = if toes.length() > 0.1 { toes.unit() } else { points(k) };
            // The heel comes up behind, and the knee brings it forward under the body.
            self.high[k] = 6.75 * p * (1.0 - p) * (1.0 - p) * (0.04 + 0.05 * quick.min(1.5) + 0.055 * quick * run);
            self.swing[k] = (p < 1.0).then_some((t, whole));
        }
        // Who is furthest from where it should be goes first.
        let lacks = |k: usize| {
            let off = self.at[k] - home(k);
            if quick > 0.3 { -off.dot(way) - (over - front) } else { off.length() - SLACK }
        };
        let first = usize::from(lacks(1) > lacks(0));
        let other = 1 - first;
        // From standing side by side the first step comes at once.
        let starts = quick > 0.5 && self.swing[other].is_none() && (self.at[first] - self.at[other]).dot(way).abs() < 0.3 * over && lacks(first) > 0.15 - (over - front);
        // One foot carries the body. Only running has moments without any.
        let free = match self.swing[other] { None => true, Some((t, whole)) => quick > 2.2 && (t > 0.55 * whole || lacks(first) > 0.10) };
        if self.swing[first].is_none() && free && (lacks(first) > 0.0 || starts) {
            // A bad leg swings slowly, and a good one hurries while a bad one carries.
            // Running legs keep half a round apart.
            let beat = match self.swing[other] {
                Some((t, whole)) => (whole - t + 0.5 * (swing + over / quick)).clamp(0.75 * swing, 1.2 * swing),
                None => swing,
            };
            let time = beat * (1.0 + 0.8 * (1.0 - g.legs[first])) * (0.5 + 0.5 * g.legs[other]);
            (self.from[first], self.swing[first]) = ((self.at[first], self.toes[first]), Some((0.0, time)));
        }
    }

    /// Where the ankle is, and how far the sole is tilted (radians, heel up), for a leg
    /// of this length from a hip at `top`. A leg that gets too short lifts the heel, so
    /// that the foot rolls over its ball; landing ahead it comes down on the heel.
    /// The last number: how much of the lean of the shin comes on top, for a foot that hangs in the air.
    pub fn foot(&mut self, k: usize, top: V3, leg: f64, ground: f64) -> (V3, f64, f64) {
        let (toes, base) = (self.toes[k], v3(self.at[k].x, ground + self.high[k], self.at[k].z));
        let Some(p) = self.swings(k) else {
            let behind = (base - top).dot(toes) < 0.0;
            let roll = |a: f64| {
                let (s, c) = crate::math::sin_cos(a);
                if a >= 0.0 {
                    base + toes * (BALL - BALL * c + ANKLE * s) + v3(0.0, BALL * s + ANKLE * c, 0.0)
                } else {
                    base + toes * (HEEL * c + ANKLE * s - HEEL) + v3(0.0, ANKLE * c - HEEL * s, 0.0)
                }
            };
            let (way, most) = if behind { (0.05, 24) } else { (-0.05, 8) };
            let a = (0..=most).map(|i| way * i as f64).find(|&a| (roll(a) - top).length() <= leg).unwrap_or(way * most as f64);
            // Between two steps of the search, so that it turns smoothly.
            let a = if a == 0.0 { a } else {
                let (near, far) = ((roll(a) - top).length(), (roll(a - way) - top).length());
                a - way * ((leg - near) / (far - near).max(1e-6)).clamp(0.0, 1.0)
            };
            let at = roll(a);
            let off = at - base;
            self.left[k] = (off.dot(toes), off.y - ANKLE);
            return (at, a, 0.0);
        };
        let rest = (1.0 - p) * (1.0 - p);
        let (ahead, up) = self.left[k];
        let at = base + toes * (ahead * rest) + v3(0.0, ANKLE + up * rest, 0.0);
        // Hanging from the shin at first, and with the toes up before it lands.
        let on = p * p;
        (at, -0.22 * on, 1.0 - on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(s: &mut Steps, speed: f64, legs: [f64; 2], seconds: f64) -> (usize, [f64; 2], f64) {
        let (mut x, dt) = (0.0, 0.004);
        let (mut steps, mut stood, mut slid) = (0, [0.0; 2], 0.0f64);
        for _ in 0..(seconds / dt) as usize {
            x += speed * dt;
            let old = *s;
            s.step(v3(0.0, 0.0, -x), &Gait { speed: v3(0.0, 0.0, -speed), ahead: v3(0.0, 0.0, -1.0), wide: 0.12, apart: 0.14, legs }, dt);
            for k in 0..2 {
                if s.stands(k) && old.stands(k) {
                    slid = slid.max((s.at[k] - old.at[k]).length());
                    stood[k] += dt;
                }
                steps += usize::from(old.stands(k) && !s.stands(k));
            }
        }
        (steps, stood, slid)
    }

    /// Feet on the ground never slide. Walking takes about two steps per second,
    /// standing none, and a bad leg stands shorter than the good one.
    #[test]
    fn feet_stand_still_and_bad_legs_limp() {
        let mut s = Steps::default();
        walk(&mut s, 0.0, [1.0; 2], 0.1);
        assert_eq!(walk(&mut s, 0.0, [1.0; 2], 2.0).0, 0);
        let (steps, stood, slid) = walk(&mut s, 1.4, [1.0; 2], 10.0);
        assert!((15..32).contains(&steps) && slid < 1e-9, "{steps} {slid}");
        assert!((stood[0] - stood[1]).abs() < 0.6, "{stood:?}");
        let (_, stood, _) = walk(&mut Steps::default(), 1.0, [0.5, 1.0], 10.0);
        assert!(stood[0] < 0.85 * stood[1], "{stood:?}");
        let (run, ..) = walk(&mut Steps::default(), 5.0, [1.0; 2], 10.0);
        assert!((26..40).contains(&run), "{run}");
    }

    /// A push without any wish to walk makes somebody step to catch themselves.
    #[test]
    fn a_push_makes_somebody_step() {
        let mut s = Steps::default();
        let g = |v: f64| Gait { speed: v3(v, 0.0, 0.0), ahead: v3(0.0, 0.0, -1.0), wide: 0.12, apart: 0.14, legs: [1.0; 2] };
        s.step(ZERO, &g(0.0), 0.004);
        let (mut x, mut v, mut steps) = (0.0, 1.5f64, 0);
        for _ in 0..400 {
            let was = [s.stands(0), s.stands(1)];
            x += v * 0.004;
            v = (v - 0.02).max(0.0);
            s.step(v3(x, 0.0, 0.0), &g(v), 0.004);
            steps += (0..2).filter(|&k| was[k] && !s.stands(k)).count();
        }
        assert!((1..6).contains(&steps) && (0..2).all(|k| s.stands(k) && (s.at[k].x - x).abs() < 0.3), "{steps} {s:?} {x}");
    }
}
