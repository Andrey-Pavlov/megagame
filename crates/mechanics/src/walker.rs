//! A person on foot: feet push against the ground, gravity pulls down.

use crate::{flight::GRAVITY, space::{v3, V3}};

#[derive(Clone, Copy, Debug)]
pub struct Legs {
    /// Hardest push of the feet, in m/s per second.
    pub grip: f64,
    pub jump: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Walker {
    pub feet: V3,
    pub speed: V3,
    pub grounded: bool,
    /// How high the ground is here.
    pub floor: f64,
}

impl Walker {
    /// `wish` is the wanted speed over the ground.
    pub fn step(&mut self, legs: &Legs, wish: V3, jump: bool, dt: f64) {
        if self.grounded {
            let miss = v3(wish.x - self.speed.x, 0.0, wish.z - self.speed.z);
            let most = legs.grip * dt;
            let l = miss.length();
            self.speed += if l > most { miss * (most / l) } else { miss };
            if jump {
                self.speed.y = legs.jump;
                self.grounded = false;
            }
        }
        if !self.grounded {
            self.speed.y -= GRAVITY * dt;
        }
        self.feet += self.speed * dt;
        if self.feet.y <= self.floor || self.grounded {
            self.feet.y = self.floor;
            self.speed.y = 0.0;
            self.grounded = true;
        }
    }

    /// Push a round person out of a box seen from above. Walking along it stays
    /// possible, walking into it does not.
    pub fn keep_out(&mut self, low: V3, high: V3, radius: f64) {
        let p = self.feet;
        let (nx, nz) = (p.x.clamp(low.x, high.x), p.z.clamp(low.z, high.z));
        let (dx, dz) = (p.x - nx, p.z - nz);
        let d = (dx * dx + dz * dz).sqrt();
        if d >= radius {
            return;
        }
        let (out, far) = if d > 1e-9 {
            (v3(dx / d, 0.0, dz / d), radius - d)
        } else {
            // Inside the box: leave by the nearest side.
            [
                (v3(-1.0, 0.0, 0.0), p.x - low.x),
                (v3(1.0, 0.0, 0.0), high.x - p.x),
                (v3(0.0, 0.0, -1.0), p.z - low.z),
                (v3(0.0, 0.0, 1.0), high.z - p.z),
            ]
            .into_iter()
            .map(|(n, l)| (n, l + radius))
            .fold((v3(0.0, 0.0, 0.0), f64::MAX), |a, b| if b.1 < a.1 { b } else { a })
        };
        self.feet += out * far;
        let into = self.speed.dot(out);
        if into < 0.0 {
            self.speed -= out * into;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A person walking into a wall stops at it, and slides along it.
    #[test]
    fn walls_stop_people() {
        let legs = Legs { grip: 15.0, jump: 3.0 };
        let mut w = Walker { grounded: true, ..Default::default() };
        for _ in 0..3000 {
            w.step(&legs, v3(2.0, 0.0, 1.0), false, 1e-3);
            w.keep_out(v3(1.0, 0.0, -50.0), v3(2.0, 3.0, 50.0), 0.3);
        }
        assert!((w.feet.x - 0.7).abs() < 0.01 && w.feet.z > 2.5, "{:?}", w.feet);
    }
}
