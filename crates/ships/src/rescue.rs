//! The game "save the ship": the player is the ship's computer. There is no
//! limit on orders, but each takes the computer a moment and doors take time to
//! move. Orders reach a room only while a cable ties it to a working computer. What they do follows from the same rules as everything.

use crate::{Vessel, World};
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
    /// Sends the medics to the wounded in a room, or calls them off.
    Medics(u32),
    /// Sends those who put out fires, close holes and mend cables and pipes, or lets them go where they like.
    Repairs(u32),
    /// Pumps water and fuel off the floor of a room.
    Pump(u32),
    /// Takes the current from a room, or gives it back. The switch is elsewhere, so it works where the room itself does not obey.
    Power(u32),
    /// Stops the reactor, or starts it again.
    Reactor,
}

/// An order together with what it should become: true is shut for doors and
/// bulkheads and the fuel valve, off for the reactor and the current in a room, open for hatches and for a single door, stopped for the ventilation, on for the rest.
pub type Wish = (Order, bool);

#[derive(Clone, Debug)]
pub struct Rescue {
    pub ship: usize,
    /// Orders that the computer is still working on.
    pub waiting: Queue<Wish>,
    /// What people have asked by radio, and whether to listen at all.
    pub calls: Vec<Call>,
    pub listens: bool,
    /// Seconds that it lasts, when the usual times do not count.
    pub lasts: Option<f64>,
    looked: f64,
    /// Whether the three laws bind the computer, what they did, and the calls it has thought about.
    pub laws: bool,
    pub notes: Vec<crate::lawful::Note>,
    pub(crate) weighed: Vec<u32>,
}

/// How it ended. `score` counts to 100: people 60, air 20, engine 20.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub people: usize,
    pub with_air: usize,
    /// Left in a pod.
    pub escaped: usize,
    pub lost: usize,
    /// Wounded people who are alive, and those of them who will not pull through. These do not count as having air.
    pub wounded: usize,
    pub dying: usize,
    pub air: f64,
    pub engine: bool,
    pub score: f64,
}

impl Rescue {
    pub fn new(ship: usize) -> Rescue {
        Rescue { ship, waiting: Queue::default(), calls: vec![], listens: true, lasts: None, looked: 0.0, laws: false, notes: vec![], weighed: vec![] }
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
        if let Some(lasts) = self.lasts {
            return lasts;
        }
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
            // This reaches the teams, wherever they are, not the room.
            Order::Repairs(r) => s.obeys.contains(&true) && !s.kinds[r as usize].is_tank() && (s.mending[r as usize] || s.broken(r)),
            Order::Pump(r) => ok(r) && (s.pumping[r as usize] || s.puddle(r) > 5.0),
            Order::Power(r) => s.obeys.contains(&true) && !s.kinds.get(r as usize).is_none_or(|k| k.is_tank()) && s.reactor_on,
            Order::Reactor => s.obeys.contains(&true) && (s.reactor_on || s.restarts()),
            Order::Medics(r) => s.obeys.contains(&true) && !s.kinds[r as usize].is_tank() && (s.tending[r as usize] || s.wounded(r) != [0, 0]),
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
            Order::Medics(r) => s.tending.get(r as usize) == Some(&true),
            Order::Pump(r) => s.pumping.get(r as usize) == Some(&true),
            Order::Power(r) => s.unplugged.get(r as usize) == Some(&true),
            Order::Reactor => !s.reactor_on,
            Order::Repairs(r) => s.mending.get(r as usize) == Some(&true),
        };
        let coming = self.waiting.iter().filter(|w| w.0 == order).last().map(|w| w.1);
        (order, !coming.unwrap_or(now))
    }

    /// Gives an order to the computer. False if it cannot be done.
    pub fn order(&mut self, world: &World, order: Order) -> bool {
        self.obey(world, self.wish(world, order))
    }

    pub fn obey(&mut self, world: &World, wish: Wish) -> bool {
        if !self.can(world, wish.0) {
            return false;
        }
        let stops = self.stops(world, wish);
        if let Some((law, people)) = stops {
            self.notes.push(crate::lawful::Note { law, wish, stopped: true, people });
        }
        let can = stops.is_none();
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
            Order::Medics(r) => s.send(true, r, on),
            Order::Pump(r) => s.pumping[r as usize] = on,
            Order::Power(r) => s.unplug(r, on),
            Order::Reactor => s.run_reactor(!on),
            Order::Repairs(r) => s.send(false, r, on),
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
    pub(crate) fn braces(&self, world: &World) -> Option<(u32, Option<u32>)> {
        let s = &world.ships[self.ship];
        for (_, danger, pass) in s.outlook() {
            if pass.parts == 0 || pass.when > BRACES || danger.radius < 2.0 {
                continue;
            }
            let square = (pass.along * 0.5 + 0.5) * s.built.length / 2.0;
            let after = s.walls.iter().position(|w| *w as f64 > square).unwrap_or(s.walls.len());
            for n in [after.checked_sub(1), Some(after)].into_iter().flatten().filter(|n| *n < s.walls.len()) {
                if !s.parted(n) && self.can(world, Order::Bulkhead(n as u32)) {
                    let hit = (0..s.kinds.len()).filter(|r| !s.kinds[*r].is_tank()).min_by(|a, b| {
                        let off = |r: usize| s.sections[r].abs_diff(after);
                        off(*a).cmp(&off(*b)).then(s.known(*b)[3].total_cmp(&s.known(*a)[3]))
                    });
                    return Some((n as u32, hit.map(|r| r as u32)));
                }
            }
        }
        None
    }

    pub fn outcome(&self, world: &World) -> Outcome {
        world.ships[self.ship].outcome()
    }
}

