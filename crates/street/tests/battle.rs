use mechanics::{space::{v3, V3, ZERO}, tumble::Tumbler};
use street::{feet::Fail, kit::Busy, scene::RoundId, sense::Threat, world::{Command, Fate, Happening}, World};

fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The city with these people, "kind x z turn, ...". The player is first.
fn city(west: &str, east: &str) -> World {
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    let teams = format!("{}\n[team one]\nalike = 1\nside = 0\npeople = {west}\n[team two]\nside = 1\npeople = {east}\n", text("folk"));
    w.populate(&text("body"), &teams).unwrap();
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

fn bullet(w: &mut World, from: V3, to: V3) {
    let r = RoundId(w.rounds.iter().position(|r| r.name == "7.62x39 steel core").unwrap());
    let way = (to - from).unit();
    w.shoot_from(r, Tumbler { at: from, speed: way * 700.0, axis: way, turn: ZERO });
}

/// A bullet on its way to the player is felt before it arrives and asks for slow
/// motion; one that will pass two metres away is not.
#[test]
fn danger_is_felt_in_advance() {
    let mut w = city("player -5 5 -90", "soldier 30 -15 0");
    let me = w.player.body.feet + v3(0.0, 1.2, 0.0);
    bullet(&mut w, me + v3(0.0, 0.0, 9.0), me);
    wait(&mut w, 0.004);
    let d = w.dangers.first().expect("nothing felt");
    assert!(matches!(d.what, Threat::Bullet(_)) && d.time > 0.004 && w.wants_slow() > 20.0, "{d:?}");
    let mut w = city("player -5 5 -90", "soldier 30 -15 0");
    bullet(&mut w, me + v3(2.0, 0.0, 9.0), me + v3(2.0, 0.0, 0.0));
    wait(&mut w, 0.004);
    assert!(w.dangers.is_empty() && w.wants_slow() == 1.0);
}

/// Somebody who starts to dodge a quarter of a second ahead is no longer there
/// when the bullet comes.
#[test]
fn a_dodge_in_time_saves_the_player() {
    let hurt = |dodge: bool| {
        let mut w = city("soldier -5 5 0", "conscript 30 -15 0");
        let me = w.player.body.feet + v3(0.0, 1.25, 0.0);
        if dodge {
            w.command(Command::Move { ahead: 0.0, side: 1.0 });
            w.command(Command::Dodge);
        }
        wait(&mut w, 0.25);
        bullet(&mut w, me + v3(0.0, 0.0, 3.5), me);
        wait(&mut w, 0.05);
        w.folk.all[0].vitals.bleeds.len()
    };
    assert!(hurt(false) > 0);
    assert_eq!(hurt(true), 0);
}

/// Thirty shots empty the magazine, then nothing comes out until a new one is in,
/// which takes between two and four seconds.
#[test]
fn magazines_run_empty() {
    let mut w = city("player -5 5 0", "soldier 30 -15 0");
    w.command(Command::Trigger(true));
    wait(&mut w, 4.5);
    let shots = |w: &World| w.events.iter().filter(|e| e.what == Happening::Shot).count();
    let jammed = w.held(0).unwrap().jammed;
    assert!(shots(&w) == 30 || jammed, "{}", shots(&w));
    w.command(Command::Trigger(false));
    w.command(Command::Reload);
    wait(&mut w, 1.5);
    assert!(w.folk.all[0].busy.is_some_and(|b| b.0 == Busy::Reload || jammed));
    wait(&mut w, 2.5);
    assert!(w.held(0).unwrap().rounds == 30 && w.held(0).unwrap().spares == 5);
    w.command(Command::Swap(1));
    wait(&mut w, 1.0);
    assert_eq!(w.rifle().name, "pistol .45");
}

/// A barrel that fires magazine after magazine gets hot and starts to jam; a cool
/// one hardly ever does.
#[test]
fn hot_weapons_jam() {
    let mut w = city("player -5 5 0", "soldier 30 -15 0");
    let mut jams = |warm: f64| {
        let mut n = 0;
        for _ in 0..400 {
            w.time += 1000;
            let a = &mut w.folk.all[0].arms[0];
            (a.warm, a.rounds, a.jammed) = (warm, 30, false);
            w.use_round(0);
            n += w.folk.all[0].arms[0].jammed as u32;
        }
        n
    };
    let (cool, hot) = (jams(40.0), jams(330.0));
    assert!(cool <= 2 && (25..80).contains(&hot), "{cool} {hot}");
}

/// A bullet that meets the rifle breaks it. The player can take the weapon that a
/// fallen enemy dropped.
#[test]
fn weapons_break_and_can_be_taken() {
    let mut w = city("player -5 5 0", "raider -5 3.9 180");
    let v = w.view();
    let at = v.shoulder + v.barrel * 0.5;
    bullet(&mut w, at + v3(-1.5, 0.0, 0.0), at);
    wait(&mut w, 0.02);
    assert!(w.held(0).unwrap().broken && !w.ready(0));
    let n = w.folk.all[1].vitals.torn.len();
    w.folk.all[1].vitals.torn = vec![1.0; n];
    w.folk.all[1].vitals.alive = false;
    w.folk.all[1].vitals.awake = false;
    wait(&mut w, 1.5);
    assert!(w.folk.all[1].limp && w.folk.lying.len() == 1, "{} {}", w.folk.all[1].limp, w.folk.lying.len());
    w.command(Command::Take);
    wait(&mut w, 1.0);
    assert!(w.rifle().name == "kriss vector" && w.ready(0), "{:?}", w.folk.all[0].arms);
}

/// Crouching takes about half a second and lying down about a second, without a
/// sudden start or stop.
#[test]
fn stances_change_smoothly() {
    let mut w = city("player -5 5 0", "soldier 30 -15 0");
    let until = |w: &mut World, c: Command, value: fn(&World) -> f64| {
        w.command(c);
        let (begun, mut old, mut most) = (w.time, value(w), 0.0f64);
        while value(w) < 0.95 && w.time < begun + 5_000_000 {
            wait(w, 0.016);
            most = most.max(value(w) - old);
            old = value(w);
        }
        ((w.time - begun) as f64 * 1e-6, most)
    };
    let (t, most) = until(&mut w, Command::Stance { sprint: false, crouch: true, aim: false }, |w| w.player.low);
    assert!((0.35..0.8).contains(&t) && most < 0.09, "{t} {most}");
    w.command(Command::Stance { sprint: false, crouch: false, aim: false });
    wait(&mut w, 1.5);
    let (t, most) = until(&mut w, Command::Prone(true), |w| w.player.down);
    assert!((0.9..1.8).contains(&t) && most < 0.04, "{t} {most}");
}

/// Behind a barrier the player hides completely, aiming brings the eyes over it,
/// and letting go hides again.
#[test]
fn cover_hides_and_aiming_leans_out() {
    // Barrier c runs along z at x = -3: the threat is to the east.
    let mut w = city("player -5 6 -90", "soldier 30 -15 0");
    w.command(Command::Look { yaw: -std::f64::consts::FRAC_PI_2, pitch: 0.0 });
    w.command(Command::Cover);
    wait(&mut w, 1.8);
    let seen = |w: &World| {
        let to = w.on_body(0, 2, v3(0.0, 1.70, 0.0));
        let from = v3(6.0, 1.3, to.z);
        w.look_past(from, (to - from).unit(), (to - from).length() - 0.2, 1).is_none()
    };
    assert!(w.player.cover.is_some() && !seen(&w) && w.player.low > 0.8, "{:?} {:?} {} {}", w.player.cover, w.on_body(0, 2, v3(0.0, 1.78, 0.0)), w.player.low, seen(&w));
    w.command(Command::Stance { sprint: false, crouch: false, aim: true });
    wait(&mut w, 1.2);
    assert!(seen(&w));
    w.command(Command::Stance { sprint: false, crouch: false, aim: false });
    wait(&mut w, 1.2);
    assert!(!seen(&w));
}

/// How much of somebody an enemy at this place could hit: the share of body parts.
fn open_to(w: &World, from: V3) -> f64 {
    let parts = w.folk.plan.parts.len();
    (0..parts).filter(|&i| {
        let b = &w.folk.plan.parts[i];
        let to = w.on_body(0, i, (b.joint + b.end) * 0.5);
        w.look_past(from, (to - from).unit(), (to - from).length() - 0.1, 1).is_none()
    }).count() as f64 / parts as f64
}

/// Firing without aiming from cover only brings out hands and weapon, over the top and
/// around an edge: enemies see far less of the player than when aiming, the bullets get
/// past the cover, and they spread much wider. Aiming at an edge comes out only a part.
#[test]
fn blind_fire_keeps_the_head_down() {
    for (name, place, turn) in [("over a barrier", "player -5 6 -90", -90.0f64), ("beside a kiosk", "player -9.0 2.0 -90", -90.0)] {
        let shoot = |aim: bool| {
            let mut w = city(place, "soldier 30 -15 0");
            w.command(Command::Look { yaw: turn.to_radians(), pitch: 0.0 });
            if name.starts_with("over") {
                w.command(Command::Cover);
            }
            wait(&mut w, 1.6);
            assert!(w.player.cover.is_some(), "{name}: no cover at {:?}", w.player.body.feet);
            let feet = w.player.body.feet;
            let enemy = feet + v3(14.0, 1.4, 0.0);
            let hidden = open_to(&w, enemy);
            w.command(Command::Stance { sprint: false, crouch: false, aim });
            if aim {
                wait(&mut w, 0.8);
            }
            w.command(Command::Automatic(true));
            w.command(Command::Trigger(true));
            let (mut most, mut ways) = (0.0f64, vec![]);
            let rounds = |w: &World| w.folk.all[0].arms[w.folk.all[0].held].rounds;
            let mut left = rounds(&w);
            for _ in 0..300 {
                wait(&mut w, 0.005);
                if rounds(&w) < left {
                    left = rounds(&w);
                    most = most.max(open_to(&w, enemy));
                    ways.extend(w.own_bullet().map(|b| w.bullets[b.0].t.speed.unit()));
                }
            }
            w.command(Command::Trigger(false));
            let held = w.view();
            let hand = w.on_body(0, 5, w.folk.plan.parts[5].end);
            w.command(Command::Stance { sprint: false, crouch: false, aim: false });
            wait(&mut w, 2.0);
            let back = (w.player.body.feet - feet).length();
            let n = ways.len().max(1) as f64;
            let wide = (ways.iter().map(|x| { let d = *x - v3(1.0, 0.0, 0.0); d.dot(d) }).sum::<f64>() / n).sqrt();
            let far = w.hits.iter().filter(|h| h.entry.x > feet.x + 2.5).count();
            println!("{name}, aim {aim}: hidden {hidden:.2}, open {most:.2}, {} shots off by {:.0} mrad, {far} hits behind it, back {back:.2}, left hand {:.2} from the muzzle, head now {:.2}", ways.len(), wide * 1e3, (hand - held.muzzle).length(), open_to(&w, enemy));
            (hidden, most, ways.len(), wide, back)
        };
        let (blind, aimed) = (shoot(false), shoot(true));
            assert!(blind.0 < 0.1 && blind.1 < 0.3 && blind.1 < aimed.1 * 0.5, "{name}: seen {blind:?} {aimed:?}");
            // Ten of thirteen parts at the most.
            assert!(aimed.1 < 0.78, "{name}: aiming comes out too far, {aimed:?}");
            assert!(blind.2 > 5 && aimed.2 > 5 && blind.3 > aimed.3 * 1.4 && blind.3 < 0.25, "{name}: {blind:?} {aimed:?}");
            assert!(blind.4 < 0.3 && aimed.4 < 0.3, "{name}: does not go back {blind:?} {aimed:?}");
    }
}

/// Somebody with a leg shot off, a torn belly and hardly any blood is well again at once,
/// stands and walks, and the rest of the world stays as it was.
#[test]
fn the_player_can_be_mended() {
    let mut w = city("player -5 9 0", "soldier 30 -15 0");
    for at in [v3(0.1, 0.35, 0.0), v3(0.1, 0.37, 0.0), v3(0.1, 0.33, 0.0), v3(0.0, 1.0, 0.0), v3(0.05, 1.1, 0.0), v3(0.1, 0.6, 0.0)] {
        let to = w.player.body.feet + at;
        bullet(&mut w, to + v3(0.0, 0.0, 2.0), to);
        wait(&mut w, 0.05);
    }
    wait(&mut w, 20.0);
    let f = &w.folk.all[0];
    println!("before: awake {}, blood {:.2}, legs {:?}, limp {}", f.vitals.awake, f.vitals.blood, f.vitals.legs, f.limp);
    assert!(f.vitals.blood < 4.9 && f.vitals.pace() < 0.9);
    let (holes, others) = (w.scene.craters.all.len(), w.folk.all[1].vitals.blood);
    w.command(Command::Mend);
    w.command(Command::Prone(false));
    wait(&mut w, 4.0);
    let f = &w.folk.all[0];
    assert!(f.vitals.awake && !f.limp && f.vitals.blood > 4.99 && f.vitals.legs == [1.0, 1.0] && f.vitals.bleeds.is_empty(), "{:?} {:?}", f.vitals.blood, f.vitals.legs);
    assert!(f.solids.iter().all(|s| !w.scene.solids[s.0].gone && w.scene.solids[s.0].own.is_none()));
    let from = w.player.body.feet;
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    wait(&mut w, 1.5);
    let head = w.on_body(0, 2, v3(0.0, 1.70, 0.0)).y - w.player.body.feet.y;
    assert!((w.player.body.feet - from).length() > 3.0 && head > 1.5, "{} {head}", (w.player.body.feet - from).length());
    assert!(w.scene.craters.all.len() == holes && w.folk.all[1].vitals.blood == others);
}

/// A bleeding friend who stands in the open goes behind something by himself as soon as
/// the player starts to help, slowly, and the player walks along and stops the blood on
/// the way.
#[test]
fn a_helped_friend_walks_to_cover() {
    let mut w = city("player -5 9.0 -90, soldier -5 8.2 -90", "soldier 30 -15 90");
    w.command(Command::Look { yaw: -std::f64::consts::FRAC_PI_2, pitch: 0.0 });
    // Through the arm, from the side.
    w.folk.all[1].resolve.nerve = 9.0;
    let arm = w.on_body(1, 5, w.folk.plan.parts[5].joint);
    bullet(&mut w, arm + v3(-2.0, 0.0, 0.0), arm);
    wait(&mut w, 0.4);
    let lost = |w: &World| w.folk.all[1].vitals.losing(&w.folk.plan).0;
    let before = lost(&w);
    w.folk.calm = false;
    // They know where the enemy is.
    w.folk.known[1][2] = street::brain::Known { at: v3(24.0, 0.0, 9.0), time: w.time, since: w.time };
    w.command(Command::Aid(true));
    let (mut far, mut safe) = (0.0f64, false);
    for _ in 0..90 {
        wait(&mut w, 0.1);
        // The enemy stays where he is said to be, and does nothing.
        w.folk.known[1][2] = street::brain::Known { at: v3(24.0, 0.0, 9.0), time: w.time, since: 1 };
        w.folk.all[2].mind.think_at = u64::MAX;
        far = far.max((w.folk.all[1].body.feet - w.player.body.feet).length());
        let f = &w.folk.all[1];
        safe |= w.folk.all[0].aids.is_some() && f.mind.act == street::brain::Act::Wait && f.mind.spot.is_some_and(|s| (s.at[0] - f.body.feet.x).hypot(s.at[1] - f.body.feet.z) < 0.4);
    }
    println!("lost {before:.2} then {:.2} litres a minute; behind something while helped: {safe}; never more than {far:.1} m apart", lost(&w));
    assert!(safe && far < 1.6 && lost(&w) < before * 0.4);
}

/// Nobody is perfect: a conscript who turns to an enemy behind them turns too far and
/// comes back, needs longer when somebody stands right in front, and trips easier than an
/// elite soldier, most of all when tired. Bodies lean into a start and against a stop.
#[test]
fn people_are_not_perfect() {
    let turns = |kind: &str| {
        let mut w = city(&format!("player -30 20 0, {kind} -5 9 -90"), "soldier 30 -15 90");
        w.folk.calm = false;
        let mut beyond = 0.0f64;
        for _ in 0..250 {
            // Somebody is heard straight behind.
            w.folk.known[1][2] = street::brain::Known { at: v3(-25.0, 0.0, 9.0), time: w.time, since: 1 };
            w.folk.all[2].mind.think_at = u64::MAX;
            wait(&mut w, 0.01);
            let f = &w.folk.all[1];
            let to = v3(-25.0, 0.0, 9.0) - f.body.feet;
            let (s, c) = f.yaw.sin_cos();
            // Past the target, in the direction of the turn.
            let (ahead, side) = (v3(-s, 0.0, -c), v3(-c, 0.0, s));
            if ahead.dot(to) > 0.0 && f.yaw_rate.abs() > 0.02 {
                let off = to.unit().dot(side) * f.yaw_rate.signum();
                beyond = beyond.max(-off);
            }
        }
        let mut f = w.folk.all.swap_remove(1);
        let (fresh, close) = (f.clumsy(), f.startled(2.0));
        f.going.effort.left = 0.0;
        (beyond, fresh, f.clumsy(), close)
    };
    let (new, old) = (turns("conscript"), turns("elite"));
    println!("turned too far, clumsy, tired, startled: conscript {new:.2?}, elite {old:.2?}");
    assert!(new.0 > old.0 && new.1 > 2.5 * old.1 && new.2 > 1.5 * new.1 && new.3 > 1.5 && old.3 < 1.2);
    let mut w = city("player -5 9 -90", "soldier 30 -15 0");
    w.command(Command::Look { yaw: -std::f64::consts::FRAC_PI_2, pitch: 0.0 });
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    let (mut start, mut stop) = (0.0f64, 0.0f64);
    for i in 0..160 {
        wait(&mut w, 0.01);
        let tip = w.folk.all[0].tip.x;
        if i < 80 { start = start.max(tip) } else { stop = stop.min(tip) }
        if i == 80 {
            w.command(Command::Move { ahead: 0.0, side: 0.0 });
        }
    }
    println!("leans {start:.3} into the start and {stop:.3} against the stop");
    assert!(start > 0.05 && stop < -0.05);
}

/// C while lying on the belly brings the body up to the knees and no further, by its own
/// muscles and with time; C again stands up.
#[test]
fn from_the_belly_to_the_knees() {
    let mut w = city("player -5 9 0", "soldier 30 -15 0");
    w.command(Command::Prone(true));
    wait(&mut w, 2.5);
    let head = |w: &World| w.on_body(0, 2, v3(0.0, 1.70, 0.0)).y;
    let lying = head(&w);
    w.command(Command::Stance { sprint: false, crouch: true, aim: false });
    wait(&mut w, 0.1);
    w.command(Command::Stance { sprint: false, crouch: false, aim: false });
    let (mut top, mut half) = (0.0f64, 0.0);
    for i in 0..300 {
        wait(&mut w, 0.01);
        top = top.max(head(&w));
        if half == 0.0 && head(&w) > 1.0 {
            half = 0.1 + i as f64 * 0.01;
        }
    }
    let kneels = head(&w);
    w.command(Command::Stance { sprint: false, crouch: true, aim: false });
    w.command(Command::Stance { sprint: false, crouch: false, aim: false });
    wait(&mut w, 2.0);
    println!("head lying {lying:.2}, kneeling {kneels:.2}, highest on the way {top:.2}, 1 m after {half:.2} s, standing {:.2}", head(&w));
    assert!(lying < 0.75 && (0.9..1.35).contains(&kneels) && top < kneels + 0.15 && half > 0.3 && head(&w) > 1.5);
}

/// Nothing sticks: whoever walks past something low does not duck, whoever stops
/// behind it does, and the first step away from it stands up and goes at full
/// speed.
#[test]
fn cover_does_not_stick() {
    let mut w = city("player -3.5 9.5 -90", "soldier 30 -15 0");
    w.command(Command::Look { yaw: -std::f64::consts::FRAC_PI_2, pitch: 0.0 });
    // Past the barrier, along it.
    w.command(Command::Move { ahead: 0.0, side: -1.0 });
    let mut lowest = 0.0f64;
    for _ in 0..12 {
        wait(&mut w, 0.1);
        lowest = lowest.max(w.player.low);
    }
    assert!(lowest < 0.1 && w.player.body.speed.length() > 2.5, "{lowest} {:?}", w.player.body.feet);
    w.command(Command::Move { ahead: 0.0, side: 0.0 });
    wait(&mut w, 1.5);
    assert!(w.player.low > 0.8 && w.player.cover.is_some(), "{} {:?}", w.player.low, w.player.body.feet);
    let from = w.player.body.feet;
    w.command(Command::Move { ahead: -1.0, side: 0.0 });
    wait(&mut w, 0.85);
    assert!((w.player.body.feet - from).length() > 1.2 && w.player.low < 0.6, "{} {}", (w.player.body.feet - from).length(), w.player.low);
}

/// A weapon never sticks in a wall: it is held closer when there is no room, and
/// somebody lying down keeps his head and legs out of walls as well.
#[test]
fn nothing_sticks_in_walls() {
    let mut w = city("player -5 9 0", "soldier 30 -15 0");
    // A pillar of a house that has no window there.
    let wall = (-240..-100).map(|x| x as f64 * 0.1).find(|&x| [-0.5, 0.0, 0.5].iter().all(|a| [0.3, 1.0, 1.5].iter().all(|y|
        w.scene.look(v3(x + a, *y, -3.0), v3(0.0, 0.0, -1.0), 2.0).is_some_and(|l| l.0 < 1.6)))).unwrap();
    w.player.body.feet = v3(wall, 0.0, -3.6);
    w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    wait(&mut w, 1.0);
    let v = w.view();
    assert!(w.player.tuck.0 > 0.1 && v.muzzle.z > -4.5, "{:?} {:?} {:?}", w.player.tuck, v.muzzle, w.player.body.feet);
    w.command(Command::Prone(true));
    w.command(Command::Move { ahead: 0.0, side: 0.0 });
    wait(&mut w, 2.5);
    let head = w.on_body(0, 2, v3(0.0, 1.70, -0.05));
    assert!(head.z > -4.45, "{head:?}");
}

/// A grenade digs a hole in the garden that people walk down into, leaves a flat
/// dish in the asphalt, and only chips the concrete pavement.
#[test]
fn explosions_dig_the_ground() {
    let mut w = city("player -24 20 0", "soldier 30 -15 0");
    for (x, z) in [(-6.5, -6.0), (-12.0, 3.0), (-7.0, 7.5)] {
        w.explode(v3(x, 0.03, z), ZERO);
        wait(&mut w, 0.02);
    }
    let [soil, road, slab] = [0, 1, 2].map(|i| w.scene.craters.all[i]);
    assert!((0.25..0.6).contains(&soil.radius) && soil.deep > 0.10, "{soil:?}");
    assert!((0.02..0.07).contains(&road.deep) && slab.deep < 0.015, "{road:?} {slab:?}");
    w.player.body.feet = v3(-6.5, 0.0, -6.0);
    wait(&mut w, 0.1);
    assert!(w.player.body.feet.y < -0.05);
}

/// The player binds a comrade's leg: the bleeding almost stops, while the broken
/// bone stays broken.
#[test]
fn the_player_can_bandage_a_comrade() {
    let mut w = city("player -5 5 0, soldier -5 3.9 180", "soldier 30 -15 0");
    let thigh = w.folk.plan.part("left thigh").unwrap();
    let (at, way) = (w.on_body(1, thigh, v3(-0.09, 0.7, -0.10)), v3(0.0, 0.0, -1.0));
    bullet(&mut w, at - way * 0.5, at);
    wait(&mut w, 1.5);
    let (before, legs) = (w.folk.all[1].vitals.losing(&w.folk.plan).0, w.folk.all[1].vitals.legs);
    assert!(before > 0.05 && legs[0] < 0.4, "{before} {legs:?}");
    w.command(Command::Aid(true));
    wait(&mut w, 11.0);
    let after = w.folk.all[1].vitals.losing(&w.folk.plan).0;
    assert!(after < 0.35 * before, "{before} {after}");
    assert!(w.folk.all[1].vitals.legs[0] <= legs[0]);
}

/// Two fallen bodies on top of each other stop a pistol bullet that one person
/// behind them would have got.
#[test]
fn fallen_bodies_stop_bullets() {
    let mut w = city("player -5 5 0", "raider -5 2 0, raider -5 1.7 0, soldier 30 -15 0");
    for i in [1, 2] {
        w.folk.all[i].vitals.alive = false;
        w.folk.all[i].vitals.awake = false;
    }
    wait(&mut w, 4.0);
    let chest = [1, 2].map(|i| w.on_body(i, 1, v3(0.0, 1.3, 0.0)));
    let way = (chest[1] - chest[0]).unit();
    let r = RoundId(w.rounds.iter().position(|r| r.name == ".45 hollow point").unwrap());
    let n = w.bullets.len();
    w.shoot_from(r, Tumbler { at: chest[0] - way * 0.8, speed: way * 270.0, axis: way, turn: ZERO });
    wait(&mut w, 0.05);
    assert!(w.bullets[n].fate == Fate::Stuck || w.energy(&w.bullets[n]) < 40.0, "{:.0}", w.energy(&w.bullets[n]));
}

/// Twenty people fight: they shoot, take cover, go around each other and reload by
/// themselves, and the same battle always goes the same way.
#[test]
fn a_battle_runs_by_itself_and_repeats() {
    let run = || {
        let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
        w.populate(&text("body"), &format!("{}\n{}", text("folk"), text("battle"))).unwrap();
        let mut done = std::collections::BTreeSet::new();
        while w.time < 14_000_000 {
            w.step();
            if w.time % 100_000 == 0 {
                done.extend(w.folk.all.iter().flat_map(|f| f.mind.plan.first().copied()));
            }
        }
        (w.fingerprint(), done, w.bullets.len(), w.folk.all.iter().map(|f| f.vitals.blood.to_bits()).collect::<Vec<_>>())
    };
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(run);
        (run(), a.join().unwrap())
    });
    assert_eq!(a, b);
    for name in ["take cover", "go around", "reload", "shoot from cover"] {
        assert!(a.1.contains(name), "nobody did '{name}': {:?}", a.1);
    }
}

