use sword::{Content, EventKind, Start, World};

fn world(start: Start, seconds: f64) -> World {
    let f = |n: &str| std::fs::read_to_string(format!("../../content/{n}.txt")).unwrap();
    let mut w = World::new(Content::load(&f("materials"), &f("slicing_car"), &f("slicing"), &f("handbook")).unwrap());
    w.begin(start);
    while w.awake() && w.time() < seconds {
        w.step();
    }
    w
}

fn whole() -> f64 {
    world(Start::default(), 0.0).car.mass()
}

/// Pieces that are more than loose parts.
fn big(w: &World) -> Vec<(f64, mechanics::space::V3, mechanics::space::V3)> {
    w.pieces().into_iter().filter(|p| p.0 > 60.0).collect()
}

/// At 100 km/h nose first, the car ends up as two halves of about the same
/// weight. Nothing appears or vanishes: halves, chips and glass add up to the car.
#[test]
fn a_fast_car_is_cut_in_two() {
    let w = world(Start::default(), 1.0);
    let p = big(&w);
    assert_eq!(p.len(), 2, "{p:?}");
    assert!((p[0].0 / p[1].0 - 1.0).abs() < 0.1, "{p:?}");
    let all: f64 = w.car.mass() + w.car.chips + w.glass_lost;
    assert!((all - whole()).abs() < 0.1, "{all} {}", whole());
}

/// The energy the cut takes really is missing from the speed of the car.
#[test]
fn cutting_costs_speed() {
    let w = world(Start::default(), 0.42);
    let speed = Start::default().speed;
    let moving: f64 = w.pieces().iter().map(|p| 0.5 * p.0 * p.2.dot(p.2)).sum();
    let lost = 0.5 * whole() * speed * speed - moving;
    assert!(w.work.energy > 5e4 && lost > 0.8 * w.work.energy && lost < 1.7 * w.work.energy, "{lost} {}", w.work.energy);
}

/// At 30 km/h the car has too little energy: it gets stuck on the blade in one piece.
#[test]
fn a_slow_car_gets_stuck() {
    let w = world(Start { speed: 30.0 / 3.6, ..Start::default() }, 8.0);
    assert_eq!(big(&w).len(), 1);
    assert!(w.event(EventKind::Stuck).is_some() && w.asleep);
}

/// Sideways, the blade parts the front of the car from the back.
#[test]
fn sideways_parts_front_from_back() {
    let w = world(Start { angle: std::f64::consts::FRAC_PI_2, ..Start::default() }, 0.8);
    let p = big(&w);
    assert_eq!(p.len(), 2, "{p:?}");
    // The engine is in the front, which came in on one side of the blade.
    let engine = w.stuffs().iter().position(|s| s.name == "cast iron").unwrap() as u32;
    let with: std::collections::BTreeSet<u32> = w.car.cells.iter().zip(&w.car.body)
        .filter(|(c, _)| c.alive && c.block == 0 && c.scraps.iter().any(|s| s.stuff == engine)).map(|c| *c.1).collect();
    assert_eq!(with.len(), 1);
}

/// A blade lying across the road takes the top off and leaves the wheels below.
#[test]
fn a_lying_blade_takes_the_top_off() {
    let w = world(Start { upright: false, height: 1.0, ..Start::default() }, 0.45);
    let p = big(&w);
    assert_eq!(p.len(), 2, "{p:?}");
    assert!(p[0].0 > 2.0 * p[1].0 && p[0].1.y < 0.7 && p[1].1.y > 0.9, "{p:?}");
}

/// A car that passes beside the sword is not touched and drives straight on.
#[test]
fn a_miss_changes_nothing() {
    let w = world(Start { offset: 1.5, ..Start::default() }, 1.5);
    let p = w.pieces();
    assert!(w.events.is_empty() && p.len() == 1);
    assert!(p[0].2.x > 26.0 && (p[0].1.z - 1.5).abs() < 0.2, "{p:?}");
}

