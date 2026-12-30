use mechanics::space::{v3, V3};
use street::{scene::SolidId, world::Hit, Command, World};

fn world() -> World {
    World::new(
        include_str!("../../../content/materials.txt"),
        include_str!("../../../content/ammo.txt"),
        include_str!("../../../content/weapons.txt"),
        include_str!("../../../content/holds.txt"),
        include_str!("../../../content/street_car.txt"),
        include_str!("../../../content/street_house.txt"),
    )
    .unwrap()
}

/// Turns the player until the crosshair is on this point.
fn aim_at(w: &mut World, target: V3) {
    w.command(Command::Stance { sprint: false, crouch: false, aim: true });
    for _ in 0..30 {
        let v = w.view();
        let (d, l) = ((target - v.camera).unit(), v.look);
        let yaw = w.player.yaw + (l.x * d.z - l.z * d.x) * -1.0;
        let pitch = w.player.pitch + d.y - l.y;
        w.command(Command::Look { yaw, pitch });
    }
}

fn settle(w: &mut World) {
    w.step();
    while w.shooting() {
        w.step();
    }
}

fn shoot(w: &mut World, target: V3) -> Vec<Hit> {
    // Let the last kick die down first.
    for _ in 0..3000 {
        w.step();
    }
    let known = w.hits.len();
    aim_at(w, target);
    w.command(Command::Automatic(false));
    w.command(Command::Trigger(true));
    w.command(Command::Trigger(false));
    while !w.shooting() {
        w.step();
    }
    settle(w);
    w.hits[known..].to_vec()
}

fn name<'a>(w: &'a World, h: &Hit) -> &'a str {
    &w.scene.solids[h.solid.0].name
}

fn stuff<'a>(w: &'a World, h: &Hit) -> &'a str {
    &w.scene.stuff_of(h.solid).name
}

fn wait(w: &mut World, seconds: f64) {
    let end = w.time + (seconds * 1e6) as u64;
    while w.time < end {
        w.step();
    }
}

/// A shot into the car door leaves a real opening: looking along the bullet's
/// path, the sheet is no longer in the way, but a hand's width beside it still is.
#[test]
fn a_shot_leaves_a_real_hole_in_the_door() {
    let mut w = world();
    let h = shoot(&mut w, v3(0.4, 0.7, 0.83));
    assert!(name(&w, &h[0]).starts_with("front door skin"), "{}", name(&w, &h[0]));
    let way = (h[0].exit - h[0].entry).unit();
    let seen = |w: &World, p: V3| w.scene.look(p - way * 0.02, way, 0.05).map(|l| l.1);
    assert_ne!(seen(&w, h[0].entry), Some(h[0].solid));
    assert_eq!(seen(&w, h[0].entry + v3(0.08, 0.0, 0.0)), Some(h[0].solid));
}

/// The bullet goes through the car and damages the house behind it.
#[test]
fn bullets_go_through_the_car_into_the_house() {
    let mut w = world();
    let h = shoot(&mut w, v3(0.4, 0.7, 0.83));
    assert!(h.iter().any(|h| name(&w, h) == "brick"));
}

/// One bullet does not get through both brick layers. Enough bullets on the same
/// spot do, because each one makes the hole deeper.
#[test]
fn a_wall_stops_one_bullet_but_not_twenty() {
    let mut w = world();
    let spot = v3(3.85, 1.3, -3.4);
    let h = shoot(&mut w, spot);
    assert!(["red brick", "mortar"].contains(&stuff(&w, &h[0])));
    let behind = |h: &Hit| h.exit.z < -3.70 + 0.0 && !h.stuck && h.exit.z < -3.79;
    assert!(!h.iter().any(behind));
    let through = (0..20).any(|_| shoot(&mut w, spot).iter().any(behind) || w.scene.look(spot + v3(0.0, 0.0, 0.1), v3(0.0, 0.0, -1.0), 0.6).is_none());
    assert!(through);
}

/// Behind the red brick there is a cavity and then white silicate brick.
#[test]
fn the_wall_has_two_layers() {
    let w = world();
    let look = |z: f64| {
        let l = w.scene.look(v3(3.9, 1.3375, z), v3(0.0, 0.0, -1.0), 1.0).unwrap();
        (w.scene.stuff_of(l.1).name.clone(), z - l.0)
    };
    let (outer, z) = look(-3.0);
    assert!(outer == "red brick" && (z + 3.4).abs() < 0.01, "{outer} {z}");
    let (inner, z) = look(-3.53);
    assert!(inner == "silicate brick" && (z + 3.58).abs() < 0.01, "{inner} {z}");
}

