//! The game "save the ship": the player is the ship's computer. There is no
//! limit on orders, but each takes the computer a moment and doors take time to
//! move. Orders reach a room only while a cable ties it to a working computer. What they do follows from the same rules as everything.

use crate::{Vessel, World};
use mechanics::compartments::OUTSIDE;
use mechanics::control::Queue;
use mechanics::crew::State;
pub use crate::calls::{Ask, Call};
use crate::calls::LOOKS;

/// Seconds after the first touch that the game lasts.
pub const LASTS: f64 = 20.0;
/// When the attack goes on and a captain tries to dodge it.
pub const UNDER_FIRE: f64 = 28.0;
/// And when the alarm is on, because people need time to walk.
pub const EVACUATION: f64 = 45.0;

/// The computer shuts bulkheads this many seconds before something big hits.
const BRACES: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Shuts all doors through one bulkhead, or opens them again.
    Bulkhead(u32),
    /// Shuts all doors of a room, or opens them again.
    Doors(u32),
    /// Opens a hatch to space, or shuts it again.
    Hatch(u32),
    FuelValve,
    /// Sounds the alarm: everybody to the escape pods.
    Abandon,
    /// Opens one door, or shuts it again.
    Door(u32),
    /// The pods of a bay wait until they are full, or go as they like.
    Hold(u32),
    /// Lets gas from the oxygen stores into a room, or stops it.
    Air(u32),
    /// Sprinklers in a room.
    Water(u32),
    /// Stops the ventilation of the whole ship, or starts it again.
    Fans,
}

/// An order together with what it should become: true is shut for doors and
/// bulkheads and the fuel valve, open for hatches and for a single door, stopped for the ventilation, on for the rest.
pub type Wish = (Order, bool);

#[derive(Clone, Debug)]
pub struct Rescue {
    pub ship: usize,
    /// Orders that the computer is still working on.
    pub waiting: Queue<Wish>,
    /// What people have asked by radio, and whether to listen at all.
    pub calls: Vec<Call>,
    pub listens: bool,
    looked: f64,
}

/// How it ended. `score` counts to 100: people 60, air 20, engine 20.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub people: usize,
    pub with_air: usize,
    /// Left in a pod.
    pub escaped: usize,
    pub lost: usize,
    pub air: f64,
    pub engine: bool,
    pub score: f64,
}

impl Rescue {
    pub fn new(ship: usize) -> Rescue {
        Rescue { ship, waiting: Queue::default(), calls: vec![], listens: true, looked: 0.0 }
    }

    /// Call after every step of the world. Gives the numbers of new radio calls.
    pub fn step(&mut self, world: &mut World) -> Vec<u32> {
        while let Some(order) = self.waiting.next(world.time()) {
            self.carry_out(world, order);
        }
        if self.listens && !world.cruising && world.time() - self.looked > LOOKS {
            self.looked = world.time();
            return self.listen(world);
        }
        vec![]
    }

    /// Seconds after the hit at which the game ends.
    pub fn length(&self, world: &World) -> f64 {
        let s = &world.ships[self.ship];
        if s.alarm { EVACUATION } else if s.bridge.as_ref().is_some_and(|b| b.more) { UNDER_FIRE } else { LASTS }
    }

    pub fn left(&self, world: &World) -> f64 {
        let lasts = self.length(world);
        if world.missed {
            return 0.0;
        }
        if world.cruising { lasts } else { (lasts - (world.time() - world.first_hit)).max(0.0) }
    }

    pub fn can(&self, world: &World, order: Order) -> bool {
        let s = &world.ships[self.ship];
        let ok = |r: u32| s.obeys.get(r as usize) == Some(&true);
        self.left(world) > 0.0 && match order {
            // Power on one side is enough.
            Order::Bulkhead(n) => s.through(n as usize).next().is_some()
                && (0..s.kinds.len()).any(|r| s.obeys[r] && s.sections[r].abs_diff(n as usize) <= 1 && s.sections[r] >= n as usize),
            Order::Doors(r) => ok(r) && s.doors_of(r).next().is_some(),
            Order::Hatch(r) => ok(r) && s.hatch_of(r).is_some(),
            Order::FuelValve => s.rooms_of("fuel").any(ok),
            Order::Abandon => !s.alarm && s.obeys.contains(&true),
            Order::Door(d) => s.built.doors.get(d as usize).is_some_and(|b| s.built.shell.plates[b.plate as usize].alive && (ok(b.a) || ok(b.b))),
            Order::Water(r) => ok(r) && !s.kinds[r as usize].is_tank(),
            Order::Fans => s.obeys.contains(&true),
            Order::Hold(r) => ok(r) && s.kinds[r as usize].kind == "pods",
            Order::Air(r) => ok(r) && !s.kinds[r as usize].is_tank() && (s.airing[r as usize] || s.store().is_some()),
        }
    }

