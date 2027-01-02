//! The systems inside a ship: air ducts, sprinklers, radiators, steering jets, wings.

use mechanics::compartments::{NORMAL, OUTSIDE};
use mechanics::deckplan::Part;
use mechanics::space::{v3, V3, ZERO};
use ships::*;

/// A ship that nothing hits, with a calm crew.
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

fn living(s: &Vessel) -> Vec<u32> {
    (0..s.kinds.len() as u32).filter(|r| s.kinds[*r as usize].kind == "living").collect()
}

/// An undamaged ship keeps its air, its cooling, its wings and all its systems.
#[test]
fn a_whole_ship_stays_whole() {
    let mut w = quiet();
    run(&mut w, 4.0);
    let s = &w.ships[0];
    assert!(s.air() > 0.99 && s.cooled && s.reactor_on && s.steering.len() == 8, "{} {} {}", s.air(), s.cooled, s.steering.len());
    assert!(s.steering.iter().all(|j| !j.on && j.left > 24.0) && s.spin.length() < 0.004, "{:?}", s.spin);
    assert!(s.built.shell.torn.is_empty(), "{}", s.built.shell.torn.len());
}

/// Through the air ducts the empty front half draws air from the rest of the ship,
/// although the bulkhead is shut. With the ventilation stopped it does not.
#[test]
fn ducts_carry_air_past_a_shut_bulkhead() {
    let air = [true, false].map(|fans| {
        let mut w = quiet();
        let s = &mut w.ships[0];
        s.fans = fans;
        let half = *s.sections.iter().max().unwrap() / 2;
        s.part(half, true);
        run(&mut w, 1.5);
        let s = &mut w.ships[0];
        let bow: Vec<usize> = (0..s.kinds.len()).filter(|r| s.sections[*r] > half && !s.kinds[*r].is_tank()).collect();
        for r in &bow {
            let r = &mut s.rooms.rooms[*r];
            (r.gas, r.oxygen) = (0.1 * r.gas, 0.1 * r.oxygen);
        }
        run(&mut w, 5.0);
        let part = |of: fn(&mechanics::compartments::Room) -> f64| bow.iter().map(|r| of(&w.ships[0].rooms.rooms[*r])).sum::<f64>();
        part(|r| r.pressure() * r.built) / part(|r| NORMAL * r.built)
    });
    assert!(air[0] > air[1] + 0.01 && air[1] < 0.12, "{air:?}");
}

/// Sprinklers put out a fire that otherwise burns on, and leave water behind
/// that comes out of the tank.
#[test]
fn sprinklers_put_out_fire() {
    let end = [true, false].map(|on| {
        let mut w = quiet();
        let s = &mut w.ships[0];
        let room = living(s)[0] as usize;
        let r = &mut s.rooms.rooms[room];
        (r.fuel, r.mist, r.heat, r.burning) = (40.0, 0.5, 700.0, true);
        s.sprinklers[room] = on;
        run(&mut w, 6.0);
        let r = &w.ships[0].rooms.rooms[room];
        (r.burning, r.heat, r.water)
    });
    assert!(!end[0].0 && end[0].2 > 50.0 && (end[1].0 || end[1].1 > end[0].1 + 100.0), "{end:?}");
}

/// Without its radiators the reactor gets hotter, with them it stays cool.
#[test]
fn radiators_cool_the_reactor() {
    let mut w = quiet();
    run(&mut w, 0.5);
    assert!(w.ships[0].reactor_heat < 601.0);
    let s = &mut w.ships[0];
    let wings: Vec<u32> = (0..s.built.parts.len() as u32).filter(|p| s.built.parts[*p as usize] == Part::Wing).collect();
    wings.into_iter().for_each(|p| s.built.shell.tear_off(p));
    run(&mut w, 2.0);
    assert!(w.ships[0].reactor_heat > 650.0 && !w.ships[0].cooled, "{}", w.ships[0].reactor_heat);
}

/// Steering jets brake the spin of a ship. With empty tanks it spins on.
#[test]
fn steering_jets_stop_a_spin() {
    let spin = [true, false].map(|full| {
        let mut w = quiet();
        let s = &mut w.ships[0];
        if !full {
            s.steering.iter_mut().for_each(|j| j.left = 0.0);
        }
        let joints = &mut s.built.shell.joints;
        let mass: f64 = joints.iter().map(|j| j.mass).sum();
        let middle = joints.iter().fold(ZERO, |m: V3, j| m + j.at * (j.mass / mass));
        for j in joints.iter_mut() {
            j.speed += v3(0.0, 0.05, 0.0).cross(j.at - middle);
        }
        run(&mut w, 4.0);
        w.ships[0].spin.length()
    });
    assert!(spin[0] < 0.75 * spin[1] && spin[1] > 0.035, "{spin:?}");
}

