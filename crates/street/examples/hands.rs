//! hands kick|toss : how the foot or the hand of the player comes to a live grenade.
use mechanics::space::{v3, ZERO};
use street::{world::Command, World};
fn main() {
    let toss = std::env::args().nth(1).is_some_and(|a| a == "toss");
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
    let folk = format!("{}\n[team one]\nside = 0\npeople = soldier 0 0 0\n[team two]\nside = 1\npeople = soldier 0 60 180\n", t("folk"));
    w.populate(&t("body"), &folk).unwrap();
    w.folk.calm = true;
    let wait = |w: &mut World, s: f64| { let end = w.time + (s * 1e6) as u64; while w.time < end { w.step() } };
    wait(&mut w, 0.2);
    let feet = w.folk.all[0].body.feet;
    println!("yaw {:.2} feet {feet:?}", w.folk.all[0].yaw);
    w.hurl(feet + v3(0.1, 0.1, if toss { -0.9 } else { -0.6 }), v3(0.0, -0.5, 0.0));
    let g = w.loose.bodies.len() - 1;
    wait(&mut w, 0.5);
    w.command(if toss { Command::Throw } else { Command::Kick });
    let mut was = ZERO;
    for i in 0..if toss { 90 } else { 40 } {
        wait(&mut w, 0.016);
        let f = &w.folk.all[0];
        let part = if toss { 5 + f.toss.map_or(0, |t| t.hand) } else { 9 + f.kick.map_or(1, |k| k.leg) };
        let end = w.on_body(0, part, w.folk.plan.parts[part].end);
        let b = &w.loose.bodies[g];
        println!("{:.3} {} end {:.2?} gap {:.2} speed {:.1} | body {:.2} low {:.2} | grenade {:.2?} {:.1} m/s r {:.3}", i as f64 * 0.016,
            f.toss.map_or(f.kick.map_or("-".into(), |k| format!("kick {:.2} hit {}", k.seconds, k.hit)), |t| format!("held {} {:.2}", t.held, t.part)),
            (end - feet).array(), (end - b.at).length(), (end - was).length() / 0.016, f.body.feet.z, f.low, (b.at - feet).array(), b.speed.length(), b.reach);
        was = end;
    }
}