/// The player with this kit at a place, walking ahead and jumping once.
fn climbs(kit: &str, x: f64, z: f64, turn: f64, harm: impl Fn(&mut World)) -> (World, V3, f64) {
    let mut w = city(&format!("{kit} {x} {z} {turn}"), "soldier 30 -15 0");
    harm(&mut w);
    wait(&mut w, 0.2);
    w.command(Command::Look { yaw: turn.to_radians(), pitch: 0.0 });
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    w.command(Command::Jump);
    let (from, mut top) = (w.player.body.feet, 0.0f64);
    for _ in 0..1500 {
        wait(&mut w, 0.002);
        top = top.max(w.player.body.feet.y);
    }
    (w, from, top)
}

/// The player climbs through a window of a house and over a road barrier, and
/// stands on the ground behind it.
#[test]
fn the_player_climbs_through_a_window() {
    // The second wall piece of the south wall has a window.
    let (w, _, top) = climbs("player", -23.5, -3.9, 0.0, |_| {});
    let feet = w.player.body.feet;
    assert!(feet.z < -5.0 && top > 0.8 && feet.y < 0.3, "window: {feet:?} {top}");
    let (w, _, top) = climbs("player", -18.9, 5.7, -90.0, |_| {});
    let feet = w.player.body.feet;
    assert!(feet.x > -17.3 && top > 0.8 && feet.y < 0.1, "barrier: {feet:?} {top}");
}

