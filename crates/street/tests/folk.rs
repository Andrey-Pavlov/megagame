use mechanics::{space::{v3, V3, ZERO}, tumble::Tumbler, vitals::Voice};
use street::{scene::RoundId, World};

/// The player far away, and these people in the open: "kind x z turn, ...".
fn world(people: &str) -> World {
    let mut w = World::new(
        include_str!("../../../content/materials.txt"),
        include_str!("../../../content/ammo.txt"),
        include_str!("../../../content/weapons.txt"),
        include_str!("../../../content/holds.txt"),
        include_str!("../../../content/street_car.txt"),
        include_str!("../../../content/street_house.txt"),
    )
    .unwrap();
    let folk = format!("{}\n[team one]\nside = 0\npeople = soldier 0 0 0\n[team two]\nside = 1\npeople = {people}\n", include_str!("../../../content/folk.txt"));
    w.populate(include_str!("../../../content/body.txt"), &folk).unwrap();
    w.folk.calm = true;
    wait(&mut w, 0.1);
    w
}

fn wait(w: &mut World, seconds: f64) {
    let end = w.time + (seconds * 1e6) as u64;
    while w.time < end {
        w.step();
    }
}

fn round(w: &World, name: &str) -> RoundId {
    RoundId(w.rounds.iter().position(|r| r.name == name).unwrap())
}

/// Shoots at a place of somebody's body from close by, straight at its front.
fn shoot(w: &mut World, who: usize, part: &str, built: V3, name: &str) {
    let part = w.folk.plan.part(part).unwrap();
    let at = w.on_body(who, part, built);
    // Straight at the front of that part, wherever it points now.
    let way = w.now_at(w.folk.all[who].mains[part], built, v3(0.0, 0.0, 1.0)).1;
    let r = round(w, name);
    let speed = w.rounds[r.0].muzzle_speed;
    w.shoot_from(r, Tumbler { at: at - way * 0.6, speed: way * speed, axis: way, turn: ZERO });
    wait(w, 0.02);
}

const AK: &str = "7.62x39 steel core";

/// A rifle bullet through the chest leaves a real tunnel through the body, and
/// blood on the ground behind.
#[test]
fn a_bullet_leaves_a_hole_through_a_person() {
    let mut w = world("soldier 0 20 180");
    shoot(&mut w, 1, "chest", v3(-0.09, 1.33, -0.12), AK);
    let f = &w.folk.all[1];
    assert!(f.vitals.torn.iter().any(|t| *t > 0.1) && !f.vitals.bleeds.is_empty());
    let own = &w.scene.solids[f.mains[1].0].own;
    assert!(own.as_ref().is_some_and(|p| p.len() > 4), "no hole");
    assert!(w.events.iter().any(|e| e.what == street::world::Happening::Splat && e.at.z != 0.0));
}

/// A shot heart: this person stands for some seconds more, then goes limp, falls
/// to the ground and stays in one piece.
#[test]
fn a_deadly_hit_takes_seconds_and_then_the_body_falls() {
    let mut w = world("soldier 0 20 180");
    shoot(&mut w, 1, "chest", v3(-0.02, 1.30, -0.12), AK);
    wait(&mut w, 2.0);
    assert!(w.folk.all[1].vitals.awake && !w.folk.all[1].limp, "{:?}", w.folk.all[1].vitals);
    wait(&mut w, 22.0);
    let f = &w.folk.all[1];
    assert!(f.limp && !f.vitals.awake);
    let high = (0..11).map(|p| w.on_body(1, p, w.folk.plan.parts[p].joint).y).fold(0.0, f64::max);
    assert!(high < 0.6, "{high}");
    for (i, p) in w.folk.plan.parts.iter().enumerate().filter(|(i, _)| f.joined[*i]) {
        let Some(q) = p.parent else { continue };
        let gap = (w.on_body(1, i, p.joint) - w.on_body(1, q, p.joint)).length();
        assert!(gap < 0.06, "{} {gap}", p.name);
    }
}

/// A steel plate stops a rifle bullet that would have gone through the chest, but
/// it does not cover the legs.
#[test]
fn armour_stops_what_would_have_killed() {
    let mut w = world("guard 0 20 180");
    shoot(&mut w, 1, "chest", v3(0.0, 1.30, -0.13), AK);
    let f = &w.folk.all[1];
    assert!(f.vitals.torn.iter().zip(&w.folk.plan.organs).all(|(t, o)| *t < 0.05 || o.name == "ribs"), "{:?}", f.vitals.torn);
    shoot(&mut w, 1, "left thigh", v3(-0.09, 0.7, -0.08), AK);
    assert!(!w.folk.all[1].vitals.can_stand(), "{:?}", w.folk.all[1].vitals.legs);
}

/// Expanding bullets across the forearm cut it off: the rest of the arm and the body
/// stay, the hand lies on the ground, and the weapon is held with the other one.
#[test]
fn bullets_can_cut_off_a_forearm() {
    let mut w = world("soldier 0 20 180");
    let left = w.folk.plan.part("left forearm").unwrap();
    let whole = low(&w, left);
    let mut shots = 0;
    while low(&w, left) < whole + 0.1 && shots < 8 {
        shoot(&mut w, 1, "left forearm", v3(-0.225 + 0.012 * (shots % 3) as f64 - 0.012, 1.0, 0.0), "7.62x39 hollow point");
        shots += 1;
    }
    assert!((2..8).contains(&shots), "{shots}");
    wait(&mut w, 2.0);
    let f = &w.folk.all[1];
    let hand = f.solids.iter().filter(|s| w.scene.solids[s.0].owner.is_some_and(|o| o.part == left && o.flesh && !o.main) && w.scene.left(**s) > 0.05)
        .map(|s| w.now_at(*s, v3(-0.225, 0.75, 0.0), ZERO).0.y).fold(9.0, f64::min);
    assert!(hand < 0.2, "{hand}");
    assert!(f.vitals.there[left - 2] && f.armed && f.vitals.arms[0] == 0.0 && f.vitals.arms[1] > 0.5 && f.vitals.shaking() > 3.0);
}

/// Where the flesh of a part ends now, in the body as it was built.
fn low(w: &World, part: usize) -> f64 {
    w.scene.pieces(w.folk.all[1].mains[part]).iter().map(|p| p.shape.bounds().0.y).fold(9.0, f64::min)
}

/// A bullet through the nerve of an arm makes somebody scream.
#[test]
fn a_torn_nerve_makes_somebody_scream() {
    let mut w = world("soldier 0 20 180");
    shoot(&mut w, 1, "left upper arm", v3(-0.20, 1.28, 0.0), AK);
    wait(&mut w, 0.2);
    assert_eq!(w.folk.all[1].voice, Voice::Scream, "{:?}", w.folk.all[1].vitals.torn);
}