    /// The same order again undoes it: what this order would mean now.
    pub fn wish(&self, world: &World, order: Order) -> Wish {
        let s = &world.ships[self.ship];
        let now = match order {
            Order::Bulkhead(n) => s.parted(n as usize),
            Order::Doors(r) => s.sealed(r),
            Order::Hatch(r) => s.hatches.get(r as usize) == Some(&true),
            Order::FuelValve => s.valves_shut,
            Order::Abandon => s.alarm,
            Order::Door(d) => (d as usize) < s.built.doors.len() && !s.shut_now(d as usize),
            Order::Hold(r) => s.holding.get(r as usize) == Some(&true),
            Order::Air(r) => s.airing.get(r as usize) == Some(&true),
            Order::Water(r) => s.sprinklers.get(r as usize) == Some(&true),
            Order::Fans => !s.fans,
        };
        let coming = self.waiting.iter().filter(|w| w.0 == order).last().map(|w| w.1);
        (order, !coming.unwrap_or(now))
    }

    /// Gives an order to the computer. False if it cannot be done.
    pub fn order(&mut self, world: &World, order: Order) -> bool {
        self.obey(world, self.wish(world, order))
    }

    pub fn obey(&mut self, world: &World, wish: Wish) -> bool {
        let can = self.can(world, wish.0);
        if can {
            self.waiting.give(world.time(), wish, world.ships[self.ship].thinks());
            for c in self.calls.iter_mut().filter(|c| c.open && c.answers.contains(&wish)) {
                c.answered = true;
            }
        }
        can
    }

    fn carry_out(&mut self, world: &mut World, (order, on): Wish) {
        // The cable may have been cut while the computer was thinking.
        if !self.can(world, order) {
            return;
        }
        let s = &mut world.ships[self.ship];
        match order {
            Order::Bulkhead(n) => s.part(n as usize, on),
            Order::Doors(r) => s.seal(r, on),
            Order::Hatch(r) => s.hatches[r as usize] = on,
            Order::FuelValve => s.valves_shut = on,
            Order::Abandon => s.sound_alarm(),
            Order::Door(d) => s.set_door(d as usize, !on),
            Order::Hold(r) => s.holding[r as usize] = on,
            Order::Air(r) => s.airing[r as usize] = on,
            Order::Water(r) => s.sprinklers[r as usize] = on,
            Order::Fans => s.fans = !on,
        }
    }

    /// The built-in computer looks ten times per second and gives one order.
    pub fn advise(&mut self, world: &mut World) {
        if self.looks(world) {
            if let Some(order) = self.advice(world) {
                self.order(world, order);
            }
        }
    }

    /// Whether the built-in computer looks at this step. Before the hit there is
    /// only something to do when somebody at the helm sees it coming.
    pub fn looks(&self, world: &World) -> bool {
        world.steps % 100 == 0 && (!world.cruising || world.ships[self.ship].bridge.is_some())
    }

    /// A bulkhead next to the place where something big is going to hit soon.
    fn braces(&self, world: &World) -> Option<u32> {
        let s = &world.ships[self.ship];
        for (_, danger, pass) in s.outlook() {
            if pass.parts == 0 || pass.when > BRACES || danger.radius < 2.0 {
                continue;
            }
            let square = (pass.along * 0.5 + 0.5) * s.built.length / 2.0;
            let after = s.walls.iter().position(|w| *w as f64 > square).unwrap_or(s.walls.len());
            for n in [after.checked_sub(1), Some(after)].into_iter().flatten().filter(|n| *n < s.walls.len()) {
                if !s.parted(n) && self.can(world, Order::Bulkhead(n as u32)) {
                    return Some(n as u32);
                }
            }
        }
        None
    }

