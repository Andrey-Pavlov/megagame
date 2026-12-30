use mechanics::{axle::lowest, bend::BarKind, bump::ground, carve::{beam, Shape}, lattice::*, space::*};

/// A loose wheel set rolling keeps rolling: it does not slow down or hop by itself.
#[test]
fn a_wheel_keeps_rolling() {
    let mut l = Lattice { density: vec![400.0], ..Lattice::default() };
    let r = 0.31;
    let shape = Shape::from_sides(&beam(v3(0.0, r, -0.1), v3(0.0, r, 0.1), r, 20)).unwrap();
    l.fill(0, v3(-r, 0.0, -0.1), v3(2.0 * r, 2.0 * r, 0.2), [1, 1, 1], &[Scrap { shape, stuff: 0, part: 0 }], (1.0, 0.0),
        BarKind { stiffness: 9e5, damping: 0.3, springs_back: 0.08, snaps: 0.6, hardens: 1.0 });
    l.join();
    for j in &mut l.frame.joints {
        j.speed = v3(20.0, 0.0, 0.0) + v3(0.0, 0.0, -20.0 / r).cross(j.at - v3(0.0, r, 0.0));
    }
    let dt = 1.0 / 3840.0;
    for _ in 0..3840 {
        l.frame.pull();
        for s in lowest(&l, 0) {
            ground(&mut l, &s, 0.9, dt);
        }
        l.frame.go(9.81, dt);
    }
    let (at, speed, _) = l.frame.motion();
    assert!(speed.x > 19.0 && (at.y - r).abs() < 0.02, "{at:?} {speed:?}");
}
