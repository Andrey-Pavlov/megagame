//! Somebody in command who has to decide in time, and who can be wrong. Nothing
//! here says when a mistake happens. A mistake comes from four things:
//!  - a danger is noticed late (the look-out needs time);
//!  - it is misjudged: how fast and where exactly is only an estimate, which gets
//!    better the longer one looks, and is better with years of experience;
//!  - fright and little experience leave few ideas. The first ideas are what
//!    everybody would do: push straight away from what is coming, which for
//!    something ahead means brake;
//!  - people stick to what they have begun, and expect more of their craft than
//!    it can do.
//!
//! Background: on the Titanic about 37 seconds passed between the bell and the
//! blow, and the ship had hardly begun to turn. Of ship accidents that came from
//! not knowing what was going on, 58 percent had not noticed the danger and
//! 42 percent had noticed but not understood it (Gommosani and others, 2021).
//! That experts take the first idea that fits follows Gary Klein's studies of
//! commanders. All numbers in this file are estimates.

use crate::chance::Chance;
use crate::helm::{best, harms, Craft, Danger, Move, Powers, PARTS, STEADY};
use crate::space::{v3, V3};

/// One danger as the captain sees it. `id` never changes.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub id: u32,
    pub danger: Danger,
}

#[derive(Clone, Copy, Debug)]
struct Track {
    id: u32,
    /// Seconds until it is noticed, then seconds that it has been watched.
    until: f64,
    watched: f64,
    /// Wrong by this share of the distance, in three directions.
    wrong: V3,
}

/// What the captain says this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Says {
    /// Something comes: how many, and seconds until it is here.
    Spots(u32, f64),
    Orders(Move),
    /// The engine or the jets do nothing.
    NoAnswer,
}

/// An order that was given, and what would have been best at that moment.
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    pub time: f64,
    pub given: Move,
    pub harm: f64,
    pub best: Move,
    pub best_harm: f64,
}

#[derive(Clone, Debug)]
pub struct Captain {
    /// 0 first command, 1 has seen it all.
    pub years: f64,
    /// What the helm was told last.
    pub order: Move,
    /// What the helm does: the order, a little later.
    pub helm: Move,
    passes_on: f64,
    tracks: Vec<Track>,
    looks: f64,
    /// Share of the engine that the captain counts on.
    trusts: f64,
    silent: f64,
    pub choices: Vec<Choice>,
    time: f64,
    chance: Chance,
}

/// Seconds between two looks at everything.
const LOOKS: f64 = 0.5;
/// Seconds until something is noticed and understood: the quickest, and what a beginner needs more.
const NOTICES: f64 = 0.8;
const SLOWER: f64 = 4.0;
/// Seconds from a word to a hand on the lever.
const HANDS: f64 = 0.6;
/// A beginner is wrong by about this share of the distance.
const WRONG: f64 = 0.10;
/// From here on the error does not grow any more: instruments measure the rest.
const FAR: f64 = 600.0;
/// Seconds of watching that halve the error.
const LEARNS: f64 = 4.0;
/// Metres that feel safe.
const MARGIN: f64 = 12.0;
const HORIZON: f64 = 30.0;

impl Captain {
    pub fn new(seed: u64) -> Captain {
        let mut chance = Chance::new(seed.wrapping_mul(53) + 29);
        Captain {
            years: chance.next(), order: STEADY, helm: STEADY, passes_on: 0.0, tracks: vec![], looks: 0.0, trusts: 1.0, silent: 0.0,
            choices: vec![], time: 0.0, chance,
        }
    }

    /// 0 no idea, 1 as good as it gets, at this much fright.
    pub fn judgement(&self, stress: f64) -> f64 {
        (0.15 + 0.85 * self.years - 0.5 * stress).clamp(0.0, 1.0)
    }

    /// The same danger the way the captain sees it now.
    fn believed(&self, s: &Sight, craft: &Craft, t: &Track) -> Danger {
        let far = (s.danger.at - craft.at).length().min(FAR);
        let d = s.danger;
        Danger { at: d.at + t.wrong * (far * LEARNS / (LEARNS + t.watched)), ..d }
    }

