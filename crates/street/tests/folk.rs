use mechanics::{space::{v3, V3, ZERO}, tumble::Tumbler, vitals::Voice};
use street::{scene::RoundId, world::Command, World};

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
    let folk = format!("{}\n[team one]\nalike = 1\nside = 0\npeople = soldier 0 0 0\n[team two]\nside = 1\npeople = {people}\n", include_str!("../../../content/folk.txt"));
    w.populate(include_str!("../../../content/body.txt"), &folk).unwrap();
    w.folk.calm = true;
    // What the mind makes of it is tested separately.
    w.folk.all.iter_mut().for_each(|f| f.resolve.nerve = 99.0);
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
    assert!(w.folk.all[1].vitals.awake && !w.folk.all[1].limp);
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
/// stay, the hand lies on the ground, and somebody well trained goes on holding the
/// weapon with the other one.
#[test]
fn bullets_can_cut_off_a_forearm() {
    let mut w = world("soldier 0 20 180");
    w.folk.all[1].skill.training = 1.0;
    let left = w.folk.plan.part("left forearm").unwrap();
    let whole = low(&w, left);
    let mut shots = 0;
    while low(&w, left) < whole + 0.1 && shots < 8 {
        shoot(&mut w, 1, "left forearm", v3(-0.225 + 0.012 * (shots % 3) as f64 - 0.012, 1.0, 0.0), "7.62x39 hollow point");
        shots += 1;
    }
    assert!((1..8).contains(&shots), "{shots}");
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
    // The nerve is as thin as a pencil: some of these shots cut it.
    let mut cut = 0;
    for aside in [-0.010, -0.005, 0.0, 0.005, 0.010] {
        let mut w = world("soldier 0 20 180");
        shoot(&mut w, 1, "left upper arm", v3(-0.199 + aside, 1.27, 0.007), AK);
        wait(&mut w, 0.2);
        let nerve = w.folk.plan.organs.iter().position(|o| o.kind == mechanics::vitals::Kind::Nerve && o.part == 3).unwrap();
        if w.folk.all[1].vitals.torn[nerve] > 0.9 {
            cut += 1;
            assert!(matches!(w.folk.all[1].voice, Voice::Scream | Voice::Shriek), "{:?} {:?}", w.folk.all[1].voice, w.folk.all[1].vitals.torn);
        }
    }
    assert!(cut > 0, "no shot cut the nerve");
}

/// A grenade at somebody's feet tears limbs off and breaks the bones it does not
/// tear; at three metres everything stays on.
#[test]
fn a_close_blast_tears_limbs_off() {
    let after = |far: f64| {
        let mut w = world("soldier 0 30 0, soldier 6 30 0");
        let foot = w.on_body(1, 9, v3(-0.09, 0.2, 0.0));
        w.explode(foot + v3(0.0, 0.0, far), ZERO);
        wait(&mut w, 0.15);
        let v = &w.folk.all[1].vitals;
        (v.there.iter().filter(|t| !**t).count(), v.bones(&w.folk.plan, 9).min(v.bones(&w.folk.plan, 10)))
    };
    let (near, apart) = (after(0.35), after(3.0));
    assert!(near.0 >= 1 && near.1 < 0.5 && apart.0 == 0, "{near:?} {apart:?}");
}

/// Hits move people by their weight: the arm that is hit is flung aside more than
/// the other one, and it is back on the weapon half a second later. An arm whose
/// bone is broken hangs down.
#[test]
fn hits_and_wounds_move_the_body() {
    let mut w = world("soldier 0 30 0, soldier 6 30 0");
    wait(&mut w, 0.5);
    let hand = |w: &World, k: usize| w.on_body(1, 5 + k, v3(if k == 0 { -0.225 } else { 0.225 }, 0.80, 0.0));
    let (l, r) = (hand(&w, 0), hand(&w, 1));
    let id = w.folk.all[1].mains[5];
    let b = w.scene.solids[id.0].body.unwrap();
    let at = hand(&w, 0);
    w.loose.bodies[b].push(at, v3(4.0, 0.0, 0.0));
    let (mut left, mut right) = (0.0f64, 0.0f64);
    for _ in 0..40 {
        wait(&mut w, 0.004);
        left = left.max((hand(&w, 0) - l).length());
        right = right.max((hand(&w, 1) - r).length());
    }
    assert!(left > 0.06 && left > 1.5 * right, "{left} {right}");
    let plan = w.folk.plan.clone();
    w.folk.all[1].vitals.snap(&plan, 3);
    wait(&mut w, 1.5);
    assert!(hand(&w, 0).y < w.folk.all[1].shoulder.y - 0.4, "{:?} {:?}", hand(&w, 0), w.folk.all[1].shoulder);
}

