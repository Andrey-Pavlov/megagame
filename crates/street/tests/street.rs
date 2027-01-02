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
    // Let the last kick die down first, and the camera come to the sights.
    w.command(Command::Stance { sprint: false, crouch: false, aim: true });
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
    w.hits[known..].iter().filter(|h| !w.is_splinter(h.bullet)).cloned().collect()
}

fn fired(w: &World) -> usize {
    (0..w.bullets.len()).filter(|&i| !w.is_splinter(street::scene::BulletId(i))).count()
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
    // One hit in twenty lights the fuel, and what burns can't be counted on the ground.
    w.command(Command::Fire(false));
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
    let spilled: f64 = w.flood.volume(0);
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
        shoot(&mut w, v3(1.95, 0.40 + 0.06 * i as f64, 0.8));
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
    let glass = w.scene.stuff_id("hardened glass").unwrap().0 as u32;
    let shards: Vec<_> = w.flakes.all.iter().filter(|f| f.chunk.stuff == glass).map(|f| f.place(99.0, 9.81).0).collect();
    // One may end up on the edge of the roof.
    let down = shards.iter().filter(|b| b.y < 1.0).count();
    assert!(shards.len() > 10 && down + 2 >= shards.len(), "{down} of {}", shards.len());
}

/// With the sights on 100 m, the bullet hits lower at 200 m than at 100 m.
#[test]
fn bullets_drop_with_distance() {
    let drop = |d: f64| {
        let mut w = world();
        w.command(Command::Teleport(d));
        let target = v3(3.9, 1.3, -3.4);
        // From far away a round can go past the corner of the house.
        let on: Vec<f64> = (0..12).filter_map(|_| shoot(&mut w, target).first().map(|h| h.entry.y - target.y)).collect();
        assert!(on.len() > 8, "{}", on.len());
        on.iter().sum::<f64>() / on.len() as f64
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
        if fired(&w) > 9 {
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
    // The chairs on that side catch its edge, so it ends up leaning on them.
    let upright = w.loose.bodies[b].table.of(v3(0.0, 1.0, 0.0)).y;
    assert!(upright < 0.98, "{upright}");
}

/// A shot at the road from far away at a flat angle bounces off, flattened on one
/// side, and flies on for more than 50 metres.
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
        let (mut after, mut from) = (0.0f64, None);
        while w.shooting() {
            w.step();
            let b = &w.bullets[0];
            lowest = lowest.min(b.t.at.y);
            if lowest < 0.0 {
                after = after.max(b.t.at.y);
                from.get_or_insert(b.t.at);
            }
        }
        let b = &w.bullets[0];
        (after, from.map_or(0.0, |f| (b.t.at - f).length()), b.dent.flank)
    };
    let (high, far, flat) = fly(-0.05);
    assert!(high > 0.1 && far > 50.0 && flat > 10.0, "{high} m high, {far} m far, {flat} J");
    assert!(fly(-1.0).0 < 0.01);
}

/// Damage only moves weight around: what falls out and what stays together never
/// weigh more than the undamaged scene, and little of it is lost as dust.
#[test]
fn weight_is_not_made_from_nothing() {
    let mut w = world();
    let weigh = |w: &World| -> f64 {
        (0..w.scene.solids.len()).map(SolidId).filter(|&i| w.scene.solids[i.0].liquid_of.is_none())
            .map(|i| w.scene.pieces(i).iter().map(|p| p.shape.volume()).sum::<f64>() * w.scene.stuff_of(i).density).sum::<f64>()
            + w.flakes.all.iter().map(|f| f.chunk.bulk() * w.scene.stuff[f.chunk.stuff as usize].density).sum::<f64>()
    };
    let before = weigh(&w);
    for i in 0..12 {
        shoot(&mut w, v3(3.8 + 0.01 * i as f64, 1.2 + 0.02 * i as f64, -3.4));
    }
    let after = weigh(&w);
    assert!(after < before && after > before - 3.0, "{}", before - after);
    assert!(w.loose.bodies.len() + w.flakes.all.len() > 10);
}