impl Vessel {
    /// How it ends if the danger stops now, with the wounded who will not pull through.
    pub fn outcome(&self) -> Outcome {
        self.count(self.dying())
    }

    /// The same without a look at what comes afterwards, which takes a while.
    pub fn standing(&self) -> Outcome {
        self.count(vec![false; self.crew.len()])
    }

    fn count(&self, dooms: Vec<bool>) -> Outcome {
        let people = self.crew.len();
        let alive = |away: bool| self.crew.iter().zip(&dooms).filter(|(b, dies)| !**dies && if away { b.state == State::Away } else {
            b.state == State::Well || (b.state == State::Fainted && b.wound.fainted() && self.rooms.rooms.get(self.things[b.thing as usize].room as usize).is_some_and(|r| r.breathable()))
        }).count();
        let (with_air, escaped) = (alive(false), alive(true));
        let wounded = self.crew.iter().filter(|b| !b.lost() && b.wound.serious()).count();
        let dying = dooms.iter().filter(|d| **d).count();
        let lost = self.crew.iter().filter(|b| b.lost()).count();
        let (air, engine) = (self.air(), self.engine_runs);
        let score = 60.0 * (with_air + escaped) as f64 / people.max(1) as f64 + 20.0 * air + if engine { 20.0 } else { 0.0 };
        Outcome { people, with_air, escaped, lost, wounded, dying, air, engine, score }
    }
}

/// How the same crash ends when the built-in computer gives the orders.
pub fn with_computer(world: World, ship: usize) -> Outcome {
    computer(world, ship, false)
}

/// The same computer under the three laws of Asimov, which also make it listen to everybody.
pub fn with_laws(world: World, ship: usize) -> Outcome {
    computer(world, ship, true)
}

fn computer(mut world: World, ship: usize, laws: bool) -> Outcome {
    let mut game = Rescue::new(ship);
    (game.listens, game.laws) = (laws, laws);
    while game.left(&world) > 0.0 {
        world.step();
        game.step(&mut world);
        if let Some(wish) = game.must(&world) {
            game.obey(&world, wish);
        }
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