/// A rifle bullet through the head bursts the skull: more is gone than the bullet
/// is wide.
#[test]
fn a_rifle_bullet_bursts_a_skull() {
    let mut w = world("soldier 0 30 0, soldier 6 30 0");
    let whole = |w: &World| w.scene.pieces(w.folk.all[1].mains[2]).iter().map(|p| p.volume).sum::<f64>();
    let before = whole(&w);
    // In the middle of the head, off the bone of the nose.
    shoot(&mut w, 1, "head", v3(0.03, 1.70, 0.0), "7.62x39 hollow point");
    wait(&mut w, 0.3);
    assert!(!w.folk.all[1].vitals.alive && whole(&w) < before * 0.97, "{} of {before}, {:?}", whole(&w), w.hits.iter().map(|h| (w.scene.solids[h.solid.0].name.clone(), h.before, h.after, h.entry, h.exit)).collect::<Vec<_>>());
}

/// Somebody who was firing when a bullet went through the head can keep the trigger
/// pulled while falling: about half of them do, the shots go wide, and then the
/// weapon drops.
#[test]
fn a_cramped_hand_keeps_firing() {
    let people: Vec<String> = (0..12).map(|i| format!("soldier {} 20 180", -11 + 2 * i)).collect();
    let mut w = world(&people.join(", "));
    for who in 1..=12 {
        w.folk.all[who].mind.fires = true;
        shoot(&mut w, who, "head", v3(0.02, 1.73, -0.10), AK);
    }
    let old = w.bullets.iter().filter(|b| b.by.is_some()).count();
    let held = w.folk.all.iter().filter(|f| f.cramp > 0).count();
    wait(&mut w, 4.0);
    let fired = w.bullets.iter().filter(|b| b.by.is_some()).count();
    assert!((2..11).contains(&held) && fired > old + 2 * held, "{held} held on, {old} {fired}");
    assert!(w.folk.all[1..].iter().all(|f| f.cramp == 0 && f.arms.is_empty()), "{:?}", w.folk.all.iter().map(|f| (f.cramp, f.arms.len(), f.vitals.awake, f.limp, f.armed, f.gun)).collect::<Vec<_>>());
}

/// One rifle bullet somewhere takes between 45 and 80 of 100 people out of the fight
/// at once, as in real shootings (58), and elite fighters less often than conscripts.
#[test]
fn not_everybody_fights_on() {
    let out = |kind: &str| {
        let people: Vec<String> = (0..40).map(|i| format!("{kind} {} {} 180", -20 + 2 * (i % 20), 20 + 4 * (i / 20))).collect();
        let mut w = world(&people.join(", "));
        let plan = w.folk.kinds[w.folk.all[1].kind].skill.fear;
        for who in 1..=40 {
            let mut luck = mechanics::chance::Chance::new(who as u64);
            luck.next();
            w.folk.all[who].resolve = mechanics::resolve::Resolve::new(street::folk::NERVE / plan.sqrt(), luck.next());
        }
        let mut luck = mechanics::chance::Chance::new(5);
        for who in 1..=40 {
            // Where bullets arrive: spread around the chest.
            let at = w.folk.all[who].body.feet + v3(luck.bell() * 0.11, 1.12 + luck.bell() * 0.24, -1.1);
            let (round, way) = (round(&w, AK), v3(0.0, 0.0, 1.0));
            w.shoot_from(round, Tumbler { at, speed: way * 715.0, axis: way, turn: ZERO });
        }
        wait(&mut w, 1.0);
        let hit: Vec<_> = w.folk.all[1..].iter().filter(|f| !f.vitals.bleeds.is_empty()).collect();
        assert!(hit.len() > 30);
        hit.iter().filter(|f| !f.vitals.awake || f.resolve.broken.is_some() || !f.armed).count() * 100 / hit.len()
    };
    let (green, elite) = (out("conscript"), out("elite"));
    assert!((45..=80).contains(&green) && elite < green && elite > 20, "{green} {elite}");
}

