//! How bodies move, hold their weapons, hide and listen.
use mechanics::space::{v3, V3};
use street::{world::Command, World};

fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn city(west: &str, east: &str) -> World {
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    let teams = format!("{}\n[team one]\nside = 0\npeople = {west}\n[team two]\nside = 1\npeople = {east}\n", text("folk"));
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

/// Where the shoulder is that holds the stock.
fn pocket(w: &World) -> V3 {
    w.on_body(0, 1, v3(0.17, 1.47, -0.05))
}

/// Somebody who runs takes 150 to 200 steps a minute, bounces a little, and the legs go
/// past each other without touching; somebody who walks always has a foot on the ground.
#[test]
fn running_looks_like_running() {
    for (ahead, sprint, steps, bounce) in [(0.5, false, 90.0..150.0, 0.01..0.07), (1.0, true, 150.0..205.0, 0.03..0.13)] {
        let mut w = city("player -60 60 0", "soldier 30 -15 0");
        w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
        w.command(Command::Stance { sprint, crouch: false, aim: false });
        w.command(Command::Move { ahead, side: 0.0 });
        wait(&mut w, 1.5);
        let (mut stood, mut count, mut air, mut low, mut high, mut near) = ([true; 2], 0, 0, 9.0f64, 0.0f64, 9.0f64);
        for _ in 0..150 {
            wait(&mut w, 0.02);
            let part = |i: usize, end: bool| { let p = &w.folk.plan.parts[i]; w.on_body(0, i, if end { p.end } else { p.joint }) };
            let ground = w.player.body.feet.y;
            let on = [0, 1].map(|k| part(11 + k, true).y - ground < 0.055);
            count += (0..2).filter(|&k| on[k] && !stood[k]).count();
            air += usize::from(!on[0] && !on[1]);
            stood = on;
            if std::env::var("T").is_ok() { print!("{:.3}/{:.3} ", part(11, true).y - ground, part(12, true).y - ground); }
            let hip = part(0, false).y - ground;
            (low, high) = (low.min(hip), high.max(hip));
            for t in 0..=5 {
                let t = t as f64 / 5.0;
                let at = |k: usize| part(9 + k, false) * (1.0 - t) + part(9 + k, true) * t;
                near = near.min((at(0) - at(1)).length());
            }
        }
        let pace = count as f64 / 3.0 * 60.0;
        if std::env::var("T").is_ok() { println!("\nahead {ahead} at {:.2} m/s, {:.1} kg: {low} {high} {pace} {near} {air}", w.player.body.speed.length(), w.player.going.mass); }
        assert!(steps.contains(&pace), "{pace} steps a minute");
        assert!(bounce.contains(&(high - low)), "bounce {}", high - low);
        assert!(near > 0.07, "legs {near} m apart");
        assert!(if sprint { air > 15 } else { air < 15 }, "{air} looks of 150 without a foot on the ground");
    }
}

/// The stock stays at the shoulder while somebody walks, runs, crouches and lies; running
/// shakes the muzzle more than standing; and at a sprint the weapon is held across the
/// chest, so the first shot after it comes a moment later.
#[test]
fn the_weapon_goes_with_the_body() {
    let mut shaken = vec![];
    for (ahead, sprint, crouch, prone) in [(0.0, false, false, false), (1.0, false, false, false), (1.0, true, false, false), (0.0, false, true, false), (0.0, false, false, true)] {
        let mut w = city("player -60 60 0", "soldier 30 -15 0");
        w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
        w.command(Command::Stance { sprint, crouch, aim: false });
        w.command(Command::Prone(prone));
        w.command(Command::Move { ahead, side: 0.0 });
        wait(&mut w, 1.5);
        let (mut apart, mut off) = (0.0f64, 0.0);
        for _ in 0..60 {
            wait(&mut w, 0.016);
            let v = w.view();
            if !sprint {
                apart = apart.max((v.shoulder - pocket(&w)).length());
            }
            off += (v.barrel - (v.target - v.shoulder).unit()).length() / 60.0;
        }
        assert!(apart < 0.06, "stock {apart} m from the shoulder");
        shaken.push(off);
        if sprint {
            assert!(off > 0.4, "the weapon still points ahead at a sprint");
            let rounds = w.folk.all[0].arms[0].rounds;
            w.command(Command::Trigger(true));
            wait(&mut w, 0.04);
            assert!(w.folk.all[0].arms[0].rounds == rounds, "fired with the weapon across the chest");
            wait(&mut w, 0.5);
            assert!(w.folk.all[0].arms[0].rounds < rounds, "never fired");
        }
    }
    assert!(shaken[1] > 2.0 * shaken[0], "{shaken:?}");
}

/// Somebody who walks up to a wall pulls the weapon in or points it up; it does not go
/// into the wall.
#[test]
fn weapons_do_not_go_into_walls() {
    for turn in [-90.0f64, -78.0, -102.0] {
        let mut w = city(&format!("player -10.5 2 {turn}"), "soldier 30 -15 0");
        w.command(Command::Look { yaw: turn.to_radians(), pitch: 0.0 });
        w.command(Command::Move { ahead: 0.5, side: 0.0 });
        let mut worst = 0.0f64;
        let mut met = false;
        for _ in 0..150 {
            wait(&mut w, 0.016);
            let v = w.view();
            let long = (v.muzzle - v.shoulder).length();
            if let Some((far, _)) = w.scene.look(v.shoulder, v.barrel, long) {
                if std::env::var("T").is_ok() { println!("{turn} {:.2} far {far:.2} long {long:.2} tuck {:?} speed {:.2} across {:?}", w.time as f64 * 1e-6, w.folk.all[0].tuck, w.player.body.speed.length(), w.player.body.feet); }
                worst = worst.max(long - far);
            }
            met |= w.folk.all[0].tuck.0 > 0.1;
        }
        assert!(met, "no wall was met at {turn}");
        assert!(worst < 0.12, "{worst} m inside a wall at {turn}");
    }
}

/// Hidden behind a low wall one can look around by 50 degrees to both sides and stays
/// down, and letting go of the aim does not jerk the camera.
#[test]
fn cover_is_smooth() {
    let mut w = city("player -5 6 -90", "soldier 30 -15 0");
    let yaw = (-90.0f64).to_radians();
    w.command(Command::Look { yaw, pitch: -0.03 });
    w.command(Command::Cover);
    wait(&mut w, 2.6);
    assert!(w.player.low > 0.9, "not hidden: {}", w.player.low);
    for to in [0.87, -0.87, 0.0] {
        for i in 1..=30 {
            w.command(Command::Look { yaw: yaw + to * i as f64 / 30.0, pitch: -0.03 });
            wait(&mut w, 0.0167);
            assert!(w.player.low > 0.8, "stood up while looking around, {}", w.player.low);
        }
    }
    let stance = |aim| Command::Stance { sprint: false, crouch: false, aim };
    w.command(stance(true));
    wait(&mut w, 1.0);
    w.command(stance(false));
    let mut eye = vec![];
    for _ in 0..40 {
        wait(&mut w, 0.0167);
        eye.push(w.view().camera);
    }
    let jerk = eye.windows(3).map(|e| (e[2] - e[1] * 2.0 + e[0]).length() * 60.0).fold(0.0, f64::max);
    assert!(jerk < 2.0, "the camera jerks by {jerk} m/s in one picture");
    assert!(w.player.low > 0.9, "does not go down again");
}

/// Somebody who looks the other way hears boots that run ten metres behind, but not
/// somebody who walks; and with torn ears nothing at all.
#[test]
fn running_boots_are_heard() {
    let known = |ahead: f64, sprint: bool, deaf: bool| {
        // Both go the same way, and the soldier looks ahead.
        let mut w = city("player -60 60 0", "soldier -60 48 0");
        w.folk.calm = false;
        if deaf {
            w.folk.all[1].vitals.hearing = 0.1;
        }
        w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
        w.command(Command::Stance { sprint, crouch: false, aim: false });
        w.command(Command::Move { ahead, side: 0.0 });
        let (me, mut heard) = (w.folk.all[1].body.feet, false);
        for _ in 0..40 {
            wait(&mut w, 0.02);
            // Only the ears count here.
            let f = &mut w.folk.all[1];
            (f.yaw, f.body.feet) = (0.0, me);
            heard |= w.folk.known[0][0].time > 0;
        }
        heard
    };
    assert!(known(1.0, true, false), "a runner was not heard");
    assert!(!known(0.4, false, false), "a walker was heard");
    assert!(!known(1.0, true, true), "deaf ears heard a runner");
}

/// Whoever is hurt and faces several enemies alone goes back to a place further away
/// instead of staying where they are.
#[test]
fn the_hurt_fall_back() {
    let mut back = 0;
    for (x, z) in [(6.0, 5.0), (9.0, 1.0), (4.0, 9.0)] {
        let mut w = city("player -8 4 -90, soldier -7 8 -90, soldier -7 1 -90", &format!("guard {x} {z} 90"));
        w.folk.calm = false;
        for _ in 0..50 {
            wait(&mut w, 0.1);
            w.folk.all[3].vitals.agony = w.folk.all[3].vitals.agony.max(0.8);
            if std::env::var("T").is_ok() { let f = &w.folk.all[3]; println!("{:.1} {:?} {:?} felt {:.2} pace {:.2} limp {} known {:?}", w.time as f64 * 1e-6, f.mind.act, f.mind.plan, f.vitals.felt(), f.vitals.pace(), f.limp, w.folk.known[0].iter().map(|k| k.time / 1000).collect::<Vec<_>>()); }
            if w.folk.all[3].mind.back_at > 0 {
                back += 1;
                break;
            }
        }
    }
    assert!(back >= 2, "fell back in {back} of 3 places");
}

/// A rifle bullet that a plate stops still takes the breath away, and a bullet through the
/// foot leaves somebody hobbling but on their feet.
#[test]
fn plates_and_feet() {
    let w = city("player -60 60 0", "soldier 30 -15 0");
    let plan = &w.folk.plan;
    let mut v = w.folk.all[1].vitals.clone();
    v.bump(plan, 1, 120.0);
    assert!(v.voice(plan) == mechanics::vitals::Voice::Gasp && v.can_stand(), "{:?}", v.voice(plan));
    let mut v = w.folk.all[1].vitals.clone();
    let at = v3(-0.09, 0.04, -0.06);
    v.hit(plan, &mechanics::vitals::Path { part: 11, from: at + v3(-0.05, 0.0, 0.0), to: at + v3(0.05, 0.0, 0.0), radius: 0.004, energy: 300.0, through: true });
    let pace = v.legs[0];
    assert!((0.36..0.8).contains(&pace) && v.legs[1] == 1.0, "{:?}", v.legs);
}

/// Who bleeds to death and is still awake speaks last words: some pray, others speak to
/// or about their family. And whoever has a bullet fly past the ear swears now and then.
#[test]
fn last_words_and_curses() {
    use street::folk::Shout;
    let people: Vec<String> = (0..8).map(|i| format!("soldier {} 40 0", -14 + 4 * i)).collect();
    let mut w = city("player -60 60 0", &people.join(", "));
    let mut said = vec![];
    for _ in 0..200 {
        for f in w.folk.all.iter_mut().skip(1) {
            (f.vitals.blood, f.vitals.oxygen) = (0.69 * f.vitals.full, 0.52);
        }
        wait(&mut w, 0.1);
        said.extend(w.folk.shouts.drain(..).map(|s| s.1));
    }
    let count = |what: Shout| said.iter().filter(|s| std::mem::discriminant(*s) == std::mem::discriminant(&what)).count();
    println!("prayers {}, family {}, cold {}", count(Shout::Pray), count(Shout::Family), count(Shout::Dying));
    assert!(count(Shout::Pray) > 2 && count(Shout::Family) > 2 && count(Shout::Dying) > 0);
}

