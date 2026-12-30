//! What goes on in the head of somebody in danger. Everyone has a character and
//! strong or weak nerves. Fright adds up, faster than it goes away, and calm
//! people nearby help. Too much of it and people freeze, run just anywhere or
//! run after somebody else. It costs a few sums per person, so it is meant for
//! crowds: a crew, passengers, spectators, a city block.
//!
//! That most people first do nothing, some stay clear-headed and a few panic
//! follows John Leach's studies of disasters. The shares here suit a trained
//! crew and are estimates.

use crate::chance::Chance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nature {
    /// Keeps thinking.
    Calm,
    /// Keeps thinking, and looks after others and the damage first.
    Helper,
    /// Does what is sensible, until it gets too much; then what others do.
    Follower,
    /// Runs anywhere when frightened.
    Nervous,
}

/// What somebody is able to do at this moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urge {
    Think,
    /// Stands still.
    Freeze,
    /// After somebody else, wherever they go.
    Follow,
    /// Through any door.
    Bolt,
}

#[derive(Clone, Debug)]
pub struct Mind {
    pub nature: Nature,
    /// 0 none, 1 cannot be frightened.
    pub nerves: f64,
    /// 0 at ease, 1 as frightened as can be.
    pub stress: f64,
    /// Seconds until an alarm sinks in.
    pub doubts: f64,
    /// Seconds that it still stands still, and whether it is over the edge.
    frozen: f64,
    shaken: bool,
    chance: Chance,
}

/// Seconds of the worst fright that weak nerves stand.
const STANDS: f64 = 3.0;
/// Fright that goes away per second, alone and near calm people.
const EASES: f64 = 0.02;
const COMPANY: f64 = 0.10;

impl Mind {
    pub fn new(seed: u64) -> Mind {
        let mut chance = Chance::new(seed.wrapping_mul(31) + 5);
        let nature = match chance.next() {
            x if x < 0.12 => Nature::Nervous,
            x if x < 0.65 => Nature::Follower,
            x if x < 0.82 => Nature::Calm,
            _ => Nature::Helper,
        };
        let strong = match nature { Nature::Nervous => 0.0, Nature::Follower => 0.3, _ => 0.6 };
        let nerves = strong + 0.3 * chance.next();
        let doubts = match nature { Nature::Calm | Nature::Helper => 0.5, _ => 1.0 } * (0.3 + 3.0 * chance.next());
        Mind { nature, nerves, stress: 0.0, doubts, frozen: 0.0, shaken: false, chance }
    }

    pub fn steady(&self) -> bool {
        !self.shaken
    }

    /// Some seconds of fright, where 1 is a fire in the same room. `company`:
    /// somebody steady is near. A sudden shock is one call with many seconds.
    pub fn feel(&mut self, fright: f64, company: bool, seconds: f64) {
        let ease = if company { COMPANY } else { EASES };
        self.stress = (self.stress + (fright * (1.0 - self.nerves) / STANDS - ease) * seconds).clamp(0.0, 1.0);
        let edge = if self.nature == Nature::Nervous { 0.4 } else { 0.6 };
        if !self.shaken && self.stress > edge {
            self.shaken = true;
            self.frozen = 0.5 + 3.0 * self.chance.next();
        } else if self.shaken && self.stress < 0.6 * edge {
            self.shaken = false;
        }
        self.frozen = (self.frozen - seconds).max(0.0);
    }

    pub fn urge(&self) -> Urge {
        if !self.shaken {
            Urge::Think
        } else if self.frozen > 0.0 {
            Urge::Freeze
        } else {
            match self.nature {
                Nature::Nervous => Urge::Bolt,
                Nature::Follower => Urge::Follow,
                _ => Urge::Think,
            }
        }
    }

    /// The alarm sounds. True once this person takes it seriously.
    pub fn believes(&mut self, seconds: f64) -> bool {
        self.doubts -= seconds;
        self.doubts <= 0.0
    }

    /// Any one of so many.
    pub fn any(&mut self, count: usize) -> usize {
        ((self.chance.next() * count as f64) as usize).min(count.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In the same fire for four seconds all nervous people lose their head and
    /// few calm ones do; ten seconds with a calm person near brings many round.
    #[test]
    fn fright_shows_character() {
        let mut crowd: Vec<Mind> = (0..1000).map(Mind::new).collect();
        crowd.iter_mut().for_each(|m| (0..40).for_each(|_| m.feel(1.0, false, 0.1)));
        let shaken = |crowd: &[Mind], n: Nature| {
            let all: Vec<&Mind> = crowd.iter().filter(|m| m.nature == n).collect();
            all.iter().filter(|m| !m.steady()).count() as f64 / all.len() as f64
        };
        assert_eq!(shaken(&crowd, Nature::Nervous), 1.0);
        assert!(shaken(&crowd, Nature::Calm) < 0.05 && shaken(&crowd, Nature::Helper) < 0.05);
        let before = shaken(&crowd, Nature::Follower);
        let mut alone = crowd.clone();
        for _ in 0..100 {
            crowd.iter_mut().for_each(|m| m.feel(0.0, true, 0.1));
            alone.iter_mut().for_each(|m| m.feel(0.0, false, 0.1));
        }
        let (near, far) = (shaken(&crowd, Nature::Follower), shaken(&alone, Nature::Follower));
        assert!(before > 0.5 && near < 0.1 && far > 0.5, "{before} {near} {far}");
    }

    /// People first freeze, then run; and the same person always does the same.
    #[test]
    fn people_freeze_before_they_run() {
        let mut m = (0..100).map(Mind::new).find(|m| m.nature == Nature::Nervous).unwrap();
        let mut again = m.clone();
        let mut urges = vec![];
        for _ in 0..100 {
            m.feel(1.0, false, 0.1);
            again.feel(1.0, false, 0.1);
            assert_eq!((m.urge(), m.any(5)), (again.urge(), again.any(5)));
            if urges.last() != Some(&m.urge()) {
                urges.push(m.urge());
            }
        }
        assert_eq!(urges, [Urge::Think, Urge::Freeze, Urge::Bolt]);
    }
}
