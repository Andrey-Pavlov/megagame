//! Liquid that is out of its tank: drops that fly, fall and run together into
//! puddles. Fuel, water, coolant, blood, rain from a gutter.

use crate::flight::GRAVITY;
use crate::math::PI;
use crate::space::{v3, V3};

#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub at: V3,
    pub speed: V3,
    /// Cubic metres.
    pub volume: f64,
    pub stuff: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Puddle {
    pub x: f64,
    pub z: f64,
    pub volume: f64,
    pub stuff: u32,
}

/// How thick a puddle lies on a flat road, in metres.
const THICK: f64 = 0.0015;
const MOST_PUDDLES: usize = 300;

impl Puddle {
    pub fn radius(&self) -> f64 {
        (self.volume / (PI * THICK)).sqrt()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Spill {
    pub drops: Vec<Drop>,
    pub puddles: Vec<Puddle>,
}

impl Spill {
    pub fn step(&mut self, dt: f64) {
        let mut landed = vec![];
        self.drops.retain_mut(|d| {
            d.speed.y -= GRAVITY * dt;
            // Air slows small drops down.
            d.speed = d.speed * (1.0 - 0.35 * dt);
            d.at += d.speed * dt;
            if d.at.y <= 0.0 {
                landed.push(*d);
            }
            d.at.y > 0.0
        });
        for d in landed {
            self.pour(d);
        }
    }

    fn pour(&mut self, d: Drop) {
        let far = |p: &Puddle| v3(p.x - d.at.x, 0.0, p.z - d.at.z).length() - p.radius();
        let near = self.puddles.iter().enumerate().filter(|(_, p)| p.stuff == d.stuff)
            .map(|(i, p)| (far(p), i)).min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((f, i)) if f < 0.05 || self.puddles.len() >= MOST_PUDDLES => {
                let p = &mut self.puddles[i];
                let all = p.volume + d.volume;
                p.x += (d.at.x - p.x) * d.volume / all;
                p.z += (d.at.z - p.z) * d.volume / all;
                p.volume = all;
            }
            _ => self.puddles.push(Puddle { x: d.at.x, z: d.at.z, volume: d.volume, stuff: d.stuff }),
        }
    }

    pub fn volume(&self) -> f64 {
        self.drops.iter().map(|d| d.volume).sum::<f64>() + self.puddles.iter().map(|p| p.volume).sum::<f64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drops fall in the time gravity takes, end up as one puddle, and no
    /// liquid gets lost on the way.
    #[test]
    fn drops_become_a_puddle() {
        let mut s = Spill::default();
        for i in 0..50 {
            s.drops.push(Drop { at: v3(0.002 * i as f64, 1.0, 0.0), speed: v3(0.0, 0.0, 0.0), volume: 4e-5, stuff: 0 });
        }
        let mut t = 0.0;
        while !s.drops.is_empty() {
            s.step(0.001);
            t += 0.001;
        }
        assert!((t - (2.0f64 / GRAVITY).sqrt()).abs() < 0.03, "{t}");
        assert_eq!(s.puddles.len(), 1);
        assert!((s.volume() - 50.0 * 4e-5).abs() < 1e-9);
    }
}
