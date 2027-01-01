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
    /// Where the feet are, seen from above, and how high they are lifted.
    pub at: [V3; 2],
    pub high: [f64; 2],
    from: [V3; 2],
    /// Seconds of the swing so far and in all; none when it stands.
    swing: [Option<(f64, f64)>; 2],
    begun: bool,
}

/// How long a swing takes, walking and running at full speed (s).
const SWING: (f64, f64) = (0.34, 0.24);
/// A leg reaches so far ahead or behind (m).
const REACH: f64 = 0.46;
/// When standing, a foot may be this far from its place (m).
const SLACK: f64 = 0.13;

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

    pub fn step(&mut self, middle: V3, g: &Gait, dt: f64) {
        let flat = |v: V3| v3(v.x, 0.0, v.z);
        let (middle, speed) = (flat(middle), flat(g.speed));
        let right = v3(-g.ahead.z, 0.0, g.ahead.x);
        let quick = speed.length();
        let calm = (1.0 - quick).max(0.0);
        let home = |k: usize| {
            let s = if k == 0 { -1.0 } else { 1.0 };
            middle + right * (s * g.wide) - g.ahead * (s * g.apart * calm)
        };
        if !self.begun || (0..2).any(|k| (self.at[k] - middle).length() > 1.3) {
            *self = Steps { at: [home(0), home(1)], begun: true, ..Default::default() };
        }
        let swing = SWING.0 + (SWING.1 - SWING.0) * (quick / 5.0).min(1.0);
        // So far ahead of the body a foot lands, and so far behind it leaves.
        let half = if quick > 1e-6 { speed * ((quick * swing * 0.62).min(REACH) / quick) } else { ZERO };
        for k in 0..2 {
            let Some((t, whole)) = self.swing[k] else { continue };
            let t = t + dt;
            let to = home(k) + speed * (whole - t).max(0.0) + half;
            let p = (t / whole).min(1.0);
            let smooth = p * p * (3.0 - 2.0 * p);
            self.at[k] = self.from[k] + (to - self.from[k]) * smooth;
            self.high[k] = 4.0 * p * (1.0 - p) * (0.05 + 0.05 * quick.min(4.0) * 0.6);
            self.swing[k] = (p < 1.0).then_some((t, whole));
        }
        // Who is furthest from where it should be goes first.
        let lacks = |k: usize| {
            let off = self.at[k] - home(k);
            if quick > 0.3 { -off.dot(speed) / quick - half.length() * 0.9 } else { off.length() - SLACK }
        };
        let first = usize::from(lacks(1) > lacks(0));
        let other = 1 - first;
        // One foot carries the body. Only running has moments without any.
        let free = match self.swing[other] { None => true, Some((t, whole)) => quick > 2.8 && t > 0.55 * whole };
        if self.swing[first].is_none() && free && lacks(first) > 0.0 {
            // A bad leg swings slowly, and a good one hurries while a bad one carries.
            let time = swing * (1.0 + 0.8 * (1.0 - g.legs[first])) * (0.5 + 0.5 * g.legs[other]);
            (self.from[first], self.swing[first]) = (self.at[first], Some((0.0, time)));
        }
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
        assert!((35..75).contains(&run), "{run}");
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
