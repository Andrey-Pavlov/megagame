//! Command and control: computers that need racks, a room that is fit for them
//! and electricity; doors and valves that take time to move; and orders that
//! wait their turn. Works for ships, factories, smart houses and bases.
//! The cables between them are a `network`.

use std::collections::VecDeque;

/// A computer room with a battery.
#[derive(Clone, Debug)]
pub struct Computer {
    pub room: u32,
    /// Numbers of the solid objects that are its racks. One whole rack is enough.
    pub racks: Vec<u32>,
    /// Seconds that the battery lasts without other power.
    pub battery: f64,
    pub works: bool,
}

impl Computer {
    /// Some seconds go by. `fit`: the room is not crushed or on fire. True when
    /// it has just stopped; it does not come back after that.
    pub fn step(&mut self, fit: bool, power: bool, seconds: f64) -> bool {
        if !power {
            self.battery = (self.battery - seconds).max(0.0);
        }
        let before = self.works;
        self.works &= fit && !self.racks.is_empty() && (power || self.battery > 0.0);
        before && !self.works
    }
}

/// Something with a motor: a door, hatch or valve. 1 is open, 0 is shut.
/// Without electricity it stays where it is.
pub fn turn(open: &mut f64, wanted_open: bool, power: bool, takes: f64, seconds: f64) {
    if power {
        let step = seconds / takes.max(1e-9);
        *open = if wanted_open { (*open + step).min(1.0) } else { (*open - step).max(0.0) };
    }
}

/// Orders in the order they were given. Each takes the computer a moment.
#[derive(Clone, Debug)]
pub struct Queue<T> {
    waiting: VecDeque<(f64, T)>,
    free: f64,
}

impl<T> Default for Queue<T> {
    fn default() -> Queue<T> {
        Queue { waiting: VecDeque::new(), free: 0.0 }
    }
}

impl<T> Queue<T> {
    pub fn give(&mut self, now: f64, order: T, takes: f64) {
        self.free = self.free.max(now) + takes;
        self.waiting.push_back((self.free, order));
    }

    /// The next order that is worked out by now.
    pub fn next(&mut self, now: f64) -> Option<T> {
        if self.waiting.front()?.0 > now { None } else { self.waiting.pop_front().map(|w| w.1) }
    }

    /// What still waits, the next one first.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.waiting.iter().map(|w| &w.1)
    }

    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer lives on its battery when the power fails, and then stops for good.
    #[test]
    fn a_battery_lasts_a_while() {
        let mut c = Computer { room: 0, racks: vec![3], battery: 2.0, works: true };
        assert!(!c.step(true, true, 100.0) && !c.step(true, false, 1.5) && c.works);
        assert!(c.step(true, false, 1.0) && !c.works);
        c.step(true, true, 1.0);
        assert!(!c.works);
    }

    /// Orders are carried out one after another, and a door without power stays half open.
    #[test]
    fn orders_wait_and_doors_need_power() {
        let mut q = Queue::default();
        (0..3).for_each(|n| q.give(1.0, n, 0.1));
        assert_eq!((q.next(1.05), q.next(1.15), q.next(1.15), q.len()), (None, Some(0), None, 2));
        let mut open = 1.0;
        turn(&mut open, false, true, 2.0, 1.0);
        turn(&mut open, false, false, 2.0, 5.0);
        assert_eq!(open, 0.5);
        turn(&mut open, false, true, 2.0, 5.0);
        assert_eq!(open, 0.0);
    }
}
