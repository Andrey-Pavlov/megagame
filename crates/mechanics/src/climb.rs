//! Getting over something: a jump, then arms that pull and push, then a foot on the
//! edge. Nothing promises that it works. It does when the forces lift the weight.

use crate::{flight::GRAVITY, space::{v3, V3}, walker::Walker};

/// How far hands reach above and below the shoulder, and ahead (m).
const UP: f64 = 0.68;
const DOWN: f64 = 0.62;
const AHEAD: f64 = 0.80;
/// How fast somebody wants to go up (m/s).
const RISE: f64 = 2.0;
/// The speed at which arms cannot pull any more (m/s).
const QUICK: f64 = 2.5;

#[derive(Clone, Copy, Debug)]
pub struct Climb {
    /// The edge where the hands go.
    pub edge: V3,
    /// The way over it, and how wide the thing is.
    pub over: V3,
    pub deep: f64,
    /// Seconds since the jump; before it while below zero.
    pub time: f64,
    /// Seconds of hanging without getting higher.
    pub hung: f64,
    /// Hands are on it now, and carried some weight at least once.
    pub holds: bool,
    pub held: bool,
    pub on_top: bool,
    /// The moment to jump, and how long the run up has taken.
    pub jump: bool,
    pub nears: f64,
}

/// The hardest push of arms and legs now (newtons).
#[derive(Clone, Copy, Debug)]
pub struct Limbs {
    pub arms: f64,
    pub legs: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Climbing {
    Going,
    Over,
    Slipped,
}

impl Climb {
    pub fn new(edge: V3, over: V3, deep: f64) -> Climb {
        Climb { edge, over, deep, time: 0.0, hung: 0.0, holds: false, held: false, on_top: false, jump: false, nears: 0.0 }
    }

    /// How far past the edge the feet are.
    pub fn past(&self, w: &Walker) -> f64 {
        (w.feet - self.edge).dot(self.over)
    }

