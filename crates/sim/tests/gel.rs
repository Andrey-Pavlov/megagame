use sim::{content::Content, BlockId, Command, Event, EventKind, Flight, World};

fn world() -> World {
    let c = Content::load(
        include_str!("../../../content/materials.txt"),
        include_str!("../../../content/ammo.txt"),
        include_str!("../../../content/weapons.txt"),
    );
    World::new(c.unwrap()).unwrap()
}

const FIRST: BlockId = BlockId(0);

fn fire_from(w: &mut World, distance: f64, cm: f64, degrees: f64, at: f64) {
    let material = w.content.material_id("ballistic gel").unwrap();
    let weapon = w.content.weapon_id("ak-103").unwrap();
    let block = BlockId(w.blocks.len());
    w.command(Command::AddBlock { material, thickness: cm / 100.0, distance });
    w.command(Command::Fire { weapon, block, wobble: degrees.to_radians(), at });
}

fn shot(cm: f64, degrees: f64) -> World {
    let mut w = world();
    fire_from(&mut w, 0.5, cm, degrees, 0.0);
    w.run();
    w
}

fn find(w: &World, kind: EventKind) -> Event {
    *w.event(FIRST, kind).unwrap_or_else(|| panic!("no {kind:?} in {:?}", w.events))
}

/// An AK-103 bullet goes right through 50 cm of gel, and comes out much slower.
#[test]
fn goes_through_50_cm() {
    for degrees in [0.0, 0.2, 1.0, 2.0, 3.7] {
        let w = shot(50.0, degrees);
        let (entry, exit) = (find(&w, EventKind::EnteredBlock), find(&w, EventKind::LeftBlock));
        assert!((entry.speed - 718.0).abs() < 1.0);
        assert!(exit.speed < entry.speed * 0.95 && exit.speed > 20.0, "{degrees}: {exit:?}");
    }
}

/// Nothing is tuned to these studies: the numbers come from shape and density.
/// A steady bullet flies point first for 25 to 27 cm, as in the US Army study.
#[test]
fn steady_bullet_matches_army_study() {
    let depth = find(&shot(50.0, 0.3), EventKind::StartedTumbling).depth;
    assert!((0.25..=0.27).contains(&depth), "{depth}");
}

/// A wobbly bullet comes close to the Amsterdam gel test: there it was sideways
/// at 17.5 to 20 cm (we allow 2 cm more) and left 1,360 to 1,470 J in 30 cm.
#[test]
fn wobbly_bullet_matches_amsterdam_study() {
    let w = shot(30.0, 5.0);
    let depth = find(&w, EventKind::TurnedSideways).depth;
    assert!((0.175..=0.22).contains(&depth), "{depth}");
    let left = find(&w, EventKind::EnteredBlock).energy - find(&w, EventKind::LeftBlock).energy;
    assert!((1360.0..=1470.0).contains(&left), "{left}");
}

/// Spin keeps the bullet straight in air, but is far too weak to do so in gel.
#[test]
fn spin_holds_in_air_but_not_in_gel() {
    let w = world();
    let (gun, body) = (&w.content.weapons[0], &w.content.ammo[0].body);
    assert!(body.stability(1.2, gun.muzzle_speed, gun.spin) > 1.0);
    assert!(body.stability(1040.0, gun.muzzle_speed, gun.spin) < 0.1);
}

/// Change only the bullet's outline and it behaves differently, with no other numbers.
#[test]
fn shape_alone_decides() {
    let mut w = world();
    let blunt = [(0.0, 0.00396), (0.0212, 0.00396)];
    w.content.ammo[0].body = mechanics::solid::Body::new(&blunt, 0.0079);
    fire_from(&mut w, 0.5, 100.0, 0.3, 0.0);
    w.run();
    let pointed = shot(100.0, 0.3);
    let early = |w: &World| w.blocks[0].slices[..20].iter().map(|s| s.energy).sum::<f64>();
    assert!(early(&w) > 3.0 * early(&pointed), "{} {}", early(&w), early(&pointed));
}

/// The more a bullet wobbles on arrival, the sooner it tumbles.
#[test]
fn more_wobble_tumbles_sooner() {
    let mut last = 1.0;
    for degrees in [0.2, 0.5, 1.0, 2.0, 3.0, 5.0] {
        let depth = find(&shot(50.0, degrees), EventKind::StartedTumbling).depth;
        assert!(depth < last, "{degrees}");
        last = depth;
    }
}

/// The widest part of the cavity is where the bullet is sideways, not at the entry.
#[test]
fn cavity_is_widest_where_it_tumbles() {
    let w = shot(50.0, 0.2);
    let sideways = find(&w, EventKind::TurnedSideways).depth;
    let widest = |s: &sim::Slice| s.widest;
    let slices = &w.blocks[0].slices;
    let n = (0..slices.len()).max_by(|a, b| widest(&slices[*a]).total_cmp(&widest(&slices[*b])));
    assert!((n.unwrap() as f64 * sim::SLICE - sideways).abs() < 0.04);
    assert!(widest(&slices[n.unwrap()]) > 2.0 * widest(&slices[10]));
}

/// No energy appears or vanishes: what the bullet loses, the gel receives.
#[test]
fn energy_adds_up() {
    let w = shot(50.0, 0.2);
    let lost = find(&w, EventKind::EnteredBlock).energy - find(&w, EventKind::LeftBlock).energy;
    let gel: f64 = w.blocks[0].slices.iter().map(|s| s.energy).sum();
    assert!((lost - gel).abs() < 1.0, "{lost} {gel}");
}

