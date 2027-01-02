//! The ship's computer under the three laws of Asimov.

use mechanics::laws::Law;
use ships::rescue::{Ask, Call, Order, Rescue};
use ships::{Content, World};

fn bound() -> (World, Rescue) {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut game = Rescue::new(0);
    (game.lasts, game.laws) = (Some(1000.0), true);
    let mut world = World::alone(&content).unwrap();
    world.ships[0].sense(0.0);
    (world, game)
}

/// Under the laws the hatch of a room with people stays shut, and the hatch of an empty room may open. Without the laws both may.
#[test]
fn the_first_law_keeps_the_hatch_shut() {
    let (w, mut g) = bound();
    let s = &w.ships[0];
    let with_hatch = |people: bool| (0..s.kinds.len() as u32).find(|r| g.can(&w, Order::Hatch(*r)) && (s.known(*r as usize)[3] > 0.5) == people).unwrap();
    let (full, empty) = (with_hatch(true), with_hatch(false));
    assert!(!g.order(&w, Order::Hatch(full)));
    assert!(g.notes[0].stopped && g.notes[0].law == Law::Harm && g.notes[0].people > 0);
    assert!(g.order(&w, Order::Hatch(empty)));
    g.laws = false;
    assert!(g.order(&w, Order::Hatch(full)));
}

/// A broken sensor that shows nobody lets the computer open a hatch on people: the law only knows what the computer knows.
#[test]
fn a_lying_sensor_gets_around_the_law() {
    let (mut w, g) = bound();
    let s = &w.ships[0];
    let r = (0..s.kinds.len() as u32).find(|r| g.can(&w, Order::Hatch(*r)) && s.known(*r as usize)[3] > 0.5 && s.watched(*r as usize).is_none()).unwrap();
    assert!(g.stops(&w, (Order::Hatch(r), true)).is_some());
    w.ships[0].lie(r, [1.0, 293.0, 0.0, 0.0, 0.0]);
    w.ships[0].sense(0.0);
    assert!(g.stops(&w, (Order::Hatch(r), true)).is_none());
}

/// Somebody asks by radio, and after two seconds the computer obeys by itself, but not when that harms somebody else.
#[test]
fn the_second_law_obeys() {
    for harmless in [true, false] {
        let (mut w, mut g) = bound();
        let r = w.ships[0].named("Q7").unwrap();
        let wish = (if harmless { Order::Water(r) } else { Order::Hatch(r) }, true);
        g.calls.push(Call { id: 0, ask: Ask::Vent, room: r, other: r, says: 3, few: 3, many: 0, answers: vec![wish], since: w.time(), open: true, answered: false });
        assert_eq!(g.must(&w), None);
        while w.time() < 2.5 {
            w.step();
        }
        assert_eq!(g.must(&w), harmless.then_some(wish));
        assert_eq!(g.notes.last().unwrap().stopped, !harmless);
        // Every call is weighed once.
        assert_eq!(g.must(&w), None);
    }
}
