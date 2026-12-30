//! Sensors that can be wrong. Each measures a few values. Heat, blasts and
//! holes damage it, and then it goes silent, sticks at an old value, or drifts
//! off. Only a silent one can be recognised; the others look perfectly fine.
//! Whoever reads them has to compare. For ships, power stations, cars, alarms.

use crate::chance::Chance;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    None,
    /// No signal at all.
    Silent,
    /// Keeps showing what it last measured.
    Stuck,
    /// Each value gets this many times bigger or smaller per second.
    Drifts(f64),
}

/// `N` values that belong together, such as the pressure and heat of a room.
#[derive(Clone, Debug)]
pub struct Sensor<const N: usize> {
    pub shown: [f64; N],
    pub fault: Fault,
    /// How far it has drifted off.
    off: f64,
    chance: Chance,
}

impl<const N: usize> Sensor<N> {
    pub fn new(seed: u64) -> Sensor<N> {
        Sensor { shown: [0.0; N], fault: Fault::None, off: 1.0, chance: Chance::new(seed.wrapping_mul(97) + 3) }
    }

    /// Something hit it: `hard` from 0 (nothing) to 1 (always breaks).
    pub fn harm(&mut self, hard: f64) {
        if self.fault != Fault::None || self.chance.next() >= hard {
            return;
        }
        self.fault = match self.chance.next() {
            x if x < 0.4 => Fault::Silent,
            x if x < 0.75 => Fault::Stuck,
            x => Fault::Drifts(if x < 0.875 { 0.8 } else { 1.25 }),
        };
    }

    /// Measures, some seconds after the last time. Without a line to it the
    /// screen keeps the last value.
    pub fn measure(&mut self, truth: [f64; N], line: bool, seconds: f64) {
        match self.fault {
            _ if !line => {}
            Fault::Silent | Fault::Stuck => {}
            Fault::None => self.shown = truth,
            Fault::Drifts(by) => {
                self.off = (self.off * (1.0 + (by - 1.0) * seconds)).clamp(0.2, 3.0);
                self.shown = truth.map(|v| v * self.off);
            }
        }
    }

    pub fn silent(&self) -> bool {
        self.fault == Fault::Silent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A good sensor shows the truth. Broken ones go silent, stick or drift off,
    /// each kind happens, and the same blow always gives the same fault.
    #[test]
    fn broken_sensors_lie() {
        let mut seen = [0; 3];
        for seed in 0..200 {
            let mut s: Sensor<1> = Sensor::new(seed);
            s.measure([5.0], true, 0.1);
            s.harm(0.0);
            assert_eq!((s.shown, s.fault), ([5.0], Fault::None));
            let mut again = s.clone();
            s.harm(1.0);
            again.harm(1.0);
            assert_eq!(s.fault, again.fault);
            (0..20).for_each(|_| s.measure([10.0], true, 0.1));
            match s.fault {
                Fault::Silent => seen[0] += 1,
                Fault::Stuck => { seen[1] += 1; assert_eq!(s.shown, [5.0]) }
                Fault::Drifts(_) => { seen[2] += 1; assert!((s.shown[0] - 10.0).abs() > 2.0) }
                Fault::None => panic!("not broken"),
            }
        }
        assert!(seen.iter().all(|n| *n > 30), "{seen:?}");
    }
}
