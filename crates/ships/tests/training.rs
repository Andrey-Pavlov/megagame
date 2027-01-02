//! The training: lessons with a real problem each.

use mechanics::crew::State;
use mechanics::trial::Stand;
use ships::drill::{Deed, Drill, Training};
use ships::rescue::{Order, Rescue};
use ships::{Content, World};
use std::sync::OnceLock;

fn content() -> &'static (Content, Training) {
    static ONCE: OnceLock<(Content, Training)> = OnceLock::new();
    ONCE.get_or_init(|| (Content::load(include_str!("../../../content/ships.txt")).unwrap(), Training::load(include_str!("../../../content/training.txt")).unwrap()))
}

fn begin(number: usize) -> (World, Rescue, Drill) {
    Drill::begin(&content().0, &content().1, number).unwrap()
}

fn named(name: &str) -> usize {
    content().1.lessons.iter().position(|l| l.name == name).unwrap()
}

/// Plays a lesson. `helps` is asked for an order every four seconds of a person's time.
fn play(number: usize, awake: bool, helps: impl Fn(&World, &Rescue, &Drill) -> Option<Deed>) -> (Stand, World) {
    let (mut world, mut game, mut drill) = begin(number);
    world.asleep &= !awake;
    let person = (4.0 / content().1.lessons[number].slower / world.dt) as u64;
    while drill.step(&world) == Stand::Busy {
        if world.steps % person == person - 1 && game.waiting.is_empty() {
            match helps(&world, &game, &drill) {
                Some(Deed::Look(r)) => drill.look(r),
                Some(Deed::Give(wish)) => { game.obey(&world, wish); }
                None => {}
            }
        }
        world.step();
        game.step(&mut world);
    }
    (drill.trial.stand, world)
}

/// Every lesson can be solved by somebody who follows the hints and needs four
/// seconds per click, and no lesson solves itself when nobody does anything.
#[test]
fn every_lesson_can_be_solved_and_none_solves_itself() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let count = content().1.lessons.len();
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n >= 2 * count {
                    return;
                }
                let name = &content().1.lessons[n / 2].name;
                if n % 2 == 0 {
                    assert_eq!(play(n / 2, false, |w, g, d| d.next(w, g)).0, Stand::Solved, "{name}");
                } else {
                    assert_eq!(play(n / 2, false, |_, _, _| None).0, Stand::Failed, "{name}");
                }
            });
        }
    });
}

/// Every order that exists and all six systems of pipes and cables are taught in some lesson.
#[test]
fn every_order_and_every_system_is_taught() {
    let mut orders = [false; 15];
    let mut systems = [false; 6];
    for n in 0..content().1.lessons.len() {
        for d in begin(n).2.solve {
            if let Deed::Give((order, _)) = d {
                // A new order does not compile here until it has a number, and then it needs a lesson.
                orders[match order {
                    Order::Bulkhead(_) => 0, Order::Doors(_) => 1, Order::Hatch(_) => 2, Order::FuelValve => 3, Order::Abandon => 4,
                    Order::Door(_) => 5, Order::Hold(_) => 6, Order::Air(_) => 7, Order::Water(_) => 8, Order::Fans => 9, Order::Medics(_) => 10,
                    Order::Repairs(_) => 11, Order::Pump(_) => 12, Order::Power(_) => 13, Order::Reactor => 14,
                }] = true;
            }
        }
        content().1.lessons[n].net.iter().for_each(|n| systems[*n] = true);
    }
    assert!(orders.iter().all(|o| *o), "{orders:?}");
    assert!(systems.iter().all(|o| *o), "{systems:?}");
}

/// In the lesson about contradictions, whoever believes the broken sensor, shuts the doors and opens the hatch
/// puts out the fire but leaves the people in there without air, and fails.
#[test]
fn believing_the_broken_sensor_fails() {
    let n = named("contradiction");
    let (stand, world) = play(n, false, |w, g, d| {
        let here = d.here.unwrap();
        [(Order::Doors(here), true), (Order::Hatch(here), true)].into_iter().find(|o| g.wish(w, o.0) == *o).map(Deed::Give)
    });
    assert_eq!(stand, Stand::Failed);
    let (s, here) = (&world.ships[0], world.ships[0].named("P3").unwrap());
    assert!(!s.rooms.rooms[here as usize].burning);
    assert!(s.crew.iter().filter(|b| b.state != State::Well).count() >= 2);
}

/// A calm ship whose metal is not worked out ends the same as one where it is: same air, same people.
#[test]
fn metal_that_rests_changes_nothing() {
    let n = named("doors");
    let ends = |awake| {
        let (stand, w) = play(n, awake, |_, _, _| None);
        let o = w.ships[0].outcome();
        (stand, w.asleep, o.with_air, o.lost, w.ships[0].rooms.total()[0])
    };
    let (a, b) = (ends(false), ends(true));
    assert!(a.1 && !b.1);
    assert_eq!((a.0, a.2, a.3), (b.0, b.2, b.3));
    assert!((a.4 / b.4 - 1.0).abs() < 0.02, "{} {}", a.4, b.4);
}