/// The same climb fails for somebody who ran until there was no strength left and
/// for somebody with a broken arm, and that shows only when they try.
#[test]
fn tired_or_hurt_people_do_not_get_over() {
    // A yard wall of 1.9 metres.
    let (w, _, _) = climbs("soldier", -6.0, -8.0, 0.0, |_| {});
    assert!(w.player.going.failed.is_none() && w.player.body.feet.z < -9.2, "{:?} {:?}", w.player.going, w.player.body.feet);
    let (w, _, _) = climbs("soldier", -6.0, -8.0, 0.0, |w| w.player.going.effort.left = 0.0);
    assert!(w.player.going.failed == Some(Fail::Tired) && w.player.body.feet.z > -8.9, "{:?} {:?}", w.player.going, w.player.body.feet);
    let (w, _, _) = climbs("soldier", -6.0, -8.0, 0.0, |w| w.folk.all[0].vitals.arms = [0.1, 0.4]);
    assert!(w.player.going.failed == Some(Fail::Hurt) && w.player.body.feet.z > -8.9, "{:?} {:?}", w.player.going, w.player.body.feet);
    assert!(w.folk.all[0].vitals.agony > 0.05, "it hurts");
}

/// Sprinting into an enemy knocks them down; walking into them does not.
#[test]
fn running_into_somebody_knocks_them_down() {
    let down = |sprint: bool, far: f64| {
        let mut w = city(&format!("player {} 9 -90", -far), "soldier 0 9 90");
        w.command(Command::Look { yaw: -90f64.to_radians(), pitch: 0.0 });
        w.command(Command::Stance { sprint, crouch: false, aim: false });
        w.command(Command::Move { ahead: if sprint { 1.0 } else { 0.5 }, side: 0.0 });
        let mut fell = false;
        for _ in 0..1000 {
            wait(&mut w, 0.004);
            fell |= w.folk.all[1].limp;
        }
        fell
    };
    assert!(down(true, 5.0) && down(true, 3.0) && !down(false, 5.0));
}