/// The halves really are separate: they fall over, stay above the ground, and
/// end up in different places.
#[test]
fn halves_live_on_by_themselves() {
    let w = world(Start { angle: std::f64::consts::FRAC_PI_2, ..Start::default() }, 6.0);
    let p = big(&w);
    assert!(p.len() >= 2);
    assert!((p[0].1 - p[1].1).length() > 1.5, "{p:?}");
    for j in w.car.cells.iter().enumerate().filter(|(_, c)| c.alive) {
        for t in &j.1.touch {
            let at = w.car.world(j.0 as u32, *t);
            assert!(at.y > -0.15 && at.y < 3.0, "{at:?}");
        }
    }
}

/// The same start gives exactly the same wreck.
#[test]
fn same_start_same_wreck() {
    let s = Start { speed: 25.0, angle: 0.6, offset: 0.2, lean: 0.3, ..Start::default() };
    assert_eq!(world(s, 1.2).fingerprint(), world(s, 1.2).fingerprint());
}

/// Nothing is ever drawn out into spikes: in ten different crashes no bar of the
/// wreck is longer than two and a half times what it was made.
#[test]
fn no_part_is_stretched_into_a_spike() {
    let runs: Vec<_> = (0..10).map(|n| {
        std::thread::spawn(move || {
            let n = n as f64;
            let s = Start { speed: 14.0 + 3.0 * n, angle: 0.63 * n, offset: 0.12 * n - 0.5, lean: 0.08 * n - 0.4,
                upright: n as u32 % 2 == 0, height: 0.4 + 0.1 * n, sharp: 0.1 * n };
            let mut w = world(s, 0.0);
            let mut worst: f64 = 0.0;
            while w.awake() && w.time() < 3.0 {
                w.step();
                if w.steps % 24 == 1 {
                    for b in &w.car.frame.bars {
                        let long = (w.car.frame.joints[b.a as usize].at - w.car.frame.joints[b.b as usize].at).length();
                        worst = worst.max(long / b.made);
                    }
                }
            }
            (n, worst)
        })
    }).collect();
    let all: Vec<_> = runs.into_iter().map(|r| r.join().unwrap()).collect();
    assert!(all.iter().all(|r| r.1 < 2.5), "{all:?}");
}

/// Free strokes: each one that goes all the way through a parked car makes more
/// pieces, in any direction, and no weight gets lost. A miss changes nothing.
#[test]
fn strokes_cut_again_and_again() {
    use mechanics::space::v3;
    let mut w = world(Start { speed: 0.0, ..Start::default() }, 0.3);
    let eye = v3(-7.0, 1.2, 8.0);
    assert_eq!(w.slash(eye, v3(-12.0, 5.0, 0.0), v3(-2.0, 5.0, 0.0)), 0);
    let mut before = w.pieces().len();
    for (a, b) in [((-7.3, 4.0), (-6.7, -2.0)), ((-12.0, 0.7), (-2.0, 0.9)), ((-11.0, -1.5), (-3.0, 3.0))] {
        assert!(w.slash(eye, v3(a.0, a.1, 0.0), v3(b.0, b.1, 0.0)) > 5);
        assert!(w.pieces().len() > before, "{} {before}", w.pieces().len());
        before = w.pieces().len();
        for _ in 0..100 {
            w.step();
        }
    }
    let all = w.car.mass() + w.car.chips + w.glass_lost;
    assert!((all - whole()).abs() < 0.1, "{all}");
}

/// A short stroke that ends inside the car leaves a gash, but the car stays in one piece.
#[test]
fn a_short_stroke_leaves_a_gash() {
    use mechanics::space::v3;
    let mut w = world(Start { speed: 0.0, ..Start::default() }, 0.1);
    assert!(w.slash(v3(-7.0, 1.2, 8.0), v3(-12.0, 0.8, 0.0), v3(-7.0, 0.8, 0.0)) > 3);
    let p = w.pieces();
    assert!(p[0].0 > 0.95 * whole(), "{p:?}");
}

