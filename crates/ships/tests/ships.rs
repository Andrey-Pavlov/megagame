use mechanics::space::{V3, ZERO};
use ships::{Content, Kind, Start, World, START};

fn content() -> Content {
    Content::load(include_str!("../../../content/ships.txt")).unwrap()
}

fn play(start: Start, seconds: f64, orders: Option<bool>) -> World {
    let mut w = World::new(&content(), start).unwrap();
    while w.time() < seconds {
        w.step();
        if let (Some(doors), true) = (orders, w.steps % 1000 == 1) {
            w.ships.iter_mut().for_each(|s| s.order(doors, false, true));
        }
    }
    w
}

fn happened(w: &World, ship: usize, kind: Kind) -> bool {
    w.events.iter().any(|e| e.ship == ship && e.kind == kind)
}

/// Movement of everything, also of what tore off, without what gas and engines added.
fn movement(w: &World) -> V3 {
    let mut sum = ZERO;
    for s in &w.ships {
        sum += s.built.shell.motion().1 - s.given;
        for t in &s.built.shell.torn {
            sum += t.speed * t.mass;
        }
        for t in s.things.iter().filter(|t| t.floor.is_none()) {
            sum += t.speed * t.mass;
        }
    }
    sum
}

/// A ship that is rammed in the middle at 80 m/s breaks into two big parts,
/// although nothing in the program says where or when.
#[test]
fn a_hard_ram_breaks_a_ship_in_two() {
    let w = play(START, 4.0, None);
    assert!(happened(&w, 1, Kind::Split), "{:?}", w.ships[1].pieces);
}

/// Ships that bump at 2 m/s stay whole, keep their air and do not burn.
#[test]
fn a_gentle_bump_does_no_harm() {
    let w = play(Start { speed: 2.0, other_speed: 0.0, ..START }, 5.0, None);
    assert!(!w.cruising, "they never touched");
    for s in &w.ships {
        assert!(s.built.shell.torn.is_empty() && s.built.shell.cracks.is_empty() && s.air() > 0.99);
    }
}

/// In a crash no movement appears from nowhere and none is lost.
#[test]
fn movement_is_kept() {
    let w = World::new(&content(), START).unwrap();
    let before = movement(&w);
    let after = movement(&play(START, 3.0, None));
    assert!((after - before).length() < 1e-4 * before.length(), "{before:?} {after:?}");
}

/// A hit in the fuel tanks starts a fire that explodes. A hit far from them does not.
#[test]
fn torn_fuel_tanks_explode() {
    assert!(happened(&play(Start { aim: -0.45, ..START }, 3.0, None), 1, Kind::Blast));
    assert!(!happened(&play(Start { aim: 0.1, ..START }, 3.0, None), 1, Kind::Blast));
}

/// Closed doors keep more of the ship's air after the same hit.
#[test]
fn closed_doors_save_air() {
    let start = Start { speed: 60.0, ..START };
    let gas = |doors| play(start, 7.0, Some(doors)).ships[1].rooms.total()[0];
    let (open, shut) = (gas(false), gas(true));
    assert!(shut > 1.3 * open, "open {open:.0} kg, closed {shut:.0} kg");
}

/// A tiny firecracker leaves the can whole, a bigger one splits it open.
#[test]
fn a_firecracker_bursts_a_can() {
    let burst = |grams| {
        let mut w = World::can(&content(), grams).unwrap();
        (0..1500).for_each(|_| w.step());
        // It has no doors or hatches to show.
        assert!(w.ships[0].openings().is_empty());
        w.ships[0].built.shell.cracks.len()
    };
    assert_eq!(burst(0.02), 0);
    assert!(burst(0.2) > 50);
}

/// After a hard ram, objects have come loose and air has dragged some into
/// space, some of them much faster than the ship. After a gentle bump only
/// light things such as chairs come loose, and nothing leaves the ship.
#[test]
fn loose_things_are_sucked_out() {
    let w = play(START, 4.0, None);
    let s = &w.ships[1];
    let out: Vec<f64> = s.things.iter().filter(|t| t.room == u32::MAX).map(|t| (t.speed - s.velocity()).length()).collect();
    assert!(out.len() >= 5 && out.iter().any(|v| *v > 25.0), "{out:.0?}");
    let w = play(Start { speed: 2.0, other_speed: 0.0, ..START }, 5.0, None);
    assert!(w.ships.iter().all(|s| s.things.iter().all(|t| t.floor.is_some() || (t.mass < 100.0 && t.room != u32::MAX))));
}