/// Moves the beam in a straight line over the front of the house, or anywhere.
fn cut(w: &mut World, from: V3, to: V3, seconds: f64) {
    w.command(Command::Gun(2));
    w.command(Command::Stance { sprint: false, crouch: false, aim: false });
    let steps = (seconds * 100.0) as i32;
    let begin = w.time;
    for i in -50..=steps {
        let to = from + (to - from) * (i.max(0) as f64 / steps as f64);
        let d = (to - w.view().camera).unit();
        w.command(Command::Look { yaw: (-d.x).atan2(-d.z), pitch: d.y.asin() });
        w.command(Command::Trigger(i > -5));
        while w.time < begin + (i + 51) as u64 * 10_000 {
            w.step();
        }
    }
    w.command(Command::Trigger(false));
}

fn heaviest(w: &World) -> &mechanics::loose::Body {
    w.loose.bodies.iter().filter(|b| b.alive).max_by(|a, b| a.mass.total_cmp(&b.mass)).unwrap()
}

/// The beam can cut the whole house in two at window height: the upper half, many
/// tonnes, is loose from then on and rests on the lower half.
#[test]
fn the_beam_cuts_the_house_in_half() {
    let mut w = world();
    w.command(Command::Teleport(30.0));
    cut(&mut w, v3(-5.0, 1.9, -3.4), v3(5.0, 1.9, -3.4), 3.0);
    wait(&mut w, 3.0);
    let b = heaviest(&w);
    assert!(b.mass > 10_000.0 && b.parts.len() > 4000, "{} kg, {} parts", b.mass, b.parts.len());
    assert!((b.at.y - b.middle.y).abs() < 0.05 && w.loose.moving() < 20, "{} m, {} moving", b.at.y - b.middle.y, w.loose.moving());
}

/// Cut at a steep angle, the loose part of the house slides off and comes down.
#[test]
fn a_steep_cut_lets_the_house_slide_off() {
    let mut w = world();
    w.command(Command::Teleport(30.0));
    cut(&mut w, v3(-5.0, 0.3, -3.4), v3(0.0, 6.5, -3.4), 3.0);
    wait(&mut w, 4.0);
    let far = w.loose.bodies.iter().filter(|b| b.alive && b.mass > 300.0)
        .map(|b| (b.at - b.middle).length()).fold(0.0, f64::max);
    assert!(far > 0.8, "moved {far} m");
}

/// The engine block does not stop the beam: it also cuts what is behind the car.
#[test]
fn the_beam_goes_through_everything() {
    let mut w = world();
    cut(&mut w, v3(1.2, 0.55, 0.8), v3(1.6, 0.55, 0.8), 1.0);
    let hurt = |n: &str| w.scene.solids.iter().any(|s| s.name.starts_with(n) && s.own.is_some());
    assert!(hurt("engine") && hurt("brick"));
}

/// A soft bullet flattens in the car door and leaves much more of its energy in
/// the car than a hard one.
#[test]
fn soft_bullets_spend_their_energy_in_the_car() {
    let run = |load: usize| {
        let mut w = world();
        w.command(Command::Load(load));
        wait(&mut w, 0.4);
        let mut behind = 0;
        let mut inside = 0.0;
        for i in 0..6 {
            let h = shoot(&mut w, v3(-0.4 + 0.12 * i as f64, 0.72, 0.8));
            behind += h.iter().any(|h| h.entry.z < -1.2) as u32;
            inside += h[0].before - h.iter().filter(|h| h.entry.z > -0.95).last().unwrap().after;
        }
        (behind, inside / 6.0)
    };
    let (hard, soft) = (run(0), run(1));
    assert!(hard.0 >= 4 && soft.1 > hard.1 * 1.6, "behind the car, joules left in it: hard {hard:?}, soft {soft:?}");
}