    pub fn outcome(&self, world: &World) -> Outcome {
        world.ships[self.ship].outcome()
    }

    /// What a careful computer would do now: cut off rooms that leak, starve
    /// fires, and shut the valve of a leaking pipe.
    pub fn advice(&self, world: &World) -> Option<Order> {
        let s = &world.ships[self.ship];
        if !self.waiting.is_empty() {
            return None;
        }
        let since = world.time() - world.first_hit;
        if since > 1.0 && s.outcome().air < 0.6 && self.can(world, Order::Abandon) {
            return Some(Order::Abandon);
        }
        // The captain needs the engine as long as something comes.
        let needs = s.needs_engine();
        if s.valves_shut == needs && (needs || s.fuel_leaks()) && self.can(world, Order::FuelValve) {
            return Some(Order::FuelValve);
        }
        if let Some(n) = self.braces(world) {
            return Some(Order::Bulkhead(n));
        }
        if world.cruising {
            return None;
        }
        // Through the ducts one hole empties every room.
        if s.fans && self.can(world, Order::Fans) && (0..s.kinds.len()).any(|r| !s.kinds[r].is_tank() && s.rooms.openings.iter().any(|o| o.b == OUTSIDE && o.a as usize == r && o.area > 0.05)) {
            return Some(Order::Fans);
        }
        // It reads the same sensors as the player, and believes them.
        let seen = |r: usize| s.sensors[r].shown;
        let mut best: Option<(f64, Order)> = None;
        let holes = |r: usize| -> f64 { s.rooms.openings.iter().filter(|o| o.b == OUTSIDE && o.a as usize == r).map(|o| o.area).sum() };
        // Bulkheads between a part that leaks or burns and a part that does not.
        let last = s.sections.iter().copied().max().unwrap_or(0);
        let part = |n: usize| {
            let rooms = (0..s.kinds.len()).filter(move |r| s.sections[*r] == n && !s.kinds[*r].is_tank());
            rooms.fold((false, 0.0), |(bad, air), r| (bad || holes(r) > 0.05 || seen(r)[2] > 0.5, air + seen(r)[0].min(1.0) * s.rooms.rooms[r].built))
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
            if s.kinds[r as usize].is_tank() {
                continue;
            }
            let hole = holes(r as usize);
            let next: f64 = s.doors_of(r).filter(|(_, n)| !s.sealed(*n)).map(|(_, n)| s.rooms.rooms[n as usize].built.min(400.0)).sum();
            let (crew, burning) = (seen(r as usize)[3] + seen(r as usize)[4], seen(r as usize)[2] > 0.5);
            let bad = if hole > 0.05 { 1.0 } else if burning { 0.8 } else { 0.0 };
            let options = [
                (bad * next * (1.0 - 0.08 * crew).max(0.1), Order::Doors(r), !s.sealed(r)),
                (if burning && seen(r as usize)[0] > 1.3 && crew < 2.0 { 900.0 } else { 0.0 }, Order::Hatch(r), !s.hatches[r as usize]),
                (if burning { 700.0 } else { 0.0 }, Order::Water(r), !s.sprinklers[r as usize]),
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
        let escaped = self.crew.iter().filter(|b| b.state == State::Away).count();
        let lost = self.crew.iter().filter(|b| b.lost()).count();
        let (air, engine) = (self.air(), self.engine_runs);
        let score = 60.0 * (with_air + escaped) as f64 / people.max(1) as f64 + 20.0 * air + if engine { 20.0 } else { 0.0 };
        Outcome { people, with_air, escaped, lost, air, engine, score }
    }
}

/// How the same crash ends when the built-in computer gives the orders.
pub fn with_computer(mut world: World, ship: usize) -> Outcome {
    let mut game = Rescue::new(ship);
    game.listens = false;
    while game.left(&world) > 0.0 {
        world.step();
        game.step(&mut world);
        game.advise(&mut world);
    }
    game.outcome(&world)
}

/// How the same crash ends after some seconds when nobody does anything.
pub fn without_help(mut world: World, ship: usize, seconds: f64) -> Outcome {
    while !world.missed && (world.cruising || world.time() < world.first_hit + seconds) {
        world.step();
    }
    world.ships[ship].outcome()
}