/// On the way to the crash, everything on board travels along with its ship.
#[test]
fn cargo_travels_along() {
    let mut w = World::new(&content(), START).unwrap();
    let apart = |w: &World| -> Vec<f64> {
        w.ships.iter().flat_map(|s| s.things.iter().map(|t| (t.at - s.built.shell.joints[t.floor.unwrap()[0] as usize].at).length())).collect()
    };
    let before = apart(&w);
    while w.cruising && w.time() < 1.0 {
        w.step();
    }
    assert!(w.time() > 0.5);
    for (a, b) in before.iter().zip(apart(&w)) {
        assert!((a - b).abs() < 0.2, "{a} became {b}");
    }
}

/// The energy that a crash takes agrees, within a factor of two, with
/// Minorsky's rule from real ship collisions: 47.2 MJ for every cubic metre of
/// damaged steel, plus 32.7 MJ.
#[test]
fn damage_agrees_with_real_ship_collisions() {
    for speed in [40.0, 60.0] {
        let mut w = World::new(&content(), Start { speed, ..START }).unwrap();
        w.ships.iter_mut().for_each(|s| s.order(false, false, false));
        let energy = |w: &World| -> f64 {
            w.ships.iter().map(|s| {
                let of = |m: f64, v: V3| 0.5 * m * v.dot(v);
                s.built.shell.energy() + s.built.shell.torn.iter().map(|t| of(t.mass, t.speed)).sum::<f64>()
                    + s.things.iter().filter(|t| t.floor.is_none()).map(|t| of(t.mass, t.speed)).sum::<f64>()
            }).sum()
        };
        let before = energy(&w);
        while w.cruising || w.time() < w.first_hit + 2.0 {
            w.step();
        }
        let damaged: f64 = w.ships.iter().map(|s| {
            let sh = &s.built.shell;
            let bent = |b: &u32| (sh.bars[*b as usize].rest / sh.bars[*b as usize].made - 1.0).abs() > 0.01;
            sh.plates.iter().filter(|p| !p.alive || p.bars.iter().any(bent)).map(|p| p.size * p.thickness).sum::<f64>()
        }).sum();
        let (taken, rule) = ((before - energy(&w)) / 1e6, 47.2 * damaged + 32.7);
        println!("{speed} m/s: {taken:.0} MJ, rule {rule:.0} MJ, {damaged:.0} m3");
        assert!(taken > 0.5 * rule && taken < 2.0 * rule, "{speed} m/s: {taken:.0} MJ, the rule says {rule:.0}");
    }
}

/// In the same crash, a player who shuts the right doors saves at least 40
/// people who would have had no air without help.
#[test]
fn good_orders_save_people() {
    use ships::rescue::{without_help, Rescue};
    let start = Start { speed: 45.0, ..START };
    let alone = std::thread::spawn(move || without_help(World::new(&content(), start).unwrap(), 1, 12.0));
    let mut w = World::new(&content(), start).unwrap();
    let mut game = Rescue::new(1);
    while w.cruising || w.time() < w.first_hit + 12.0 {
        w.step();
        game.step(&mut w);
        if w.steps % 100 == 0 && !w.cruising {
            if let Some(o) = game.advice(&w) {
                assert!(game.order(&w, o));
            }
        }
    }
    let (helped, alone) = (game.outcome(&w), alone.join().unwrap());
    assert!(helped.with_air + helped.escaped >= alone.with_air + 40 && helped.score > alone.score, "{helped:?} {alone:?}");
}