    /// Which of these orders come to mind: first what pushes straight away from
    /// the danger, as everybody would. Clear heads get to the end of the list.
    fn ideas(&self, craft: &Craft, powers: &Powers, seen: &[Danger], judgement: f64) -> Vec<Move> {
        let away = seen.iter().fold(V3::default(), |s, d| {
            let from = craft.at - d.at;
            s + from * (1.0 / from.dot(from).max(1.0))
        }).unit();
        let away = v3(away.dot(craft.ahead), away.dot(craft.up), away.dot(craft.starboard()));
        let mut list: Vec<(f64, Move)> = Move::all(powers).into_iter().map(|m| {
            let nose = m.turn * 0.5 * powers.ahead * (away.z + if away.z.abs() < 0.2 { 0.1 } else { 0.0 });
            (m.pushes(powers).dot(away) + nose, m)
        }).collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        let count = 1 + (judgement * (list.len() - 1) as f64).round() as usize;
        list.into_iter().take(count).map(|l| l.1).collect()
    }

    /// Some seconds on the bridge. `able`: the captain can think and speak;
    /// `moving`: whether the engine does what the lever says. Sights that are
    /// gone are not passed any more.
    pub fn step(&mut self, craft: &Craft, powers: &Powers, sights: &[Sight], weak: &[f64; PARTS], stress: f64, able: bool, moving: bool, seconds: f64) -> Vec<Says> {
        let mut says = vec![];
        self.time += seconds;
        self.passes_on -= seconds;
        if self.passes_on <= 0.0 {
            self.helm = self.order;
        }
        let judgement = self.judgement(stress);
        if !able {
            return says;
        }
        // The lever is not at zero and nothing happens: that sinks in after a while.
        self.silent = if self.helm.throttle != 0.0 && !moving { self.silent + seconds } else { 0.0 };
        if self.silent > 1.5 + 3.0 * (1.0 - judgement) && self.trusts > 0.0 {
            self.trusts = 0.0;
            self.looks = 0.0;
            says.push(Says::NoAnswer);
        } else if moving {
            self.trusts = (self.trusts + seconds / 2.0).min(1.0);
        }
        self.tracks.retain(|t| sights.iter().any(|s| s.id == t.id));
        let (mut news, mut soonest) = (0, f64::MAX);
        for s in sights {
            let Some(t) = self.tracks.iter_mut().find(|t| t.id == s.id) else {
                let c = &mut self.chance;
                let until = NOTICES + SLOWER * (1.0 - judgement) * c.next();
                let wrong = v3(c.bell(), 0.5 * c.bell(), c.bell()) * (WRONG * (1.05 - judgement));
                self.tracks.push(Track { id: s.id, until, watched: 0.0, wrong });
                continue;
            };
            if t.until > 0.0 {
                t.until -= seconds;
                if t.until <= 0.0 {
                    news += 1;
                    let (from, meets) = (s.danger.at - craft.at, craft.speed - s.danger.speed);
                    soonest = soonest.min(from.length() / meets.length().max(1.0));
                }
            } else {
                t.watched += seconds;
            }
        }
        if news > 0 {
            says.push(Says::Spots(news, soonest));
            self.looks = self.looks.min(0.3 + 1.2 * (1.0 - judgement));
        }
        self.looks -= seconds;
        if self.looks > 0.0 {
            return says;
        }
        self.looks = LOOKS * (2.0 - judgement);
        let seen: Vec<(Danger, Danger)> = self.tracks.iter().filter(|t| t.until <= 0.0)
            .filter_map(|t| sights.iter().find(|s| s.id == t.id).map(|s| (self.believed(s, craft, t), s.danger))).collect();
        let (guess, real): (Vec<Danger>, Vec<Danger>) = seen.into_iter().unzip();
        let wants = if guess.is_empty() {
            STEADY
        } else {
            // A beginner expects the ship to answer like a small boat.
            let hopes = 1.0 + 0.8 * (1.0 - judgement);
            let p = Powers { ahead: powers.ahead * hopes * self.trusts, astern: powers.astern * hopes * self.trusts, answers: powers.answers * judgement, slip: powers.slip * hopes, turn: powers.turn * hopes, ..*powers };
            let ideas = self.ideas(craft, &p, &guess, judgement);
            let (m, harm) = best(craft, &p, &ideas, &guess, weak, MARGIN, HORIZON);
            // To change one's mind costs something, more for who is less sure.
            let now = harms(craft, &p, &self.order, &guess, weak, MARGIN, HORIZON);
            if now - harm > 0.1 + 0.6 * (1.0 - judgement) * (self.order != STEADY) as u8 as f64 { m } else { self.order }
        };
        if wants != self.order {
            if !real.is_empty() {
                let (m, harm) = best(craft, powers, &Move::all(powers), &real, weak, MARGIN, HORIZON);
                let given = harms(craft, powers, &wants, &real, weak, MARGIN, HORIZON);
                self.choices.push(Choice { time: self.time, given: wants, harm: given, best: m, best_harm: harm });
            }
            self.order = wants;
            self.passes_on = HANDS * (1.0 + stress + (1.0 - self.years));
            says.push(Says::Orders(wants));
        }
        says
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helm::foresee;
    use crate::space::ZERO;

    const POWERS: Powers = Powers { ahead: 0.8, astern: 0.4, answers: 2.0, turn: 0.01, most_turn: 0.06, slip: 0.3 };

    /// Sails towards a rock dead ahead. Metres that it misses by, and the first order.
    fn sail(seed: u64, years: f64, stress: f64, far: f64) -> (f64, Option<Move>) {
        let mut c = Captain::new(seed);
        c.years = years;
        let mut ship = Craft { at: ZERO, speed: v3(30.0, 0.0, 0.0), ahead: v3(1.0, 0.0, 0.0), up: v3(0.0, 1.0, 0.0), half: v3(60.0, 9.0, 10.0), spin: 0.0, throttle: 0.0 };
        let rock = Danger { at: v3(80.0 + far, 3.0, 2.0), speed: ZERO, radius: 20.0 };
        let (mut clear, mut first) = (f64::MAX, None);
        for _ in 0..4000 {
            for s in c.step(&ship, &POWERS, &[Sight { id: 0, danger: rock }], &[1.0; PARTS], stress, true, true, 0.01) {
                if let (Says::Orders(m), None) = (s, first) {
                    first = Some(m);
                }
            }
            let order = c.helm;
            ship.go(&POWERS, &order, 0.01);
            clear = clear.min(foresee(&ship, &POWERS, &order, &rock, 0.02).clear);
        }
        (clear, first)
    }

    /// With the same rock in the same place, experienced captains miss it far more
    /// often than beginners, fright makes both worse, and some beginners only brake.
    #[test]
    fn experience_shows() {
        let many = |years, stress| (0..60).filter(|s| sail(*s, years, stress, 420.0).0 > 0.0).count();
        let (old, young, afraid) = (many(0.95, 0.0), many(0.1, 0.0), many(0.95, 0.8));
        assert!(old > 45 && young < old - 15 && afraid < old - 5, "{old} {young} {afraid}");
        let brakes = (0..60).filter(|s| sail(*s, 0.05, 0.3, 420.0).1.is_some_and(|m| m.throttle < 0.0)).count();
        assert!(brakes > 15, "{brakes}");
        assert_eq!(sail(3, 0.5, 0.2, 400.0).0, sail(3, 0.5, 0.2, 400.0).0);
    }

    /// A captain who cannot think gives no orders, and a dead engine is noticed.
    #[test]
    fn a_dead_engine_is_noticed() {
        let ship = Craft { at: ZERO, speed: ZERO, ahead: v3(1.0, 0.0, 0.0), up: v3(0.0, 1.0, 0.0), half: v3(60.0, 9.0, 10.0), spin: 0.0, throttle: 0.0 };
        let sight = [Sight { id: 4, danger: Danger { at: v3(-25.0, 0.0, 3000.0), speed: v3(0.0, 0.0, -250.0), radius: 5.0 } }];
        let run = |able: bool| {
            let mut c = Captain::new(1);
            c.years = 0.9;
            (0..1000).flat_map(|_| c.step(&ship, &POWERS, &sight, &[1.0; PARTS], 0.0, able, false, 0.01)).collect::<Vec<_>>()
        };
        assert!(run(false).is_empty());
        let says = run(true);
        assert!(matches!(says[0], Says::Spots(1, _)), "{says:?}");
        let orders = |s: &Says| matches!(s, Says::Orders(m) if m.throttle != 0.0);
        let dead = says.iter().position(|s| *s == Says::NoAnswer);
        assert!(says.iter().position(orders) < dead && dead.is_some(), "{says:?}");
    }
}
