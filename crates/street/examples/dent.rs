//! What each kind of bullet looks like after hitting different things.
use mechanics::space::v3;
use street::{Command, World};
fn main() {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    for gun in 0..2 { for load in 0..2 { for (what, at) in [("ground", v3(0.6, 0.0, 6.0)), ("car door", v3(0.6, 0.7, 0.8)), ("window", v3(0.4, 1.15, 0.8)), ("brick", v3(3.85, 1.3, -3.4)), ("door wood", v3(3.0, 1.2, -4.0)), ("wheel", v3(-1.3, 0.3, 0.8)), ("engine", v3(1.4, 0.7, 0.8))] {
        let mut w = World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap();
        w.command(Command::Gun(gun)); w.command(Command::Load(load));
        w.command(Command::Stance { sprint: false, crouch: false, aim: true });
        for _ in 0..300 { w.step(); }
        for _ in 0..30 { let v = w.view(); let (d, l) = ((at - v.camera).unit(), v.look); let (yaw, pitch) = (w.player.yaw - (l.x * d.z - l.z * d.x), w.player.pitch + d.y - l.y); w.command(Command::Look { yaw, pitch }); }
        w.command(Command::Automatic(false)); w.command(Command::Trigger(true)); w.command(Command::Trigger(false));
        while w.bullets.is_empty() { w.step(); }
        for _ in 0..200 { w.step(); }
        let end = w.time + 700_000; while w.time < end { w.step(); }
        let b = &w.bullets[0];
        let h: Vec<String> = w.hits.iter().filter(|h| h.bullet.0 == 0).map(|h| format!("{} {:.0}>{:.0}", w.scene.solids[h.solid.0].name, h.before, h.after)).collect();
        println!("{:22} {what:10} stage {:2} side {:.2} base {:.2} | {}", w.rounds[b.round.0].name, b.stage, mechanics::dent::share(b.dent.flank, w.rounds[b.round.0].opening), mechanics::dent::share(b.dent.base, w.rounds[b.round.0].opening), h.join(", "));
    } } }
}
