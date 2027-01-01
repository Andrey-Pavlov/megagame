//! Somebody on the bridge steers the ship, for better or worse.

use mechanics::crew::{Cause, State};
use ships::rescue::{Order, Rescue};
use ships::{Content, Kind, Start, World, START};
use std::sync::OnceLock;

fn content() -> &'static Content {
    static ONCE: OnceLock<Content> = OnceLock::new();
    ONCE.get_or_init(|| Content::load(include_str!("../../../content/ships.txt")).unwrap())
}

fn world(attack: (usize, usize), aim: f64, captain: u64) -> World {
    World::new(content(), Start { other_speed: 15.0, aim, height: 0.0, attack: Some(attack), captain: Some(captain), ..START }).unwrap()
}

const GIANT: (usize, usize) = (5, 0);

/// How a captain meets the giant rock: years of experience, and whether it missed.
fn meets(captain: u64, valve_shut: bool) -> (f64, bool) {
    let mut w = world(GIANT, 0.0, captain);
    w.ships[0].valves_shut = valve_shut;
    while w.cruising && !w.missed {
        w.step();
    }
    (w.ships[0].bridge.as_ref().unwrap().captain.years, w.missed)
}

/// A giant rock lies ahead. Most experienced captains miss it and most beginners
/// hit it. With the fuel valve shut before, everybody hits it.
#[test]
fn experience_and_engine_decide_about_the_rock() {
    let next = std::sync::atomic::AtomicU64::new(0);
    let all = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n >= 20 {
                    return;
                }
                let found = if n < 16 { (Some(meets(n, false)), None) } else { (None, Some(meets(n, true))) };
                all.lock().unwrap().push(found);
            });
        }
    });
    let all = all.into_inner().unwrap();
    let share = |old: bool| {
        let list: Vec<bool> = all.iter().filter_map(|a| a.0).filter(|a| (a.0 > 0.6) == old).map(|a| a.1).collect();
        list.iter().filter(|m| **m).count() as f64 / list.len() as f64
    };
    assert!(share(true) > 0.7 && share(false) < 0.4, "{} {}", share(true), share(false));
    assert!(all.iter().filter_map(|a| a.1).all(|a| !a.1));
}

/// After the first shells the next ones are aimed at where the ship would be.
/// With the engine running the captain gets away from them, with the valve shut more of them hit.
#[test]
fn a_running_engine_dodges_the_next_shells() {
    let hits = |shut: bool| {
        let mut w = world((1, 0), -0.45, 0);
        let mut g = Rescue::new(0);
        g.listens = false;
        if shut {
            g.order(&w, Order::FuelValve);
        }
        while w.time() < 24.0 {
            w.step();
            g.step(&mut w);
        }
        w.ships[0].strike.holes.iter().filter(|h| h.time > 15.0).count()
    };
    let (running, shut) = std::thread::scope(|s| {
        let a = s.spawn(|| hits(false));
        (a.join().unwrap(), hits(true))
    });
    assert!(shut > running + 5, "{running} {shut}");
}

/// When the captain dies somebody else on the bridge takes over within a few
/// seconds; with nobody left there, nobody steers.
#[test]
fn the_next_officer_takes_over() {
    let mut w = world(GIANT, 0.0, 2);
    let run = |w: &mut World, until: f64| while w.time() < until { w.step() };
    run(&mut w, 2.0);
    let first = w.ships[0].bridge.as_ref().unwrap().person.unwrap();
    w.ships[0].crew[first as usize].lose(Cause::Hit);
    run(&mut w, 6.0);
    let next = w.ships[0].bridge.as_ref().unwrap().person.unwrap();
    assert!(next != first && w.events.iter().any(|e| e.kind == Kind::TakesOver));
    let s = &mut w.ships[0];
    for b in &mut s.crew {
        if s.kinds.get(s.things[b.thing as usize].room as usize).is_some_and(|k| k.kind == "bridge") && b.state == State::Well {
            b.lose(Cause::Hit);
        }
    }
    run(&mut w, 10.0);
    assert!(w.ships[0].bridge.as_ref().unwrap().person.is_none());
}

/// The same captain with the same rock does exactly the same again, and another one does not.
#[test]
fn the_same_captain_does_the_same() {
    let run = |captain| {
        let mut w = world(GIANT, 0.0, captain);
        while w.time() < 15.0 {
            w.step();
        }
        w.fingerprint()
    };
    assert_eq!(run(4), run(4));
    assert_ne!(run(4), run(7));
}
