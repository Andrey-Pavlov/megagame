//! Quick looks at what bullets do to the car's side and what a blast throws.
use mechanics::space::v3;
use street::{Command, World};

fn world() -> World {
    let t = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    World::new(&t("materials"), &t("ammo"), &t("weapons"), &t("holds"), &t("street_car"), &t("street_house")).unwrap()
}

fn main() {
    for (gun, load) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        for x in [0.3, -0.5, 1.7] {
            for y in [0.72, 0.40] {
                let mut w = world();
                w.command(Command::Gun(gun));
                w.command(Command::Load(load));
                for _ in 0..500 { w.step(); }
                w.command(Command::Stance { sprint: false, crouch: false, aim: true });
                for _ in 0..30 {
                    let v = w.view();
                    let (d, l) = ((v3(x, y, 0.85) - v.camera).unit(), v.look);
                    w.command(Command::Look { yaw: w.player.yaw - (l.x * d.z - l.z * d.x), pitch: w.player.pitch + d.y - l.y });
                }
                w.command(Command::Automatic(false));
                w.command(Command::Trigger(true));
                w.command(Command::Trigger(false));
                while !w.shooting() { w.step(); }
                while w.shooting() { w.step(); }
                let l: Vec<_> = w.hits.iter().filter(|h| h.bullet.0 == 0).map(|h| format!("{} {:.0}>{:.0}", w.scene.solids[h.solid.0].name, h.before, h.after)).collect();
                println!("{} | {x} {y}: {}", w.round().unwrap().name, l.join(", "));
            }
        }
    }
    for at in [v3(-1.8, 0.1, -7.8), v3(-2.2, 0.1, -5.0), v3(2.0, 0.1, -6.0), v3(0.5, 0.1, 2.2)] {
        let mut w = world();
        let before: Vec<_> = w.loose.bodies.iter().map(|b| b.at).collect();
        w.explode(at, mechanics::space::ZERO);
        let end = w.time + 5_000;
        while w.time < end { w.step(); }
        let mut l: Vec<_> = before.iter().zip(&w.loose.bodies).filter(|(b, _)| (**b - at).length() < 3.5).map(|(b, n)| {
            ((*b - at).length(), format!("{} {:.1}kg {:.1}m {:.1}m/s{}", w.scene.solids[n.parts.first().map_or(0, |p| *p as usize)].name, n.mass, (*b - at).length(), n.speed.length(), if n.alive { "" } else { " broke" }))
        }).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("blast at {at:?}: {}", l.into_iter().map(|l| l.1).collect::<Vec<_>>().join("; "));
    }
}