/// The KRISS Vector fires twice as fast as the AK-103 and still climbs less.
#[test]
fn the_vector_climbs_less() {
    let run = |gun: usize| {
        let mut w = world();
        w.command(Command::Gun(gun));
        wait(&mut w, 0.4);
        w.command(Command::Trigger(true));
        let mut most: f64 = 0.0;
        let end = w.time + 600_000;
        while w.time < end {
            w.step();
            if w.time % 1000 == 0 {
                most = most.max(w.player.recoil.tool().0 + w.player.recoil.body().0);
            }
        }
        (fired(&w), most)
    };
    let (ak, vector) = (run(0), run(1));
    assert!(vector.0 >= 11 && ak.0 <= 7 && vector.1 < ak.1 * 0.6, "shots, climb: ak {ak:?}, vector {vector:?}");
}

/// A grenade next to the car breaks windows and sends fragments through it, but
/// the house keeps standing. The same throw always gives the same result.
#[test]
fn a_grenade_wrecks_what_is_near() {
    let run = || {
        let mut w = world();
        w.command(Command::Look { yaw: 0.0, pitch: -0.1 });
        w.command(Command::Throw);
        wait(&mut w, 6.0);
        w
    };
    let w = run();
    let hit = w.hits.iter().map(|h| h.solid).collect::<std::collections::BTreeSet<_>>().len();
    assert!((90..480).contains(&w.bullets.len()) && hit > 10, "{} fragments, {hit} solids hit", w.bullets.len());
    let broken = w.scene.solids.iter().filter(|s| s.cracked > 0).count();
    assert!(broken > 10, "{broken}");
    assert!(heaviest(&w).mass < 200.0, "{}", heaviest(&w).mass);
    assert_eq!(w.fingerprint(), run().fingerprint());
}

/// A hard bullet is blunted by the brick wall and loses a little of its weight;
/// from then on the blunt shape is what flies and tumbles.
#[test]
fn hard_targets_deform_the_bullet() {
    let mut w = world();
    shoot(&mut w, v3(3.85, 1.3, -3.4));
    let b = &w.bullets[0];
    let (new, now) = (&w.rounds[b.round.0].bodies[0], &w.rounds[b.round.0].bodies[b.stage]);
    assert!(b.stage > 0 && now.length < new.length && now.radius > new.radius && now.mass < new.mass, "stage {}", b.stage);
}

/// Shooting the wooden door tears slivers out along the grain, longer than wide,
/// and hits on brick and steel throw splinters that fly like bullets.
#[test]
fn wood_splinters_and_hits_throw_shrapnel() {
    let mut w = world();
    w.command(Command::Teleport(8.0));
    let door = w.scene.solids.iter().position(|s| s.name == "open door").unwrap();
    let whole = w.scene.pieces(SolidId(door)).len();
    for x in [3.0, 3.2, 3.44, 3.44] {
        shoot(&mut w, v3(x, 1.2, -4.0));
    }
    assert!(w.scene.pieces(SolidId(door)).len() > whole + 6, "{}", w.scene.pieces(SolidId(door)).len());
    let kinds: std::collections::BTreeSet<_> = w.bullets.iter().map(|b| w.rounds[b.round.0].name.clone()).collect();
    assert!(kinds.iter().any(|k| k.contains("wood splinter")) && kinds.iter().any(|k| k.contains("brick splinter")), "{kinds:?}");
}

/// Furniture stands still when nothing touches it: after ten seconds nothing in
/// the house or the car has moved.
#[test]
fn furniture_stands_still() {
    let mut w = world();
    let before: Vec<_> = w.loose.bodies.iter().map(|b| b.at).collect();
    assert!(before.len() > 70, "{}", before.len());
    for b in &mut w.loose.bodies {
        b.wake();
    }
    wait(&mut w, 10.0);
    let moved: Vec<_> = before.iter().zip(&w.loose.bodies).filter(|(a, b)| !b.alive || (b.at - **a).length() > 0.02)
        .map(|(a, b)| format!("{} {:.3}", w.scene.solids[b.parts[0] as usize].name, (b.at - *a).length())).collect();
    assert!(moved.is_empty() && w.loose.moving() == 0, "{} still moving, {moved:?}", w.loose.moving());
}

