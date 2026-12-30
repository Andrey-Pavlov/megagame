//! How high and how far bullets go after they bounce off the road.
use street::{Command, World};
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    for (gun, load) in [(0, 0), (0, 1), (1, 0)] { for pitch in [-0.03, -0.05, -0.08, -0.12, -0.2] {
        let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
        w.command(Command::Teleport(30.0));
        w.command(Command::Gun(gun)); w.command(Command::Load(load));
        w.command(Command::Look { yaw: 1.57, pitch });
        w.command(Command::Automatic(false)); w.command(Command::Trigger(true)); w.command(Command::Trigger(false));
        while !w.shooting() { w.step(); }
        let (mut low, mut high, mut at, mut quick) = (9.0f64, 0.0f64, None, 0.0);
        while w.shooting() {
            w.step();
            let b = &w.bullets[0];
            low = low.min(b.t.at.y);
            if low < 0.0 { high = high.max(b.t.at.y); at.get_or_insert(b.t.at); if b.t.at.y > 0.03 && quick == 0.0 { quick = b.t.speed.length(); } }
        }
        let b = &w.bullets[0];
        println!("{:22} {pitch:5}: high {high:.2} m, {:.0} m further, leaves at {quick:.0} m/s, stage {} flank {:.0} J", w.rounds[b.round.0].name, at.map_or(0.0, |a| (b.t.at - a).length()), b.stage, b.dent.flank);
    } }
}
