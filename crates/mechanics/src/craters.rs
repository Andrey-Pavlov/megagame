//! Holes that explosions dig in the ground: as wide and deep as the charge can
//! throw, with a raised edge of what came out. Later ones dig into earlier ones.

#[derive(Clone, Copy, Debug)]
pub struct Crater {
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub deep: f64,
    /// Ground here was already this low.
    pub from: f64,
}

/// Rim: how high against the depth, and how far out against the radius.
const RIM: (f64, f64) = (0.16, 1.7);

#[derive(Clone, Debug, Default)]
pub struct Craters {
    pub all: Vec<Crater>,
}

impl Craters {
    /// What `charge` kilograms (as TNT) at this height dig. `soft` is 1 for plain
    /// soil and less for a road. The size follows the cube root rule.
    pub fn dig(&mut self, x: f64, z: f64, high: f64, charge: f64, soft: f64) -> Option<Crater> {
        let size = charge.powf(1.0 / 3.0);
        let below = self.floor(x, z);
        let near = 1.0 - (high - below).max(0.0) / (0.8 * size);
        if near <= 0.05 {
            return None;
        }
        let radius = 0.62 * size * soft * near.sqrt();
        let c = Crater { x, z, radius, deep: 0.42 * radius, from: below.min(0.0) };
        self.all.push(c);
        Some(c)
    }

    /// Height of the ground; 0 where nothing happened.
    pub fn floor(&self, x: f64, z: f64) -> f64 {
        let (mut low, mut high) = (0.0f64, 0.0f64);
        for c in &self.all {
            let (dx, dz) = (x - c.x, z - c.z);
            let d2 = (dx * dx + dz * dz) / (c.radius * c.radius);
            if d2 >= RIM.1 * RIM.1 {
                continue;
            }
            if d2 < 1.0 {
                low = low.min(c.from - c.deep * (1.0 - d2));
            } else {
                let t = (d2.sqrt() - 1.0) / (RIM.1 - 1.0);
                high = high.max(c.deep * RIM.0 * 4.0 * (t * (1.0 - t)).max(0.0) * (1.0 - 0.4 * t));
            }
        }
        if low < 0.0 { low } else { high }
    }

    /// Cubic metres thrown out by one crater.
    pub fn volume(c: &Crater) -> f64 {
        crate::math::PI * c.radius * c.radius * c.deep / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight times the charge makes a crater twice as wide and deep, a charge high
    /// up makes none, and a second one in the same place digs deeper.
    #[test]
    fn craters_fit_the_explosion() {
        let mut c = Craters::default();
        let small = c.dig(0.0, 0.0, 0.0, 0.125, 1.0).unwrap();
        let big = c.dig(10.0, 0.0, 0.0, 1.0, 1.0).unwrap();
        assert!((big.radius / small.radius - 2.0).abs() < 1e-9 && (big.deep / small.deep - 2.0).abs() < 1e-9);
        assert!(c.dig(20.0, 0.0, 3.0, 1.0, 1.0).is_none());
        assert!((c.floor(10.0, 0.0) + big.deep).abs() < 1e-9 && c.floor(10.0 + big.radius * 1.3, 0.0) > 0.0 && c.floor(15.0, 0.0) == 0.0);
        c.dig(10.0, 0.0, 0.0, 1.0, 1.0);
        assert!(c.floor(10.0, 0.0) < -1.5 * big.deep);
    }
}
