//! A container that leaks through real holes: fuel tank, radiator, air lock,
//! oil sump. Weight and pressure push the liquid out; a leak ends when the
//! level reaches the hole.

use crate::flight::GRAVITY;

/// A stream narrows behind a hole. Standard value for a sharp edge.
const NARROWS: f64 = 0.62;

#[derive(Clone, Debug)]
pub struct Hole {
    pub height: f64,
    pub area: f64,
    /// What runs out now: cubic metres per second, and metres per second.
    pub flow: f64,
    pub speed: f64,
}

#[derive(Clone, Debug)]
pub struct Tank {
    /// Floor area inside, and the heights of floor, ceiling and liquid.
    pub area: f64,
    pub floor: f64,
    pub ceiling: f64,
    pub level: f64,
    pub density: f64,
    /// Pressure above the outside air, in pascal.
    pub pressure: f64,
    pub holes: Vec<Hole>,
}

impl Tank {
    pub fn volume(&self) -> f64 {
        (self.level - self.floor) * self.area
    }

    pub fn pierce(&mut self, height: f64, area: f64) {
        self.holes.push(Hole { height, area, flow: 0.0, speed: 0.0 });
    }

    pub fn step(&mut self, dt: f64) {
        let mut lost = 0.0;
        let mut open = false;
        for h in &mut self.holes {
            let above = self.level - h.height;
            open |= above <= 0.0;
            let head = above + self.pressure / (self.density * GRAVITY);
            (h.speed, h.flow) = (0.0, 0.0);
            if above > 0.0 && head > 0.0 {
                h.speed = (2.0 * GRAVITY * head).sqrt();
                // Never below the hole in one step.
                h.flow = (NARROWS * h.area * h.speed).min(above * self.area / dt);
            }
            lost += h.flow * dt;
        }
        let before = self.volume();
        lost = lost.min(before);
        self.level -= lost / self.area;
        // The gas on top spreads out into the room the liquid leaves.
        let gas = ((self.ceiling - self.level) * self.area).max(1e-9);
        self.pressure *= if open { (1.0 - 8.0 * dt).max(0.0) } else { (gas - lost).max(0.0) / gas };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tank(pressure: f64) -> Tank {
        Tank { area: 0.5, floor: 0.0, ceiling: 0.25, level: 0.2, density: 750.0, pressure, holes: vec![] }
    }

    /// A tank only drains down to its lowest hole, and drains as fast as the
    /// school formula says.
    #[test]
    fn drains_to_the_hole() {
        let mut t = tank(0.0);
        t.pierce(0.05, 5e-5);
        t.step(0.02);
        assert!((t.holes[0].speed - (2.0f64 * 9.81 * 0.15).sqrt()).abs() < 1e-6);
        for _ in 0..500_000 {
            t.step(0.02);
        }
        assert!((t.level - 0.05).abs() < 1e-3, "{}", t.level);
        assert!(t.holes[0].flow < 1e-6);
    }

    /// Pressure makes it spray harder.
    #[test]
    fn pressure_sprays() {
        let (mut a, mut b) = (tank(0.0), tank(1e5));
        for t in [&mut a, &mut b] {
            t.pierce(0.1, 5e-5);
            t.step(0.02);
        }
        assert!(b.holes[0].speed > 5.0 * a.holes[0].speed);
    }
}
