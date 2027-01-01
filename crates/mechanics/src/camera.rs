//! Security cameras as a source of facts, without a picture: whether one works
//! and how well it can see now. What it sees in a room is up to the game. It
//! needs a line to whoever watches, heat and blows break it, and smoke blinds
//! it. For ships, banks, stealth games, bases.

use crate::chance::Chance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Clear,
    /// Smoke: only the glow of a fire comes through.
    Smoke,
    Broken,
    /// It may still work, but no cable or power links it to the watcher.
    NoLine,
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub broken: bool,
    chance: Chance,
}

/// Square metres that a kilogram of soot in the air darkens (Mulholland and
/// Croarkin 2000), and the constant for things that only reflect light.
const DARKENS: f64 = 8700.0;
const REFLECTS: f64 = 3.0;

/// Metres that one can see through smoke with so much soot (kg per cubic metre).
pub fn sight(soot: f64) -> f64 {
    REFLECTS / (DARKENS * soot.max(1e-12))
}

impl Camera {
    pub fn new(seed: u64) -> Camera {
        Camera { broken: false, chance: Chance::new(seed.wrapping_mul(131) + 17) }
    }

    /// Something hit it: `hard` from 0 (nothing) to 1 (always breaks).
    pub fn harm(&mut self, hard: f64) {
        if hard > 0.0 && !self.broken {
            self.broken = self.chance.next() < hard;
        }
    }

    /// How well it sees something `far` metres away.
    pub fn view(&self, line: bool, soot: f64, far: f64) -> View {
        match (line, self.broken) {
            (false, _) => View::NoLine,
            (_, true) => View::Broken,
            _ if sight(soot) < far => View::Smoke,
            _ => View::Clear,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera shows nothing without a cable, little through smoke, and nothing
    /// any more once something has broken it.
    #[test]
    fn smoke_cables_and_blows_blind_a_camera() {
        let mut c = Camera::new(1);
        assert_eq!(c.view(true, 0.0, 10.0), View::Clear);
        assert_eq!(c.view(false, 0.0, 10.0), View::NoLine);
        // A hundredth of a gram in a cubic metre still lets one see 30 metres; ten times more does not.
        assert_eq!((c.view(true, 1e-5, 10.0), c.view(true, 1e-4, 10.0)), (View::Clear, View::Smoke));
        c.harm(0.0);
        assert!(!c.broken);
        c.harm(1.0);
        assert_eq!(c.view(true, 0.0, 10.0), View::Broken);
    }
}
