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
    /// How hard a slope pulls downhill (m/s per second).
    pub tilt: V3,
    /// Speed from pushes that the feet did not catch up with yet.
    pub shoved: V3,
    /// How fast the last landing was, until somebody takes it.
    pub landed: f64,
}

impl Legs {
    /// What legs can do with this weight on them. `push` is the hardest push along
    /// the ground (newtons), `spring` the push of a jump (newton seconds), and
    /// `footing` how well soles hold here (1.1 dry road, 0.3 spilled oil).
    pub fn of(push: f64, spring: f64, mass: f64, footing: f64) -> Legs {
        Legs { grip: (push / mass).min(footing * GRAVITY), jump: spring / mass * (footing * 1.5).min(1.0) }
    }
}

/// A step up or down that is taken without jumping or falling (m).
const STAIR: f64 = 0.35;

impl Walker {
    /// `wish` is the wanted speed over the ground.
    pub fn step(&mut self, legs: &Legs, wish: V3, jump: bool, dt: f64) {
        if self.grounded && self.feet.y - self.floor > STAIR {
            self.grounded = false;
        }
        if self.grounded {
            self.speed += self.tilt * dt;
            let miss = v3(wish.x - self.speed.x, 0.0, wish.z - self.speed.z);
            let most = legs.grip * dt;
            let l = miss.length();
            self.speed += if l > most { miss * (most / l) } else { miss };
            let s = self.shoved.length();
            self.shoved = if s > most { self.shoved * (1.0 - most / s) } else { v3(0.0, 0.0, 0.0) };
            if jump {
                self.speed.y = legs.jump;
                self.grounded = false;
            }
        }
        if !self.grounded {
            self.speed.y -= GRAVITY * dt;
        }
        self.feet += self.speed * dt;
        if self.grounded {
            // Steps are climbed quickly, but not in no time.
            self.feet.y += (self.floor - self.feet.y).clamp(-3.0 * dt, 2.5 * dt);
            self.speed.y = 0.0;
        } else if self.feet.y <= self.floor && self.speed.y <= 0.0 {
            self.landed = self.landed.max(-self.speed.y);
            if self.floor - self.feet.y < 0.1 {
                self.feet.y = self.floor;
            }
            self.speed.y = 0.0;
            self.grounded = true;
        }
    }

    /// A push from outside (newton seconds).
    pub fn shove(&mut self, push: V3, mass: f64) {
        let v = push * (1.0 / mass);
        self.speed += v;
        self.shoved += v3(v.x, 0.0, v.z);
    }

    /// How far the next step must reach to stay on the feet (m), with the hips this
    /// high. A body on legs falls over like a pole does, so a step in time must come
    /// under the point where it would be heading.
    pub fn unsteady(&self, hips: f64) -> f64 {
        self.shoved.length() * (hips.max(0.2) / GRAVITY).sqrt()
    }

    /// Two people who walk into each other: both are pushed, the heavier one less.
    /// `near` is how close they can come. Gives how fast they hit each other.
    pub fn bump(&mut self, mass: f64, other: &mut Walker, other_mass: f64, near: f64) -> f64 {
        let d = v3(self.feet.x - other.feet.x, 0.0, self.feet.z - other.feet.z);
        let l = d.length();
        if l >= near || l < 1e-9 || (self.feet.y - other.feet.y).abs() > 1.5 {
            return 0.0;
        }
        let n = d * (1.0 / l);
        let share = other_mass / (mass + other_mass);
        self.feet += n * ((near - l) * share);
        other.feet = other.feet - n * ((near - l) * (1.0 - share));
        let closing = -(self.speed - other.speed).dot(n);
        if closing <= 0.0 {
            return 0.0;
        }
        let push = n * (closing * mass * share);
        self.shove(push, mass);
        other.shove(push * -1.0, other_mass);
        closing
    }

    /// Where a box is in the way: which way is out of it, and how far.
    pub fn overlap(&self, low: V3, high: V3, radius: f64) -> Option<(V3, f64)> {
        let p = self.feet;
        let (nx, nz) = (p.x.clamp(low.x, high.x), p.z.clamp(low.z, high.z));
        let (dx, dz) = (p.x - nx, p.z - nz);
        let d = (dx * dx + dz * dz).sqrt();
        if d >= radius {
            return None;
        }
        Some(if d > 1e-9 {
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
        })
    }

    /// Push a round person out of a box seen from above. Walking along it stays
    /// possible, walking into it does not.
    pub fn keep_out(&mut self, low: V3, high: V3, radius: f64) {
        let Some((out, far)) = self.overlap(low, high, radius) else { return };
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

    /// Weight makes everybody slow off the mark, and oil makes them slip.
    #[test]
    fn weight_and_slippery_ground_slow_people() {
        let after = |mass: f64, footing: f64| {
            let legs = Legs::of(1012.0, 276.0, mass, footing);
            let mut w = Walker { grounded: true, ..Default::default() };
            (0..300).for_each(|_| w.step(&legs, v3(6.0, 0.0, 0.0), false, 1e-3));
            w.speed.x
        };
        assert!(after(92.0, 1.15) > 3.0 && after(125.0, 1.15) < 2.6 && after(92.0, 0.3) < 1.0);
    }

    /// Running into somebody pushes both, and a push that is hard enough takes them
    /// off their feet while a light one does not.
    #[test]
    fn a_hard_shove_topples() {
        let hit = |speed: f64| {
            let mut a = Walker { grounded: true, speed: v3(speed, 0.0, 0.0), ..Default::default() };
            let mut b = Walker { grounded: true, feet: v3(0.3, 0.0, 0.0), ..Default::default() };
            a.bump(100.0, &mut b, 80.0, 0.36);
            assert!((a.speed.x * 100.0 + b.speed.x * 80.0 - speed * 100.0).abs() < 1e-6, "momentum is not lost");
            b.unsteady(0.92)
        };
        assert!(hit(6.2) > 0.95 && hit(2.0) < 0.4, "{} {}", hit(6.2), hit(2.0));
    }
}
