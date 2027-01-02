//! Radio calls: moments when somebody has to choose who gets hurt. None of them
//! is written beforehand. This only looks at what the ship and its people are
//! doing, and notices when two groups want opposite things. The
//! ship's computer can answer every one of them. Whether that helps is another
//! matter, and saying nothing is a choice too.

use crate::rescue::{Order, Rescue, Wish};
use crate::{Vessel, World};
use mechanics::compartments::OUTSIDE;
use mechanics::crew::{safety, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// People are locked in with fire or without air and want the door open.
    /// What is behind it they do not know. It also lets fire or vacuum in there.
    Trapped,
    /// Air runs out through a bulkhead. Shutting it leaves people behind.
    Cut,
    /// A fire that eats its way on. A hatch to space ends it, with people inside.
    Vent,
    /// A pod wants to leave a bay that is no longer safe, while others run to it.
    Wait,
    /// Somebody bleeds, and nobody there knows first aid.
    Hurt,
}

/// Minutes that somebody who bleeds still has when the others begin to shout for a medic.
const URGENT: f64 = 4.0;

#[derive(Clone, Debug)]
pub struct Call {
    pub id: u32,
    pub ask: Ask,
    pub room: u32,
    /// The room behind the door or bulkhead.
    pub other: u32,
    /// How many there are according to who calls. Frightened people exaggerate.
    pub says: u32,
    /// How many are really in trouble there, and how many the answer puts at risk.
    pub few: u32,
    pub many: u32,
    pub answers: Vec<Wish>,
    pub since: f64,
    /// It still matters, and somebody has answered.
    pub open: bool,
    pub answered: bool,
}

/// Calls in one game, more than anybody gets to see, and seconds between two looks.
const MOST: usize = 60;
pub const LOOKS: f64 = 0.1;
/// A room as good as this is where people want to be.
const SAFE: f64 = 0.85;

/// People in every room who can still do something, and who are alive.
fn people(s: &Vessel) -> (Vec<u32>, Vec<u32>) {
    let (mut awake, mut alive) = (vec![0; s.kinds.len()], vec![0; s.kinds.len()]);
    for b in s.crew.iter().filter(|b| !b.lost() && b.pod.is_none()) {
        if let Some(n) = alive.get_mut(s.things[b.thing as usize].room as usize) {
            *n += 1;
            awake[s.things[b.thing as usize].room as usize] += matches!(b.state, State::Well | State::Gasping) as u32;
        }
    }
    (awake, alive)
}

/// All rooms that are joined to this one by open doors.
fn joined(s: &Vessel, from: u32, without: Option<usize>) -> Vec<bool> {
    let mut seen = vec![false; s.kinds.len()];
    let mut todo = vec![from];
    seen[from as usize] = true;
    while let Some(r) = todo.pop() {
        for (d, next) in s.doors_of(r) {
            if !s.shut_now(d) && Some(d) != without && !seen[next as usize] {
                seen[next as usize] = true;
                todo.push(next);
            }
        }
    }
    seen
}

fn sum(count: &[u32], rooms: &[bool]) -> u32 {
    count.iter().zip(rooms).filter(|(_, r)| **r).map(|(c, _)| c).sum()
}

/// What is asked, where, the other side, people here and there, and the answers.
type Found = (Ask, u32, u32, u32, u32, Vec<Wish>);

