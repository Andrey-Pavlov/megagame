use crash::{Content, EventKind, Start, World, GRAVITY, STEP};
use mechanics::{carve::cuboid, math::PI, space::v3};

fn world() -> World {
    World::new(&Content::load(
        include_str!("../../../content/solids.txt"),
        include_str!("../../../content/structures.txt"),
        include_str!("../../../content/vehicles.txt"),
    ).unwrap())
}

fn crash(start: Start, seconds: f64) -> World {
    let mut w = world();
    w.begin(start);
    while w.awake() && w.time() < seconds {
        w.step();
    }
    w
}

fn kmh(speed: f64) -> Start {
    Start { speed: speed / 3.6, ..Start::default() }
}

/// The curb throws the car into the air and turns it over, and the car then reaches the house.
#[test]
fn curb_flips_the_car_into_the_house() {
    let w = crash(Start::default(), 2.5);
    let time = |k| w.event(k).unwrap_or_else(|| panic!("no {k:?}")).time;
    assert!(time(EventKind::CurbHit) < time(EventKind::TookOff));
    assert!(time(EventKind::TookOff) < time(EventKind::HouseTouched));
    assert!(w.turns > 1.0 && w.erased > 1000.0, "{} {}", w.turns, w.erased);
}

/// At walking pace the car just stops against the curb: no flip, hardly any damage, no broken curb.
#[test]
fn slow_car_is_stopped_by_the_curb() {
    let mut w = world();
    w.begin(kmh(50.0)); // the skid over the road takes most of this speed
    while w.awake() && w.time() < 4.0 {
        w.step();
    }
    assert!(w.turns < 0.5 && w.erased == 0.0, "{} {}", w.turns, w.erased);
    assert!(w.car.damage() < 0.1 && w.curb_lost() < 0.01, "{} {}", w.car.damage(), w.curb_lost());
}

/// A faster crash bends the car more, and the curb gets chipped.
#[test]
fn faster_means_more_damage() {
    let (slow, fast) = (crash(kmh(80.0), 1.0), crash(kmh(150.0), 1.0));
    assert!(fast.car.damage() > 2.0 * slow.car.damage(), "{} {}", fast.car.damage(), slow.car.damage());
    assert!(fast.curb_lost() > 0.0);
}

/// The same start gives exactly the same crash.
#[test]
fn same_start_same_crash() {
    assert_eq!(crash(Start::default(), 2.5).fingerprint(), crash(Start::default(), 2.5).fingerprint());
}

/// When the house may push back, the car ends up slower.
#[test]
fn heavy_house_slows_the_car() {
    let run = |resistance| crash(Start { resistance, ..Start::default() }, 2.5).car.frame.motion().1.length();
    assert!(run(1.0) < 0.7 * run(0.0));
}

/// The untouched house stands on its own. With all outer and inner walls cut through, it comes down.
#[test]
fn house_needs_its_walls() {
    let mut w = world();
    for _ in 0..120 {
        w.solid.step(GRAVITY, STEP);
    }
    assert_eq!(w.standing(), 1.0);
    w.solid.cut(0, &cuboid(v3(8.0, 0.5, -10.0), v3(20.0, 0.9, 10.0)));
    for _ in 0..240 {
        w.solid.step(GRAVITY, STEP);
    }
    assert!(w.standing() < 0.2, "{}", w.standing());
}

/// One wall gone brings down what it carried, while the rest of the house stays.
#[test]
fn house_can_partly_collapse() {
    let mut w = world();
    // The ground floor walls of the front half.
    w.solid.cut(0, &cuboid(v3(9.0, 0.1, -10.0), v3(13.2, 2.5, 10.0)));
    for _ in 0..960 {
        w.solid.step(GRAVITY, STEP);

    }
    assert!((0.2..0.85).contains(&w.standing()), "{}", w.standing());
}

/// Even at 200 km/h the calculation stays sane: torn-off parts never go faster than twice the car did.
#[test]
fn nothing_explodes() {
    for degrees in [0.0, 45.0, 180.0] {
        let w = crash(Start { speed: 55.0, skid: degrees * PI / 180.0, ..Start::default() }, 1.5);
        for j in &w.car.frame.joints {
            assert!(j.speed.length() < 110.0 && j.at.y > -0.5, "{degrees} {j:?}");
        }
    }
}
