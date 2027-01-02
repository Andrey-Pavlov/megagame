//! Wounded people, those who help them, and the beds.

use mechanics::crew::{Cause, State};
use ships::rescue::{Order, Rescue};
use ships::{Content, World};

fn quiet() -> (World, Rescue) {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut game = Rescue::new(0);
    game.lasts = Some(1000.0);
    (World::alone(&content).unwrap(), game)
}

fn run(w: &mut World, g: &mut Rescue, seconds: f64) {
    let end = w.time() + seconds;
    while w.time() < end {
        w.step();
        g.step(w);
    }
}

/// Medics who are sent to a room with wounded people walk there and help, and without the order they stay where they are.
#[test]
fn medics_go_where_they_are_sent() {
    for sent in [true, false] {
        let (mut w, mut g) = quiet();
        let r = w.ships[0].named("Q7").unwrap();
        w.ships[0].wound(r, 2, 0.8);
        assert!(g.can(&w, Order::Medics(r)) && !w.ships[0].medic_in(r));
        if sent {
            g.order(&w, Order::Medics(r));
        }
        run(&mut w, &mut g, 25.0);
        assert_eq!(w.ships[0].tended(r), sent);
    }
}

/// Nobody can send medics to a room where nobody is wounded.
#[test]
fn healthy_people_need_no_medic() {
    let (w, g) = quiet();
    assert!(!g.can(&w, Order::Medics(w.ships[0].named("Q7").unwrap())));
}

/// A bed helps only as long as the sick bay has air and power.
#[test]
fn a_sick_bay_needs_air_and_power() {
    let (w, _) = quiet();
    let s = &w.ships[0];
    let bay = (0..s.kinds.len() as u32).find(|r| s.kinds[*r as usize].beds > 0).unwrap();
    assert!(s.ward(bay));
    let mut dark = s.clone();
    (dark.powered[bay as usize], dark.battery_power[bay as usize]) = (false, false);
    assert!(!dark.ward(bay));
    let mut empty = s.clone();
    empty.rooms.rooms[bay as usize].oxygen = 0.0;
    assert!(!empty.ward(bay));
}

/// Who will bleed to death in the hour after the attack does not count as saved. With nobody left to help, more die.
#[test]
fn the_report_counts_who_will_die_of_wounds() {
    let (mut w, _) = quiet();
    let all = w.ships[0].outcome();
    assert_eq!((all.wounded, all.dying, all.with_air), (0, 0, all.people));
    let s = &mut w.ships[0];
    for b in s.crew.iter_mut().take(30) {
        b.wound.tear(1.0);
    }
    let helped = s.outcome();
    assert_eq!(helped.wounded, 30);
    assert_eq!(helped.with_air + helped.dying, helped.people);
    for b in s.crew.iter_mut().skip(30) {
        b.state = State::Lost(Cause::Hit);
    }
    let alone = s.outcome();
    assert!(alone.dying > helped.dying, "{} and {}", alone.dying, helped.dying);
}

/// Sending medics in time saves people who bleed badly in a room where nobody else can help. Without the order the others hear of them too late.
#[test]
fn medics_in_time_save_lives() {
    let dying = |sent: bool| {
        let (mut w, mut g) = quiet();
        for name in ["Q7", "Q3"] {
            let r = w.ships[0].named(name).unwrap();
            w.ships[0].wound(r, 9, 0.95);
            if sent {
                g.order(&w, Order::Medics(r));
            }
        }
        run(&mut w, &mut g, 30.0);
        w.ships[0].outcome().dying
    };
    let (sent, not) = (dying(true), dying(false));
    assert!(sent < not, "{sent} die with medics, {not} without");
}