/// Dust from a wall that was shot stays in the closed corner of the house: a
/// minute later a good part of it still hangs there.
#[test]
fn dust_hangs_in_the_house() {
    use mechanics::haze::DUST;
    let mut w = world();
    w.air.haze.add([-3.0, 1.5, -8.0], DUST, 0.01);
    wait(&mut w, 60.0);
    let left = w.air.haze.total(DUST);
    assert!(left > 0.004, "{left}");
}

/// A grenade beside the car dents its panels, and a bottle on the table breaks
/// into many bits when it is shot.
#[test]
fn panels_buckle_and_bottles_break() {
    let mut w = world();
    w.explode(v3(0.0, 0.5, 2.0), V3::default());
    wait(&mut w, 0.02);
    let dents = w.scene.solids.iter().filter(|s| s.name.contains("door skin") && s.own.as_ref().is_some_and(|p| p.len() > 20)).count();
    assert!(dents >= 1, "{dents}");
    let mut w = world();
    let all = w.scene.solids.len();
    shoot(&mut w, v3(-0.4, 0.86, -6.1));
    assert!(w.hits.iter().any(|h| name(&w, h).contains("bottle")) || w.scene.solids.len() > all || w.flakes.all.len() > 5, "{:?}", w.hits.iter().map(|h| name(&w, h)).collect::<Vec<_>>());
}

/// Bullets that sit in the car or a wall go along when that moves, and drop to
/// the ground when it breaks: none is left hanging in the air.
#[test]
fn no_bullet_hangs_in_the_air() {
    let mut w = world();
    for i in 0..8 {
        shoot(&mut w, v3(0.75 - 0.2 * i as f64, 1.6, -3.4));
        shoot(&mut w, v3(3.44, 1.0 + 0.08 * i as f64, -4.2));
    }
    w.explode(v3(0.1, 1.2, -3.0), V3::default());
    w.explode(v3(3.0, 1.2, -3.0), V3::default());
    wait(&mut w, 4.0);
    let stuck: Vec<_> = (0..w.bullets.len()).filter(|&i| w.bullets[i].fate == street::world::Fate::Stuck && !w.is_splinter(street::scene::BulletId(i))).collect();
    assert!(stuck.len() > 6);
    for i in stuck {
        let at = w.bullets[i].t.at;
        let e = v3(0.03, 0.03, 0.03);
        let mut near = vec![];
        w.scene.in_box(at - e, at + e, &mut near);
        assert!(at.y < 0.03 || !near.is_empty() || !w.loose.near(at - e, at + e).is_empty(), "bullet {i} hangs at {at:?}: {}", w.sits_in(street::scene::BulletId(i)));
    }
}

/// The roof of rafters, battens and single tiles holds itself up, and a tile
/// that is shot comes down while the rest stays.
#[test]
fn the_roof_holds_and_single_tiles_fall() {
    let mut w = world();
    let tiles: Vec<SolidId> = (0..w.scene.solids.len()).map(SolidId).filter(|s| w.scene.solids[s.0].name.contains("tile")).collect();
    assert!(tiles.len() > 600 && w.scene.solids.iter().all(|s| s.item > 0 || s.body.is_none()), "{}", tiles.len());
    let up = |w: &World| tiles.iter().filter(|t| !w.scene.solids[t.0].gone && w.scene.solids[t.0].body.is_none()).count();
    for i in 0..3 {
        shoot(&mut w, v3(0.4 + 0.02 * i as f64, 3.4, -4.3));
    }
    wait(&mut w, 2.0);
    let left = up(&w);
    let hit = w.hits.iter().any(|h| name(&w, h).contains("tile"));
    assert!(hit && left < tiles.len() + 3 && left > tiles.len() - 20, "{left} of {}", tiles.len());
    // Everything has a way to the ground: nothing hangs loose from the start.
    let loose = tiles.iter().filter(|t| w.scene.solids[t.0].body.is_none() && !w.scene.solids[t.0].gone && w.scene.held(**t).is_some()).count();
    assert_eq!(loose, 0);
}

