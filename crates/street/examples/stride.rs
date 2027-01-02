//! One sprint in numbers: hips, sag and feet every 10 ms. cargo run --release -p street --example stride [ahead] [sprint 0/1]
use mechanics::space::v3;
use street::{world::Command, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (ahead, sprint) = (a.first().copied().unwrap_or(1.0), a.get(1).copied().unwrap_or(1.0) > 0.0);
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    w.populate(&text("body"), &format!("{}\n[team one]\nside = 0\npeople = player -60 60 0\n[team two]\nside = 1\npeople = soldier 30 -15 0\n", text("folk"))).unwrap();
    w.folk.calm = true;
    w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
    w.command(Command::Stance { sprint, crouch: false, aim: false });
    w.command(Command::Move { ahead, side: 0.0 });
    for n in 0..350 {
        let end = w.time + 10_000;
        while w.time < end { w.step(); }
        if n < 250 { continue; }
        let f = &w.folk.all[0];
        let feet = w.player.body.feet;
        let p = |i: usize, e: bool| { let q = &w.folk.plan.parts[i]; w.on_body(0, i, if e { q.end } else { q.joint }) - feet };
        let toe = |k: usize| w.on_body(0, 11 + k, v3(w.folk.plan.parts[11 + k].joint.x, 0.0, -0.17)) - feet;
        println!("{:.2} speed {:.2} hip {:.3} sag {:+.3} {:+.2} stands {} {}  ankle {:+.2},{:.3} {:+.2},{:.3}  toes {:+.3} {:+.3} plan {:+.2} {:+.2} fresh {:.2}", w.time as f64 * 1e-6, w.player.body.speed.length(), p(0, false).y, f.sag.0, f.sag.1, f.steps.stands(0) as u8, f.steps.stands(1) as u8, -p(9, true).z, p(9, true).y, -p(10, true).z, p(10, true).y, toe(0).y, toe(1).y, -(f.steps.at[0] - feet).z, -(f.steps.at[1] - feet).z, f.going.effort.fresh());
    }
}
