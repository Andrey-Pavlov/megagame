//! Cuts the house at a steep angle and shows how the loose part moves.
use mechanics::space::v3;
use street::{Command, World};
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
    w.command(Command::Teleport(30.0));
    w.command(Command::Gun(2));
    let (from, to) = (v3(-5.0, 0.3, -3.4), v3(0.0, 6.5, -3.4));
    for i in -50..=700 {
        let to = from + (to - from) * (i.clamp(0, 300) as f64 / 300.0);
        let d = (to - w.view().camera).unit();
        if i <= 300 { w.command(Command::Look { yaw: (-d.x).atan2(-d.z), pitch: d.y.asin() }); }
        w.command(Command::Trigger(i > -5 && i <= 300));
        let end = w.time + 10_000;
        while w.time < end { w.step(); }
        if i % 50 == 0 && i > 200 {
            for b in w.loose.bodies.iter().filter(|b| b.alive && !b.asleep).take(7) { let s = &w.scene.solids[b.parts[0] as usize]; println!("   {} {:.1} kg {} parts at {:.2} {:.2} {:.2} size {:.2} {:.2} {:.2}", s.name, b.mass, b.parts.len(), b.at.x, b.at.y, b.at.z, s.high.x - s.low.x, s.high.y - s.low.y, s.high.z - s.low.z); }
            let mut b: Vec<_> = w.loose.bodies.iter().filter(|b| b.alive && b.mass > 300.0).collect();
            b.sort_by(|a, b| b.mass.total_cmp(&a.mass));
            println!("{i}: moving {} {}", w.loose.moving(), b.iter().take(4).map(|b| format!("{:.0} kg {} parts moved {:.2} speed {:.2} |", b.mass, b.parts.len(), (b.at - b.middle).length(), b.speed.length())).collect::<String>());
        }
    }
}
