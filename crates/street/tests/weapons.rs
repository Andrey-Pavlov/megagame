//! Big rifles, bolts, scopes, and choosing between them.
use street::{world::Command, World};

fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The street with the car and the house; `battle`: one enemy far away as well.
fn world(battle: bool) -> World {
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), if battle { text("city") } else { String::new() }.as_str()).unwrap();
    if battle {
        let teams = format!("{}\n[team one]\nalike = 1\nside = 0\npeople = player -6 9 -90\n[team two]\nside = 1\npeople = soldier 30 -15 0\n", text("folk"));
        w.populate(&text("body"), &teams).unwrap();
        w.folk.calm = true;
    }
    wait(&mut w, 0.3);
    w
}

fn wait(w: &mut World, seconds: f64) {
    let end = w.time + (seconds * 1e6) as u64;
    while w.time < end {
        w.step();
    }
}

fn gun(w: &World, name: &str) -> usize {
    w.guns.iter().position(|g| g.name.starts_with(name)).unwrap()
}

fn shots(w: &World) -> usize {
    w.bullets.iter().filter(|b| b.by == Some(0)).count()
}

/// As long as the trigger is held the bolt stays closed on the empty case, so the shooter can watch
/// the hit. Letting go works it: the scope swings, comes back to rest, and the next shot is ready.
#[test]
fn holding_the_trigger_postpones_the_bolt() {
    for battle in [false, true] {
        let mut w = world(battle);
        let n = gun(&w, "awm");
        w.command(Command::Gun(n));
        wait(&mut w, 3.0);
        w.command(Command::Stance { sprint: false, crouch: false, aim: true });
        wait(&mut w, 1.0);
        assert!(w.player.scoped > 0.95, "the eye is not behind the scope: {}", w.player.scoped);
        w.command(Command::Trigger(true));
        wait(&mut w, 3.0);
        assert_eq!(shots(&w), 1);
        let spent = |w: &World| if battle { w.held(0).unwrap().spent } else { w.player.spent };
        assert!(spent(&w), "the bolt was worked with the finger on the trigger");
        let calm = w.view().barrel;
        w.command(Command::Trigger(false));
        let (mut swings, mut took) = (0.0f64, 0);
        while spent(&w) && took < 3000 {
            wait(&mut w, 0.001);
            took += 1;
            swings = swings.max(w.view().barrel.cross(calm).length());
        }
        assert!((900..2600).contains(&took), "the bolt took {took} ms");
        assert!((0.003..0.06).contains(&swings), "the scope swings {swings} radians");
        wait(&mut w, 1.0);
        let rest = w.view().barrel.cross(calm).length();
        assert!(rest < swings.max(0.006), "it stays off: {rest}");
        w.command(Command::Trigger(true));
        wait(&mut w, 0.1);
        assert_eq!(shots(&w), 2, "no second shot");
    }
}

/// The .50 loads itself but fires once per click, kicks harder than the AK, and its bullet carries about
/// eight times as much energy.
#[test]
fn the_fifty_is_half_automatic_and_strong() {
    let back = |name: &str| {
        let mut w = world(false);
        let n = gun(&w, name);
        w.command(Command::Gun(n));
        wait(&mut w, 1.0);
        w.command(Command::Automatic(name.starts_with("ak")));
        let before = w.view().barrel;
        w.command(Command::Trigger(true));
        let (mut most, mut joules) = (0.0f64, 0.0f64);
        for _ in 0..90 {
            wait(&mut w, 0.001);
            most = most.max(w.player.recoil.tool().2);
            joules = joules.max(w.bullets.iter().filter(|b| b.by == Some(0)).map(|b| w.energy(b)).fold(0.0, f64::max));
        }
        assert!(w.view().barrel.cross(before).length() < 0.2);
        (most, joules, w)
    };
    let (ak, fifty) = (back("ak"), back("barrett"));
    assert!(fifty.0 > 1.5 * ak.0, "kick {} {}", ak.0, fifty.0);
    assert!((6.0..10.0).contains(&(fifty.1 / ak.1)), "{} {}", ak.1, fifty.1);
    let mut w = fifty.2;
    w.command(Command::Automatic(true));
    wait(&mut w, 1.5);
    assert_eq!(shots(&w), 1, "it fires on by itself");
    w.command(Command::Trigger(false));
    w.command(Command::Trigger(true));
    wait(&mut w, 0.1);
    assert_eq!(shots(&w), 2);
}

/// In the battle every weapon can be taken from the rack: it takes a moment, a heavier one longer, its
/// weight counts, and the old one keeps the rounds that are left.
#[test]
fn every_weapon_can_be_tried_in_a_battle() {
    let mut w = world(true);
    w.command(Command::Trigger(true));
    wait(&mut w, 0.25);
    w.command(Command::Trigger(false));
    let left = w.held(0).unwrap().rounds;
    assert!(left < 30);
    wait(&mut w, 0.5);
    let light = w.player.going.mass;
    for n in 0..w.guns.len() {
        w.command(Command::Gun(n));
        wait(&mut w, 0.2);
        assert!(n == 0 || !w.ready(0), "{n} is there at once");
        wait(&mut w, 2.5);
        assert!(w.ready(0) && w.held(0).unwrap().gun == n, "{n} is not in the hands");
        let before = shots(&w);
        w.command(Command::Trigger(true));
        wait(&mut w, 0.05);
        w.command(Command::Trigger(false));
        assert!(w.guns[n].beam || shots(&w) > before, "{n} does not fire");
        if w.guns[n].name.starts_with("barrett") {
            assert!(w.player.going.mass > light + 8.0, "{} {light}", w.player.going.mass);
        }
        wait(&mut w, 0.5);
    }
    w.command(Command::Gun(0));
    wait(&mut w, 2.0);
    assert!(w.held(0).unwrap().rounds < left, "the magazine filled itself");
}

/// Another sort of bullets in the battle: a magazine change, and then these fly.
#[test]
fn bullets_can_be_chosen_in_a_battle() {
    let mut w = world(true);
    w.command(Command::Load(1));
    wait(&mut w, 0.3);
    assert!(!w.ready(0));
    wait(&mut w, 4.0);
    w.command(Command::Trigger(true));
    wait(&mut w, 0.05);
    let b = w.bullets.iter().find(|b| b.by == Some(0)).expect("no shot");
    assert!(w.rounds[b.round.0].name.ends_with("hollow point"));
}

/// The endless laser cuts people as it cuts walls: swept across somebody's legs, it takes them off.
#[test]
fn the_laser_cuts_people() {
    let mut w = world(true);
    w.command(Command::Gun(2));
    wait(&mut w, 2.5);
    let legs = |w: &World| w.on_body(1, 9, w.folk.plan.parts[9].joint);
    // Six metres in front of the enemy, looking at the knees from the right to the left.
    let at = legs(&w);
    w.player.body.feet = mechanics::space::v3(at.x - 6.0, 0.0, at.z);
    wait(&mut w, 0.1);
    w.command(Command::Trigger(true));
    for i in 0..40 {
        w.command(Command::Look { yaw: -std::f64::consts::FRAC_PI_2 + 0.12 - 0.006 * i as f64, pitch: -0.13 });
        wait(&mut w, 0.03);
    }
    w.command(Command::Trigger(false));
    wait(&mut w, 0.5);
    let f = &w.folk.all[1];
    assert!(!f.vitals.can_stand() || (9..=10).any(|p| !f.vitals.there[p]), "{:?} {:?}", f.vitals.there, f.vitals.bleeds.len());
}
