//! How much somebody can bear. Wounds, pain, noise and what happens to others put
//! a strain on the mind, and it passes slowly when things are calm. Everybody can
//! take a different amount. Beyond that they stop working for a while: some freeze,
//! some run, and some give in to their wound. Nothing here says who is a soldier:
//! a ship's crew or a crowd works the same.
//!
//! In a list of real shootings one rifle hit ended the fight for 58 of 100 people,
//! and 9 of 100 never stopped, wherever they were hit. Among soldiers, almost half
//! have seen a comrade who could not function for a while. How fast strain grows
//! and passes is an estimate that fits those numbers.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// Sits there and does nothing.
    Frozen,
    /// Away from here.
    Flees,
    /// Lies down with the wound, and nothing else counts.
    GivesIn,
}

#[derive(Clone, Copy, Debug)]
pub struct Resolve {
    /// What this one can take, and what there is to take now.
    pub nerve: f64,
    pub strain: f64,
    pub broken: Option<Broken>,
    /// Seconds in this state.
    pub since: f64,
}

/// At least so many seconds pass before somebody comes round.
const SHORTEST: f64 = 7.0;

impl Resolve {
    /// `firm`: 1 is somebody with normal training. `luck` between 0 and 1 is what
    /// nobody knows before the first time.
    pub fn new(firm: f64, luck: f64) -> Resolve {
        Resolve { nerve: firm * (0.45 + 1.1 * luck), strain: 0.0, broken: None, since: 0.0 }
    }

    /// Something bad happens.
    pub fn bear(&mut self, load: f64) {
        // Numb after a while: more of the same does not add up for ever.
        self.strain = (self.strain + load).min(1.7 * self.nerve);
    }

    /// Some time passes. `pain` is what is felt now, `calm` whether there is peace,
    /// and `luck` decides in what way somebody breaks. True: it happened just now.
    pub fn live(&mut self, pain: f64, calm: bool, luck: f64, dt: f64) -> bool {
        self.since += dt;
        // Pain keeps the strain up as long as it lasts.
        let floor = 0.55 * pain;
        let gone = if calm { 11.0 } else { 35.0 };
        self.strain = (self.strain * (1.0 - dt / gone)).max(floor.min(self.strain));
        match self.broken {
            None if self.strain > self.nerve => {
                self.broken = Some(if pain > 0.35 {
                    if luck < 0.6 { Broken::GivesIn } else if luck < 0.85 { Broken::Frozen } else { Broken::Flees }
                } else if luck < 0.55 { Broken::Frozen } else { Broken::Flees });
                self.since = 0.0;
                return true;
            }
            Some(_) if self.since > SHORTEST && self.strain < 0.55 * self.nerve => (self.broken, self.since) = (None, 0.0),
            _ => {}
        }
        false
    }

    /// Nobody gets over it by being told, but it helps when somebody comes.
    pub fn comfort(&mut self) {
        self.strain *= 0.6;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same bad moment breaks some people and not others, trained ones less
    /// often, and most come round after a while in peace.
    #[test]
    fn some_break_and_come_round() {
        let broken = |firm: f64| (0..100).filter(|i| {
            let mut r = Resolve::new(firm, (*i as f64 + 0.5) / 100.0);
            r.bear(0.9);
            r.live(0.2, false, 0.5, 0.05)
        }).count();
        let (green, trained) = (broken(0.7), broken(1.3));
        assert!(green > trained + 20 && trained > 5 && green < 95, "{green} {trained}");
        let mut r = Resolve::new(0.8, 0.3);
        r.bear(0.8);
        assert!(r.live(0.0, false, 0.2, 0.05) && r.broken == Some(Broken::Frozen));
        let mut t = 0.0;
        while r.broken.is_some() && t < 300.0 {
            r.live(0.0, true, 0.2, 0.05);
            t += 0.05;
        }
        assert!((7.0..60.0).contains(&t), "{t}");
    }
}
