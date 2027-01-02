//! Everybody is built differently. One description of the average body, and a stature
//! that fits it to somebody tall or short, thin or stout, with narrow or broad
//! shoulders: flesh, bones, organs and blood alike. Spreads and how they go together
//! follow measurements of soldiers (ANSUR II: height 1.756 m, give or take 0.069;
//! shoulder joints 0.415 m apart, give or take 0.019; height and weight go together
//! about half of the way).

use crate::{chance::Chance, makeup::USUAL, space::{v3, V3}, vitals::{Job, Plan}};

/// Ankles and necks are the places where the average body is taken apart (m).
const ANKLE: f64 = 0.08;
const NECK: f64 = 1.47;
/// How far to the side arms and legs hang (m).
const ARM: f64 = 0.215;
const LEG: f64 = 0.09;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stature {
    /// Legs, trunk and arms against the average length.
    pub tall: f64,
    /// Thickness of trunk and limbs against the average.
    pub stout: f64,
    /// How much further out each shoulder is (m).
    pub shoulders: f64,
    /// Heads differ much less than bodies.
    pub head: f64,
}

impl Default for Stature {
    fn default() -> Stature {
        Stature { tall: 1.0, stout: 1.0, shoulders: 0.0, head: 1.0 }
    }
}

impl Stature {
    /// Somebody who weighs this much (kg): heavy people are often tall as well, and
    /// what height does not explain is girth.
    pub fn of(weight: f64, luck: &mut Chance) -> Stature {
        let mut bell = || luck.bell().clamp(-2.0, 2.0);
        let heavy = (weight / USUAL - 1.0) / 0.11;
        let tall = 1.0 + 0.039 * (0.5 * heavy + 0.87 * bell()).clamp(-2.2, 2.2);
        let stout = (weight / USUAL / tall).sqrt().clamp(0.82, 1.22);
        let shoulders = 0.205 * (0.6 * (tall - 1.0) + 0.5 * (stout - 1.0) + 0.04 * bell());
        Stature { tall, stout, shoulders, head: 1.0 + 0.4 * (tall - 1.0) + 0.012 * bell() }
    }

    /// How high something is on this body that is this high on the average one.
    pub fn high(&self, y: f64) -> f64 {
        if y < ANKLE { y } else { ANKLE + (y - ANKLE) * self.tall }
    }

    /// Against the average, the trunk at the chest is this wide.
    fn chest(&self) -> f64 {
        0.45 * self.stout + 0.55 * (1.0 + self.shoulders / 0.205)
    }

    /// Where a point of the average body is on this one.
    pub fn place(&self, job: Job, p: V3) -> V3 {
        let (w, d) = self.girth(job, p.y);
        let y = if job == Job::Head { self.high(NECK) + (p.y - NECK) * self.head } else { self.high(p.y) };
        // Limbs get thicker around their own middle, and move out with what they hang on.
        let side = |k: usize| if k == 0 { -1.0 } else { 1.0 };
        let (from, to) = match job {
            Job::Arm(k) => (side(k) * ARM, side(k) * (ARM + self.shoulders)),
            Job::Leg(k) => (side(k) * LEG, side(k) * LEG * (0.5 + 0.5 * self.stout)),
            _ => (0.0, 0.0),
        };
        v3(to + (p.x - from) * w, y, p.z * d)
    }

    /// Width and depth there against the average.
    pub fn girth(&self, job: Job, y: f64) -> (f64, f64) {
        match job {
            Job::Head => (self.head, self.head),
            Job::Trunk if y > 1.3 => (self.chest(), self.stout),
            Job::Trunk => (0.5 * (self.stout + self.chest()), self.stout),
            // Feet and hands follow the height more than the girth.
            Job::Leg(_) if y < 0.11 => (0.5 + 0.5 * self.stout, self.tall),
            _ => (self.stout, self.stout),
        }
    }

    /// The inside of this body.
    pub fn fit(&self, plan: &Plan) -> Plan {
        let mut p = plan.clone();
        for part in &mut p.parts {
            (part.joint, part.end) = (self.place(part.job, part.joint), self.place(part.job, part.end));
        }
        for o in &mut p.organs {
            let job = plan.parts[o.part].job;
            (o.a, o.b) = (self.place(job, o.a), self.place(job, o.b));
            o.radius *= if job == Job::Head { self.head } else { (self.tall + self.stout) * 0.5 };
        }
        p.blood *= self.tall * self.stout * self.stout;
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Soldiers differ as much in height and shoulders as measured ones do.
    #[test]
    fn people_are_as_different_as_measured() {
        let mut luck = Chance::new(3);
        let all: Vec<(f64, Stature)> = (0..2000).map(|_| { let w = USUAL * (1.0 + 0.11 * luck.bell().clamp(-2.0, 2.0)); (w, Stature::of(w, &mut luck)) }).collect();
        let mean = |f: &dyn Fn(&(f64, Stature)) -> f64| all.iter().map(f).sum::<f64>() / all.len() as f64;
        let high = mean(&|s| s.1.high(1.78));
        let wide = (mean(&|s| (s.1.high(1.78) - high).powi(2))).sqrt();
        assert!((high - 1.78).abs() < 0.01 && (0.05..0.08).contains(&wide), "{high} {wide}");
        let broad = mean(&|s| (2.0 * s.1.shoulders).powi(2)).sqrt();
        assert!((0.012..0.026).contains(&broad), "{broad}");
        let tall = |heavy: bool| { let v: Vec<f64> = all.iter().filter(|s| (s.0 > USUAL) == heavy).map(|s| s.1.high(1.78)).collect(); v.iter().sum::<f64>() / v.len() as f64 };
        assert!(tall(true) > tall(false) + 0.03);
    }

    /// A tall person's joints still fit together, and a heavy person has more blood.
    #[test]
    fn a_body_stays_whole() {
        let plan = Plan::load(include_str!("../../../content/body.txt")).unwrap();
        for s in [Stature { tall: 1.08, stout: 1.2, shoulders: 0.02, head: 1.03 }, Stature { tall: 0.92, stout: 0.85, shoulders: -0.02, head: 0.97 }, Stature::default()] {
            let p = s.fit(&plan);
            for (i, a) in p.parts.iter().enumerate().filter(|(i, _)| [5, 6, 9, 10, 11, 12].contains(i)) {
                assert!((p.parts[a.parent.unwrap()].end - a.joint).length() < 1e-9, "{i}");
            }
            assert!((p.blood > plan.blood) == (s.stout > 1.0), "{}", p.blood);
        }
        assert_eq!(Stature::default().fit(&plan).parts[6].end, plan.parts[6].end);
    }
}