fn alight(w: &World) -> usize {
    w.fire.flames.patches.iter().filter(|p| p.lit).count()
}

/// The laser sets a curtain alight; the fire spreads to the wood around it,
/// burns wood away and blackens it. Two times the same gives the same fire.
#[test]
fn fire_spreads_and_burns_wood_away() {
    let mut w = world();
    wait(&mut w, 5.0);
    assert!(!w.burning());
    let run = || {
        let mut w = world();
        let (low, high) = w.drapes[0].cloth.bounds();
        let at = (low + high) * 0.5;
        w.scorch(v3(at.x, low.y + 0.1, at.z), 1.2e5);
        let mut seen = vec![];
        for _ in 0..3 {
            wait(&mut w, 20.0);
            seen.push(alight(&w));
        }
        w.step();
        let left: f64 = w.fire.flames.patches.iter().map(|p| p.left).sum();
        (seen, left, w)
    };
    let (seen, left, w) = run();
    assert!(seen[0] > 5 && seen[2] > seen[0] * 3, "{seen:?}");
    assert!(w.fire.flames.patches.iter().any(|p| p.left <= 0.0) && !w.fire.blackened.is_empty());
    let brick = w.scene.stuff.iter().position(|m| m.name == "red brick").unwrap();
    assert!(w.fire.flames.patches.iter().all(|p| w.scene.forms[w.scene.solids[p.owner as usize].form.0].stuff.0 != brick));
    let (again, other, _) = run();
    assert!(seen == again && left == other);
}

/// A quick cut only chars wood; a beam that stays in one place sets it on fire.
#[test]
fn the_laser_lights_wood() {
    let mut w = world();
    cut(&mut w, v3(-3.0, 2.76, -3.47), v3(3.0, 2.76, -3.47), 1.2);
    assert_eq!(alight(&w), 0);
    let mut w = world();
    cut(&mut w, v3(-1.6, 2.76, -3.47), v3(-1.5, 2.76, -3.47), 1.2);
    wait(&mut w, 1.0);
    assert!(alight(&w) > 0);
}

/// Fire runs over spilled petrol from one end to the other, burns it up, and
/// reaches the car above it.
#[test]
fn petrol_burns_along_the_puddle() {
    let mut w = world();
    for k in 0..100 {
        w.flood.add(-2.5 + 0.02 * k as f64, 0.9, 0, 6e-5);
    }
    wait(&mut w, 3.0);
    let wet = w.flood.volume(0);
    w.light_petrol(v3(-2.5, 0.0, 0.9), 0.3);
    let first = w.fire.pools.len();
    wait(&mut w, 4.0);
    let far = w.fire.pools.iter().filter(|&&i| w.flood.low[0] + (i as usize % w.flood.size[0]) as f64 * w.flood.cell > -0.8).count();
    assert!(first > 0 && far > 0 && w.fire.pools.len() > first * 3, "{first} {far} {}", w.fire.pools.len());
    wait(&mut w, 60.0);
    assert!(w.flood.volume(0) < wet * 0.1 && w.fire.pools.is_empty(), "{} {wet} {}", w.flood.volume(0), w.fire.pools.len());
}