/// A seizure moves the whole body while nobody is at the wheel, and it is over in
/// under a minute.
#[test]
fn a_seizure_shakes_the_body() {
    let mut w = world("soldier 0 20 180");
    w.folk.all[1].vitals.luck = 0.02;
    let plan = w.folk.plan.clone();
    w.folk.all[1].vitals.bump(&plan, 2, 70.0);
    wait(&mut w, 4.0);
    assert!(w.folk.all[1].limp && !w.folk.all[1].vitals.awake);
    let foot = |w: &World| w.on_body(1, 9, w.folk.plan.parts[9].end);
    let (mut way, mut old) = (0.0, foot(&w));
    for _ in 0..100 {
        wait(&mut w, 0.02);
        way += (foot(&w) - old).length();
        old = foot(&w);
    }
    assert!(way > 0.4, "{way}");
    for _ in 0..11 {
        wait(&mut w, 5.0);
    }
    assert!(w.folk.all[1].vitals.awake);
}

/// With single shots a cramped finger fires once, and sometimes a few times more at
/// random moments, but never like an automatic.
#[test]
fn a_cramp_on_a_pistol_fires_few_shots() {
    let people: Vec<String> = (0..12).map(|i| format!("guard {} 20 180", -11 + 2 * i)).collect();
    let mut w = world(&people.join(", "));
    for who in 1..=12 {
        w.swap(who, 1);
    }
    wait(&mut w, 1.5);
    for who in 1..=12 {
        w.folk.all[who].mind.fires = true;
        shoot(&mut w, who, "head", v3(0.02, 1.67, -0.10), AK);
    }
    wait(&mut w, 4.0);
    let shots: Vec<usize> = (1..=12).map(|i| (0..w.bullets.len()).filter(|&b| w.bullets[b].by == Some(i) && !w.is_splinter(street::scene::BulletId(b))).count()).collect();
    assert!(shots.iter().any(|&n| n == 1) && shots.iter().all(|&n| n < 9) && shots.iter().sum::<usize>() > 2, "{shots:?}");
}

/// A live grenade that lands at your feet can be thrown back: it flies off again with
/// what is left of its fuse and explodes far away. Too late, and it goes off in the hand.
#[test]
fn a_live_grenade_can_be_thrown_back() {
    for (wait_first, saved) in [(1.0, true), (2.9, false)] {
        let mut w = world("soldier 0 60 180");
        // A fuse of 3.5 seconds, and not one of those that burn longer.
        (w.grenade.fuse, w.grenade.spread) = (3.5, 0.0);
        let fuse = w.grenade.fuse;
        let feet = w.folk.all[0].body.feet;
        w.hurl(feet + v3(0.5, 0.3, -0.5), v3(0.0, -0.5, 0.0));
        let grenades = w.folk.all[0].mind.grenades;
        wait(&mut w, fuse - 3.6 + wait_first);
        assert!(w.live_grenade(feet, 1.45).is_some(), "rolled away");
        w.command(street::world::Command::Throw);
        let end = w.time + 1_000_000 * 4;
        let mut boom = None;
        while w.time < end && boom.is_none() {
            w.step();
            boom = w.events.iter().find(|e| matches!(e.what, street::world::Happening::Blast)).map(|e| (e.at, w.time));
        }
        let (at, _) = boom.expect("never went off");
        let far = (at - feet).length();
        println!("went off {far:.1} m away at {at:?}");
        assert_eq!(far > 8.0, saved, "{far:.1} m away");
        assert_eq!(w.folk.all[0].mind.grenades, grenades, "took one of their own");
        wait(&mut w, 2.0);
        let hurt: f64 = w.folk.all[0].vitals.torn.iter().sum();
        assert_eq!(hurt < 0.1, saved, "{hurt}");
    }
}

