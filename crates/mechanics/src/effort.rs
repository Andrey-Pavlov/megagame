//! Getting tired. A body can keep up a certain power for hours. What goes beyond it
//! comes out of a store that is empty after a minute or so and fills up again with
//! rest and breath. Sports science calls this critical power.

/// What a trained body can keep up, in watts of movement.
pub const LASTING: f64 = 300.0;

#[derive(Clone, Copy, Debug)]
pub struct Effort {
    /// The store, and what is left of it (joules).
    pub store: f64,
    pub left: f64,
    /// What this body keeps up for ever (W), and its full strength against the average.
    pub lasting: f64,
    pub strong: f64,
    /// Spent since the last look (joules).
    used: f64,
}

impl Effort {
    pub fn new(store: f64) -> Effort {
        Effort { store, left: store, lasting: LASTING, strong: 1.0, used: 0.0 }
    }

    pub fn spend(&mut self, joules: f64) {
        self.used += joules.max(0.0);
    }

    /// Some time passed. `supply` is how well blood and breath bring oxygen (0 to 1).
    pub fn rest(&mut self, supply: f64, dt: f64) {
        self.left = (self.left + self.lasting * supply * dt - std::mem::take(&mut self.used)).clamp(0.0, self.store);
    }

    /// 1 rested, 0 exhausted.
    pub fn fresh(&self) -> f64 {
        self.left / self.store
    }

    /// What the muscles can still give, against a rested average body.
    pub fn strength(&self) -> f64 {
        self.strong * (0.55 + 0.45 * (self.fresh() / 0.6).min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Running hard empties the store in about a minute, walking never does, and
    /// somebody who lost much blood does not recover.
    #[test]
    fn sprinting_tires_and_rest_helps() {
        let mut e = Effort::new(18e3);
        let run = |e: &mut Effort, watts: f64, supply: f64, seconds: usize| (0..seconds).for_each(|_| { e.spend(watts); e.rest(supply, 1.0) });
        run(&mut e, 250.0, 1.0, 600);
        assert!(e.fresh() == 1.0);
        run(&mut e, 550.0, 1.0, 60);
        assert!(e.fresh() < 0.2 && e.strength() < 0.75, "{e:?}");
        let mut pale = e;
        run(&mut e, 50.0, 1.0, 40);
        run(&mut pale, 50.0, 0.3, 40);
        assert!(e.fresh() > 0.6 && pale.fresh() < 0.35, "{e:?} {pale:?}");
    }
}
