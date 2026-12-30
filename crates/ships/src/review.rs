//! The report after the game: every decision is played again with other
//! choices, from a copy of the ship at that moment (`hindsight`). So the
//! numbers are not guesses. "Best" means the best of what was tried.

use crate::rescue::{Order, Outcome, Rescue, Wish};
use crate::World;
use mechanics::hindsight::{Log, Replay};

#[derive(Clone)]
pub struct Game {
    pub world: World,
    pub rescue: Rescue,
}

impl Replay for Game {
    type Order = Wish;
    type Outcome = Outcome;

    fn now(&self) -> u64 {
        self.world.steps
    }

    fn obey(&mut self, order: &Wish) {
        self.rescue.obey(&self.world, *order);
    }

    fn step(&mut self) -> bool {
        self.world.step();
        self.rescue.step(&mut self.world);
        self.rescue.left(&self.world) > 0.0
    }

    fn outcome(&self) -> Outcome {
        self.rescue.outcome(&self.world)
    }
}

/// Seconds within which orders are one decision, and how many are kept apart.
const TOGETHER: f64 = 0.12;
const MOST: usize = 6;
/// Other choices that are tried for one decision, besides doing nothing.
const CHOICES: usize = 2;

pub struct Review {
    pub log: Log<Game>,
}

impl Review {
    pub fn new(world: &World) -> Review {
        Review { log: Log::new((TOGETHER / world.dt) as u64, MOST) }
    }

    fn copy(world: &World, rescue: &Rescue) -> Game {
        let mut rescue = rescue.clone();
        // Only the real player gets calls.
        rescue.listens = false;
        Game { world: world.clone(), rescue }
    }

    /// Somebody calls.
    pub fn asked(&mut self, world: &World, rescue: &Rescue, call: u32) {
        let mut answers: Vec<Vec<Wish>> = rescue.calls[call as usize].answers.iter().map(|w| vec![*w]).collect();
        if let Some(o) = rescue.advice(world) {
            let w = vec![rescue.wish(world, o)];
            if !answers.contains(&w) {
                answers.push(w);
            }
        }
        self.log.asked(&Review::copy(world, rescue), call, answers);
    }

    /// Just before an order is given that can be carried out.
    pub fn ordered(&mut self, world: &World, rescue: &Rescue, order: Order) {
        let wish = rescue.wish(world, order);
        let call = rescue.calls.iter().find(|c| c.open && c.answers.contains(&wish)).map(|c| c.id);
        self.log.ordered(&Review::copy(world, rescue), wish, call, || others(world, rescue, order));
    }
}

/// What else could be done instead of this order.
fn others(world: &World, rescue: &Rescue, order: Order) -> Vec<Vec<Wish>> {
    let s = &world.ships[rescue.ship];
    let mut list: Vec<Order> = vec![];
    list.extend(rescue.advice(world));
    match order {
        Order::Doors(r) => list.extend([Order::Hatch(r), Order::Bulkhead(s.sections[r as usize] as u32)]),
        Order::Hatch(r) => list.extend([Order::Doors(r), Order::Air(r)]),
        Order::Bulkhead(n) => list.extend([Order::Bulkhead(n + 1), Order::Bulkhead(n.wrapping_sub(1))]),
        _ => {}
    }
    if order != Order::Abandon {
        list.push(Order::Abandon);
    }
    let mut out: Vec<Vec<Wish>> = vec![];
    for o in list {
        let w = vec![rescue.wish(world, o)];
        if o != order && rescue.can(world, o) && !out.contains(&w) && out.len() < CHOICES {
            out.push(w);
        }
    }
    out
}
