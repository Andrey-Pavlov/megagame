//! A task that somebody has to solve: goals that must all be true together for
//! a while, a time limit, and mistakes that end it at once. For lessons,
//! missions, driving tests and checks of machines. It only keeps count; what
//! the goals are is up to the game.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Busy,
    Solved,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Trial {
    /// Seconds that all goals have to stay true, and seconds that it may take.
    pub hold: f64,
    pub lasts: f64,
    held: f64,
    time: f64,
    pub stand: Stand,
}

impl Trial {
    pub fn new(hold: f64, lasts: f64) -> Trial {
        Trial { hold, lasts, held: 0.0, time: 0.0, stand: Stand::Busy }
    }

    /// Some seconds later. What is decided stays decided.
    pub fn step(&mut self, reached: bool, broken: bool, seconds: f64) -> Stand {
        if self.stand == Stand::Busy {
            self.time += seconds;
            self.held = if reached { self.held + seconds } else { 0.0 };
            if broken {
                self.stand = Stand::Failed;
            } else if reached && self.held >= self.hold {
                self.stand = Stand::Solved;
            } else if self.time >= self.lasts {
                self.stand = Stand::Failed;
            }
        }
        self.stand
    }

    /// How far the goals have been held, from 0 to 1.
    pub fn share(&self) -> f64 {
        if self.stand == Stand::Solved { 1.0 } else { (self.held / self.hold.max(1e-9)).min(1.0) }
    }

    pub fn left(&self) -> f64 {
        (self.lasts - self.time).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goals must stay true long enough; losing them starts the count again, and a mistake or too much time ends it.
    #[test]
    fn goals_have_to_last() {
        let mut t = Trial::new(1.0, 5.0);
        assert_eq!(t.step(true, false, 0.9), Stand::Busy);
        assert_eq!(t.step(false, false, 0.1), Stand::Busy);
        assert_eq!(t.step(true, false, 0.9), Stand::Busy);
        assert_eq!(t.step(true, false, 0.2), Stand::Solved);
        assert_eq!(t.step(false, true, 9.0), Stand::Solved);
        assert_eq!(Trial::new(1.0, 5.0).step(true, true, 2.0), Stand::Failed);
        assert_eq!(Trial::new(1.0, 5.0).step(false, false, 5.0), Stand::Failed);
    }
}
