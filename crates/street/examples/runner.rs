//! How somebody runs: steps, bounce, legs that touch each other or slide. Writes stick
//! figures as lines "time x y z ..." for tools/sticks.py when a file is named.
//! cargo run --release -p street --example runner [file]
use mechanics::space::v3;
use street::{world::Command, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn main() {
    let mut file = String::new();
    for (name, ahead, side, sprint, crouch) in [("walk", 0.5, 0.0, false, false), ("forward", 1.0, 0.0, false, false), ("sprint", 1.0, 0.0, true, false), ("right", 0.0, 1.0, false, false), ("back", -1.0, 0.0, false, false), ("diagonal", 1.0, -1.0, false, false), ("crouched", 1.0, 0.0, false, true)] {
        let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
        w.populate(&text("body"), &format!("{}\n[team one]\nside = 0\npeople = player -60 60 0\n[team two]\nside = 1\npeople = soldier 30 -15 0\n", text("folk"))).unwrap();
        w.folk.calm = true;
        let wait = |w: &mut World, s: f64| { let end = w.time + (s * 1e6) as u64; while w.time < end { w.step(); } };
        wait(&mut w, 0.5);
        w.command(Command::Look { yaw: 0.0, pitch: 0.0 });
        w.command(Command::Stance { sprint, crouch, aim: false });
        w.command(Command::Move { ahead, side });
        let parts = w.folk.plan.parts.len();
        let p = |w: &World, i: usize, end: bool| { let q = &w.folk.plan.parts[i]; w.on_body(0, i, if end { q.end } else { q.joint }) };
        let (mut low, mut high, mut near, mut slid, mut sunk, mut late, mut legs) = (9.0f64, -9.0f64, 9.0f64, 0.0f64, 0.0f64, 0.0f64, 0);
        let mut old: Option<[mechanics::space::V3; 2]> = None;
        let mut stood = [false; 2];
        let mut sink = vec![];
        for n in 0..(4.0f64 / 0.02) as usize {
            wait(&mut w, 0.02);
            let feet = w.player.body.feet;
            if n >= 75 {
                let hip = p(&w, 0, false).y - feet.y;
                (low, high) = (low.min(hip), high.max(hip));
                // The nearest that shins and feet of both legs get.
                for a in 0..=6 {
                    for b in 0..=6 {
                        let at = |k: usize, t: f64| p(&w, 9 + k, false) * (1.0 - t) + p(&w, 9 + k, true) * t;
                        near = near.min((at(0, a as f64 / 6.0) - at(1, b as f64 / 6.0)).length());
                    }
                }
                if parts > 11 {
                    let now = [0, 1].map(|k| p(&w, 11 + k, true));
                    let on = [0, 1].map(|k| now[k].y - feet.y < 0.055);
                    if let Some(o) = old {
                        for k in 0..2 {
                            if on[k] && stood[k] {
                                slid = slid.max(v3(now[k].x - o[k].x, 0.0, now[k].z - o[k].z).length() / 0.02);
                            }
                            legs += usize::from(on[k] && !stood[k]);
                            sunk = sunk.min(w.on_body(0, 11 + k, v3(w.folk.plan.parts[11 + k].joint.x, 0.0, -0.17)).y - feet.y).min(w.on_body(0, 11 + k, v3(w.folk.plan.parts[11 + k].joint.x, 0.0, 0.07)).y - feet.y);
                        }
                    }
                    (old, stood) = (Some(now), on);
                }
            }
            if (75..125).contains(&n) {
                sink.push(format!("{name} {}", (0..parts).flat_map(|i| [p(&w, i, false), p(&w, i, true)]).map(|v| format!("{:.3} {:.3} {:.3}", v.x - feet.x, v.y - feet.y, v.z - feet.z)).collect::<Vec<_>>().join(" ")));
            }
            late = late.max(0.0);
        }
        println!("{name}: {:.1} m/s, hips {:.3} to {:.3} m, {:.0} steps per minute, shins at least {:.0} mm apart, toes slide at most {slid:.2} m/s, soles {:.0} mm into the ground", w.player.body.speed.length(), low, high, legs as f64 / 2.5 * 60.0, near * 1e3, -sunk * 1e3);
        file += &(sink.join("\n") + "\n");
    }
    if let Some(f) = std::env::args().nth(1) {
        std::fs::write(f, file).unwrap();
    }
}
