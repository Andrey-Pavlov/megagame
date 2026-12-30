//! Lots of small hard bits that fly, bounce, slide and come to rest: crumbs of
//! broken glass, gravel, sand, empty shells.

use crate::flight::GRAVITY;
use crate::space::{v3, V3};

#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub at: V3,
    pub speed: V3,
    /// Edge length in metres.
    pub size: f64,
    pub still: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Grains {
    pub list: Vec<Grain>,
    /// Share of the speed left after a bounce.
    pub bounce: f64,
    pub friction: f64,
}

impl Grains {
    pub fn step(&mut self, dt: f64) {
        for g in self.list.iter_mut().filter(|g| !g.still) {
            g.speed.y -= GRAVITY * dt;
            g.speed = g.speed * (1.0 - 0.3 * dt);
            g.at += g.speed * dt;
            let low = g.size * 0.5;
            if g.at.y < low && g.speed.y <= 0.0 {
                g.at.y = low;
                let hit = -g.speed.y * (1.0 + self.bounce);
                let flat = v3(g.speed.x, 0.0, g.speed.z);
                let slide = flat.length();
                // The harder it lands, the more the road slows it down.
                let left = (slide - self.friction * hit).max(0.0);
                let up = -g.speed.y * self.bounce;
                g.speed = flat.unit() * left + v3(0.0, up, 0.0);
                g.still = left < 0.02 && up < 0.05;
            }
        }
    }

    pub fn moving(&self) -> bool {
        self.list.iter().any(|g| !g.still)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thrown crumb slides about as far as friction allows, then lies still on the ground.
    #[test]
    fn a_crumb_slides_and_stops() {
        let g = Grain { at: v3(0.0, 0.003, 0.0), speed: v3(5.0, 0.0, 0.0), size: 0.006, still: false };
        let mut all = Grains { list: vec![g], bounce: 0.0, friction: 0.5 };
        for _ in 0..4000 {
            all.step(0.001);
        }
        // Speed squared divided by twice the braking.
        let expected = 25.0 / (2.0 * 0.5 * GRAVITY);
        assert!(!all.moving() && (all.list[0].at.x / expected - 1.0).abs() < 0.2, "{} {expected}", all.list[0].at.x);
        assert!((all.list[0].at.y - 0.003).abs() < 1e-9);
    }
}
