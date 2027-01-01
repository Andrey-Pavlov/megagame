//! What makes people less than perfect: they duck before they think, trip over what lies
//! around, fumble, and need a moment when somebody stands right in front of them. All of
//! it is more with fear, pain and empty muscles, and less with training.

use crate::{folk::Fighter, world::World};
use mechanics::{chance::Chance, space::{v3, V3}};

/// Chance to trip per running step, over nothing and over something that lies there.
const TRIP: f64 = 0.004;
const RUBBLE: f64 = 0.10;
/// Nobody trips who goes slower than this (m/s).
const RUNS: f64 = 3.0;

impl Fighter {
    /// 0.15 is somebody trained and fresh, 1.1 somebody new, and more with bad legs.
    pub fn clumsy(&self) -> f64 {
        (1.15 - self.skill.training) * (1.0 + 1.5 * (1.0 - self.going.effort.fresh())) * (1.0 + self.vitals.felt().min(1.0)) * self.unsettled()
    }

    /// Ducks by reflex. Nobody can train that away completely.
    pub(crate) fn flinch(&mut self, hard: f64) {
        self.low_rate += 2.6 * hard * (1.25 - 0.8 * self.skill.training);
        self.mind.error += 0.03 * hard * (1.25 - self.skill.training);
    }

    /// How much longer it takes to answer somebody who is suddenly this close (m).
    pub fn startled(&self, far: f64) -> f64 {
        1.0 + 1.4 * (1.0 - self.skill.training) * (1.0 - far / 10.0).clamp(0.0, 1.0)
    }
}

impl World {
    /// Looks at the feet that have just come down. True: that was a fall.
    pub(crate) fn trips(&mut self, who: usize) -> bool {
        let f = &self.folk.all[who];
        let speed = v3(f.body.speed.x, 0.0, f.body.speed.z);
        let down = [f.steps.stands(0), f.steps.stands(1)];
        let landed = (0..2).find(|&k| down[k] && !f.stood[k]);
        let runs = speed.length() > RUNS && f.body.grounded && f.going.climb.is_none() && f.down < 0.3 && f.steps.ready();
        let foot = landed.map(|k| f.steps.at[k] + v3(0.0, f.body.feet.y, 0.0));
        self.folk.all[who].stood = down;
        let Some(foot) = foot.filter(|_| runs) else { return false };
        let over = self.loose.bodies.iter().any(|b| {
            let to: V3 = b.at - foot;
            b.alive && !b.led && b.mass > 0.8 && to.x * to.x + to.z * to.z < 0.09 && to.y > -0.05 && to.y < 0.35
        });
        let clumsy = self.folk.all[who].clumsy();
        let mut luck = Chance::new(self.time ^ (who as u64) << 42 ^ 0x7219);
        if luck.next() > clumsy * if over { RUBBLE } else { TRIP } {
            return false;
        }
        // The foot stops and the body goes on: over the knees, and sometimes all the way.
        let f = &mut self.folk.all[who];
        f.body.speed = f.body.speed * 0.55;
        f.low_rate += 4.5;
        f.tip += speed.unit() * 0.28;
        self.folk.tripped += 1;
        luck.next() < 0.22 * clumsy
    }
}
