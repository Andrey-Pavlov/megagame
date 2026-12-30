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