/// A room listens only while a computer reaches it. The computer needs a moment
/// for each order, and a door needs time to move.
#[test]
fn orders_need_a_computer_and_time() {
    use ships::rescue::{Order, Rescue};
    let mut w = World::new(&content(), START).unwrap();
    let mut game = Rescue::new(1);
    let rooms: Vec<u32> = (0..w.ships[1].kinds.len() as u32).filter(|r| w.ships[1].doors_of(*r).next().is_some()).collect();
    w.ships[1].obeys[rooms[0] as usize] = false;
    assert!(!game.order(&w, Order::Doors(rooms[0])));
    assert!(rooms[1..].iter().filter(|r| game.order(&w, Order::Doors(**r))).count() > 10);
    w.step();
    game.step(&mut w);
    let first = rooms[1];
    let ready = |w: &World| (w.ships[1].sealed(first), w.ships[1].moving(w.ships[1].doors_of(first).map(|d| d.0)));
    assert_eq!(ready(&w), (false, false), "still thinking");
    let mut run = |w: &mut World, until: f64| while w.time() < until {
        w.step();
        game.step(w);
    };
    run(&mut w, 0.05);
    assert_eq!(ready(&w), (true, true), "still moving");
    run(&mut w, 1.2);
    assert_eq!(ready(&w), (true, false), "shut");
}

/// With the main computer gone the backup at the other end takes over. With
/// both gone nothing obeys any more.
#[test]
fn the_backup_computer_takes_over() {
    let mut w = World::new(&content(), START).unwrap();
    w.cruising = false;
    let length = |w: &World, n: usize| w.ships[1].sections[w.ships[1].computers[n].room as usize];
    assert!(length(&w, 1) >= length(&w, 0) + 4, "at opposite ends");
    let obey = |w: &World| w.ships[1].obeys.iter().filter(|o| **o).count();
    let all = obey(&w);
    let fast = w.ships[1].thinks();
    for (n, left) in [(0, all), (1, 0)] {
        w.ships[1].computers[n].racks.clear();
        (0..80).for_each(|_| w.step());
        assert_eq!(obey(&w), left);
    }
    assert!(w.ships[1].working().is_none() && w.ships[1].thinks() > fast);
}

/// A whole ship has a seat in a pod for everyone, and after the alarm all of
/// them get away within 90 seconds. There are far fewer spacesuits, in pairs.
#[test]
fn everybody_fits_in_the_pods() {
    let mut w = quiet();
    let s = &w.ships[0];
    assert!(s.pods.iter().map(|p| p.seats).sum::<usize>() >= s.crew.len());
    let suits: usize = s.lockers.iter().map(|l| l.1).sum();
    assert!(suits * 5 < s.crew.len() && s.lockers.iter().all(|l| l.1 == 2), "{suits}");
    assert!(s.crew.iter().all(|b| b.pod.is_none()));
    w.ships[0].sound_alarm();
    (0..90000).for_each(|_| w.step());
    let (o, s) = (w.ships[0].outcome(), &w.ships[0]);
    let left: Vec<_> = s.crew.iter().filter(|b| b.state != mechanics::crew::State::Away)
        .map(|b| (&s.kinds[s.things[b.thing as usize].room as usize % s.kinds.len()].name, b.pod, s.things[b.thing as usize].floor.is_some())).collect();
    assert!(o.escaped == o.people, "{o:?} {left:?} {:?}", s.pods.iter().filter(|p| p.free()).map(|p| (p.room, p.aboard.len())).collect::<Vec<_>>());
}

/// Before the hit the pods travel along on the hull of the moving ship.
#[test]
fn pods_travel_along() {
    let mut w = World::new(&content(), START).unwrap();
    (0..1000).for_each(|_| w.step());
    assert!(w.cruising);
    for s in &w.ships {
        assert_eq!(s.pods.len(), 24);
        for p in &s.pods {
            assert!((p.at - s.built.shell.middle(&s.built.shell.plates[p.plate as usize])).length() < 1.7);
        }
    }
}

/// People behind shut doors in a room with a hole in the hull take the suits
/// from the locker there, fly out through the hole and get into a pod from outside.
#[test]
fn suits_lead_out_through_the_hull() {
    let mut w = quiet();
    let s = &mut w.ships[0];
    let hull = |s: &ships::Vessel, r: u32| (0..s.built.sides.len()).find(|p| s.built.sides[*p].contains(&u32::MAX) && s.built.sides[*p].contains(&r));
    let room = s.lockers.iter().map(|l| s.things[l.0 as usize].room)
        .find(|r| hull(s, *r).is_some() && s.crew.iter().filter(|b| s.things[b.thing as usize].room == *r).count() >= 2).unwrap();
    let people: Vec<usize> = (0..s.crew.len()).filter(|n| s.things[s.crew[*n].thing as usize].room == room).collect();
    s.built.shell.tear_off(hull(s, room).unwrap() as u32);
    s.order(true, true, true);
    s.sound_alarm();
    for _ in 0..45000 {
        w.step();
    }
    let s = &w.ships[0];
    let saved: Vec<_> = people.iter().map(|n| (s.crew[*n].suit, s.crew[*n].pod.is_some(), s.crew[*n].state, s.minds[*n].nature, s.minds[*n].urge())).collect();
    assert!(s.flown >= 1 && saved.iter().any(|p| p.0 && p.1), "{} flew, {saved:?}", s.flown);
}

