//! Keeps the picture smooth by slowing down game time. It measures how long a
//! step takes on this PC and hands out only as many steps as fit in a frame.
//! Steps never get bigger, so the result is always the same; only the time it
//! takes to watch changes.

#[derive(Clone, Debug)]
pub struct Governor {
    /// Game seconds per step.
    pub step: f64,
    /// Share of each frame that may be spent on calculating.
    pub share: f64,
    /// Smoothed time one step takes, in real seconds.
    cost: f64,
    /// Game seconds per real second now, 1 = real time.
    pace: f64,
    owed: f64,
}

/// The pace drops at once, but rises gently, so that motion never jumps.
const RISES: f64 = 1.5;
const LONGEST_FRAME: f64 = 0.1;

impl Governor {
    pub fn new(step: f64, share: f64) -> Governor {
        Governor { step, share, cost: 0.0, pace: 1.0, owed: 0.0 }
    }

    /// Steps to run in a frame of `seconds`, when the game wants to run
    /// `wanted` times real time.
    pub fn steps(&mut self, seconds: f64, wanted: f64) -> usize {
        let seconds = seconds.clamp(0.0, LONGEST_FRAME);
        let can = if self.cost > 0.0 { self.share * self.step / self.cost } else { wanted };
        let aim = wanted.min(can);
        self.pace = if aim < self.pace { aim } else { aim.min(self.pace + (self.pace + 0.05) * RISES * seconds) };
        self.owed += seconds * self.pace;
        let n = (self.owed / self.step + 1e-9).floor();
        self.owed = (self.owed - n * self.step).max(0.0);
        n as usize
    }

    /// Tells it how long some steps really took.
    pub fn took(&mut self, steps: usize, seconds: f64) {
        if steps > 0 {
            let now = seconds / steps as f64;
            // Trust a slower measurement quickly, a faster one slowly.
            let trust = if now > self.cost { 0.5 } else { 0.08 };
            self.cost += (now - self.cost) * trust;
        }
    }

    /// Forgets steps that were due, after a frame that took too long.
    pub fn drop_rest(&mut self) {
        self.owed = 0.0;
    }

    pub fn pace(&self) -> f64 {
        self.pace
    }

    /// Milliseconds per step, as measured.
    pub fn cost(&self) -> f64 {
        self.cost * 1000.0
    }

    /// A share of a step that is due but not run yet, for smooth drawing.
    pub fn ahead(&self) -> f64 {
        self.owed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays ten seconds on a PC where a step takes `cost`, and gives the game
    /// time that passed and the longest calculation in any frame.
    fn play(cost: f64) -> (f64, f64) {
        let mut g = Governor::new(0.001, 0.7);
        let (mut game, mut longest) = (0.0, 0.0f64);
        for frame in 0..600 {
            let n = g.steps(1.0 / 60.0, 1.0);
            g.took(n, n as f64 * cost);
            game += n as f64 * 0.001;
            if frame > 20 {
                longest = longest.max(n as f64 * cost);
            }
        }
        (game, longest)
    }

    /// On a fast PC time runs normally. On a slow one time runs slower, but no
    /// frame is ever late.
    #[test]
    fn slows_time_instead_of_the_picture() {
        let (game, _) = play(0.0001);
        assert!((game - 10.0).abs() < 0.1, "{game}");
        let (game, longest) = play(0.007);
        assert!(game > 0.8 && game < 1.2 && longest < 1.0 / 60.0, "{game} {longest}");
    }
}
