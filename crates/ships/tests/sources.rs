//! What the player gets to know, and what the game says to do about it.

use mechanics::camera::View;
use mechanics::crew::State;
use ships::known::ABOUT_PEOPLE;
use ships::rescue::{Order, Rescue};
use ships::{Content, Start, World, START};

fn attack(which: usize, level: usize, aim: f64) -> World {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    World::new(&content, Start { attack: Some((which, level)), aim, height: 0.0, ..START }).unwrap()
}

/// Corridors, the bridge and the engine room have a camera, bedrooms and the sick
/// bay do not. A camera counts the people who are really there, says so when a
/// sensor lies, and shows nothing once its cable is cut.
#[test]
fn cameras_tell_what_sensors_do_not() {
    let mut w = attack(1, 0, -0.45);
    let s = &mut w.ships[0];
    for (r, k) in s.kinds.iter().enumerate() {
        match k.kind.as_str() {
            "hall" | "bridge" | "engine" => assert!(s.watched(r).is_some(), "{}", k.name),
            "living" => assert!(s.watched(r).is_none(), "{}", k.name),
            _ => {}
        }
    }
    let r = s.rooms_of("engine").next().unwrap() as usize;
    let real = s.crew.iter().filter(|b| b.state == State::Well && s.things[b.thing as usize].room as usize == r).count();
    let seen = s.watched(r).unwrap();
    assert_eq!((seen.view, seen.up as usize, seen.hole), (View::Clear, real, 0.0));
    assert!(real > 0);
    // The sensor says that nobody is there.
    s.sensors[r].shown[3] = 0.0;
    assert_eq!(s.known(r)[3] as usize, real);
    assert!(Rescue::new(0).doubts(&w, r) & ABOUT_PEOPLE != 0);
    w.ships[0].obeys[r] = false;
    assert_eq!(w.ships[0].watched(r).unwrap().view, View::NoLine);
    assert_eq!(w.ships[0].known(r)[3], 0.0);
}

/// In every moment of two attacks each room in trouble either has an order that
/// can be given, or a reason why none helps. Fire, holes and cut cables all occur.
#[test]
fn there_is_an_answer_to_every_problem() {
    let runs = [(1, 0, -0.45), (0, 1, 0.1)].map(|(which, level, aim)| std::thread::spawn(move || {
        let (mut w, mut game) = (attack(which, level, aim), Rescue::new(0));
        let mut reasons = vec![];
        while game.left(&w) > 0.0 {
            w.step();
            game.step(&mut w);
            if w.cruising || w.steps % 200 != 0 {
                continue;
            }
            let (tips, s) = (game.tips(&w), &w.ships[0]);
            for r in (0..s.kinds.len()).filter(|r| !s.kinds[*r].is_tank()) {
                let k = s.known(r);
                if k[2] > 0.5 || k[0] < 0.75 || k[4] > 0.5 || s.sensors[r].silent() {
                    assert!(tips.iter().any(|t| t.room == Some(r as u32)), "room {r} at {}", w.time());
                }
            }
            for t in &tips {
                assert!(t.order.is_none_or(|o| game.can(&w, o)), "{t:?}");
                reasons.push(t.why as u8);
            }
            // Gives one order in a while, like a person who does what is on top.
            if let Some(o) = tips.first().and_then(|t| t.order).filter(|o| *o != Order::Abandon && w.steps % 800 == 0) {
                game.order(&w, o);
            }
        }
        reasons
    }));
    let mut all: Vec<u8> = runs.into_iter().flat_map(|r| r.join().unwrap()).collect();
    all.sort_unstable();
    all.dedup();
    assert!(all.len() >= 6, "{all:?}");
}
