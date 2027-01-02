//! The crew looks after its ship by itself: fires, holes, cables and pipes in
//! rooms where nobody stands who can fix them.

use ships::rescue::{Order, Rescue};
use ships::{Content, Vessel, World};

fn quiet() -> (World, Rescue) {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut game = Rescue::new(0);
    game.lasts = Some(1000.0);
    (World::alone(&content).unwrap(), game)
}

/// Seconds until this is true, at most `most`.
fn until(w: &mut World, g: &mut Rescue, most: f64, done: impl Fn(&Vessel) -> bool) -> f64 {
    let start = w.time();
    while w.time() - start < most {
        w.step();
        g.step(w);
        if w.steps % 250 == 0 && done(&w.ships[0]) {
            return w.time() - start;
        }
    }
    f64::INFINITY
}

/// Engineers from elsewhere walk to a cut cable and mend it, so that the room obeys the computer again. Sent by you, they are there sooner.
#[test]
fn engineers_mend_a_cut_cable_by_themselves() {
    let time = |sent: bool| {
        let (mut w, mut g) = quiet();
        let r = w.ships[0].named("Q6").unwrap();
        assert!(w.ships[0].cut(1, r) && w.ships[0].cut(0, r));
        until(&mut w, &mut g, 0.1, |_| false);
        assert!(!w.ships[0].obeys[r as usize] && w.ships[0].broken(r));
        if sent {
            assert!(g.order(&w, Order::Repairs(r)));
        }
        until(&mut w, &mut g, 90.0, |s| s.obeys[r as usize])
    };
    let (alone, sent) = (time(false), time(true));
    println!("{alone} {sent}");
    assert!(alone < 90.0 && sent + 5.0 < alone, "{sent} and {alone}");
}

/// A mended fuel pipe sprays no more.
#[test]
fn engineers_mend_a_fuel_pipe() {
    let (mut w, mut g) = quiet();
    let s = &mut w.ships[0];
    let r = (0..s.kinds.len() as u32).find(|r| !s.kinds[*r as usize].is_tank() && s.cut(2, *r)).unwrap();
    assert!(s.broken(r));
    assert!(until(&mut w, &mut g, 90.0, |s| !s.broken(r) && s.deeds.mended > 0).is_finite());
}

/// The repair crew walks to a small hole in a room without people and closes it.
#[test]
fn a_hole_in_an_empty_room_gets_closed() {
    let (mut w, mut g) = quiet();
    let s = &mut w.ships[0];
    let r = s.named("K4").unwrap();
    assert!(s.hole(r, 0.05));
    let away = s.named("Q1").unwrap();
    for n in 0..s.crew.len() {
        let t = s.crew[n].thing as usize;
        if s.things[t].room == r {
            s.things[t].room = away;
        }
    }
    assert!(until(&mut w, &mut g, 120.0, |s| !s.broken(r)).is_finite());
    assert!(w.ships[0].deeds.patched > 0);
}

/// On a healthy ship there is nothing to send a repair crew to, and nobody leaves their place.
#[test]
fn a_healthy_ship_stays_quiet() {
    let (mut w, mut g) = quiet();
    let places = |w: &World| w.ships[0].crew.iter().map(|b| w.ships[0].things[b.thing as usize].room).collect::<Vec<_>>();
    let before = places(&w);
    assert!((0..w.ships[0].kinds.len() as u32).all(|r| !g.can(&w, Order::Repairs(r))));
    until(&mut w, &mut g, 15.0, |_| false);
    assert_eq!(before, places(&w));
}

/// Whoever has the watch on the bridge stops the ventilation by themselves once a big leak is reported, and only once: if you start it again, it stays on.
#[test]
fn the_watch_stops_the_ventilation() {
    let (mut w, mut g) = quiet();
    let s = &mut w.ships[0];
    let r = s.named("Q6").unwrap();
    assert!(s.hole(r, 0.8) && s.fans);
    let when = until(&mut w, &mut g, 30.0, |s| !s.fans);
    assert!((3.0..30.0).contains(&when), "{when}");
    assert!(g.order(&w, Order::Fans));
    until(&mut w, &mut g, 5.0, |_| false);
    assert!(w.ships[0].fans);
}

/// Pumps take fuel off a floor, a room without current has no live cable, and a reactor that has cooled down runs again when you start it.
#[test]
fn the_new_systems_do_what_they_say() {
    let (mut w, mut g) = quiet();
    let s = &mut w.ships[0];
    let r = s.named("Q6").unwrap();
    s.rooms.rooms[r as usize].fuel = 300.0;
    s.cut(0, r);
    s.wire(r);
    let p = s.named("P5").unwrap();
    s.rooms.rooms[p as usize].fuel = 300.0;
    until(&mut w, &mut g, 0.2, |_| false);
    assert!(w.ships[0].live_in(r) && !g.can(&w, Order::Pump(r)), "the room does not obey");
    assert!(g.order(&w, Order::Power(r)) && g.order(&w, Order::Pump(p)) && g.order(&w, Order::Reactor));
    until(&mut w, &mut g, 6.0, |_| false);
    let s = &w.ships[0];
    assert!(!s.live_in(r) && !s.powered[r as usize] && s.puddle(p) < 5.0 && !s.reactor_on);
    assert!(!s.powered[p as usize] && s.obeys[p as usize], "the batteries feed the rest");
    assert!(g.order(&w, Order::Reactor));
    until(&mut w, &mut g, 1.0, |_| false);
    assert!(w.ships[0].reactor_on && w.ships[0].powered[p as usize]);
}
