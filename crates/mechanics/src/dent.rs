//! How a round body loses its shape. Pressure on the tip blunts it, pressure on
//! its side flattens and bends it, and pressure on its base flares that. Every
//! hit adds to it. How far depends on the work done, so it never runs back.

use crate::{solid::Body, space::{V3, ZERO}, tumble::Tumbler};

/// Even below its strength a little of a body gives way, most of all a sharp tip.
const CREEP: f64 = 0.4;

#[derive(Clone, Copy, Debug)]
pub struct Dent {
    /// Joules spent on squeezing the tip, the side and the base.
    pub tip: f64,
    pub flank: f64,
    pub base: f64,
    /// Which way the flattened side faces. Zero: it has none yet.
    pub side: V3,
}

impl Default for Dent {
    fn default() -> Self {
        Dent { tip: 0.0, flank: 0.0, base: 0.0, side: ZERO }
    }
}

/// How much of the energy lost at this pressure goes into the shape of something
/// this strong. Never more than all of it.
pub fn yields(pressure: f64, strength: f64) -> f64 {
    let p = pressure / strength;
    ((1.0 - 1.0 / p.max(1.0)) + CREEP * p.min(1.0) * p.min(1.0)).min(1.0)
}

/// From joules to a share of the whole way. The first bit goes easily, because
/// little material is in the way; the more it is squeezed, the harder it gets.
pub fn share(joules: f64, all: f64) -> f64 {
    (joules / all).max(0.0).sqrt().min(1.0)
}

impl Dent {
    /// `against` points from the body to what presses on it, `lost` the
    /// joules it lost while this pressure was on.
    pub fn press(&mut self, t: &Tumbler, against: V3, pressure: f64, strength: f64, lost: f64) {
        let work = yields(pressure, strength) * lost.max(0.0);
        let c = t.axis.dot(against);
        let end = c * c * work;
        if c > 0.0 { self.tip += end } else { self.base += end }
        let across = against - t.axis * c;
        if work - end > 0.0 && across != ZERO {
            // A new flat spot elsewhere moves the old one a bit that way.
            let new = work - end;
            self.side = (self.side * self.flank + across.unit() * new).unit();
            self.flank += new;
        }
    }

    /// Keeps the flat side square to the body while that turns.
    pub fn follow(&mut self, axis: V3) {
        if self.side != ZERO {
            self.side = (self.side - axis * self.side.dot(axis)).unit();
        }
    }

    /// A lopsided body is not pushed through its middle: that turns it. `was` is
    /// its speed before the push, `all` the joules that flatten it completely.
    pub fn skew(&self, t: &mut Tumbler, body: &Body, was: V3, all: f64) {
        if self.flank > 0.0 {
            t.off_centre(body, self.side * (body.radius * 0.5 * share(self.flank, all)), was);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::v3;

    fn body() -> (Body, Tumbler) {
        let b = Body::new(&[(0.0, 0.004), (0.015, 0.004), (0.026, 0.0004)], 0.008);
        (b, Tumbler { at: ZERO, speed: v3(700.0, 0.0, 0.0), axis: v3(1.0, 0.0, 0.0), turn: ZERO })
    }

    /// Hit head on it blunts at the tip, hit sideways it gets one flat side, and
    /// harder material or a stronger push always leaves more damage.
    #[test]
    fn the_side_that_is_pressed_gives_way() {
        let (_, t) = body();
        let mut head = Dent::default();
        head.press(&t, v3(1.0, 0.0, 0.0), 5e8, 4e8, 100.0);
        assert!(head.tip > 0.0 && head.flank == 0.0 && head.base == 0.0);
        let mut side = Dent::default();
        side.press(&t, v3(0.0, -1.0, 0.0), 5e8, 4e8, 100.0);
        assert!(side.flank > 0.0 && side.tip == 0.0 && side.side.y < -0.99);
        let mut soft = Dent::default();
        soft.press(&t, v3(1.0, 0.0, 0.0), 1e8, 4e8, 100.0);
        assert!(soft.tip > 0.0 && soft.tip < head.tip * 0.1);
    }

    /// A bullet with one flat side starts to turn over in plain air, a whole one
    /// flies straight, and turning never gives it extra energy.
    #[test]
    fn a_lopsided_bullet_starts_to_turn() {
        let fly = |flank: f64| {
            let (b, mut t) = body();
            let had = t.energy(&b);
            let d = Dent { flank, side: v3(0.0, 1.0, 0.0), ..Dent::default() };
            for _ in 0..200 {
                let was = t.speed;
                t.push(&b, 1.2, 0.0, 1.0, 1e-5);
                d.skew(&mut t, &b, was, 400.0);
            }
            assert!(t.energy(&b) <= had);
            t.turn.length()
        };
        assert!(fly(0.0) < 1e-6 && fly(200.0) > 1.0, "{} {}", fly(0.0), fly(200.0));
    }
}