/// The same jerk turns solar wings to splinters, while the cloth covers only give.
#[test]
fn solar_wings_shatter_and_cloth_gives() {
    let mut w = quiet();
    let shell = &mut w.ships[0].built.shell;
    let named = |shell: &mechanics::shell::Shell, name: &str| {
        let metal = shell.metals.iter().position(|m| m.name == name).unwrap() as u8;
        (0..shell.plates.len()).filter(|p| shell.plates[*p].metal == metal).collect::<Vec<_>>()
    };
    let lists = ["solar cell", "cloth"].map(|n| named(shell, n));
    // Only joints that nothing but the wing holds.
    let hull: std::collections::BTreeSet<u32> = w.ships[0].built.parts.iter().enumerate().filter(|p| *p.1 != Part::Wing).flat_map(|p| w.ships[0].built.shell.plates[p.0].corners).collect();
    let shell = &mut w.ships[0].built.shell;
    for list in &lists {
        let free: std::collections::BTreeSet<u32> = list.iter().flat_map(|p| shell.plates[*p].corners).filter(|c| !hull.contains(c)).collect();
        free.into_iter().for_each(|c| shell.joints[c as usize].speed += v3(0.0, 45.0, 0.0));
    }
    run(&mut w, 1.0);
    let shell = &w.ships[0].built.shell;
    let left = lists.map(|l| l.iter().filter(|p| shell.plates[**p].alive).count() as f64 / l.len() as f64);
    assert!(left[0] < 0.8 && left[1] > 0.95, "{left:?}");
    assert!(w.ships[0].rooms.openings.iter().all(|o| o.b != OUTSIDE || o.area < 0.2));
}

/// The map of openings has every door, between its two rooms, and a hatch to
/// space for every room that has an outer wall and is no tank. After an order the map shows the door
/// shut and the hatch open, torn metal beside a door does not move it, and a door that is torn out is marked as gone.
#[test]
fn doors_and_hatches_are_on_the_map() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut w = World::new(&content, START).unwrap();
    let s = &mut w.ships[0];
    let doors = s.built.doors.len();
    let map = s.openings();
    assert_eq!(map.len(), doors + (0..s.kinds.len()).filter(|r| !s.kinds[*r].is_tank() && s.hatch_of(*r as u32).is_some()).count());
    assert!(map.len() > doors + 50);
    for (d, row) in s.built.doors.iter().zip(&map) {
        assert!(s.built.sides[d.plate as usize].contains(&d.a) && s.built.sides[d.plate as usize].contains(&d.b));
        assert_eq!(row[..3], [0.0, d.a as f64, d.b as f64]);
        assert_eq!(row[7..], [1.0, 3.0]);
    }
    assert!(map[doors..].iter().all(|h| h[0] == 1.0 && h[2] == -1.0 && h[7..] == [0.0, 3.0]));
    let (d, room) = (0, map[doors][1] as usize);
    s.set_door(d, true);
    s.hatches[room] = true;
    for _ in 0..200_000 {
        if w.ships[0].openings()[d][7] == 0.0 && w.ships[0].openings()[doors][7] == 1.0 {
            break;
        }
        w.step();
    }
    let s = &mut w.ships[0];
    assert_eq!((s.openings()[d][7], s.openings()[doors][7]), (0.0, 1.0));
    let plate = s.built.doors[d].plate as usize;
    // Metal tears beside every door: each stays where it is on the map.
    for n in 0..doors {
        let c = s.built.shell.plates[s.built.doors[n].plate as usize].corners[0];
        s.built.shell.split(c, v3(1.0, 0.3, 0.2));
    }
    assert!(s.built.shell.joints.len() > s.homes.len());
    assert!(s.openings()[..doors].iter().zip(&map).all(|(now, old)| now[..7] == old[..7]));
    s.built.shell.plates[plate].alive = false;
    assert!(s.openings()[d][8] < 2.0);
}

/// The map of damage is empty for a new ship. A plate that is torn away, a shot
/// hole and a hole that the crew closed are on it, in the wall where they are.
#[test]
fn damage_is_on_the_map() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut w = World::new(&content, START).unwrap();
    let s = &mut w.ships[0];
    assert!(s.damage().is_empty());
    let hatch = *s.openings().iter().find(|o| o[0] == 1.0 && o[6] == 2.0).unwrap();
    let plate = s.hatch_of(hatch[1] as u32).unwrap();
    for u in [0.5, 1.0] {
        s.strike.holes.push(mechanics::strike::Hole { plate, u, v: 0.5, radius: 0.1, time: 0.0 });
    }
    let map = s.damage();
    assert_eq!(map[0], [1.0, hatch[1], -1.0, hatch[3], hatch[4], hatch[5], 2.0, 0.1]);
    // The second one is at the edge, half a plate further along the ship or up.
    let off = (map[1][3] - map[0][3]).abs() + (map[1][4] - map[0][4]).abs();
    assert!((off - 0.5).abs() < 0.1, "{off}");
    s.built.shell.plates[plate as usize].alive = false;
    let map = s.damage();
    assert_eq!((map.len(), map[0][0], map[0][7].round()), (1, 0.0, 1.0));
}

/// Every pod hangs on the map beside its own room, at the side of the ship.
#[test]
fn pods_are_on_the_map() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let w = World::new(&content, START).unwrap();
    let s = &w.ships[0];
    assert!(!s.pods.is_empty());
    for p in &s.pods {
        let at = s.pod_place(p);
        assert_eq!(at[0], p.room as f64);
        assert!(s.built.sides[p.plate as usize].contains(&p.room) && s.built.sides[p.plate as usize].contains(&OUTSIDE));
        assert!(at[3] < 3.0 || at[3] > 7.0, "{at:?}");
    }
}

/// In every line of a whole ship something flows, from the source on without gaps.
#[test]
fn lines_flow_from_their_source() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let w = World::new(&content, START).unwrap();
    for which in 0..6 {
        let list = w.ships[0].system(which);
        assert!(list.iter().any(|s| s[7] == 0.0), "{which}");
        for s in list.iter().filter(|s| s[6] == 1.0 && s[7] > 0.0) {
            assert!(list.iter().any(|t| t[6] == 1.0 && t[3..6] == s[..3] && t[7] == s[7] - 1.0), "{which}: {s:?}");
        }
    }
}
