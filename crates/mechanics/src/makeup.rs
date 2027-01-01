//! What a body is made of: no two people are equally strong, heavy or enduring. Strong
//! bodies are mostly heavier, and heavy ones mostly tire sooner.

use crate::chance::Chance;

/// The body of the average trained adult (kg).
pub const USUAL: f64 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Makeup {
    /// Muscle force against the average, and the same for how long it lasts.
    pub strong: f64,
    pub lasting: f64,
    pub weight: f64,
}

impl Default for Makeup {
    fn default() -> Makeup {
        Makeup { strong: 1.0, lasting: 1.0, weight: USUAL }
    }
}

impl Makeup {
    /// Somebody from a group that is this strong and enduring on average.
    pub fn of(strong: f64, lasting: f64, luck: &mut Chance) -> Makeup {
        let build = luck.bell().clamp(-2.0, 2.0);
        let (a, b) = (luck.bell().clamp(-2.0, 2.0), luck.bell().clamp(-2.0, 2.0));
        Makeup {
            strong: strong * (1.0 + 0.08 * build + 0.05 * a),
            lasting: (lasting * (1.0 - 0.07 * build + 0.13 * b)).max(0.3),
            weight: USUAL * (1.0 + 0.11 * build),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// People differ, the average stays, and strong people are mostly the heavy ones.
    #[test]
    fn people_differ() {
        let mut luck = Chance::new(5);
        let all: Vec<Makeup> = (0..400).map(|_| Makeup::of(1.0, 1.0, &mut luck)).collect();
        let mean = |f: fn(&Makeup) -> f64| all.iter().map(f).sum::<f64>() / 400.0;
        assert!((mean(|m| m.strong) - 1.0).abs() < 0.02 && (mean(|m| m.lasting) - 1.0).abs() < 0.03 && (mean(|m| m.weight) - 80.0).abs() < 2.0);
        let heavy = |m: &&Makeup| m.weight > 86.0;
        let strength = |v: Vec<&Makeup>| v.iter().map(|m| m.strong).sum::<f64>() / v.len() as f64;
        assert!(strength(all.iter().filter(heavy).collect()) > strength(all.iter().filter(|m| m.weight < 74.0).collect()) + 0.1);
    }
}