/// The same crash with three blades: the sharper the edge, the less energy the
/// cut takes. The sharpest cuts the car in two; the dullest only wrecks it.
#[test]
fn a_sharper_blade_cuts_easier() {
    let runs: Vec<World> = [1.0, 0.85, 0.0].map(|sharp| world(Start { speed: 70.0 / 3.6, sharp, ..Start::default() }, 1.5)).into();
    assert_eq!(big(&runs[0]).len(), 2);
    assert_eq!(big(&runs[2]).len(), 1);
    // Metres of car that the blade got through.
    let through: Vec<usize> = runs.iter().map(|w| w.work.cut).collect();
    assert!(through[0] >= through[1] && through[1] > 2 * through[2], "{through:?}");
    assert!(runs[2].car.bent() > runs[0].car.bent(), "{} {}", runs[2].car.bent(), runs[0].car.bent());
}

/// Cutting lengthwise through the seats leaves seat halves that nothing holds:
/// they are objects of their own, with their own weight and speed.
#[test]
fn loose_parts_are_objects() {
    let w = world(Start { upright: false, height: 0.6, ..Start::default() }, 1.5);
    let foam = w.stuffs().iter().position(|s| s.name == "seat foam").unwrap() as u32;
    let mut only_seat = std::collections::BTreeMap::new();
    for (c, b) in w.car.cells.iter().zip(&w.car.body).filter(|(c, _)| c.alive) {
        *only_seat.entry(*b).or_insert(true) &= c.scraps.iter().all(|s| s.stuff == foam);
    }
    assert!(only_seat.values().filter(|s| **s).count() > 0, "{} bodies", w.car.bodies);
}

/// A cut through the fuel tank lets the petrol out. What is left, what flies
/// and what lies on the road add up to what was in the car. A miss leaks nothing.
#[test]
fn cut_tanks_leak() {
    let missed = world(Start { offset: 1.5, ..Start::default() }, 0.5);
    let full = missed.liquid_left();
    assert_eq!(missed.spill.volume(), 0.0);
    let w = world(Start::default(), 3.0);
    assert!(w.liquid_left() < 0.7 * full, "{} {full}", w.liquid_left());
    assert!((w.liquid_left() + w.spill.volume() + w.unshed() - full).abs() < 1e-6 * full);
    assert!(w.spill.puddles.len() > 3);
}

/// The wheels of a parked car stand upright, within three degrees.
#[test]
fn wheels_stand_straight() {
    let w = world(Start { speed: 0.0, ..Start::default() }, 1.0);
    for (i, _) in w.car.cells.iter().enumerate().filter(|(_, c)| c.block > 0) {
        let axle = w.car.stretch(i as u32).1.flipped().0[2].unit();
        assert!(axle.y.abs() < 0.05, "{axle:?}");
    }
}

/// Glass behaves like glass: tempered side windows fall into crumbs that end up
/// on the ground, while the windscreen cracks but stays on its foil.
#[test]
fn glass_breaks_like_glass() {
    let w = world(Start::default(), 6.0);
    assert!(w.event(EventKind::Glass).is_some() && w.event(EventKind::Cracked).is_some());
    assert!(w.crumbs.list.len() > 200, "{}", w.crumbs.list.len());
    let down = w.crumbs.list.iter().filter(|g| g.still && g.at.y < 0.02).count();
    assert!(down * 10 > w.crumbs.list.len() * 9, "{down} of {}", w.crumbs.list.len());
    let left = |name: &str| {
        let n = w.stuffs().iter().position(|s| s.name == name).unwrap() as u32;
        w.car.cells.iter().filter(|c| c.alive).flat_map(|c| &c.scraps).filter(|s| s.stuff == n).count()
    };
    assert!(left("window glass") > 0);
    assert!(w.event(EventKind::Cracked).unwrap().speed > 0.0);
}

/// Pieces that lie still are held still, and start moving again when they are cut.
#[test]
fn resting_pieces_wake_up() {
    use mechanics::space::v3;
    let mut w = world(Start { speed: 0.0, ..Start::default() }, 3.0);
    assert!(w.asleep);
    let eye = v3(-7.0, 1.2, 8.0);
    w.slash(eye, v3(-12.0, 0.9, 0.0), v3(-2.0, 0.9, 0.0));
    let before = w.pieces();
    for _ in 0..200 {
        w.step();
    }
    assert!(w.pieces().iter().zip(&before).any(|(a, b)| (a.1 - b.1).length() > 0.02));
}
