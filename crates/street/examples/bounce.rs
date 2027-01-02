//! How bullets come off floors and walls: of ten shots per angle, how many bounce off, at
//! which angle and speed they leave, how far they stay close to the surface, and how
//! often one bullet touches something. cargo run --release --example bounce [surface]
use mechanics::{space::{v3, V3, ZERO}, tumble::Tumbler};
use street::{scene::RoundId, world::Fate, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
const UP: V3 = V3 { x: 0.0, y: 1.0, z: 0.0 };
fn main() {
    let only = std::env::args().nth(1);
    let places = [
        ("road", v3(-60.0, 0.0, 0.0), UP, v3(-1.0, 0.0, 0.0)), ("slabs", v3(-60.0, 0.0, 6.0), UP, v3(-1.0, 0.0, 0.0)),
        ("soil", v3(6.0, 0.0, -11.5), UP, v3(-1.0, 0.0, 0.0)), ("container", v3(-31.5, 0.6, -3.6), v3(-1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0)),
        ("concrete", v3(-24.4, 1.3, 0.2), v3(-1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0)),
    ];
    let rows: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = ["7.62x39 steel core", "7.62x39 hollow point", ".45 full jacket"].into_iter().map(|round| {
            let (places, only) = (&places, &only);
            s.spawn(move || places.iter().filter(|p| only.as_ref().map_or(true, |o| p.0 == o)).map(|&p| surface(round, p)).collect::<String>())
        }).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    print!("{}", rows.concat());
}
fn surface(round: &str, (name, at, flat, along): (&str, V3, V3, V3)) -> String {
    let mut out = String::new();
    for angle in [1.0f64, 2.0, 5.0, 8.0, 10.0, 13.0, 20.0, 30.0, 45.0] {
        let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
        let r = RoundId(w.rounds.iter().position(|r| r.name == round).unwrap());
        let v = w.rounds[r.0].muzzle_speed;
        let a = angle.to_radians();
        let way = along * a.cos() - flat * a.sin();
        let (mut off, mut angles, mut speeds, mut close, mut glide, mut most) = (0, vec![], 0.0, 0.0f64, 0.0f64, 0);
        for n in 0..10 {
            let here = at + flat.cross(along) * (0.07 * n as f64 - 0.3);
            let id = w.bullets.len();
            let start = w.time;
            w.shoot_from(r, Tumbler { at: here - way * (0.3 / a.sin()).min(3.0), speed: way * v, axis: way, turn: ZERO });
            let (mut touches, mut inside, mut left, mut near) = (0, false, None, 0.0);
            let mut last = w.bullets[id].t.at;
            while w.bullets[id].fate == Fate::Flying && w.time < start + 150_000 {
                w.step();
                let b = &w.bullets[id];
                let (h, went, now) = ((b.t.at - here).dot(flat), (b.t.at - last).length(), b.touches());
                last = b.t.at;
                touches += usize::from(now && !inside);
                inside = now;
                glide = glide.max(if now { went } else { 0.0 });
                if touches > 0 && left.is_none() {
                    near += went;
                    if h > 0.05 {
                        let s = b.t.speed;
                        left = Some((s.dot(flat).atan2((s - flat * s.dot(flat)).length()).to_degrees(), s.length()));
                    }
                }
            }
            most = most.max(touches);
            if let Some((g, s)) = left {
                off += 1;
                angles.push(g);
                speeds += s;
                close += near;
            }
        }
        let n = off.max(1) as f64;
        angles.sort_by(f64::total_cmp);
        let of = |k: f64| angles.get(((angles.len().max(1) - 1) as f64 * k) as usize).copied().unwrap_or(0.0);
        out += &format!("{round:20} {name:9} {angle:3.0} deg: {off:2} of 10 bounce off, at {:4.1} ({:.1} to {:.1}) deg, {:3.0}% of the speed, {:5.2} m within 5 cm, at most {most} touches\n", of(0.5), of(0.0), of(1.0), 100.0 * speeds / n / v, close / n);
    }
    out
}
