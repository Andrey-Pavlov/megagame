//! The ship's computer under the three laws (`mechanics::laws`). It believes the same sensors and
//! cameras as the player. It stops every order that harms somebody at once, and does by itself
//! what people ask over the radio. Nobody wrote down which order is good: the laws get in the way
//! where they do because of what happens on the ship.

use crate::rescue::{Order, Rescue, Wish};
use crate::{Vessel, World};
use mechanics::compartments::OUTSIDE;
use mechanics::laws::{self, Deed, Law};

/// Something that a law did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub law: Law,
    pub wish: Wish,
    /// It stopped the order, or else it made the computer give it.
    pub stopped: bool,
    /// People it thought of.
    pub people: u32,
}

/// Seconds that somebody who asks for something waits until the computer has to obey.
const PATIENCE: f64 = 2.0;

impl Vessel {
    /// People who would be harmed at once by this, as far as the computer knows.
    fn harms(&self, (order, on): Wish) -> u32 {
        let all: Vec<[f64; 5]> = (0..self.kinds.len()).map(|r| self.known(r)).collect();
        let people = |r: u32| (all[r as usize][3] + all[r as usize][4]).round() as u32;
        let holed = |r: u32| self.rooms.openings.iter().any(|o| o.b == OUTSIDE && o.a == r && o.area > 0.05);
        let bad = |r: u32| !self.kinds[r as usize].is_tank() && (all[r as usize][0] < 0.75 || all[r as usize][2] > 0.5 || holed(r));
        let rooms = || (0..self.kinds.len() as u32).filter(|r| !self.kinds[*r as usize].is_tank());
        // Shut between good and bad: who stays with the trouble. Open: who gets it.
        let between = |a: &[u32], b: &[u32], shut: bool| -> u32 {
            let side = |s: &[u32], is: bool| s.iter().filter(|r| bad(**r) == is).map(|r| people(*r)).sum::<u32>();
            match (a.iter().any(|r| bad(*r)), b.iter().any(|r| bad(*r))) {
                (true, false) => if shut { side(a, true) } else { side(b, false) },
                (false, true) => if shut { side(b, true) } else { side(a, false) },
                _ => 0,
            }
        };
        match order {
            Order::Doors(r) => {
                let next: Vec<u32> = self.doors_of(r).map(|d| d.1).filter(|q| !bad(*q)).collect();
                if !bad(r) { 0 } else if on { people(r) } else { next.iter().map(|q| people(*q)).sum() }
            }
            Order::Door(d) => {
                let Some(door) = self.built.doors.get(d as usize) else { return 0 };
                between(&[door.a], &[door.b], !on)
            }
            Order::Bulkhead(n) => {
                let part = |n: usize| rooms().filter(|r| self.sections[*r as usize] == n).collect::<Vec<_>>();
                between(&part(n as usize), &part(n as usize + 1), on)
            }
            Order::Hatch(r) if on => people(r),
            Order::Air(r) if on && all[r as usize][2] > 0.5 => people(r),
            Order::Air(r) if !on => all[r as usize][4].round() as u32,
            Order::FuelValve if on && self.needs_engine() => rooms().map(people).sum(),
            Order::Hold(r) if on && bad(r) => self.pods.iter().filter(|p| p.room == r && p.free()).map(|p| p.aboard.len() as u32).sum(),
            _ => 0,
        }
    }

    fn deed(&self, wish: Wish, asked: bool) -> Deed {
        // Water in a room full of computers.
        let risky = matches!(wish, (Order::Water(r), true) if self.computers.iter().any(|c| c.room == r && c.works));
        Deed { harms: self.harms(wish), asked, risky }
    }
}

impl Rescue {
    /// The law that forbids this now, and the people it would harm.
    pub fn stops(&self, world: &World, wish: Wish) -> Option<(Law, u32)> {
        if !self.laws {
            return None;
        }
        let asked = self.calls.iter().any(|c| c.open && c.answers.contains(&wish));
        let deed = world.ships[self.ship].deed(wish, asked);
        laws::forbids(&deed).map(|l| (l, deed.harms))
    }

    /// What the computer has to do now because somebody has asked for it and waited long enough.
    /// The caller gives the order. Every call is looked at once.
    pub fn must(&mut self, world: &World) -> Option<Wish> {
        if !self.laws || self.left(world) <= 0.0 {
            return None;
        }
        let at = self.calls.iter().position(|c| c.open && !c.answered && world.time() - c.since > PATIENCE && !self.weighed.contains(&c.id))?;
        let c = &self.calls[at];
        self.weighed.push(c.id);
        // What is so already, or cannot be done, is no answer.
        let can: Vec<Wish> = c.answers.iter().copied().filter(|w| self.can(world, w.0) && self.wish(world, w.0) == *w).collect();
        let deeds: Vec<Deed> = can.iter().map(|w| world.ships[self.ship].deed(*w, true)).collect();
        match laws::must(&deeds) {
            Some(n) => {
                self.notes.push(Note { law: Law::Obey, wish: can[n], stopped: false, people: c.says });
                Some(can[n])
            }
            None => {
                if let (Some(w), Some(d)) = (can.first(), deeds.first()) {
                    self.notes.push(Note { law: Law::Harm, wish: *w, stopped: true, people: d.harms });
                }
                None
            }
        }
    }
}