/// No bullet ever comes out of something with more energy than it went in with.
#[test]
fn bullets_only_lose_energy() {
    let mut w = world();
    for i in 0..60 {
        let p = v3(-2.0 + 0.067 * i as f64, 0.4 + 0.017 * i as f64, 0.8);
        for h in shoot(&mut w, p) {
            assert!(h.after <= h.before * 1.001 && h.before < 2300.0, "{h:?}");
        }
    }
    assert!(w.hits.len() > 150, "{}", w.hits.len());
}

/// A hit fuel tank leaks down to the hole and not further, and every drop that
/// left the tank lies on the ground.
#[test]
fn the_fuel_tank_leaks_down_to_the_hole() {
    let mut w = world();
    let full = w.scene.vessels[0].tank.volume();
    for y in [0.36, 0.38, 0.40] {
        shoot(&mut w, v3(-1.85, y, 0.8));
    }
    let leaks = w.leaks.iter().filter(|l| w.scene.vessels[l.tank.0].name == "fuel").count();
    assert!(leaks > 0, "{:?}", w.hits.iter().map(|h| name(&w, h)).collect::<Vec<_>>());
    wait(&mut w, 1500.0);
    let t = &w.scene.vessels[0].tank;
    let lowest = t.holes.iter().map(|h| h.height).fold(9.0, f64::min);
    assert!((t.level - lowest).abs() < 0.004, "{} {lowest}", t.level);
    let spilled: f64 = w.puddles.iter().filter(|p| w.scene.stuff[p.liquid.0].name == "petrol").map(|p| p.volume).sum();
    assert!((full - t.volume() - spilled).abs() < 1e-6 && spilled > 1e-3);
}

/// Hot coolant on the exhaust steams at once. Without coolant the idling engine
/// slowly overheats, smokes, and stops. An undamaged engine runs for ever.
#[test]
fn a_shot_engine_steams_overheats_and_stops() {
    let mut w = world();
    wait(&mut w, 900.0);
    assert!(w.engine.running && w.engine.heat < 95.0 && w.engine.steam == 0.0);
    for i in 0..4 {
        shoot(&mut w, v3(1.67 + 0.01 * i as f64, 0.45, 0.8));
        shoot(&mut w, v3(1.0 + 0.5 * i as f64 * 0.1, 0.5, 0.8));
        shoot(&mut w, v3(1.2 + 0.06 * i as f64, 0.76, 0.8));
        shoot(&mut w, v3(2.0, 0.40 + 0.03 * i as f64, 0.8));
    }
    assert!(w.leaks.iter().any(|l| w.scene.vessels[l.tank.0].name == "cooling"),
        "{:?}", w.hits.iter().map(|h| name(&w, h)).collect::<Vec<_>>());
    wait(&mut w, 0.1);
    assert!(w.engine.steam > 0.0);
    wait(&mut w, 1500.0);
    assert!(!w.engine.running && w.engine.heat > 100.0);
}

/// Hardened side windows fall apart after one hit; the shards fall down.
#[test]
fn side_windows_fall_apart() {
    let mut w = world();
    let h = shoot(&mut w, v3(0.3, 1.1, 0.73));
    assert_eq!(stuff(&w, &h[0]), "hardened glass");
    // Nothing of it is left in the frame, and the shards lie on the ground.
    wait(&mut w, 4.0);
    assert!(!w.scene.solids.iter().any(|s| s.name == "front side window" && !s.gone && s.body.is_none() && s.low.z > 0.0));
    let shards: Vec<_> = w.loose.bodies.iter().filter(|b| b.alive && w.scene.solids[b.parts[0] as usize].name == "front side window").collect();
    assert!(shards.len() > 10 && shards.iter().all(|b| b.at.y < 0.95), "{}", shards.len());
}

/// With the sights on 100 m, the bullet hits lower at 200 m than at 100 m.
#[test]
fn bullets_drop_with_distance() {
    let drop = |d: f64| {
        let mut w = world();
        w.command(Command::Teleport(d));
        let target = v3(3.9, 1.3, -3.4);
        let sum: f64 = (0..12).map(|_| shoot(&mut w, target)[0].entry.y - target.y).sum();
        sum / 12.0
    };
    let (near, far) = (drop(96.6), drop(196.6));
    assert!(near.abs() < 0.12, "{near}");
    assert!((-0.60..-0.15).contains(&(far - near)), "{near} {far}");
}

/// Holding the trigger makes the rifle climb, and it settles again afterwards.
#[test]
fn a_burst_climbs() {
    let mut w = world();
    let start = w.view().barrel.y;
    w.command(Command::Trigger(true));
    let mut top = start;
    for _ in 0..200_000 {
        w.step();
        top = top.max(w.view().barrel.y);
        if w.bullets.len() > 9 {
            break;
        }
    }
    w.command(Command::Trigger(false));
    // Ten shots at 600 a minute take nine tenths of a second.
    assert!((880_000..=920_000).contains(&w.time), "{}", w.time);
    assert!(top - start > 0.015, "{}", top - start);
    wait(&mut w, 4.0);
    assert!((w.view().barrel.y - start).abs() < 0.006);
}

