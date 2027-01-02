//! Decisions, what people ask, and the report afterwards.

use mechanics::hindsight::{study, Replay};
use mechanics::sensors::Fault;
use ships::rescue::{Ask, Order, Rescue};
use ships::review::{Game, Review};
use ships::{Content, Start, World, START};

const TEXT: &str = include_str!("../../../content/ships.txt");

fn attack(text: &str, which: usize, level: usize, aim: f64) -> World {
    World::new(&Content::load(text).unwrap(), Start { attack: Some((which, level)), aim, height: 0.0, ..START }).unwrap()
}

/// After a hit near the fuel people call by radio. The report plays the decision
/// again: without the answer it ends exactly as it really did, and with the best
/// answer at least 5 more people are safe.
#[test]
fn the_report_finds_a_better_answer() {
    let mut w = attack(TEXT, 3, 0, -0.45);
    let mut game = Rescue::new(0);
    let mut review = Review::new(&w);
    while game.left(&w) > 0.0 {
        w.step();
        for call in game.step(&mut w) {
            review.asked(&w, &game, call);
        }
    }
    assert!(game.calls.iter().any(|c| c.ask == Ask::Vent), "{:?}", game.calls);
    review.log.moments.retain(|m| m.question.is_some_and(|q| game.calls[q as usize].ask == Ask::Vent));
    review.log.moments.truncate(2);
    let nothing = review.log.again(0, &[]);
    let same = std::thread::spawn(move || nothing.play());
    let real = game.outcome(&w);
    let safe = |o: &ships::rescue::Outcome| o.with_air + o.escaped;
    let best = study(review.log.jobs(), 3).iter().map(|(_, _, o)| safe(&o)).max().unwrap();
    assert_eq!(same.join().unwrap(), real);
    assert!(best >= safe(&real) + 5, "best {best}, real {real:?}");
}

/// Of the same hail of cannon shells the armoured ship keeps more air than the
/// same ship without armour, although big shells go through both.
#[test]
fn armour_stops_small_shells() {
    let bare: String = TEXT.lines().filter(|l| !l.starts_with("armour")).map(|l| format!("{l}\n")).collect();
    let run = |text: String, which: usize, seconds: f64| std::thread::spawn(move || {
        let mut w = attack(&text, which, if which == 4 { 1 } else { 0 }, -0.3);
        while w.time() < seconds {
            w.step();
        }
        (w.ships[0].air(), w.ships[0].tank("fuel"), w.ships[0].strike.holes.iter().filter(|h| h.radius > 0.1).count())
    });
    let runs = [run(TEXT.into(), 4, 9.0), run(bare, 4, 9.0), run(TEXT.into(), 1, 5.0)].map(|r| r.join().unwrap());
    assert!(runs[0].0 > runs[1].0 + 0.2, "{runs:?}");
    assert!(runs[2].2 > 4, "big shells: {runs:?}");
}

/// Under fire some of the crew cover holes, some lose their head, and some
/// sensors break without saying so.
#[test]
fn people_help_panic_and_sensors_lie() {
    let mut w = attack(TEXT, 4, 0, -0.3);
    let mut game = Rescue::new(0);
    while game.left(&w) > 0.0 {
        w.step();
        game.step(&mut w);
    }
    let s = &w.ships[0];
    assert!(s.deeds.patched > 0 && s.deeds.shaken > 0, "{:?}", s.deeds);
    assert!(s.sensors.iter().any(|q| matches!(q.fault, Fault::Stuck | Fault::Drifts(_))));
}

/// Oxygen from the store brings an airless room back to air that people can
/// breathe, and pods that are told to wait do not leave half empty.
#[test]
fn oxygen_and_waiting_pods() {
    let mut w = attack(TEXT, 1, 0, 0.1);
    w.cruising = false;
    w.ships[0].strike.shots.clear();
    let mut g = Game { rescue: Rescue::new(0), world: w };
    let s = &mut g.world.ships[0];
    let room = (0..s.kinds.len() as u32).find(|r| s.kinds[*r as usize].kind == "living").unwrap();
    let bays: Vec<u32> = s.rooms_of("pods").collect();
    // Nobody panics this time and opens the hatch.
    s.minds.iter_mut().for_each(|m| m.nerves = 1.0);
    s.seal(room, true);
    let r = &mut s.rooms.rooms[room as usize];
    (r.gas, r.oxygen) = (0.3 * r.gas, 0.3 * r.oxygen);
    assert!(!r.breathable());
    g.obey(&(Order::Air(room), true));
    bays.iter().for_each(|b| g.obey(&(Order::Hold(*b), true)));
    g.obey(&(Order::Abandon, true));
    for _ in 0..15_000 {
        g.step();
    }
    let s = &g.world.ships[0];
    let r = &s.rooms.rooms[room as usize];
    assert!(r.breathable(), "{} {} {} air {} hatch {} burning {} store {:?} obeys {}", r.pressure(), r.heat, r.oxygen_share(), s.airing[room as usize], s.hatches[room as usize], r.burning, s.store(), s.obeys[room as usize]);
    let gone: Vec<usize> = s.pods.iter().filter(|p| p.berth == mechanics::evacuate::Berth::Away).map(|p| p.aboard.len()).collect();
    assert!(gone.iter().filter(|n| **n < 6).count() <= s.deeds.crazy, "{gone:?} {:?}", s.deeds);
    assert!(s.pods.iter().any(|p| !p.aboard.is_empty()));
}