/// What could be asked now, the most pressing first.
fn look(s: &Vessel) -> Vec<Found> {
    let (awake, alive) = people(s);
    let mut found = vec![];
    let safe: Vec<f64> = s.rooms.rooms.iter().map(safety).collect();
    let obeys = |r: u32| s.obeys[r as usize];
    for r in 0..s.kinds.len() as u32 {
        let i = r as usize;
        if s.kinds[i].is_tank() {
            continue;
        }
        let room = &s.rooms.rooms[i];
        // Locked in: every open door leads to nothing better.
        if awake[i] >= 1 && safe[i] < 0.75 {
            let out = joined(s, r, None);
            let better = (0..safe.len()).any(|q| out[q] && safe[q] > SAFE);
            if !better {
                // They hope for the first door. Nobody in there knows what is behind it.
                let door = s.doors_of(r).find(|(d, q)| s.shut_now(*d) && !s.kinds[*q as usize].is_tank() && (obeys(r) || obeys(*q)));
                if let Some((d, q)) = door {
                    let many = sum(&alive, &joined(s, q, None));
                    let mut answers = vec![(Order::Door(d as u32), true)];
                    if !room.burning && obeys(r) && s.store().is_some() && !s.airing[i] {
                        answers.push((Order::Air(r), true));
                    }
                    found.push((Ask::Trapped, r, q, awake[i], many, answers));
                }
            }
        }
        // A fire with people in it and more people next to it.
        if room.burning && room.fire > 1e6 && alive[i] >= 1 && obeys(r) && s.hatch_of(r).is_some() && !s.hatches[i] {
            let many = sum(&alive, &joined(s, r, None)) - alive[i];
            if many > alive[i] {
                found.push((Ask::Vent, r, r, alive[i], many, vec![(Order::Hatch(r), true), (Order::Water(r), true), (Order::Doors(r), true)]));
            }
        }
        let bleeding = s.wounded(r)[0] as u32;
        if s.bleeds_out(r) < URGENT && awake[i] > 0 && safe[i] > SAFE && obeys(r) && !s.tending[i] && !s.heard(0, r) && !s.medic_in(r) {
            found.push((Ask::Hurt, r, r, bleeding, 0, vec![(Order::Medics(r), true)]));
        }
        if s.alarm && s.kinds[i].kind == "pods" && !s.holding[i] && obeys(r) && safe[i] < SAFE {
            let aboard: u32 = s.pods.iter().filter(|p| p.room == r && p.free()).map(|p| p.aboard.len() as u32).sum();
            let coming = s.coming(r);
            if aboard > 0 && coming > 0 {
                found.push((Ask::Wait, r, r, coming, aboard, vec![(Order::Hold(r), true)]));
            }
        }
    }
    // Air that runs out through a bulkhead that still stands open.
    let last = s.sections.iter().copied().max().unwrap_or(0);
    let mut leaks = vec![0.0; last + 1];
    for o in s.rooms.openings.iter().filter(|o| o.b == OUTSIDE && o.gas > 1.0) {
        leaks[s.sections[o.a as usize]] += o.area;
    }
    for n in 0..last {
        if (leaks[n] > 0.1) == (leaks[n + 1] > 0.1) || s.parted(n) || s.through(n).next().is_none() || !(0..s.kinds.len()).any(|r| s.obeys[r] && s.sections[r] == n + 1) {
            continue;
        }
        let side = |leaking: bool| -> u32 {
            let ahead = leaking == (leaks[n + 1] > 0.1);
            (0..s.kinds.len()).filter(|r| (s.sections[*r] > n) == ahead && (!leaking || s.sections[*r].abs_diff(n) <= 1)).map(|r| alive[r]).sum()
        };
        let (few, many) = (side(true), side(false));
        if few > 0 && many > few {
            let most = |section: usize| (0..s.kinds.len()).filter(|r| s.sections[*r] == section).max_by_key(|r| (alive[*r], usize::MAX - r)).unwrap_or(0) as u32;
            let (bad, good) = if leaks[n] > 0.1 { (n, n + 1) } else { (n + 1, n) };
            found.push((Ask::Cut, most(bad), most(good), few, many, vec![(Order::Bulkhead(n as u32), true)]));
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.3 + f.4.min(3 * f.3)));
    found
}

/// The number of people that somebody there shouts into the radio.
fn says(s: &Vessel, room: u32, few: u32) -> u32 {
    let afraid = s.crew.iter().zip(&s.minds).filter(|(b, _)| !b.lost() && s.things[b.thing as usize].room == room).map(|(_, m)| m.stress).fold(0.0, f64::max);
    if afraid > 0.5 { few + few.div_ceil(2) } else { few }
}

impl Rescue {
    /// Looks around. Gives the numbers of calls that are new.
    pub(crate) fn listen(&mut self, world: &World) -> Vec<u32> {
        let s = &world.ships[self.ship];
        let found = look(s);
        for c in self.calls.iter_mut().filter(|c| c.open) {
            let still = found.iter().find(|f| f.0 == c.ask && (f.1 == c.room || f.5 == c.answers));
            match still {
                Some(f) if !c.answered => {
                    (c.few, c.many) = (f.3, f.4);
                    c.says = says(s, c.room, c.few);
                }
                // Not at the first blink: a fire may die down for a moment.
                None if world.time() - c.since > 1.0 => c.open = false,
                _ => {}
            }
        }
        let mut fresh = vec![];
        for (ask, room, other, few, many, answers) in found {
            if self.calls.len() >= MOST {
                break;
            }
            // The same people ask the same thing once.
            if self.calls.iter().any(|c| c.ask == ask && (c.room == room || c.answers == answers)) {
                continue;
            }
            let id = self.calls.len() as u32;
            self.calls.push(Call { id, ask, room, other, says: says(s, room, few), few, many, answers, since: world.time(), open: true, answered: false });
            fresh.push(id);
        }
        fresh
    }
}
