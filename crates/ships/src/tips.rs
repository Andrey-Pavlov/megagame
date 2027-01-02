//! What to do now and why: every order that the built-in computer can think of,
//! the most urgent first, and for every other room in trouble why no order
//! helps there. The words for the reasons stand in content/ships_words.txt.

use crate::rescue::{Order, Rescue};
use crate::World;
use mechanics::compartments::OUTSIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Too little air is left for everybody.
    Lost,
    /// The captain needs the engine to dodge.
    Engine,
    /// A cut fuel pipe sprays.
    FuelLeak,
    /// Something will hit here soon.
    Brace,
    /// The ducts would empty every room through one hole.
    Ducts,
    /// Good rooms hang together with a leak or fire.
    Spreads,
    /// This room leaks, or burns, into its neighbours.
    Leaks,
    Burns,
    /// Nobody is inside, so a hatch ends the fire.
    Vent,
    Sprinkle,
    /// People without air, and no hole.
    Suffocate,
    /// Somebody bleeds, and no medic is there.
    Wounded,
    /// Something that a repair crew could fix, and it has not heard of it.
    Broken,
    /// Fuel or water on the floor.
    Puddle,
    /// A cut cable still carries current, and people are near.
    Live,
    /// The reactor could run again.
    Restart,
    /// One of the three laws stops the order that would help.
    Forbidden,
    /// No order reaches this room.
    NoLine,
    /// Everything that helps has been ordered.
    Done,
    /// Nobody knows what happens there.
    Silent,
}

