//! Holes that explosions dig in the ground: as wide and deep as the charge can
//! throw, with a raised edge of what came out. Later ones dig into earlier ones.
//! Hard layers such as concrete only chip, until a charge is strong enough to
//! break through them; then it digs what lies below.

/// How a kind of ground gives way.
#[derive(Clone, Copy, Debug)]
pub struct Soil {
    /// Radius that one kilogram digs, in metres.
    pub wide: f64,
    /// Depth against the radius.
    pub deep: f64,
    /// Thickness of a hard layer. Zero: it goes on for ever.
    pub thick: f64,
}

/// Dry soil.
pub const PLAIN: Soil = Soil { wide: 0.58, deep: 0.42, thick: 0.0 };
/// A charge on a hard layer breaks it when the layer is thinner than this many
/// metres for one kilogram. Army tables for a charge that only lies on concrete.
const BREAKS: f64 = 0.13;

#[derive(Clone, Copy, Debug)]
pub struct Crater {
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub deep: f64,
    /// Ground here was already this low.
    pub from: f64,
    /// It broke through a hard layer.
    pub through: bool,
}

/// Rim: how high against the depth, and how far out against the radius.
const RIM: (f64, f64) = (0.16, 1.7);

#[derive(Clone, Debug, Default)]
pub struct Craters {
    pub all: Vec<Crater>,
}

impl Craters {
    /// What `charge` kilograms (as TNT) at this height dig in `top` with `under`
    /// below it. The size follows the cube root rule.
    pub fn dig(&mut self, x: f64, z: f64, high: f64, charge: f64, top: Soil, under: Soil) -> Option<Crater> {
        let size = charge.powf(1.0 / 3.0);
        let below = self.floor(x, z);
        let near = 1.0 - (high - below).max(0.0) / (0.8 * size);
        if near <= 0.05 {
            return None;
        }
        // What earlier ones left of the hard layer.
        let left = top.thick + below.min(0.0);
        let hard = top.thick > 0.0;
        let through = hard && left < BREAKS * size * near;
        // Through a broken layer some of the strength is lost.
        let (kind, rest) = if through { (under, 1.0 - 0.4 * (left / (BREAKS * size)).clamp(0.0, 1.0)) } else { (top, 1.0) };
        let radius = kind.wide * size * rest * near.sqrt();
        let c = Crater { x, z, radius, deep: kind.deep * radius, from: below.min(0.0), through };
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
        let small = c.dig(0.0, 0.0, 0.0, 0.125, PLAIN, PLAIN).unwrap();
        let big = c.dig(10.0, 0.0, 0.0, 1.0, PLAIN, PLAIN).unwrap();
        assert!((big.radius / small.radius - 2.0).abs() < 1e-9 && (big.deep / small.deep - 2.0).abs() < 1e-9);
        assert!(c.dig(20.0, 0.0, 3.0, 1.0, PLAIN, PLAIN).is_none());
        assert!((c.floor(10.0, 0.0) + big.deep).abs() < 1e-9 && c.floor(10.0 + big.radius * 1.3, 0.0) > 0.0 && c.floor(15.0, 0.0) == 0.0);
        c.dig(10.0, 0.0, 0.0, 1.0, PLAIN, PLAIN);
        assert!(c.floor(10.0, 0.0) < -1.5 * big.deep);
    }

    /// A hand grenade digs a real hole in soil but only chips concrete; a big
    /// charge breaks the same concrete and digs the soil below it.
    #[test]
    fn concrete_only_chips() {
        let slab = Soil { wide: 0.28, deep: 0.075, thick: 0.1 };
        let mut c = Craters::default();
        let soil = c.dig(0.0, 0.0, 0.03, 0.24, PLAIN, PLAIN).unwrap();
        let chip = c.dig(9.0, 0.0, 0.03, 0.24, slab, PLAIN).unwrap();
        let big = c.dig(20.0, 0.0, 0.1, 5.0, slab, PLAIN).unwrap();
        assert!(soil.deep > 0.10 && !chip.through && chip.deep < 0.015, "{soil:?} {chip:?}");
        assert!(big.through && big.deep > 0.2, "{big:?}");
    }
}
