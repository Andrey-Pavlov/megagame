//! Where the weapon is against the shoulder that should hold it, in every stance, and how
//! much the barrel moves. cargo run --release -p street --example pocket
use mechanics::space::v3;
use street::{world::Command, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    for (name, ahead, side, sprint, crouch, prone, aim, fire) in [
        ("stand", 0.0, 0.0, false, false, false, false, false), ("aim", 0.0, 0.0, false, false, false, true, false), ("aim, shooting", 0.0, 0.0, false, false, false, true, true), ("shooting", 0.0, 0.0, false, false, false, false, true), ("walk", 0.5, 0.0, false, false, false, false, false), ("walk, aim", 0.5, 0.0, false, false, false, true, false), ("run", 1.0, 0.0, false, false, false, false, false),
        ("sprint", 1.0, 0.0, true, false, false, false, false), ("right", 0.0, 1.0, false, false, false, false, false), ("back", -1.0, 0.0, false, false, false, false, false), ("crouch", 0.0, 0.0, false, true, false, false, false), ("crouch aim", 0.0, 0.0, false, true, false, true, false), ("prone", 0.0, 0.0, false, false, true, false, false)] {
        let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
        w.populate(&text("body"), &format!("{}\n[team one]\nside = 0\npeople = player -60 60 0\n[team two]\nside = 1\npeople = soldier 30 -15 0\n", text("folk"))).unwrap();
        w.folk.calm = true;
        let wait = |w: &mut World, s: f64| { let end = w.time + (s * 1e6) as u64; while w.time < end { w.step(); } };
        w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
        w.command(Command::Stance { sprint, crouch, aim });
        w.command(Command::Prone(prone));
        w.command(Command::Move { ahead, side });
        wait(&mut w, 2.0);
        w.command(Command::Automatic(true));
        w.command(Command::Trigger(fire));
        let (mut sum, mut n, mut wide, mut most, mut apart) = (v3(0.0, 0.0, 0.0), 0.0, 0.0, 0.0f64, 0.0f64);
        for _ in 0..100 {
            wait(&mut w, 0.016);
            let v = w.view();
            let off = w.on_body(0, 1, v3(0.17, 1.47, -0.05)) - v.shoulder;
            let line = (v.target - v.shoulder).unit();
            let miss = (v.barrel - line).length();
            (sum, n) = (sum + off, n + 1.0);
            wide += miss * miss;
            most = most.max(miss);
            apart = apart.max(off.length());
        }
        let m = sum * (1.0 / n);
        println!("{name:14} shoulder against the butt: {:+.2} right, {:+.2} up, {:+.2} ahead, at most {apart:.2} m; barrel off by {:.1} mrad, at most {:.1}", m.x, m.y, -m.z, (wide / n as f64).sqrt() * 1e3, most * 1e3);
    }
}