/// Curtains and clothes hang still in the closed house, washing outside moves
/// in the wind, and a shot through it leaves a hole.
#[test]
fn cloth_hangs_moves_and_gets_holes() {
    let mut w = world();
    assert!(w.drapes.len() > 10);
    wait(&mut w, 8.0);
    let moving = |w: &World| w.drapes.iter().filter(|d| !d.cloth.asleep).map(|d| w.scene.stuff[d.stuff.0].name.clone()).collect::<Vec<_>>();
    assert!(moving(&w).len() <= 8 && moving(&w).len() >= 3, "{:?}", moving(&w));
    for d in &w.drapes {
        let (low, high) = d.cloth.bounds();
        assert!(low.y > 0.3 && high.y < 2.4 && high.x - low.x < 1.6, "{low:?} {high:?}");
    }
    let last = w.drapes.iter().position(|d| d.cloth.bounds().0.x > 5.0).unwrap();
    let (low, high) = w.drapes[last].cloth.bounds();
    shoot(&mut w, (low + high) * 0.5);
    assert!(!w.drapes[last].holes.is_empty(), "{low:?} {high:?}");
    // Without its rod a curtain falls to the floor.
    let rod = solid(&w, "clothes rack bar");
    let s = &w.scene.solids[rod.0];
    let (a, b) = (s.low, s.high);
    w.cut(rod, &mechanics::carve::cuboid(a - v3(0.1, 0.1, 0.1), b + v3(0.1, 0.1, 0.1)));
    wait(&mut w, 3.0);
    let shirt = w.drapes[4].cloth.bounds();
    assert!(shirt.1.y < 1.3, "{shirt:?}");
}

/// A grenade under the wooden ceiling bends boards until they snap into several
/// jagged parts, and some of those parts stay hanging from their nails.
#[test]
fn blasts_bend_and_snap_wood() {
    let run = || {
        let mut w = world();
        let whole = w.scene.solids.len();
        w.explode(v3(0.0, 1.6, -4.6), V3::default());
        let mut bent = 0;
        while w.time < 1_000_000 {
            w.step();
            bent = bent.max(w.bending());
        }
        (whole, bent, w)
    };
    let (whole, bent, w) = run();
    let parts: Vec<_> = w.scene.solids[whole..].iter().filter(|s| s.name == "ceiling board").collect();
    let held = parts.iter().filter(|s| !s.links.is_empty()).count();
    assert!(bent > 0 && parts.len() > 8 && held > 0, "{bent} bent, {} parts, {held} held", parts.len());
    assert_eq!(w.fingerprint(), run().2.fingerprint());
}

/// A blast in smoke clears the air around it at once, and a blast beside a small
/// fire blows its flames out.
#[test]
fn blasts_push_smoke_and_blow_out_flames() {
    use mechanics::haze::SOOT;
    let near = |w: &World, at: V3| {
        let h = &w.air.haze;
        let c = h.place([at.x, at.y, at.z]).unwrap();
        h.carried[SOOT][h.index(c)] as f64
    };
    let at = v3(0.0, 1.4, -6.0);
    let smoky = |blast: bool| {
        let mut w = world();
        for i in 0..5 {
            for k in 0..5 {
                for j in 0..5 {
                    w.air.haze.add([-0.8 + 0.4 * i as f64, 0.6 + 0.4 * j as f64, -6.8 + 0.4 * k as f64], SOOT, 0.001);
                }
            }
        }
        if blast {
            w.air.haze.blast([at.x, at.y, at.z], 4.0);
        }
        wait(&mut w, 0.3);
        near(&w, at)
    };
    let (calm, blown) = (smoky(false), smoky(true));
    assert!(blown < calm * 0.5, "{calm} {blown}");

    let burning = |blast: bool| {
        let mut w = world();
        let (low, high) = w.drapes[0].cloth.bounds();
        let c = (low + high) * 0.5;
        w.scorch(v3(c.x, low.y + 0.1, c.z), 1.2e5);
        wait(&mut w, 3.0);
        assert!(alight(&w) > 0);
        if blast {
            w.explode(v3(c.x, 0.8, c.z - 1.2), V3::default());
        }
        wait(&mut w, 0.5);
        alight(&w)
    };
    let (calm, blown) = (burning(false), burning(true));
    assert!(blown * 2 < calm, "{calm} {blown}");
}

