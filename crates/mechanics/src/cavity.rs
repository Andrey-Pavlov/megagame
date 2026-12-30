//! A round hole in soft material that is thrown open and springs shut.
//! Size is kept as radius squared, which makes the motion simple.

use crate::math::{ln, PI};

#[derive(Clone, Copy)]
pub struct Soft {
    pub density: f64,
    /// Pressure that pulls the hole shut (pascal).
    pub spring: f64,
    /// Share of closing speed left after it snaps shut.
    pub bounce: f64,
    /// Distance from the hole to the outside of the material.
    pub edge: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hole {
    /// Radius squared.
    pub area: f64,
    pub rate: f64,
    /// Has snapped shut at least once since it was last hit.
    pub closed: bool,
}

impl Hole {
    pub fn radius(&self) -> f64 {
        self.area.sqrt()
    }

    pub fn moving(&self) -> bool {
        self.rate != 0.0
    }

    /// Energy per metre of depth throws the material outwards.
    /// `cut` is the radius that is cut away for good.
    pub fn hit(&mut self, soft: &Soft, energy: f64, cut: f64) {
        self.area = self.area.max(cut * cut);
        let k = PI * soft.density * carried(soft.edge, self.area) * 0.25;
        self.rate = (self.rate * self.rate + energy / k).sqrt();
        self.closed = false;
    }

    /// One step of Newton's law for material moving straight outwards.
    pub fn step(&mut self, soft: &Soft, cut: f64, dt: f64) {
        let pull = 2.0 * soft.spring / soft.density;
        let force = self.rate * self.rate / (4.0 * self.area) - pull;
        self.rate += force / carried(soft.edge, self.area) * dt;
        self.area += self.rate * dt;
        if self.area <= cut * cut {
            self.area = cut * cut;
            self.closed = true;
            self.rate = -self.rate * soft.bounce;
            // Too weak to open visibly again (under a tenth of a square cm).
            if self.rate * self.rate < pull * 1e-5 {
                self.rate = 0.0;
            }
        }
    }
}

/// How much material moves along with the hole. What is nearest moves most.
fn carried(edge: f64, area: f64) -> f64 {
    (0.5 * ln(edge * edge / area)).max(0.25)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hole opens until its energy is used up by the spring, then shuts.
    #[test]
    fn opens_as_far_as_energy_allows() {
        let soft = Soft { density: 1000.0, spring: 1e6, bounce: 0.3, edge: 0.2 };
        let mut hole = Hole::default();
        hole.hit(&soft, 3000.0, 0.005);
        let mut widest: f64 = 0.0;
        while hole.moving() {
            hole.step(&soft, 0.005, 1e-6);
            widest = widest.max(hole.area);
        }
        // Energy = spring x area of the hole.
        let expected = 3000.0 / (PI * 1e6) + 0.005 * 0.005;
        assert!((widest / expected - 1.0).abs() < 0.02, "{widest} {expected}");
        assert_eq!(hole.radius(), 0.005);
    }
}