/// After the shot the cavity closes to the narrow hole the bullet cut, and the
/// simulation goes to sleep.
#[test]
fn gel_closes_and_sleeps() {
    let mut w = shot(50.0, 0.2);
    assert!(w.blocks[0].slices.iter().all(|s| (s.radius() - s.cut).abs() < 1e-6 && s.widest > s.cut));
    let steps = w.steps;
    w.step();
    assert_eq!(w.steps, steps);
    assert_eq!(w.projectiles[0].flight, Flight::Gone);
}

/// The same shot always gives exactly the same result.
#[test]
fn same_shot_same_result() {
    assert_eq!(shot(50.0, 0.2).fingerprint(), shot(50.0, 0.2).fingerprint());
    assert_ne!(shot(50.0, 0.2).fingerprint(), shot(50.0, 0.21).fingerprint());
}

/// Every bullet either leaves the gel or stops in it, whatever the settings.
#[test]
fn every_shot_ends() {
    for cm in [5.0, 20.0, 50.0, 100.0] {
        for i in 0..11 {
            let w = shot(cm, i as f64 * 0.5);
            let ends = w.event(FIRST, EventKind::LeftBlock).is_some() as u8
                + w.event(FIRST, EventKind::StoppedInBlock).is_some() as u8;
            assert_eq!(ends, 1, "{cm} cm, wobble {i}: {:?}", w.events);
            assert!(w.time() < 0.3);
            assert!(w.blocks[0].slices.iter().all(|s| s.widest.is_finite()));
        }
    }
}

/// A second shot into the same block is refused and changes nothing.
#[test]
fn second_shot_is_refused() {
    let mut w = shot(50.0, 0.2);
    let weapon = w.content.weapon_id("ak-103").unwrap();
    w.command(Command::Fire { weapon, block: FIRST, wobble: 0.0, at: 0.0 });
    assert_eq!(w.events.last().unwrap().kind, EventKind::Refused);
    assert_eq!(w.projectiles.len(), 1);
    assert!(!w.awake());
}

/// A mistake in a content file gives a clear message instead of a crash.
#[test]
fn bad_content_is_explained() {
    let e = Content::load("[gel]\ndensity = heavy", "", "").err().unwrap();
    assert_eq!(e, "[gel] 'density' must be a number, zero or more");
    let e = Content::load("", "", "[gun]\nammo = peas\nmuzzle_speed = 1").err().unwrap();
    assert_eq!(e, "[gun] uses unknown ammo 'peas'");
}

const DISTANCES: [f64; 6] = [1000.0, 500.0, 250.0, 100.0, 10.0, 1.0];

/// The six-distance test: farthest first, one shot per second.
fn six_shots() -> World {
    let mut w = world();
    for (i, d) in DISTANCES.iter().enumerate() {
        fire_from(&mut w, *d, 50.0, 0.2, i as f64);
    }
    w.run();
    w
}

fn time_of(w: &World, block: usize, kind: EventKind) -> f64 {
    w.event(BlockId(block), kind).unwrap_or_else(|| panic!("block {block}: no {kind:?}")).time
}

/// The six triggers are pulled exactly 1 second apart, and every bullet hits its gel.
#[test]
fn six_shots_one_second_apart() {
    let w = six_shots();
    for i in 0..6 {
        assert!((time_of(&w, i, EventKind::Fired) - i as f64).abs() < 1e-9);
        let hit = w.event(BlockId(i), EventKind::EnteredBlock).expect("missed");
        assert!(hit.depth < 0.01);
        // Aimed at the middle: the path starts within 1 cm of it.
        assert!(w.blocks[i].slices[0].centre.abs() < 0.01, "{i}");
    }
}

/// The 1 km bullet is fired first, but the 500 m and 250 m bullets hit before it.
#[test]
fn far_bullet_is_overtaken() {
    let w = six_shots();
    let hits: Vec<f64> = (0..6).map(|i| time_of(&w, i, EventKind::EnteredBlock)).collect();
    assert!(hits[1] < hits[2] && hits[2] < hits[0] && hits[0] < hits[3], "{hits:?}");
}

/// The farther the shot, the slower the bullet arrives.
#[test]
fn far_bullets_arrive_slower() {
    let w = six_shots();
    let speed = |i| w.event(BlockId(i), EventKind::EnteredBlock).unwrap().speed;
    for i in 1..6 {
        assert!(speed(i) > speed(i - 1));
    }
}

/// Without air, flight matches the school formula for a thrown object.
#[test]
fn without_air_matches_school_physics() {
    let mut w = world();
    w.content.materials[w.air.0].density = 1e-12;
    fire_from(&mut w, 1000.0, 50.0, 0.0, 0.0);
    w.run();
    let hit = find(&w, EventKind::EnteredBlock);
    // Range = v^2 sin(2a) / g gives a = 0.5454 degrees, and so 1.3928 s of flight.
    assert!((hit.time - 1.3928).abs() < 0.001, "{}", hit.time);
    assert!((hit.speed - 718.0).abs() < 0.5);
}

/// A bullet that has not reached the gel costs almost nothing to simulate.
#[test]
fn long_flight_is_cheap() {
    let mut w = world();
    fire_from(&mut w, 1000.0, 50.0, 0.2, 0.0);
    let mut calls = 0;
    while w.event(FIRST, EventKind::EnteredBlock).is_none() {
        w.step();
        calls += 1;
    }
    assert!(calls < 10_000, "{calls}");
}
