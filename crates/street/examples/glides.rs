//! Looks for bullets that slide: shoots many times from where a person stands, follows every
//! bullet to its end, and shows the ones that stay close to a surface for long.
//! cargo run --release --example glides [round] [shots] [number to trace]
use mechanics::{chance::Chance, space::{v3, ZERO}, tumble::Tumbler};
use street::{scene::RoundId, world::Fate, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    let arg = |n: usize| std::env::args().nth(n);
    let round = arg(1).unwrap_or("7.62x39 steel core".into());
    let shots: u64 = arg(2).map_or(200, |n| n.parse().unwrap());
    let trace: Option<u64> = arg(3).map(|n| n.parse().unwrap());
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    let r = RoundId(w.rounds.iter().position(|r| r.name == round).unwrap());
    let v = w.rounds[r.0].muzzle_speed;
    let low: f64 = arg(4).map_or(0.012, |n| n.parse().unwrap());
    let mut all = vec![];
    for n in 0..shots {
        let mut luck = Chance::new(n * 7919 + 1);
        let at = v3(-50.0 + 90.0 * luck.next(), 1.3, if luck.next() < 0.5 { 0.0 } else { 7.0 } + 3.0 * luck.next());
        let (turn, down) = (luck.next() * 6.283, (0.5 + 24.0 * luck.next()).to_radians());
        let way = v3(turn.cos() * down.cos(), -down.sin(), turn.sin() * down.cos());
        let id = w.bullets.len();
        w.shoot_from(r, Tumbler { at, speed: way * v, axis: way, turn: ZERO });
        let (start, mut met) = (w.time, None);
        let (mut near, mut time, mut most, mut last, mut slow) = (0.0, 0.0, (0.0f64, 0.0f64, 0.0f64), at, 0.0);
        while w.bullets[id].fate == Fate::Flying && w.time < start + 3_000_000 {
            w.step();
            let b = &w.bullets[id];
            let went = (b.t.at - last).length();
            if b.touches() && met.is_none() { met = Some(b.t.at); }
            let close = b.touches() || b.t.at.y < low;
            if trace == Some(n) && met.is_some() {
                println!("{:7.3} ms  {:.4} {:.4} {:.4}  {:6.1} m/s up {:6.2} touch {} stage {}", (w.time - start) as f64 * 1e-3, b.t.at.x, b.t.at.y, b.t.at.z, b.t.speed.length(), b.t.speed.y, b.touches(), b.stage);
            }
            if close && met.is_some() {
                near += went; time += 1.0; slow = b.t.speed.length();
                if near > most.0 { most = (near, time, slow); }
            } else { near = 0.0; time = 0.0; }
            last = b.t.at;
        }
        let b = &w.bullets[id];
        all.push((most, n, down.to_degrees(), b.fate, b.trail.len(), met));
    }
    all.sort_by(|a, b| b.0.1.total_cmp(&a.0.1));
    for (m, n, d, f, t, met) in all.iter().take(25) {
        println!("shot {n:4} at {d:4.1} deg: close for {:.2} m in {:.0} ms, then {:.0} m/s, {f:?}, trail {t}, first at {:?}", m.0, m.1, m.2, met.map(|m| m.array().map(|v| (v * 10.0).round() / 10.0)));
    }
}
