//! Is cover smooth? Goes through the same actions at several places (in by key, looking
//! around, aiming, letting go, firing blindly, walking along, leaving) and prints how
//! abruptly head, body and camera move. cargo run --release -p street --example hide [trace]
use mechanics::space::{v3, V3};
use street::{world::Command, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    let trace = std::env::args().nth(1).is_some();
    for (name, x, z, turn) in [("barrier", -5.0, 6.0, -90.0f64), ("kiosk", -9.0, 2.0, -90.0), ("container", 7.05, 16.45, 60.0), ("slanted edge", -13.35, -9.35, 240.0), ("from 7 m", 13.35, -5.15, 190.0)] {
        let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
        w.populate(&text("body"), &format!("{}\n[team one]\nside = 0\npeople = player {x} {z} {turn}\n[team two]\nside = 1\npeople = soldier 30 -15 0\n", text("folk"))).unwrap();
        w.folk.calm = true;
        let yaw = turn.to_radians();
        let stance = |aim| Command::Stance { sprint: false, crouch: false, aim };
        let steps: [(&str, f64, Vec<Command>); 13] = [
            ("stand", 0.6, vec![Command::Look { yaw, pitch: -0.03 }]), ("key", 2.6, vec![Command::Cover]),
            ("look 50 left", 0.8, vec![]), ("look 50 right", 1.6, vec![]), ("look back", 0.8, vec![]),
            ("aim", 1.0, vec![stance(true)]), ("let go", 1.0, vec![stance(false)]), ("aim briefly", 0.25, vec![stance(true)]), ("let go", 0.9, vec![stance(false)]),
            ("blind", 0.7, vec![Command::Automatic(true), Command::Trigger(true)]), ("stop", 1.2, vec![Command::Trigger(false)]),
            ("along", 1.0, vec![Command::Move { ahead: 0.0, side: 0.5 }]), ("leave", 1.2, vec![Command::Move { ahead: -1.0, side: 0.0 }])];
        println!("{name}:");
        let mut turned = 0.0;
        for (what, seconds, commands) in steps {
            for c in commands {
                w.command(c);
            }
            let to = match what { "look 50 left" => 0.87, "look 50 right" => -0.87, _ => 0.0 };
            let from = turned;
            let n = (seconds * 60.0) as usize;
            let mut track: Vec<(V3, f64, V3, bool)> = vec![];
            for i in 0..n {
                let t = ((i + 1) as f64 / (n as f64 * 0.6)).min(1.0);
                turned = from + (to - from) * t;
                if what.starts_with("look") {
                    w.command(Command::Look { yaw: yaw + turned, pitch: -0.03 });
                }
                let end = w.time + 16_667;
                while w.time < end { w.step(); }
                let v = w.view();
                let p = &w.player;
                track.push((v.camera - p.body.feet, p.low, p.body.feet, p.cover.is_some()));
                if trace && i % 4 == 0 {
                    println!("   {what} {:.2}: low {:.2} cover {:?} feet {:.2} {:.2} eye {:.2} {:.2} {:.2}", i as f64 / 60.0, p.low, p.cover.map(|c| c.over), p.body.feet.x, p.body.feet.z, v.camera.x, v.camera.y, v.camera.z);
                }
            }
            // Speed changes from picture to picture, in m/s per picture.
            let speed = |f: &dyn Fn(usize) -> V3| (2..track.len()).map(|i| ((f(i) - f(i - 1)) - (f(i - 1) - f(i - 2))).length() * 60.0).fold(0.0, f64::max);
            let eye = if what.starts_with("look") { 0.0 } else { speed(&|i| track[i].0 + track[i].2) };
            let body = speed(&|i| track[i].2);
            let low = speed(&|i| v3(0.0, track[i].1 * 0.5, 0.0));
            let flips = track.windows(2).filter(|t| t[0].3 != t[1].3).count();
            let turns = track.windows(3).filter(|t| { let (a, b) = (t[1].1 - t[0].1, t[2].1 - t[1].1); a * b < 0.0 && (a - b).abs() > 1e-3 }).count();
            let (a, b) = (track[0].1, track[track.len() - 1].1);
            println!("  {what:14} low {a:.2} to {b:.2}, moved {:.2} m; jerks (m/s per picture): eye {eye:.2}, feet {body:.2}, height {low:.2}; cover on/off {flips}x, up/down {turns}x", (track[track.len() - 1].2 - track[0].2).length());
        }
    }
}