/// Somebody exhausted with heavy gear needs clearly longer to reload, to lie down and to
/// pick something up than somebody fresh, and throws less far.
#[test]
fn weight_and_tiredness_slow_everything() {
    let try_it = |mass: f64, left: f64| {
        let mut w = world("soldier 0 20 180");
        w.player.going.effort.spend(18e3 * (1.0 - left));
        wait(&mut w, 0.01);
        w.folk.all[0].going.mass = mass;
        let (slow, throws) = (w.folk.all[0].heavy(), w.folk.all[0].throws());
        w.command(street::world::Command::Prone(true));
        let begin = w.time;
        while w.player.down < 0.9 {
            w.step();
        }
        (slow, throws, (w.time - begin) as f64 * 1e-6)
    };
    let (a, b) = (try_it(92.0, 1.0), try_it(125.0, 0.05));
    println!("{a:?} {b:?}");
    assert!(b.0 > a.0 * 1.4 && b.1 < a.1 * 0.7 && b.2 > a.2 * 1.15);
}

/// A hurried kick sends a live grenade forward by some metres, never twice the same way,
/// and somebody with a broken leg can't kick at all.
#[test]
fn a_kick_sends_a_grenade_away() {
    let (mut angles, mut speeds) = (vec![], vec![]);
    for n in 0..8 {
        let mut w = world("soldier 0 60 180");
        (w.grenade.fuse, w.grenade.spread) = (4.0, 0.0);
        wait(&mut w, 0.05 * n as f64);
        let feet = w.folk.all[0].body.feet;
        w.hurl(feet + v3(0.1, 0.1, -0.6), v3(0.0, -0.5, 0.0));
        let g = w.loose.bodies.len() - 1;
        if n == 7 {
            w.folk.all[0].vitals.legs[0] = 0.0;
        }
        wait(&mut w, 0.5);
        w.command(street::world::Command::Kick);
        let (mut most, mut way, end) = (0.0, ZERO, w.time + 700_000);
        while w.time < end {
            w.step();
            let s = w.loose.bodies[g].speed;
            if s.length() > most {
                (most, way) = (s.length(), s);
            }
        }
        wait(&mut w, 1.0);
        let b = &w.loose.bodies[g];
        println!("{n}: {most:.1} m/s, {:.0} degrees aside, {:.0} up, lies {:.1} m away", way.x.atan2(-way.z).to_degrees(), (way.y / most.max(0.01)).asin().to_degrees(), (b.at - feet).length());
        if n == 7 {
            assert!(most < 0.5);
        } else {
            angles.push(way.x.atan2(-way.z).to_degrees());
            speeds.push(most);
        }
    }
    assert!(speeds.iter().filter(|s| **s > 3.0).count() >= 5 && speeds.iter().all(|s| *s < 16.0), "{speeds:?}");
    let spread = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
    assert!(spread(&angles) > 8.0 && spread(&speeds) > 0.8 && angles.iter().all(|a| a.abs() < 80.0), "{angles:?}");
}

/// A kevlar helmet keeps a pistol bullet out of the brain, and not a rifle bullet.
#[test]
fn a_kevlar_helmet_stops_pistol_bullets() {
    for (round, stopped) in [(".45 full jacket", true), (AK, false)] {
        let mut w = world("elite 0 20 180");
        shoot(&mut w, 1, "head", v3(0.0, 1.77, -0.11), round);
        let f = &w.folk.all[1];
        let brain = w.folk.plan.organs.iter().position(|o| o.name == "brain").unwrap();
        println!("{round}: brain {:.2}", f.vitals.torn[brain]);
        assert_eq!(f.vitals.torn[brain] < 0.02, stopped, "{round}");
    }
}

/// How fast a fallen body goes as a whole.
fn drift(w: &World, who: usize) -> V3 {
    let f = &w.folk.all[who];
    let all: Vec<_> = f.mains.iter().filter_map(|id| w.scene.solids[id.0].body).map(|b| &w.loose.bodies[b]).collect();
    all.iter().fold(ZERO, |s, b| s + b.speed * b.mass) * (1.0 / all.iter().map(|b| b.mass).sum::<f64>())
}

