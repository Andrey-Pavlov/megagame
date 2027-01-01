//! Looking ahead at the helm: where a craft ends up with a certain manoeuvre, and
//! whether it then misses what is coming. Works for everything that is heavy and
//! answers slowly: ships in space or at sea, submarines, lorries. It is an
//! estimate with boxes and balls. What really happens is up to the world.

use crate::math::sin_cos;
use crate::space::{v3, V3};

/// An order to the helm, each from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Move {
    /// 1 full ahead, -1 full astern.
    pub throttle: f64,
    /// 1 to starboard (right), -1 to port.
    pub turn: f64,
    /// Sideways without turning: up, and to starboard.
    pub up: f64,
    pub side: f64,
}

pub const STEADY: Move = Move { throttle: 0.0, turn: 0.0, up: 0.0, side: 0.0 };

/// What the craft can do, in m/s2 and rad/s2.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Powers {
    pub ahead: f64,
    pub astern: f64,
    /// Seconds the engine needs from nothing to full.
    pub answers: f64,
    pub turn: f64,
    /// Turning faster than this is not wanted, rad/s.
    pub most_turn: f64,
    pub slip: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Craft {
    pub at: V3,
    pub speed: V3,
    /// Two directions that stand square to each other.
    pub ahead: V3,
    pub up: V3,
    /// Half the length, height and width.
    pub half: V3,
    /// Turning to starboard, rad/s.
    pub spin: f64,
    /// Where the throttle is now.
    pub throttle: f64,
}

/// Something that is coming, as a ball.
#[derive(Clone, Copy, Debug)]
pub struct Danger {
    pub at: V3,
    pub speed: V3,
    pub radius: f64,
}

/// How close it comes. Less than zero is a hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    pub clear: f64,
    /// Seconds from now until it is closest, or hits.
    pub when: f64,
    /// Where along the craft: -1 stern, 1 bow.
    pub along: f64,
    /// Metres per second between the two at that moment.
    pub speed: f64,
    /// Parts of the length that get scraped or hit, one bit each, from the stern.
    pub parts: u32,
    /// Met in full, not scraped.
    pub full: bool,
}

/// Parts in which the length is counted.
pub const PARTS: usize = 12;
/// Seconds that one look ahead steps over while nothing is near.
const STEP: f64 = 0.25;

impl Move {
    /// Which way the craft is pushed at once, seen from its own deck: ahead, up, starboard.
    pub fn pushes(&self, p: &Powers) -> V3 {
        v3(if self.throttle > 0.0 { self.throttle * p.ahead } else { self.throttle * p.astern }, self.up * p.slip, self.side * p.slip)
    }

    /// Every combination that a helmsman has a word for. Turning and slipping use the
    /// same jets, so never both. What this craft has no power for is left out.
    pub fn all(powers: &Powers) -> Vec<Move> {
        let mut list = vec![];
        for throttle in [0.0, 1.0, -1.0] {
            for turn in [0.0, 1.0, -1.0] {
                list.push(Move { throttle, turn, ..STEADY });
            }
            for (up, side) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].into_iter().filter(|_| powers.slip > 0.0) {
                list.push(Move { throttle, up, side, ..STEADY });
            }
        }
        list
    }
}

impl Craft {
    pub fn starboard(&self) -> V3 {
        self.ahead.cross(self.up)
    }

    /// A moment of obeying an order, as far as the powers allow.
    pub fn go(&mut self, powers: &Powers, order: &Move, dt: f64) {
        let most = dt / powers.answers.max(1e-3);
        self.throttle += (order.throttle - self.throttle).clamp(-most, most);
        let push = Move { throttle: self.throttle, ..*order }.pushes(powers);
        let right = self.starboard();
        self.speed += (self.ahead * push.x + self.up * push.y + right * push.z) * dt;
        self.spin += (order.turn * powers.most_turn - self.spin).clamp(-powers.turn * dt, powers.turn * dt);
        let (s, c) = sin_cos(self.spin * dt);
        self.ahead = (self.ahead * c + right * s).unit();
        self.at += self.speed * dt;
    }
}

/// Keeps this order for `horizon` seconds and watches one danger go by.
pub fn foresee(craft: &Craft, powers: &Powers, order: &Move, danger: &Danger, horizon: f64) -> Pass {
    let (mut c, mut at, mut t) = (*craft, danger.at, 0.0);
    let round = c.half.length() + danger.radius;
    let mut best = Pass { clear: f64::MAX, when: 0.0, along: 0.0, speed: 0.0, parts: 0, full: false };
    while t < horizon {
        let (between, meets) = (at - c.at, danger.speed - c.speed);
        let fast = meets.length();
        let p = v3(between.dot(c.ahead), between.dot(c.up), between.dot(c.starboard()));
        let out = v3((p.x.abs() - c.half.x).max(0.0), (p.y.abs() - c.half.y).max(0.0), (p.z.abs() - c.half.z).max(0.0));
        let clear = out.length() - danger.radius;
        let along = (p.x / c.half.x).clamp(-1.0, 1.0);
        if best.parts == 0 && clear < best.clear {
            best = Pass { clear, when: t, along, speed: fast, parts: 0, full: false };
        }
        let gap = between.length() - round - 5.0;
        if clear < 0.0 {
            best.clear = best.clear.min(clear);
            best.parts |= 1 << ((along * 0.5 + 0.5) * PARTS as f64).min(PARTS as f64 - 1.0) as u32;
            // Met in full it goes no further. Else it scrapes along the side.
            let full = p.y.abs() < c.half.y && p.z.abs() < c.half.z;
            best.full |= full;
            if full || meets.dot(c.ahead).abs() < 0.7 * fast {
                return best;
            }
        } else if best.parts != 0 || gap > 2.0 * round && between.dot(meets) > 0.0 {
            return best;
        }
        // Small steps only while it is near.
        let dt = (if gap < 0.0 { 3.0 } else { 3.0 + 0.9 * gap } / fast.max(1.0)).min(STEP);
        c.go(powers, order, dt);
        at += danger.speed * dt;
        t += dt;
    }
    best
}