/// You cannot walk through the car, but you can walk in through the front door.
#[test]
fn the_car_blocks_and_the_door_is_open() {
    let mut w = world();
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    wait(&mut w, 8.0);
    assert!(w.player.body.feet.z > 0.9, "{:?}", w.player.body.feet);
    let mut w = world();
    w.player.body.feet = v3(2.92, 0.0, 6.0);
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    wait(&mut w, 4.0);
    let z = w.player.body.feet.z;
    assert!((-9.0..-5.0).contains(&z), "{z}");
}

/// The same commands at the same moments give exactly the same world.
#[test]
fn same_commands_same_result() {
    let run = || {
        let mut w = world();
        w.command(Command::Look { yaw: 0.03, pitch: -0.06 });
        w.command(Command::Move { ahead: 0.3, side: 1.0 });
        w.command(Command::Trigger(true));
        wait(&mut w, 2.0);
        w.fingerprint()
    };
    assert_eq!(run(), run());
}

fn solid(w: &World, name: &str) -> SolidId {
    SolidId(w.scene.solids.iter().position(|s| s.name == name).unwrap())
}

/// Shoot the legs from under the table and the table top falls to the floor.
#[test]
fn a_table_without_legs_falls() {
    let mut w = world();
    let top = solid(&w, "table top");
    for leg in ["table leg a", "table leg b", "table leg c", "table leg d"] {
        let id = solid(&w, leg);
        let s = &w.scene.solids[id.0];
        let middle = (s.low + s.high) * 0.5;
        w.cut(id, &mechanics::carve::beam(middle - v3(1.0, 0.0, 0.0), middle + v3(1.0, 0.0, 0.0), 0.06, 8));
    }
    wait(&mut w, 3.0);
    let b = &w.loose.bodies[w.scene.solids[top.0].body.expect("still up")];
    assert!(b.at.y < 0.7 && b.asleep, "{:?}", b.at);
}

/// With only two legs on one side left, the table tips over instead of hanging
/// in the air.
#[test]
fn a_table_on_two_legs_tips_over() {
    let mut w = world();
    let top = solid(&w, "table top");
    for leg in ["table leg a", "table leg b"] {
        let id = solid(&w, leg);
        let s = &w.scene.solids[id.0];
        let middle = (s.low + s.high) * 0.5;
        w.cut(id, &mechanics::carve::beam(middle - v3(1.0, 0.0, 0.0), middle + v3(1.0, 0.0, 0.0), 0.06, 8));
    }
    wait(&mut w, 3.0);
    let b = w.scene.solids[top.0].body.expect("still up");
    assert!(w.loose.bodies[b].table.of(v3(0.0, 1.0, 0.0)).y < 0.95);
}

/// A shot at the road from far away at a flat angle bounces off and flies on.
/// Straight down it stays in the ground.
#[test]
fn flat_shots_bounce_off_the_ground() {
    let fly = |pitch: f64| {
        let mut w = world();
        w.command(Command::Teleport(30.0));
        // Turned away from the car and the house.
        w.command(Command::Look { yaw: 1.57, pitch });
        w.command(Command::Automatic(false));
        w.command(Command::Trigger(true));
        w.command(Command::Trigger(false));
        while !w.shooting() {
            w.step();
        }
        let mut lowest = 9.0f64;
        let mut after = 0.0f64;
        while w.shooting() {
            w.step();
            let b = &w.bullets[0];
            lowest = lowest.min(b.t.at.y);
            if lowest < 0.0 {
                after = after.max(b.t.at.y);
            }
        }
        after
    };
    assert!(fly(-0.05) > 0.5, "{}", fly(-0.05));
    assert!(fly(-1.0) < 0.01);
}

/// Damage only moves weight around: what falls out and what stays together never
/// weigh more than the undamaged scene, and little of it is lost as dust.
#[test]
fn weight_is_not_made_from_nothing() {
    let mut w = world();
    let weigh = |w: &World| -> f64 {
        (0..w.scene.solids.len()).map(SolidId).filter(|&i| w.scene.solids[i.0].liquid_of.is_none())
            .map(|i| w.scene.pieces(i).iter().map(|p| p.shape.volume()).sum::<f64>() * w.scene.stuff_of(i).density).sum()
    };
    let before = weigh(&w);
    for i in 0..12 {
        shoot(&mut w, v3(3.8 + 0.01 * i as f64, 1.2 + 0.02 * i as f64, -3.4));
    }
    let after = weigh(&w);
    assert!(after < before && after > before - 3.0, "{}", before - after);
    assert!(w.loose.bodies.len() > 10);
}