/// Somebody who crawls with a leg that does not work drags it over the ground and not
/// through it, and who faints like that stays where they are instead of being thrown
/// into the air.
#[test]
fn nobody_is_thrown_up_when_they_faint() {
    let mut w = world("soldier 0 20 180");
    let plan = w.folk.plan.clone();
    for part in [8, 10] {
        w.folk.all[1].vitals.snap(&plan, part);
    }
    (w.folk.all[1].prone, w.folk.all[1].down) = (true, 1.0);
    wait(&mut w, 3.0);
    for part in [8, 10, 12] {
        let y = w.on_body(1, part, w.folk.plan.parts[part].end).y;
        assert!(y > -0.03 && !w.folk.all[1].limp, "{part} {y}");
    }
    w.folk.all[1].vitals.bump(&plan, 2, 120.0);
    let mut most = 0.0f64;
    for _ in 0..100 {
        wait(&mut w, 0.008);
        most = most.max(drift(&w, 1).y);
    }
    assert!(w.folk.all[1].limp && most < 1.0, "{most}");
}

/// Who runs over a fallen body pushes it a little, and does not launch it.
#[test]
fn runners_do_not_kick_bodies_away() {
    let mut w = world("soldier 0 4 180");
    let plan = w.folk.plan.clone();
    w.folk.all[1].body.feet = w.player.body.feet + v3(0.0, 0.0, 4.0);
    wait(&mut w, 0.5);
    w.folk.all[1].vitals.bump(&plan, 2, 300.0);
    wait(&mut w, 2.5);
    assert!(w.folk.all[1].limp);
    w.folk.all[1].vitals.stunned = 60.0;
    w.command(Command::Look { yaw: std::f64::consts::PI, pitch: 0.0 });
    w.command(Command::Stance { sprint: true, crouch: false, aim: false });
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    let (mut most, mut near) = (0.0f64, 9.0f64);
    for _ in 0..250 {
        wait(&mut w, 0.008);
        most = most.max(drift(&w, 1).length());
        near = near.min((w.on_body(1, 1, v3(0.0, 1.3, 0.0)) - w.player.body.feet).length());
    }
    assert!(near < 0.6 && most < 1.6, "{near} {most}");
}

/// Flesh that is left of this part, as a share of the healthy one.
fn flesh(w: &World, who: usize, part: usize) -> f64 {
    let id = w.folk.all[who].mains[part];
    let size = |p: &[mechanics::pierce::Piece]| p.iter().map(|p| p.volume).sum::<f64>();
    size(w.scene.pieces(id)) / size(&w.scene.forms[w.scene.solids[id.0].form.0].pieces)
}

/// A soft rifle bullet tears a hole in a thigh that one can put a fist into. The steel core one leaves a
/// narrow tunnel. The first bleeds much more.
#[test]
fn hollow_points_tear_flesh_away() {
    let wound = |name: &str| {
        let mut w = world("soldier 0 20 180");
        let thigh = w.folk.plan.part("left thigh").unwrap();
        let p = &w.folk.plan.parts[thigh];
        let at = (p.joint + p.end) * 0.5;
        // Beside the bone.
        shoot(&mut w, 1, "left thigh", at + v3(0.035, 0.0, 0.0), name);
        (1.0 - flesh(&w, 1, thigh), w.folk.all[1].vitals.bleeds.iter().map(|b| b.flow).sum::<f64>())
    };
    let (soft, hard) = (wound("7.62x39 hollow point"), wound(AK));
    assert!(soft.0 > 2.5 * hard.0 && soft.1 > 1.5 * hard.1, "{soft:?} {hard:?}");
}

/// One .50 hit takes an arm off.
#[test]
fn a_fifty_takes_an_arm_off() {
    let mut w = world("soldier 0 20 180");
    let arm = w.folk.plan.part("left upper arm").unwrap();
    let p = &w.folk.plan.parts[arm];
    let at = (p.joint + p.end) * 0.5;
    shoot(&mut w, 1, "left upper arm", at, ".50 hollow point");
    wait(&mut w, 1.0);
    let f = &w.folk.all[1];
    assert!(!f.vitals.there[arm + 2] && f.vitals.arms[0] == 0.0, "{}", flesh(&w, 1, arm));
}