/// An enemy climbs through a window when the path leads there, and plate armour
/// makes people heavier and slower.
#[test]
fn enemies_climb_and_gear_weighs() {
    let mut w = city("player 20 5 90", "soldier -23.5 -2.5 0");
    assert!(w.folk.all[0].going.mass > w.folk.all[1].going.mass + 8.0, "{} {}", w.folk.all[0].going.mass, w.folk.all[1].going.mass);
    w.folk.calm = false;
    w.folk.all[1].mind.act = street::brain::Act::Go;
    w.folk.all[1].mind.think_at = u64::MAX;
    w.folk.all[1].mind.path = w.folk.map.way([-23.5, -2.5], [-23.5, -8.0], |_| 0.0).unwrap();
    wait(&mut w, 7.0);
    let f = &w.folk.all[1];
    assert!(f.body.feet.z < -6.5 && f.body.feet.y < 0.3, "{:?} {:?} {:?}", f.body.feet, f.mind.path, f.going);
}

/// Enemies dare to throw a live grenade back now and then, and mostly run.
#[test]
fn enemies_sometimes_throw_grenades_back() {
    let one = |k: u64| {
        let mut w = city("player -5 5 -90", "elite 30 -15 0");
        w.folk.calm = false;
        // Another moment is another roll of the dice.
        wait(&mut w, 0.1 + 0.05 * k as f64);
        let feet = w.folk.all[1].body.feet;
        w.hurl(feet + v3(1.0, 0.2, 0.5), v3(0.0, -0.5, 0.0));
        let end = w.time + 5_600_000;
        let (mut dared, mut far) = (false, 0.0);
        while w.time < end {
            w.events.clear();
            w.step();
            dared |= w.folk.all[1].toss.is_some();
            if let Some(e) = w.events.iter().find(|e| matches!(e.what, Happening::Blast)) {
                far = (e.at - feet).length();
            }
        }
        (dared, far)
    };
    let all: Vec<_> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..4u64).map(|t| s.spawn(move || (0..3).map(|i| one(t * 3 + i)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    let (tried, done) = (all.iter().filter(|a| a.0).count(), all.iter().filter(|a| a.0 && a.1 > 5.0).count());
    println!("{tried} of 12 tried, {done} managed {all:.1?}");
    assert!((2..=10).contains(&tried) && done > 0);
}

/// A grenade that is aimed at a window mostly goes through it, one without aiming or
/// with empty muscles misses more often.
#[test]
fn aimed_grenades_go_through_windows() {
    let inside = |aim: f64, tired: bool| -> usize {
        let one = |k: u64| {
            // The window of the climbing test, from 9 metres away.
            let mut w = city("player -23.5 4.5 0", "soldier 30 -15 0");
            wait(&mut w, 0.05 * k as f64);
            w.command(Command::Look { yaw: 0.0, pitch: -0.02 });
            if tired {
                w.player.going.effort.spend(1e6);
            }
            w.command(Command::Grenade(1));
            wait(&mut w, 0.6 + aim);
            w.command(Command::Grenade(0));
            let g = w.loose.bodies.len() - 1;
            wait(&mut w, 3.2);
            let at = w.loose.bodies[g].at;
            println!("aim {aim} tired {tired}: {at:.1?}");
            at.z < -4.9 && at.z > -14.0 && at.y < 2.0
        };
        std::thread::scope(|s| {
            let parts: Vec<_> = (0..4u64).map(|t| s.spawn(move || (0..6).filter(|i| one(t * 6 + i)).count())).collect();
            parts.into_iter().map(|p| p.join().unwrap()).sum()
        })
    };
    let (calm, hasty) = (inside(1.0, false), inside(0.0, true));
    println!("{calm} of 24 when calm, {hasty} of 24 in a hurry and out of breath");
    assert!(calm >= 14 && hasty < calm);
}

/// A grenade that was never lit can be put away again. A cooked one can't, goes off soon
/// after it lands, and goes off in the hand of whoever waits too long.
#[test]
fn grenades_can_be_cooked_or_put_away() {
    let mut w = city("player -5 5 -90", "soldier 30 -15 0");
    let had = w.folk.all[0].mind.grenades;
    w.command(Command::Grenade(1));
    wait(&mut w, 1.0);
    assert!(w.folk.all[0].mind.grenades == had - 1 && !w.arc.is_empty());
    w.command(Command::Grenade(3));
    wait(&mut w, 0.1);
    assert!(w.folk.all[0].mind.grenades == had && w.folk.all[0].toss.is_none());
    // Cooked for too long.
    w.command(Command::Grenade(1));
    wait(&mut w, 1.0);
    w.command(Command::Grenade(2));
    wait(&mut w, 0.1);
    w.command(Command::Grenade(3));
    wait(&mut w, 3.0);
    assert!(w.folk.all[0].toss.is_some() && w.folk.all[0].vitals.awake, "a lit one was put away");
    wait(&mut w, 3.0);
    let f = &w.folk.all[0].vitals;
    assert!(!f.awake || !f.alive, "blood {} arms {:?}", f.blood, f.arms);
}

/// Nobody is the same: in one team people differ in strength, stamina, weight, aim and
/// temper, and the strong ones with little gear run faster than the weak ones with much.
#[test]
fn nobody_is_the_same() {
    let w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city"));
    let mut w = w.unwrap();
    w.populate(&text("body"), &format!("{}\n{}", text("folk"), text("battle"))).unwrap();
    wait(&mut w, 0.1);
    let mut all: Vec<(f64, f64)> = vec![];
    for (i, f) in w.folk.all.iter().enumerate() {
        let e = &f.going.effort;
        println!("{i:2} {:10} {:9} strong {:.2} lasting {:.2} body {:3.0} kg, all {:3.0} kg, runs {:.2}, aims {:.1} mrad, reacts {:.2} s, nerve {:.2}", w.folk.kinds[f.kind].name, f.temper,
            e.strong, e.lasting / 300.0, f.going.body, f.going.mass, f.going.quick(), f.skill.aim * 1e3, f.skill.react, f.resolve.nerve);
        all.push((f.going.quick(), e.strong));
    }
    let tempers: std::collections::BTreeSet<_> = w.folk.all.iter().map(|f| f.temper.clone()).collect();
    let (low, high) = all.iter().fold((9.0f64, 0.0f64), |m, a| (m.0.min(a.0), m.1.max(a.0)));
    assert!(tempers.len() >= 4 && high / low > 1.1, "{tempers:?} {low:.2} to {high:.2}");
}

/// Eight of a kind, all hit in the same place by the same rifle bullet. Nobody does
/// anything by themselves but react.
fn same_wound(kind: &str, part: usize, place: V3) -> World {
    let east: Vec<String> = (0..8).map(|i| format!("{kind} {} {} 180", -14.0 + 4.0 * i as f64, 8.0)).collect();
    let mut w = city("soldier 30 20 0", &east.join(", "));
    w.folk.calm = true;
    wait(&mut w, 0.1);
    for who in 1..9 {
        let at = w.on_body(who, part, place);
        // From behind: in front of them they hold a weapon that would stop a part of it.
        bullet(&mut w, at + v3(0.0, 0.0, 1.5), at);
    }
    w
}

/// The same bullet breaks the arm of eight untrained and eight highly trained people:
/// most of the untrained drop the weapon, hold the arm and scream; most of the trained
/// have a hand back on the weapon within a second and keep their teeth together.
#[test]
fn training_shows_when_somebody_is_hit() {
    let run = |kind: &str| {
        let mut w = same_wound(kind, 3, v3(-0.215, 1.25, 0.0));
        let (mut lost, mut loud, mut free) = (0, 0, 0);
        let mut screamed = [false; 9];
        for s in 0..30 {
            wait(&mut w, 0.1);
            for who in 1..9 {
                let f = &w.folk.all[who];
                screamed[who] |= matches!(f.voice, mechanics::vitals::Voice::Scream | mechanics::vitals::Voice::Shriek);
                if s == 12 {
                    lost += usize::from(!f.armed);
                    free += usize::from(f.armed && f.clutch <= 0.0);
                }
            }
        }
        loud += screamed.iter().filter(|s| **s).count();
        (lost, free, loud)
    };
    let (green, elite) = (run("conscript"), run("elite"));
    println!("dropped, hands free after a second, screamed: untrained {green:?}, trained {elite:?}");
    assert!(elite.0 <= 1 && elite.1 >= 5 && green.1 <= 3 && green.0 >= 4 && green.2 >= 4 && elite.2 <= 3, "{green:?} {elite:?}");
}

/// A bullet through the muscle of a thigh makes that leg give way for a moment and
/// then it carries again; a broken thigh bone brings most of them down.
#[test]
fn a_hit_leg_gives_way() {
    let dips = |x: f64| {
        let mut w = same_wound("soldier", 7, v3(x, 0.72, 0.0));
        let (mut deep, mut fell) = (0.0f64, 0);
        for _ in 0..100 {
            wait(&mut w, 0.02);
            (1..9).for_each(|i| deep = deep.min(w.folk.all[i].sag.0));
        }
        fell += (1..9).filter(|&i| w.folk.all[i].limp || w.folk.all[i].down > 0.3).count();
        (deep, fell)
    };
    let (flesh, bone) = (dips(-0.14), dips(-0.09));
    println!("knees give way {:.2} m, {} of 8 fall; broken bone: {} of 8", -flesh.0, flesh.1, bone.1);
    assert!(flesh.0 < -0.04 && flesh.1 <= 3 && bone.1 >= 6, "{flesh:?} {bone:?}");
}

/// Blood tells what happened: a torn neck artery spurts once per heartbeat, blood
/// runs together to a pool that grows, a crawling person draws a smear, and whoever
/// walks through the pool leaves prints that get fainter.
#[test]
fn blood_leaves_traces() {
    let mut w = city("soldier 0 8 0", "soldier 4 8 180");
    w.folk.calm = true;
    wait(&mut w, 0.1);
    let at = w.on_body(1, 2, v3(-0.033, 1.55, -0.01));
    bullet(&mut w, at + v3(0.0, 0.0, -1.5), at);
    wait(&mut w, 0.3);
    let count = |w: &World, from: usize, what: Happening| w.events[from..].iter().filter(|e| std::mem::discriminant(&e.what) == std::mem::discriminant(&what)).count();
    let from = w.events.len();
    let mut beats = 0.0;
    for _ in 0..40 {
        wait(&mut w, 0.1);
        beats += w.folk.all[1].vitals.ails.pulse / 600.0;
    }
    let spurts = w.events[from..].iter().filter(|e| matches!(e.what, Happening::Blood) && e.size > 4.0).count() as f64;
    println!("{beats:.1} heartbeats, {spurts} spurts");
    assert!((spurts - beats).abs() <= 2.5 && beats > 4.0, "{beats} {spurts}");
    wait(&mut w, 8.0);
    let pools: Vec<f64> = w.events[from..].iter().filter(|e| matches!(e.what, Happening::Pool)).map(|e| e.size).collect();
    assert!(pools.len() > 3 && pools.iter().fold(0.0f64, |a, b| a.max(*b)) > 50.0, "{pools:?}");
    // Through a pool, and on.
    let feet = w.player.body.feet;
    for k in 0..45 {
        let p = feet + v3(0.3 * ((k % 5) as f64 - 2.0), 0.0, -1.0 - 0.3 * (k / 5) as f64);
        let i = w.folk.map.at(p.x, p.z).unwrap();
        w.folk.stains.wet.insert(i, (200.0, p, 200.0));
    }
    let from = w.events.len();
    w.command(Command::Move { ahead: 1.0, side: 0.0 });
    wait(&mut w, 2.5);
    w.command(Command::Move { ahead: 0.0, side: 0.0 });
    let prints: Vec<f64> = w.events[from..].iter().filter(|e| matches!(e.what, Happening::Print)).map(|e| e.size).collect();
    assert!(prints.len() >= 3 && prints.last().unwrap() < &prints[0], "{prints:?}");
    // And back on the belly, with a broken leg.
    let at = w.on_body(0, 7, v3(-0.09, 0.72, 0.0));
    bullet(&mut w, at + v3(0.0, 0.0, -1.5), at);
    wait(&mut w, 4.0);
    let (from, feet) = (w.events.len(), w.player.body.feet);
    w.command(Command::Move { ahead: -1.0, side: 0.0 });
    wait(&mut w, 6.0);
    let far = (w.player.body.feet - feet).length();
    let smears = count(&w, from, Happening::Smear);
    println!("crawled {far:.1} m, {smears} smears");
    assert!(far > 0.8 && smears >= 3, "{far} {smears}");
}

/// Standing next to a grenade puts everybody out of the fight, at three metres some are
/// hurt badly and some get away with little, and at twenty metres only the ears ring.
#[test]
fn a_grenade_is_deadly_up_close() {
    let around = |far: f64| {
        let n = 6;
        let list: Vec<String> = (0..n).map(|i| {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            format!("conscript {:.2} {:.2} {:.0}", -60.0 + far * a.cos(), 60.0 + far * a.sin(), i * 60)
        }).collect();
        let mut w = city("player 40 60 0", &list.join(", "));
        w.explode(v3(-60.0, 0.03, 60.0), ZERO);
        wait(&mut w, 2.0);
        let f = &w.folk.all[1..];
        let out = f.iter().filter(|f| !f.vitals.awake || !f.vitals.can_stand()).count();
        let hurt = f.iter().filter(|f| !f.vitals.bleeds.is_empty()).count();
        (out, hurt, f.iter().filter(|f| f.vitals.ringing > 1.0).count())
    };
    let (next, near, away) = (around(0.9), around(3.0), around(20.0));
    println!("{next:?} {near:?} {away:?}");
    assert!(next.0 >= 5 && near.1 >= 3 && near.0 < next.0 && away.0 == 0 && away.1 <= 1 && near.2 == 6, "{next:?} {near:?} {away:?}");
}

/// The cover key runs to cover that lies where the player looks, around what is in the
/// way, and on arrival the player is hidden from that side.
#[test]
fn cover_is_looked_for_where_the_player_looks() {
    let mut reached = 0;
    for (x, z, turn) in [(13.35, -5.15, 190.0f64), (4.65, -0.35, 250.0), (10.65, -16.25, 263.0), (1.05, 10.15, 178.0), (-22.05, 7.45, 275.0)] {
        let mut w = city(&format!("player {x} {z} {turn}"), "soldier 30 -15 0");
        let yaw = turn.to_radians();
        w.command(Command::Look { yaw, pitch: -0.03 });
        wait(&mut w, 0.3);
        let from = w.player.body.feet;
        w.command(Command::Cover);
        let to = w.player.run_to.unwrap_or_else(|| panic!("nothing from {x} {z}"));
        let way = v3(to.at[0] - from.x, 0.0, to.at[1] - from.z);
        let (s, c) = yaw.sin_cos();
        assert!(way.unit().dot(v3(-s, 0.0, -c)) > 0.8, "{x} {z}: runs elsewhere, {way:?}");
        wait(&mut w, 5.0);
        reached += usize::from(w.player.run_to.is_none() && w.player.cover.is_some());
    }
    assert!(reached >= 4, "{reached} of 5");
}

/// At edges that stand at an angle too, firing without aiming brings the weapon out at
/// the side, left and right, and the player is back behind the edge afterwards.
#[test]
fn edges_work_from_every_angle() {
    let mut sides = [0, 0];
    for (x, z, turn) in [(-13.35, -9.35, 240.0f64), (4.05, 25.45, 0.0), (9.15, -9.95, 270.0), (-10.05, 20.05, 180.0), (-22.35, 16.75, 300.0), (9.75, -9.35, 30.0)] {
        let mut w = city(&format!("player {x} {z} {turn}"), "soldier 30 -15 0");
        w.command(Command::Look { yaw: turn.to_radians(), pitch: 0.0 });
        wait(&mut w, 0.6);
        let from = w.player.body.feet;
        w.command(Command::Trigger(true));
        wait(&mut w, 0.5);
        let b = &w.folk.all[0].blind;
        let v = w.view();
        assert!(b.to.is_some() && b.side != 0.0 && w.scene.look(v.muzzle, v.barrel, 1.0).is_none(), "{x} {z}: {b:?} {:?}", w.player.cover);
        sides[usize::from(b.side > 0.0)] += 1;
        w.command(Command::Trigger(false));
        wait(&mut w, 1.5);
        assert!((w.player.body.feet - from).length() < 0.3);
    }
    assert!(sides[0] > 0 && sides[1] > 0, "{sides:?}");
}

/// A rifle bullet that meets concrete at four degrees bounces off after a single touch,
/// clearly away from the wall and with most of its speed. At thirty degrees none do.
#[test]
fn flat_shots_bounce_once() {
    let mut w = city("player -5 5 0", "soldier 30 -15 0");
    let r = RoundId(w.rounds.iter().position(|r| r.name == "7.62x39 steel core").unwrap());
    let (out, along) = (v3(-1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0));
    let mut shot = |degrees: f64, k: usize| {
        let (s, c) = degrees.to_radians().sin_cos();
        let way = along * c - out * s;
        let on = v3(-24.4, 1.0 + 0.09 * k as f64, 0.2);
        let id = w.bullets.len();
        w.shoot_from(r, Tumbler { at: on - way * (0.3 / s).min(3.0), speed: way * 700.0, axis: way, turn: ZERO });
        let (mut touches, mut inside, start) = (0, false, w.time);
        while w.bullets[id].fate == Fate::Flying && w.time < start + 60_000 && (touches == 0 || (w.bullets[id].t.at - on).dot(out) < 0.05) {
            w.step();
            let now = w.bullets[id].touches();
            touches += usize::from(now && !inside);
            inside = now;
        }
        let b = &w.bullets[id];
        let v = b.t.speed;
        (b.fate == Fate::Flying && touches > 0 && v.dot(out) > 0.0, (v.dot(out) / v.length().max(1.0)).asin().to_degrees(), v.length(), touches)
    };
    let flat: Vec<_> = (0..6).map(|k| shot(4.0, k)).collect();
    println!("{flat:?}");
    assert!(flat.iter().filter(|s| s.0 && s.1 > 1.0 && s.2 > 450.0 && s.3 == 1).count() >= 5, "{flat:?}");
    let steep: Vec<_> = (6..10).map(|k| shot(30.0, k)).collect();
    // One that falls out of its own hole again with the speed of a dropped stone does not count.
    assert!(steep.iter().all(|s| !s.0 || s.2 < 20.0), "{steep:?}");
}

/// However a bullet comes down, it never slides along a surface: it digs in, or it bounces
/// and skips with less speed every time. The longest way in touch with something is a metre.
#[test]
fn no_bullet_slides() {
    let mut w = city("player -60 60 0", "soldier 30 -15 0");
    for round in ["7.62x39 steel core", ".45 full jacket"] {
        let r = RoundId(w.rounds.iter().position(|r| r.name == round).unwrap());
        // Three of these came back to the ground and slid 30 to 240 m before this was mended.
        for n in [31u64, 62, 156, 108, 46, 17, 139, 13] {
            let mut luck = mechanics::chance::Chance::new(n * 7919 + 1);
            let at = v3(-50.0 + 90.0 * luck.next(), 1.3, if luck.next() < 0.5 { 0.0 } else { 7.0 } + 3.0 * luck.next());
            let (turn, down) = (luck.next() * 6.283, (0.5 + 24.0 * luck.next()).to_radians());
            let way = v3(turn.cos() * down.cos(), -down.sin(), turn.sin() * down.cos());
            let id = w.bullets.len();
            w.shoot_from(r, Tumbler { at, speed: way * w.rounds[r.0].muzzle_speed, axis: way, turn: ZERO });
            let (mut near, mut last, start) = (0.0, at, w.time);
            while w.bullets[id].fate == Fate::Flying && w.time < start + 1_500_000 {
                w.step();
                let b = &w.bullets[id];
                near = if b.touches() { near + (b.t.at - last).length() } else { 0.0 };
                last = b.t.at;
                assert!(near < 1.0, "{round}, shot {n} slides");
            }
        }
    }
}
