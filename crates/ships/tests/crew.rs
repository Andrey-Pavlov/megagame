//! What the crew does by itself, and that it can go wrong.

use mechanics::plug::Stuff;
use mechanics::trained::Trained;
use ships::*;

fn quiet() -> World {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut w = World::new(&content, Start { attack: Some((1, 0)), height: 500.0, ..START }).unwrap();
    w.cruising = false;
    w.ships[0].strike.shots.clear();
    w.ships[0].minds.iter_mut().for_each(|m| m.nerves = 1.0);
    w
}

fn run(w: &mut World, seconds: f64) {
    let end = w.time() + seconds;
    while w.time() < end {
        w.step();
    }
}

fn living(s: &Vessel) -> u32 {
    (0..s.kinds.len() as u32).find(|r| s.kinds[*r as usize].kind == "living").unwrap()
}

/// Everybody in the crew is brave and has this training, 0 to 1.
fn all(s: &mut Vessel, knows: f64, courage: f64) {
    let job = mechanics::trained::Job { knows: [knows; 5], share: 1.0, ..Default::default() };
    s.skills = (0..s.crew.len() as u64).map(|n| Trained { courage, years: 1.0, ..Trained::new(n, mechanics::minds::Nature::Calm, std::slice::from_ref(&job), "") }).collect();
}

/// A brave, trained crew puts out a small fire with the extinguisher; without
/// courage nobody touches it, and it burns on.
#[test]
fn brave_people_put_out_a_small_fire() {
    let end = [1.0, 0.0].map(|courage| {
        let mut w = quiet();
        let s = &mut w.ships[0];
        all(s, courage, courage);
        let room = living(s);
        let r = &mut s.rooms.rooms[room as usize];
        (r.fuel, r.heat, r.burning) = (1.0, 330.0, true);
        run(&mut w, 1.5);
        let s = &w.ships[0];
        (s.deeds.doused, s.agent[room as usize])
    });
    assert!(end[0].0 > 0 && end[0].1 < 13.4 && end[1] == (0, 13.4), "{end:?}");
}

/// Shut in with bad air, people open the door by hand and get good air. When
/// the room behind it is far emptier, the air holds the door and nobody can.
#[test]
fn doors_open_by_hand_unless_the_air_holds_them() {
    let end = [false, true].map(|empty| {
        let mut w = quiet();
        let s = &mut w.ships[0];
        all(s, 1.0, 1.0);
        let room = living(s);
        s.seal(room, true);
        run(&mut w, 1.5);
        let s = &mut w.ships[0];
        s.rooms.rooms[room as usize].oxygen *= 0.2;
        if empty {
            for r in (0..s.kinds.len()).filter(|r| *r != room as usize && !s.kinds[*r].is_tank()) {
                s.rooms.rooms[r].gas *= 0.3;
                s.rooms.rooms[r].oxygen *= 0.3;
            }
        }
        run(&mut w, 6.0);
        let s = &w.ships[0];
        let by_hand = w.events.iter().filter(|e| e.kind == Kind::DoorByHand && e.room == Some(room)).count();
        (by_hand, w.events.iter().filter(|e| e.kind == Kind::DoorStuck && e.room == Some(room)).count(), s.sealed(room))
    });
    assert!(end[0].0 > 0 && !end[0].2 && end[1].0 == 0 && end[1].1 > 0, "{end:?}");
}

/// Under heavy shells the crew fills holes with foam, balloons and plates; some
/// of them hold and some are blown out again.
#[test]
fn some_plugs_hold_and_some_do_not() {
    let runs: Vec<_> = [(4, 0), (1, 0), (3, 1)].into_iter().map(|(which, level)| std::thread::spawn(move || {
        let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
        let mut w = World::new(&content, Start { attack: Some((which, level)), aim: -0.3, height: 0.0, ..START }).unwrap();
        run(&mut w, 10.0);
        let kinds: Vec<Stuff> = w.ships[0].patched.values().map(|p| p.stuff).collect();
        (w.ships[0].deeds.patched, w.ships[0].deeds.blown, kinds)
    })).collect();
    let runs: Vec<_> = runs.into_iter().map(|r| r.join().unwrap()).collect();
    let (tried, gone) = runs.iter().fold((0, 0), |s, r| (s.0 + r.0, s.1 + r.1));
    let kinds: Vec<Stuff> = runs.iter().flat_map(|r| r.2.clone()).collect();
    assert!(gone > 0 && tried > gone && kinds.contains(&Stuff::Foam) && kinds.contains(&Stuff::Balloon), "{runs:?}");
}