/// A ship that nothing hits.
fn quiet() -> World {
    let mut w = World::new(&content(), Start { attack: Some((1, 0)), height: 500.0, ..START }).unwrap();
    w.cruising = false;
    (0..200).for_each(|_| w.step());
    w
}

fn attacked(which: usize, level: usize, seconds: f64) -> World {
    play(Start { attack: Some((which, level)), aim: 0.1, height: 0.0, ..START }, seconds, None)
}

/// A bigger meteor tears more metal, and rock and ship together keep their movement.
#[test]
fn bigger_meteors_do_more_damage() {
    let start = |level| World::new(&content(), Start { attack: Some((0, level)), aim: 0.1, height: 0.0, ..START }).unwrap();
    let mut torn = vec![];
    for level in 0..3 {
        let whole = |w: &World| movement(w) + w.ships[0].strike.motion();
        let (before, w) = (whole(&start(level)), attacked(0, level, 2.2));
        let rock = start(level).ships[0].strike.motion().length();
        assert!((whole(&w) - before).length() < 0.02 * rock, "{level}: {:?} {before:?}", whole(&w));
        torn.push(w.ships[0].built.shell.torn.len());
    }
    assert!(torn[0] > 20 && torn[1] > 2 * torn[0] && torn[2] > torn[1], "{torn:?}");
}

/// Rail shots go in on one side and out on the other, and let out air. The same
/// attack always ends exactly the same.
#[test]
fn rail_shots_go_right_through() {
    let w = attacked(2, 0, 4.0);
    let s = &w.ships[0];
    let through = |side: f64| s.strike.holes.iter().filter(|h| {
        let p = &s.built.shell.plates[h.plate as usize];
        let x = p.corners.iter().map(|c| s.homes[*c as usize].z).sum::<f64>() / 4.0;
        h.radius > 0.03 && x * side > 4.0 && s.built.sides[h.plate as usize].contains(&u32::MAX)
    }).count();
    assert!(through(1.0) > 0 && through(-1.0) > 0, "{} {}", through(1.0), through(-1.0));
    assert!(s.air() < 0.99);
    assert_eq!(w.fingerprint(), attacked(2, 0, 4.0).fingerprint());
}

/// Away from the fuel, explosive shells go off inside the ship and cost more
/// people than solid ones. (Near the fuel either kind can burn everybody.)
#[test]
fn explosive_shells_burst_inside() {
    let at_the_bow = |which| play(Start { attack: Some((which, 0)), aim: -0.3, height: 0.0, ..START }, 6.0, None);
    let (solid, explosive) = (at_the_bow(1), at_the_bow(3));
    let bursts = &explosive.ships[0].strike.bursts;
    assert!(bursts.len() == 3 && bursts.iter().any(|b| b.room != u32::MAX), "{bursts:?}");
    let lost = |w: &World| w.ships[0].outcome().lost;
    assert!(lost(&explosive) > lost(&solid), "{} {}", lost(&explosive), lost(&solid));
}

/// Pressure and fire inside do not push the ship away by themselves; only gas
/// that streams out does, and that is little for such a heavy ship. The main
/// engine is off, or it would speed up the ship on purpose.
#[test]
fn pressure_inside_does_not_move_the_ship() {
    let mut w = World::new(&content(), Start { attack: Some((3, 1)), aim: 0.1, height: 0.0, ..START }).unwrap();
    w.ships[0].order(false, false, false);
    while w.time() < 4.5 {
        w.step();
    }
    let (mass, moved) = w.ships[0].built.shell.motion();
    let speed = moved * (1.0 / mass);
    assert!((speed - mechanics::space::v3(0.0, 0.0, START.other_speed)).length() < 1.5, "{speed:?}");
}