    /// The pushes of one moment. `shoulder` is its height now. Gives how it goes, and
    /// the work that was done (joules). Gravity is up to the walker.
    pub fn step(&mut self, w: &mut Walker, mass: f64, limbs: &Limbs, shoulder: f64, dt: f64) -> (Climbing, f64) {
        self.holds = false;
        let past = self.past(w);
        if self.time <= 0.0 {
            // First up to it: as close as a jump at this speed needs.
            self.nears += dt;
            let near = past > -0.5 - 0.25 * w.speed.dot(self.over).max(0.0);
            self.jump = near && w.grounded && self.time + dt > 0.0;
            self.time = if self.jump { self.time + dt } else { (self.time + dt).min(0.0) };
            return (if self.nears > 1.5 { Climbing::Slipped } else { Climbing::Going }, 0.0);
        }
        self.time += dt;
        self.on_top |= w.feet.y > self.edge.y - 0.04 && past > -0.05;
        if self.on_top {
            return (if past > self.deep.min(0.35) + 0.32 || self.time > 4.0 { Climbing::Over } else { Climbing::Going }, 0.0);
        }
        let high = self.edge.y - w.feet.y;
        let mut force = 0.0;
        if past > -AHEAD && !w.grounded {
            if self.edge.y < shoulder + UP && self.edge.y > shoulder - DOWN {
                // Muscles that shorten quickly pull less hard.
                force += limbs.arms * (1.0 - w.speed.y / QUICK).clamp(0.1, 1.0);
                self.holds = true;
            }
            // A foot on the edge pushes best, soles against the wall help a little.
            force += if high < 0.45 { limbs.legs } else if self.holds { limbs.legs * 0.15 } else { 0.0 };
        }
        let mut work = 0.0;
        if force > 0.0 && high > -0.05 {
            let wanted = if high > 0.0 { RISE.min(0.6 + 6.0 * high) } else { 0.0 };
            let lift = (mass * (GRAVITY + (wanted - w.speed.y) / 0.06)).clamp(0.0, force);
            w.speed.y += lift / mass * dt;
            // Holding on costs strength too, even when nothing moves.
            work = lift * (w.speed.y.max(0.0) + 0.5) * dt;
            self.held = true;
            self.hung = if w.speed.y < 0.15 && high > 0.05 { self.hung + dt } else { 0.0 };
        }
        // Along: up to the wall, and over it as soon as the feet are high enough.
        let wanted = if high < 0.02 { 2.2 } else if past < -0.45 { 2.5 } else { 0.3 };
        let along = w.speed.dot(self.over);
        if (self.holds || high < 0.45) && along < wanted {
            w.speed += self.over * (wanted - along).min(force.max(300.0) * 0.5 / mass * dt);
        }
        let failed = self.hung > 0.7 || w.grounded && self.time > 0.35 || self.time > 4.0;
        (if failed { Climbing::Slipped } else { Climbing::Going }, work)
    }
}

/// Flat and level, for a direction over the ground.
pub fn level(way: V3) -> V3 {
    v3(way.x, 0.0, way.z).unit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walker::Legs;

    /// One try at a wall: how it ends and how much work it took.
    fn try_it(high: f64, mass: f64, arms: f64, strength: f64) -> (bool, f64) {
        let legs = Legs::of(1012.0 * strength, 276.0 * strength, mass, 1.15);
        let mut w = Walker { grounded: true, feet: v3(0.2, 0.0, 0.0), ..Default::default() };
        let mut c = Climb::new(v3(0.5, high, 0.0), v3(1.0, 0.0, 0.0), 0.2);
        let (mut work, mut low) = (0.0, 0.0f64);
        for _ in 0..5000 {
            // Legs are pulled up in the air.
            let tuck = if w.grounded { 0.0 } else { (low + 5e-3).min(1.3) - low };
            low += tuck;
            w.feet.y += tuck * 0.42;
            let shoulder = w.feet.y + 1.43 * (1.0 - 0.32 * low);
            w.floor = if c.past(&w) > -0.1 && c.past(&w) < 0.3 && w.feet.y > high - 0.2 { high } else { 0.0 };
            w.step(&legs, if c.on_top { v3(2.0, 0.0, 0.0) } else { v3(0.0, 0.0, 0.0) }, std::mem::take(&mut c.jump), 1e-3);
            if !c.on_top && w.feet.y < high - 0.05 {
                w.keep_out(v3(0.5, 0.0, -9.0), v3(0.7, high, 9.0), 0.28);
            }
            let (how, j) = c.step(&mut w, mass, &Limbs { arms: arms * strength, legs: 1400.0 * strength }, shoulder, 1e-3);
            work += j;
            match how {
                Climbing::Going => {}
                Climbing::Over => return (true, work),
                Climbing::Slipped => return (false, work),
            }
        }
        (false, work)
    }

    /// Strong arms lift a person over a wall of two metres. The same person fails
    /// with too much weight, with tired arms or with only one arm, and a low sill
    /// still works with one.
    #[test]
    fn climbing_is_a_question_of_force_and_weight() {
        let whole = 1240.0;
        assert!(try_it(0.95, 95.0, whole, 1.0).0);
        assert!(try_it(2.0, 95.0, whole, 1.0).0);
        assert!(!try_it(2.0, 150.0, whole, 1.0).0, "too heavy");
        assert!(!try_it(2.0, 95.0, whole, 0.55).0, "exhausted");
        assert!(!try_it(2.0, 95.0, whole * 0.5, 1.0).0, "one arm");
        assert!(try_it(0.95, 95.0, whole * 0.5, 1.0).0, "a sill with one arm");
        assert!(!try_it(3.0, 95.0, whole, 1.0).0, "too high");
        assert!(try_it(2.0, 95.0, whole, 1.0).1 > 3.0 * try_it(0.95, 95.0, whole, 1.0).1);
    }
}