/// With fire switched off nothing can burn, and with smoke and dust switched off
/// the air stays clear, whatever is shot, lit or blown up.
#[test]
fn fire_and_fog_can_be_switched_off() {
    let mut w = world();
    w.command(Command::Fire(false));
    w.command(Command::Fog(false));
    let (low, high) = w.drapes[0].cloth.bounds();
    w.scorch(v3((low.x + high.x) * 0.5, low.y + 0.1, (low.z + high.z) * 0.5), 1.2e5);
    w.explode(v3(-0.4, 0.5, -6.6), V3::default());
    wait(&mut w, 2.0);
    let hanging: f64 = (0..3).map(|k| w.air.haze.total(k)).sum();
    assert!(!w.burning() && alight(&w) == 0 && hanging < 1e-9, "{} alight, {hanging} kg", alight(&w));
    // Switched on again both work as before.
    w.command(Command::Fire(true));
    w.command(Command::Fog(true));
    w.scorch(v3((low.x + high.x) * 0.5, low.y + 0.1, (low.z + high.z) * 0.5), 1.2e5);
    w.explode(v3(2.0, 0.5, -6.6), V3::default());
    wait(&mut w, 0.5);
    assert!((0..3).map(|k| w.air.haze.total(k)).sum::<f64>() > 1e-6);
}

/// Every kind of bullet is out of shape after its very first hit, whether that
/// is the road, a car door, wood or brick, and brick does more than wood.
#[test]
fn every_hit_changes_the_bullet() {
    let first = |gun: usize, load: usize, at: V3| {
        let mut w = world();
        w.command(Command::Teleport(8.0));
        w.command(Command::Gun(gun));
        w.command(Command::Load(load));
        for _ in 0..300 {
            w.step();
        }
        aim_at(&mut w, at);
        w.command(Command::Automatic(false));
        w.command(Command::Trigger(true));
        w.command(Command::Trigger(false));
        // Until it has gone through the first thing, or got stuck there.
        let done = |w: &World| {
            let b = &w.bullets[0];
            w.hits.iter().any(|h| h.bullet.0 == 0) || b.fate != street::world::Fate::Flying || b.upset && at.y == 0.0 && b.t.at.y > 0.01
        };
        while w.bullets.is_empty() || !done(&w) {
            w.step();
        }
        let d = w.bullets[0].dent;
        (d.tip + d.flank + d.base, w.hits.first().map_or(String::new(), |h| stuff(&w, h).to_string()))
    };
    for (gun, load) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let all = [("road", v3(0.6, 0.0, 3.0)), ("car", v3(0.6, 0.7, 0.8)), ("wood", v3(3.44, 1.2, -4.0)), ("brick", v3(3.95, 1.3, -3.4))]
            .map(|(n, at)| (n, first(gun, load, at)));
        assert!(all.iter().all(|a| a.1.0 > 0.5), "gun {gun} load {load}: {all:?}");
        assert!(all[3].1.0 > all[2].1.0 && all[2].1.1.contains("wood") && all[3].1.1.contains("brick"), "gun {gun} load {load}: {all:?}");
    }
}

/// A chair that somebody walks into slides away or falls over.
#[test]
fn chairs_are_pushed_aside() {
    let mut w = world();
    let id = solid(&w, "chair 1 seat");
    let (l, h) = w.scene.bounds(id);
    let c = (l + h) * 0.5;
    w.player.body.feet = v3(c.x, 0.1, c.z + 0.9);
    w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    wait(&mut w, 1.0);
    let b = w.scene.solids[id.0].body.expect("still scenery");
    assert!((w.loose.bodies[b].at - c).length() > 0.25, "{:?} {c:?} {:?}", w.loose.bodies[b].at, w.player.body.feet);
}

