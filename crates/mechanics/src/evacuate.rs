//! Getting out: the quickest way from every room to an exit, and escape pods
//! or lifeboats that leave when they are full or when it gets too dangerous.
//! Works for ships, aeroplanes, mines and buildings on fire.

use crate::compartments::Room;
use crate::crew;
use crate::space::V3;

/// Extra seconds that people would rather walk than cross a room without air.
const HOLDS_BREATH: f64 = 8.0;
/// Seconds that a pod waits after the last one got in.
const WAITS: f64 = 8.0;
/// Seconds to get in and strap down.
pub const BOARDING: f64 = 1.0;

pub const OUTSIDE: u32 = u32::MAX;

/// A door or opening: the rooms on both sides and the seconds from one to the other.
#[derive(Clone, Copy, Debug)]
pub struct Passage {
    pub a: u32,
    pub b: u32,
    pub seconds: f64,
}

/// For every room the seconds to the nearest exit and the next room on the way.
/// Nobody goes through fire. A room without a way out has endless seconds.
/// Exits come with the seconds that it still takes from there. In a spacesuit a
/// room without air is no trouble, and passages to outside can be used too.
pub fn ways_out(rooms: &[Room], exits: &[(u32, f64)], passages: &[Passage], suit: bool) -> Vec<(f64, u32)> {
    let mut best = vec![(f64::INFINITY, u32::MAX); rooms.len()];
    for &(e, more) in exits {
        if more < best[e as usize].0 {
            best[e as usize] = (more, e);
        }
    }
    for p in passages.iter().filter(|p| suit && p.b == OUTSIDE) {
        if p.seconds < best[p.a as usize].0 {
            best[p.a as usize] = (p.seconds, OUTSIDE);
        }
    }
    let enter = |r: u32| {
        let room = &rooms[r as usize];
        if room.burning || room.heat > crew::BURNS { f64::INFINITY } else if suit || room.breathable() { 0.0 } else { HOLDS_BREATH }
    };
    loop {
        let mut changed = false;
        for p in passages.iter().filter(|p| p.b != OUTSIDE) {
            for (from, to) in [(p.a, p.b), (p.b, p.a)] {
                let long = best[to as usize].0 + p.seconds + enter(to);
                if long < best[from as usize].0 {
                    best[from as usize] = (long, to);
                    changed = true;
                }
            }
        }
        if !changed {
            return best;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Berth {
    Docked,
    Away,
    /// Destroyed with everyone in it.
    Lost,
}

#[derive(Clone, Debug)]
pub struct Pod {
    /// The room where people get in, and the plate of the hull it hangs on.
    pub room: u32,
    pub plate: u32,
    pub seats: usize,
    /// Numbers of the people inside.
    pub aboard: Vec<u32>,
    pub berth: Berth,
    pub at: V3,
    /// Away from the hull.
    pub way: V3,
    pub speed: V3,
    waited: f64,
    /// Somebody in it does not wait for the others.
    pub hurry: bool,
}

impl Pod {
    pub fn new(room: u32, plate: u32, seats: usize, at: V3, way: V3) -> Pod {
        Pod { room, plate, seats, aboard: vec![], berth: Berth::Docked, at, way, speed: crate::space::ZERO, waited: 0.0, hurry: false }
    }

    pub fn free(&self) -> bool {
        self.berth == Berth::Docked && self.aboard.len() < self.seats
    }

    pub fn board(&mut self, who: u32) {
        self.aboard.push(who);
        self.waited = 0.0;
    }

    /// For a pod that is told to wait: true when the last seat is taken.
    pub fn waits_full(&self) -> bool {
        self.berth == Berth::Docked && (self.aboard.len() >= self.seats || (self.hurry && !self.aboard.is_empty()))
    }

    /// True when it is time to go: full, waited long enough while the other pods
    /// have seats for everyone (`spare`), or the room behind it is no place to stay.
    pub fn leaves(&mut self, behind: &Room, spare: bool, seconds: f64) -> bool {
        if self.berth != Berth::Docked || self.aboard.is_empty() {
            return false;
        }
        self.waited += seconds;
        (spare && self.waited > WAITS) || (self.hurry && self.waited > 0.5) || (self.waited > 0.5 && (self.aboard.len() >= self.seats || crew::safety(behind) < 0.3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compartments::NORMAL;
    use crate::space::ZERO;

    /// People take the quickest way out, go round a fire, and know when there is none.
    #[test]
    fn the_way_out_goes_round_fire() {
        let mut rooms = vec![Room::with_gas(50.0, NORMAL, 0.23); 5];
        let p = |a, b, seconds| Passage { a, b, seconds };
        let doors = [p(0, 1, 2.0), p(1, 3, 2.0), p(0, 2, 5.0), p(2, 3, 5.0)];
        assert_eq!(ways_out(&rooms, &[(3, 0.0)], &doors, false)[0], (4.0, 1));
        rooms[1].burning = true;
        let ways = ways_out(&rooms, &[(3, 0.0)], &doors, false);
        assert_eq!(ways[0], (10.0, 2));
        assert!(ways[4].0.is_infinite());
    }

    /// In a spacesuit the way through a hole in the hull counts too, if it is quicker.
    #[test]
    fn a_suit_opens_the_way_through_the_hull() {
        let mut rooms = vec![Room::with_gas(50.0, NORMAL, 0.23); 3];
        rooms[1] = Room::with_gas(50.0, 0.0, 0.0);
        let p = |a, b, seconds| Passage { a, b, seconds };
        let doors = [p(0, 1, 2.0), p(1, 2, 20.0), p(1, OUTSIDE, 6.0)];
        assert_eq!(ways_out(&rooms, &[(2, 0.0)], &doors, false)[0].0, 30.0);
        let suited = ways_out(&rooms, &[(2, 0.0)], &doors, true);
        assert_eq!((suited[0], suited[1]), ((8.0, 1), (6.0, OUTSIDE)));
    }

    /// A pod waits for more people, but not when it is full or when the air goes.
    #[test]
    fn pods_leave_in_time() {
        let (good, bad) = (Room::with_gas(50.0, NORMAL, 0.23), Room::with_gas(50.0, 0.0, 0.0));
        let mut pod = Pod::new(0, 0, 2, ZERO, ZERO);
        assert!(!pod.leaves(&bad, true, 100.0), "empty");
        pod.board(7);
        assert!(!pod.clone().leaves(&good, true, 1.0) && pod.clone().leaves(&bad, false, 1.0) && pod.clone().leaves(&good, true, 9.0) && !pod.clone().leaves(&good, false, 9.0));
        pod.board(8);
        assert!(!pod.free() && pod.leaves(&good, false, 1.0));
    }
}
