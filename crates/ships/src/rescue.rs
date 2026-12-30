//! The game "save the ship": the player is the ship's computer. A few orders,
//! that come back slowly, go to single rooms. Orders reach a room only while
//! its cable is whole. What they do follows from the same rules as everything.

use crate::{Vessel, World};
use mechanics::compartments::{NORMAL, OUTSIDE};
use mechanics::crew::State;

/// Orders at the start, most that can be saved up, and seconds for a new one.
const FIRST: f64 = 4.0;
const MOST: f64 = 5.0;
const RETURNS: f64 = 0.6;
/// Seconds after the first touch that the game lasts.
pub const LASTS: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Shuts all doors through one bulkhead, or opens them again.
    Bulkhead(u32),
    /// Shuts all doors of a room, or opens them again.
    Doors(u32),
    /// Opens a hatch to space, or shuts it again.
    Hatch(u32),
    FuelValve,
}

#[derive(Clone, Copy, Debug)]
pub struct Rescue {
    pub ship: usize,
    pub orders: f64,
}

/// How it ended. `score` counts to 100: people 60, air 20, engine 20.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub people: usize,
    pub with_air: usize,
    pub lost: usize,
    pub air: f64,
    pub engine: bool,
    pub score: f64,
}

impl Rescue {
    pub fn new(ship: usize) -> Rescue {
        Rescue { ship, orders: FIRST }
    }

    /// Call after every step of the world.
    pub fn step(&mut self, world: &World) {
        if !world.cruising {
            self.orders = (self.orders + world.dt / RETURNS).min(MOST);
        }
    }

    pub fn left(&self, world: &World) -> f64 {
        if world.cruising { LASTS } else { (LASTS - (world.time() - world.first_hit)).max(0.0) }
    }

    pub fn can(&self, world: &World, order: Order) -> bool {
        let s = &world.ships[self.ship];
        let ok = |r: u32| s.powered.get(r as usize) == Some(&true);
        self.orders >= 1.0 && self.left(world) > 0.0 && match order {
            // Power on one side is enough.
            Order::Bulkhead(n) => s.through(n as usize).next().is_some()
                && (0..s.kinds.len()).any(|r| s.powered[r] && s.sections[r].abs_diff(n as usize) <= 1 && s.sections[r] >= n as usize),
            Order::Doors(r) => ok(r) && s.doors_of(r).next().is_some(),
            Order::Hatch(r) => ok(r) && s.hatch_of(r).is_some(),
            Order::FuelValve => s.rooms_of("fuel").any(ok),
        }
    }

    /// Carries out an order if it can. False if nothing happened.
    pub fn order(&mut self, world: &mut World, order: Order) -> bool {
        if !self.can(world, order) {
            return false;
        }
        self.orders -= 1.0;
        let s = &mut world.ships[self.ship];
        match order {
            Order::Bulkhead(n) => s.part(n as usize, !s.parted(n as usize)),
            Order::Doors(r) => s.seal(r, !s.sealed(r)),
            Order::Hatch(r) => s.hatches[r as usize] = !s.hatches[r as usize],
            Order::FuelValve => s.valves_shut = !s.valves_shut,
        }
        true
    }

    pub fn outcome(&self, world: &World) -> Outcome {
        world.ships[self.ship].outcome()
    }

    /// What a careful computer would do now: cut off rooms that leak, starve
    /// fires, and shut the valve of a leaking pipe.
    pub fn advice(&self, world: &World) -> Option<Order> {
        let s = &world.ships[self.ship];
        if s.fuel_leaks() && !s.valves_shut && self.can(world, Order::FuelValve) {
            return Some(Order::FuelValve);
        }
        let mut best: Option<(f64, Order)> = None;
        let holes = |r: usize| -> f64 { s.rooms.openings.iter().filter(|o| o.b == OUTSIDE && o.a as usize == r).map(|o| o.area).sum() };
        // Bulkheads between a part that leaks or burns and a part that does not.
        let last = s.sections.iter().copied().max().unwrap_or(0);
        let part = |n: usize| {
            let rooms = (0..s.kinds.len()).filter(move |r| s.sections[*r] == n && !s.kinds[*r].is_tank());
            rooms.fold((false, 0.0), |(bad, air), r| (bad || holes(r) > 0.05 || s.rooms.rooms[r].burning, air + s.rooms.rooms[r].pressure() / NORMAL * s.rooms.rooms[r].built))
        };
        let parts: Vec<(bool, f64)> = (0..=last).map(part).collect();
        for n in 0..last {
            if parts[n].0 == parts[n + 1].0 || s.parted(n) {
                continue;
            }
            let behind: f64 = if parts[n].0 { parts[n + 1..].iter().take_while(|p| !p.0).map(|p| p.1).sum() } else { parts[..=n].iter().rev().take_while(|p| !p.0).map(|p| p.1).sum() };
            if behind * 10.0 > best.map_or(1000.0, |b| b.0) && self.can(world, Order::Bulkhead(n as u32)) {
                best = Some((behind * 10.0, Order::Bulkhead(n as u32)));
            }
        }
        for r in 0..s.kinds.len() as u32 {
            let room = &s.rooms.rooms[r as usize];
            if s.kinds[r as usize].is_tank() {
                continue;
            }
            let hole = holes(r as usize);
            let next: f64 = s.doors_of(r).filter(|(_, n)| !s.sealed(*n)).map(|(_, n)| s.rooms.rooms[n as usize].built.min(400.0)).sum();
            let crew = s.crew.iter().filter(|b| !b.lost() && s.things[b.thing as usize].room == r).count() as f64;
            let bad = if hole > 0.05 { 1.0 } else if room.burning { 0.8 } else { 0.0 };
            let options = [
                (bad * next * (1.0 - 0.08 * crew).max(0.1), Order::Doors(r), !s.sealed(r)),
                (if room.burning && room.pressure() > 1.3 * NORMAL && crew < 2.0 { 900.0 } else { 0.0 }, Order::Hatch(r), !s.hatches[r as usize]),
            ];
            for (worth, order, new) in options {
                if new && worth > best.map_or(1.0, |b| b.0) && self.can(world, order) {
                    best = Some((worth, order));
                }
            }
        }
        best.map(|b| b.1)
    }
}

impl Vessel {
    pub fn outcome(&self) -> Outcome {
        let people = self.crew.len();
        let with_air = self.crew.iter().filter(|b| b.state == State::Well).count();
        let lost = self.crew.iter().filter(|b| b.lost()).count();
        let (air, engine) = (self.air(), self.engine_runs);
        let score = 60.0 * with_air as f64 / people.max(1) as f64 + 20.0 * air + if engine { 20.0 } else { 0.0 };
        Outcome { people, with_air, lost, air, engine, score }
    }
}

/// How the same crash ends when nobody does anything.
pub fn without_help(mut world: World, ship: usize) -> Outcome {
    while world.cruising || world.time() < world.first_hit + LASTS {
        world.step();
    }
    world.ships[ship].outcome()
}
