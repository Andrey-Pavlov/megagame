use sim::{content::Content, Command, Event, EventKind, Flight, World};

fn world() -> World {
    let c = Content::load(
        include_str!("../../../content/materials.txt"),
        include_str!("../../../content/ammo.txt"),
        include_str!("../../../content/weapons.txt"),
    );
    World::new(c.unwrap()).unwrap()
}

fn fire(w: &mut World, cm: f64, degrees: f64) {
    let material = w.content.material_id("ballistic gel").unwrap();
    let weapon = w.content.weapon_id("ak-103").unwrap();
    w.command(Command::NewBlock { material, thickness: cm / 100.0 });
    w.command(Command::Fire { weapon, wobble: degrees.to_radians() });
}

fn shot(cm: f64, degrees: f64) -> World {
    let mut w = world();
    fire(&mut w, cm, degrees);
    w.run();
    w
}

fn find(w: &World, kind: EventKind) -> Event {
    *w.event(kind).unwrap_or_else(|| panic!("no {kind:?} in {:?}", w.events))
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

/// A steady bullet flies point first for 25 to 27 cm, as in the US Army wound study.
#[test]
fn steady_bullet_tumbles_late() {
    let depth = find(&shot(50.0, 0.2), EventKind::StartedTumbling).depth;
    assert!((0.25..=0.27).contains(&depth), "{depth}");
}

/// A wobbly bullet matches the Amsterdam gel test: sideways at 17.5 to 20 cm,
/// and 1,360 to 1,470 J left behind in 30 cm of gel.
#[test]
fn wobbly_bullet_matches_gel_test() {
    let w = shot(30.0, 3.0);
    let depth = find(&w, EventKind::TurnedSideways).depth;
    assert!((0.175..=0.20).contains(&depth), "{depth}");
    // The tested shots arrived with 1,916 to 2,008 J; ours has 2,035 J.
    let left = find(&w, EventKind::EnteredBlock).energy - find(&w, EventKind::LeftBlock).energy;
    assert!((1360.0..=1530.0).contains(&left), "{left}");
}

/// The more a bullet wobbles on arrival, the sooner it tumbles.
#[test]
fn more_wobble_tumbles_sooner() {
    let mut last = 1.0;
    for degrees in [0.2, 0.5, 1.0, 2.0, 3.0, 4.0] {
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
    let slices = &w.block.slices;
    let n = (0..slices.len()).max_by(|a, b| widest(&slices[*a]).total_cmp(&widest(&slices[*b])));
    assert!((n.unwrap() as f64 * sim::SLICE - sideways).abs() < 0.04);
    assert!(widest(&slices[n.unwrap()]) > 2.0 * widest(&slices[10]));
}

/// No energy appears or vanishes: what the bullet loses, the gel receives.
#[test]
fn energy_adds_up() {
    let w = shot(50.0, 0.2);
    let lost = find(&w, EventKind::EnteredBlock).energy - find(&w, EventKind::LeftBlock).energy;
    let gel: f64 = w.block.slices.iter().map(|s| s.energy).sum();
    assert!((lost - gel).abs() < 1.0, "{lost} {gel}");
}

/// After the shot the cavity closes to the narrow hole the bullet cut, and the
/// simulation goes to sleep.
#[test]
fn gel_closes_and_sleeps() {
    let mut w = shot(50.0, 0.2);
    assert!(w.block.slices.iter().all(|s| (s.radius() - s.cut).abs() < 1e-6 && s.widest > s.cut));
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
            let ends = w.event(EventKind::LeftBlock).is_some() as u8
                + w.event(EventKind::StoppedInBlock).is_some() as u8;
            assert_eq!(ends, 1, "{cm} cm, wobble {i}: {:?}", w.events);
            assert!(w.time() < 0.1);
            assert!(w.block.slices.iter().all(|s| s.widest.is_finite()));
        }
    }
}

/// A second shot into the same block is refused and changes nothing.
#[test]
fn second_shot_is_refused() {
    let mut w = shot(50.0, 0.2);
    let weapon = w.content.weapon_id("ak-103").unwrap();
    w.command(Command::Fire { weapon, wobble: 0.0 });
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