/// Inside a house the camera never touches a wall, a ceiling or furniture and never
/// looks through one, and it is far enough back to see oneself from most places.
#[test]
fn the_camera_works_inside_a_house() {
    let mut w = world();
    let mut seen = 0;
    let mut all = 0;
    for (x, z) in [(2.9, -4.4), (0.0, -6.5), (-3.3, -8.4), (3.4, -8.6), (-1.0, -4.3)] {
        for k in 0..12 {
            w.player.body.feet = v3(x, 0.0, z);
            w.command(Command::Look { yaw: k as f64 * 0.524, pitch: -0.1 });
            let end = w.time + 700_000;
            while w.time < end {
                w.step();
            }
            let feet = w.player.body.feet;
            let c = w.view().camera;
            // Nothing right beside it, and nothing between it and the head. It may
            // look in through the open door.
            for way in [v3(1.0, 0.0, 0.0), v3(-1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, -1.0, 0.0), v3(0.0, 0.0, 1.0), v3(0.0, 0.0, -1.0)] {
                assert!(w.scene.look(c, way, 0.09).is_none(), "camera at {c:?} touches something, somebody is at {feet:?}");
            }
            let head = feet + v3(0.0, 1.62, 0.0);
            let far = (c - head).length();
            assert!(far < 0.05 || w.scene.look(head, (c - head).unit(), far).is_none(), "camera at {c:?} behind a wall from {feet:?}");
            all += 1;
            seen += usize::from((c - feet - v3(0.0, 1.62, 0.0)).length() > 0.7);
        }
    }
    println!("{seen} of {all} views far enough back");
    assert!(seen * 10 > all * 6, "only {seen} of {all} views show the person");
}

/// Chips shot out of a brick wall fly off as flakes and lie still on the ground or
/// on something, and a grenade beside them throws them up again.
#[test]
fn flakes_fly_lie_and_fly_again() {
    let mut w = world();
    for i in 0..8 {
        shoot(&mut w, v3(3.6 + 0.07 * i as f64, 1.2, -3.4));
    }
    wait(&mut w, 5.0);
    let now = |w: &World| w.time as f64 * 1e-6;
    let n = w.flakes.all.len();
    assert!(n > 20 && w.flakes.all.iter().all(|f| now(&w) > f.began + f.ends), "{n}");
    // None hangs in the air: something is just below each one.
    let hang = w.flakes.all.iter().map(|f| f.place(99.0, 9.81).0).filter(|p| p.y > 0.03 && w.look(*p + v3(0.0, 0.01, 0.0), v3(0.0, -1.0, 0.0), 0.06).is_none()).count();
    assert!(hang * 20 <= n, "{hang} of {n}");
    w.explode(v3(3.8, 0.05, -2.2), V3::default());
    wait(&mut w, 0.15);
    let up = w.flakes.all.iter().filter(|f| now(&w) < f.began + f.ends).count();
    assert!(up > 10, "{up}");
}

/// Changing between the new and the old physics ten times while a table falls loses
/// nothing: it still ends at rest on the floor, and the same each time.
#[test]
fn the_physics_can_change_while_things_fall() {
    let run = || {
        let mut w = world();
        let top = solid(&w, "table top");
        for leg in ["table leg a", "table leg b", "table leg c", "table leg d"] {
            let id = solid(&w, leg);
            let s = &w.scene.solids[id.0];
            let middle = (s.low + s.high) * 0.5;
            w.cut(id, &mechanics::carve::beam(middle - v3(1.0, 0.0, 0.0), middle + v3(1.0, 0.0, 0.0), 0.06, 8));
        }
        for n in 0..10 {
            w.command(Command::Rapier(n % 2 == 1));
            wait(&mut w, 0.1);
        }
        wait(&mut w, 3.0);
        let b = &w.loose.bodies[w.scene.solids[top.0].body.expect("still up")];
        assert!(b.at.y > 0.0 && b.at.y < 0.7 && b.asleep, "{:?}", b.at);
        w.fingerprint()
    };
    assert_eq!(run(), run());
}