pub const WHYS: [&str; 20] = ["lost", "engine", "fuel_leak", "brace", "ducts", "spreads", "leaks", "burns", "vent", "sprinkle", "suffocate", "wounded", "broken", "puddle", "live", "restart", "forbidden", "no_line", "done", "silent"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip {
    /// Nothing: there is no order that helps.
    pub order: Option<Order>,
    pub why: Why,
    /// The room in trouble.
    pub room: Option<u32>,
    /// People it helps, and people it leaves with the trouble.
    pub helps: u32,
    pub risks: u32,
    worth: f64,
}

impl Rescue {
    /// A list for the player, the most urgent first.
    pub fn tips(&self, world: &World) -> Vec<Tip> {
        let s = &world.ships[self.ship];
        let mut tips: Vec<Tip> = vec![];
        if self.left(world) <= 0.0 {
            return tips;
        }
        let rooms = || (0..s.kinds.len()).filter(|r| !s.kinds[*r].is_tank());
        // It reads the same sensors and cameras as the player, and believes them.
        let all: Vec<[f64; 5]> = (0..s.kinds.len()).map(|r| s.known(r)).collect();
        let seen = |r: usize| all[r];
        let people = |r: usize| (seen(r)[3] + seen(r)[4]).round();
        let aboard: f64 = rooms().map(people).sum();
        let mut add = |order, why, room, helps: f64, risks: f64, worth| tips.push(Tip { order: Some(order), why, room, helps: helps as u32, risks: risks as u32, worth });
        let since = world.time() - world.first_hit;
        if since > 1.0 && s.air() < 0.6 {
            add(Order::Abandon, Why::Lost, None, aboard, 0.0, 1e9);
        }
        // The captain needs the engine as long as something comes.
        let needs = s.needs_engine();
        if s.valves_shut == needs && (needs || s.fuel_leaks()) {
            add(Order::FuelValve, if needs { Why::Engine } else { Why::FuelLeak }, s.rooms_of("fuel").next(), aboard, 0.0, 1e8);
        }
        if s.restarts() {
            add(Order::Reactor, Why::Restart, s.rooms_of("reactor").next(), aboard, 0.0, 1e8);
        }
        if let Some((n, room)) = self.braces(world) {
            add(Order::Bulkhead(n), Why::Brace, room, aboard, 0.0, 1e7);
        }
        if !world.cruising {
            let holes = |r: usize| -> f64 { s.rooms.openings.iter().filter(|o| o.b == OUTSIDE && o.a as usize == r).map(|o| o.area).sum() };
            // Through the ducts one hole empties every room.
            if let Some(r) = rooms().find(|r| s.fans && s.rooms.openings.iter().any(|o| o.b == OUTSIDE && o.a as usize == *r && o.area > 0.05)) {
                add(Order::Fans, Why::Ducts, Some(r as u32), aboard - people(r), 0.0, 1e6);
            }
            // Bulkheads between a part that leaks or burns and a part that does not.
            let last = s.sections.iter().copied().max().unwrap_or(0);
            let trouble = |r: usize| holes(r) > 0.05 || seen(r)[2] > 0.5;
            let part = |n: usize| {
                rooms().filter(move |r| s.sections[*r] == n)
                    .fold((false, 0.0, 0.0), |(bad, air, who), r| (bad || trouble(r), air + seen(r)[0].min(1.0) * s.rooms.rooms[r].built, who + people(r)))
            };
            let parts: Vec<(bool, f64, f64)> = (0..=last).map(part).collect();
            for n in 0..last {
                if parts[n].0 == parts[n + 1].0 || s.parted(n) {
                    continue;
                }
                let good: Vec<&(bool, f64, f64)> = if parts[n].0 { parts[n + 1..].iter().take_while(|p| !p.0).collect() } else { parts[..=n].iter().rev().take_while(|p| !p.0).collect() };
                let worth = 10.0 * good.iter().map(|p| p.1).sum::<f64>();
                let bad = if parts[n].0 { n } else { n + 1 };
                let room = rooms().filter(|r| s.sections[*r] == bad && trouble(*r)).max_by(|a, b| holes(*a).total_cmp(&holes(*b)).then(b.cmp(a)));
                if worth > 1000.0 {
                    add(Order::Bulkhead(n as u32), Why::Spreads, room.map(|r| r as u32), good.iter().map(|p| p.2).sum(), parts[bad].2, worth);
                }
            }
            let broken = s.troubles();
            for i in rooms() {
                let r = i as u32;
                let hole = holes(i);
                let open: Vec<usize> = s.doors_of(r).filter(|(_, n)| !s.sealed(*n)).map(|(_, n)| n as usize).collect();
                let next: f64 = open.iter().map(|n| s.rooms.rooms[*n].built.min(400.0)).sum();
                let beside: f64 = open.iter().filter(|n| !s.kinds[**n].is_tank()).map(|n| people(*n)).sum();
                let (crew, burning) = (seen(i)[3] + seen(i)[4], seen(i)[2] > 0.5);
                let bad = if hole > 0.05 { 1.0 } else if burning { 0.8 } else { 0.0 };
                let worth = bad * next * (1.0 - 0.08 * crew).max(0.1);
                if !s.sealed(r) && worth > 1.0 {
                    add(Order::Doors(r), if hole > 0.05 { Why::Leaks } else { Why::Burns }, Some(r), beside, crew, worth);
                }
                if burning && seen(i)[0] > 1.3 && crew < 2.0 && !s.hatches[i] {
                    add(Order::Hatch(r), Why::Vent, Some(r), beside, crew, 900.0);
                }
                if burning && !s.sprinklers[i] {
                    add(Order::Water(r), Why::Sprinkle, Some(r), crew + beside, 0.0, 700.0);
                }
                let [bleed, bed] = s.wounded(r);
                if !s.tending[i] && !s.heard(0, r) && !burning && seen(i)[0] > 0.75 && bleed + bed > 0 && !s.medic_in(r) {
                    add(Order::Medics(r), Why::Wounded, Some(r), (bleed + bed) as f64, 0.0, 200.0 + 50.0 * bleed as f64 + 300.0 / s.bleeds_out(r).max(1.0));
                }
                // It notices by itself when a line goes dead, and the rest only in rooms that it reaches.
                if !s.mending[i] && seen(i)[0] > 0.75 && (broken[i][3] > 0 || s.obeys[i] && broken[i][1..3] != [0, 0]) && !(1..4).any(|t| s.heard(t, r)) {
                    add(Order::Repairs(r), Why::Broken, Some(r), crew + beside, 0.0, 150.0);
                }
                let puddle = s.rooms.rooms[i].fuel;
                if s.obeys[i] && !s.pumping[i] && !burning && (puddle > 20.0 || s.rooms.rooms[i].filled() > 0.2) {
                    add(Order::Pump(r), Why::Puddle, Some(r), crew + beside, 0.0, 600.0);
                }
                // Where the computer reaches, a breaker does it by itself.
                if !s.obeys[i] && !s.unplugged[i] && crew > 0.0 && s.live_in(r) {
                    add(Order::Power(r), Why::Live, Some(r), crew, 0.0, 800.0);
                }
                // A store that empties into a hole helps nobody.
                if hole < 0.01 && !burning && seen(i)[0] < 0.6 && crew > 0.0 && !s.airing[i] && !s.hatches[i] {
                    add(Order::Air(r), Why::Suffocate, Some(r), crew, 0.0, 300.0 + 100.0 * crew);
                }
            }
        }
        // What is on its way already need not be told again.
        tips.retain(|t| t.order.is_some_and(|o| self.can(world, o) && !self.waiting.iter().any(|w| w.0 == o)));
        for t in &mut tips {
            if let Some((_, harms)) = t.order.and_then(|o| self.stops(world, self.wish(world, o))) {
                (t.order, t.why, t.risks) = (None, Why::Forbidden, harms);
            }
        }
        tips.sort_by(|a, b| b.worth.total_cmp(&a.worth));
        for r in rooms() {
            let silent = s.sensors[r].silent();
            let (k, crew) = (seen(r), people(r));
            if tips.iter().any(|t| t.room == Some(r as u32)) || !(silent || k[2] > 0.5 || k[0] < 0.75 || k[4] > 0.5) {
                continue;
            }
            let why = if !s.obeys[r] { Why::NoLine } else if silent { Why::Silent } else { Why::Done };
            tips.push(Tip { order: None, why, room: Some(r as u32), helps: 0, risks: crew as u32, worth: 0.0 });
        }
        tips
    }

    /// What a careful computer would do now.
    pub fn advice(&self, world: &World) -> Option<Order> {
        if !self.waiting.is_empty() {
            return None;
        }
        self.tips(world).iter().find_map(|t| t.order)
    }
}