/// Metres that something has to come in before a scrape is as bad as a full hit.
const DEEP: f64 = 6.0;

/// How bad that is: 0 is a wide miss, 1 and more is a hit. `weak`: what every
/// part of the length is worth; `margin`: metres that feel safe; `usual`: the
/// speed at which a hit counts once. Twice as fast counts four times.
pub fn harm(pass: &Pass, weak: &[f64; PARTS], margin: f64, usual: f64) -> f64 {
    if pass.parts == 0 {
        return 0.5 * (1.0 - pass.clear / margin.max(1e-3)).clamp(0.0, 1.0);
    }
    let deep = if pass.full { 1.0 } else { (-pass.clear / DEEP).min(1.0) };
    1.0 + (pass.speed / usual.max(1e-3)).powi(2) * deep * (0..PARTS).filter(|n| pass.parts >> n & 1 == 1).map(|n| weak[n]).sum::<f64>()
}

/// The same for everything that comes.
pub fn harms(craft: &Craft, powers: &Powers, order: &Move, dangers: &[Danger], weak: &[f64; PARTS], margin: f64, horizon: f64) -> f64 {
    dangers.iter().map(|d| harm(&foresee(craft, powers, order, d, horizon), weak, margin, (d.speed - craft.speed).length())).sum()
}

/// The order that does the least harm by this estimate, and how much that is.
pub fn best(craft: &Craft, powers: &Powers, orders: &[Move], dangers: &[Danger], weak: &[f64; PARTS], margin: f64, horizon: f64) -> (Move, f64) {
    orders.iter().map(|m| (*m, harms(craft, powers, m, dangers, weak, margin, horizon)))
        .fold((STEADY, f64::MAX), |b, n| if n.1 < b.1 - 1e-9 { n } else { b })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::ZERO;

    const SHIP: Craft = Craft { at: ZERO, speed: v3(30.0, 0.0, 0.0), ahead: v3(1.0, 0.0, 0.0), up: v3(0.0, 1.0, 0.0), half: v3(60.0, 9.0, 10.0), spin: 0.0, throttle: 0.0 };
    const POWERS: Powers = Powers { ahead: 0.8, astern: 0.4, answers: 2.0, turn: 0.01, most_turn: 0.06, slip: 0.3 };
    const WEAK: [f64; PARTS] = [1.0; PARTS];

    /// A rock dead ahead: braking does not help a ship at speed, sliding aside
    /// does when there is time, and when there is none the bow takes it.
    #[test]
    fn a_rock_dead_ahead() {
        let rock = |far: f64| Danger { at: v3(60.0 + 20.0 + far, 0.0, 0.0), speed: ZERO, radius: 20.0 };
        let brake = foresee(&SHIP, &POWERS, &Move { throttle: -1.0, ..STEADY }, &rock(450.0), 60.0);
        assert!(brake.clear < 0.0 && brake.along == 1.0 && brake.speed < 28.0, "{brake:?}");
        let (order, harm) = best(&SHIP, &POWERS, &Move::all(&POWERS), &[rock(450.0)], &WEAK, 5.0, 60.0);
        assert!(harm < 1.0 && (order.up != 0.0 || order.side != 0.0 || order.turn != 0.0), "{order:?} {harm}");
        let late = foresee(&SHIP, &POWERS, &Move { side: 1.0, ..STEADY }, &rock(300.0), 60.0);
        let straight = foresee(&SHIP, &POWERS, &STEADY, &rock(300.0), 60.0);
        // Turning away too late tears the side open instead of the bow.
        assert!(late.parts.count_ones() > 3 && straight.parts.count_ones() == 1, "{late:?} {straight:?}");
    }

    /// Without an engine a rock from the side hits; full ahead lets it pass behind.
    #[test]
    fn the_engine_makes_the_difference() {
        let rock = Danger { at: v3(12.0 * 30.0 - 25.0, 0.0, 250.0 * 12.0), speed: v3(0.0, 0.0, -250.0), radius: 5.0 };
        let run = |p: &Powers| best(&SHIP, p, &[STEADY, Move { throttle: 1.0, ..STEADY }, Move { throttle: -1.0, ..STEADY }], &[rock], &WEAK, 3.0, 30.0);
        let (order, harm) = run(&POWERS);
        assert!(order.throttle == 1.0 && harm < 1.0, "{order:?} {harm}");
        assert!(run(&Powers { ahead: 0.0, astern: 0.0, ..POWERS }).1 > 1.0);
        let pass = foresee(&SHIP, &POWERS, &STEADY, &rock, 30.0);
        assert!((pass.when - 12.0).abs() < 0.2 && (pass.along + 25.0 / 60.0).abs() < 0.05, "{pass:?}");
    }
}
