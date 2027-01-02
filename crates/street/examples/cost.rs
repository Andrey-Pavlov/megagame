//! What fixed pieces of work cost, for the speed ratchet (tools/ratchet.py). Everything here
//! starts the same every time; only the work inside `measured` is counted.
//! cost <name>   or   cost list
use mechanics::{space::{v3, ZERO}, tumble::Tumbler};
use street::{scene::RoundId, world::Command, World};
fn text(n: &str) -> String {
    std::fs::read_to_string(format!("{}/../../content/{n}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
// The same battle, but it breaks out a moment later each time, so three different ones.
const NAMES: [&str; 8] = ["battle1", "battle2", "battle3", "crowd", "running", "bullets", "grenade", "cover"];

/// Valgrind counts only while this runs.
#[inline(never)]
#[no_mangle]
pub fn measured_work(w: &mut World, seconds: f64) {
    let end = w.time + (seconds * 1e6) as u64;
    while w.time < end {
        w.step();
    }
}

fn main() {
    let name = std::env::args().nth(1).unwrap_or_default();
    if name == "list" {
        return println!("{}", NAMES.join(" "));
    }
    let mut w = World::with_city(&text("materials"), &text("ammo"), &text("weapons"), &text("holds"), &text("street_car"), &text("street_house"), &text("city")).unwrap();
    let battle = name.strip_prefix("battle").map(|n| n.parse::<u32>().unwrap());
    let teams = if battle.is_some() { text("battle") } else if name == "crowd" {
        let row = |x: f64, turn: f64| (0..10).map(|i| format!("soldier {x} {} {turn}", -14.0 + 2.2 * i as f64)).collect::<Vec<_>>().join(", ");
        format!("[team one]\nside = 0\npeople = {}\n[team two]\nside = 1\npeople = {}\n", row(-30.0, -90.0), row(30.0, 90.0))
    } else {
        "[team one]\nside = 0\npeople = player -6 9 -90\n[team two]\nside = 1\npeople = soldier 30 -15 0\n".to_string()
    };
    w.populate(&text("body"), &format!("{}\n{teams}", text("folk"))).unwrap();
    w.folk.calm = true;
    // Let everything settle before counting.
    let settle = battle.map_or(3.0, |n| 0.1 * n as f64);
    let end = (settle * 1e6) as u64;
    while w.time < end { w.step(); }
    w.folk.calm = battle.is_none();
    match name.as_str() {
        "running" => {
            w.command(Command::Stance { sprint: true, crouch: false, aim: false });
            w.command(Command::Move { ahead: 1.0, side: 0.0 });
            measured_work(&mut w, 0.5);
        }
        "bullets" => {
            let r = RoundId(w.rounds.iter().position(|r| r.name == "7.62x39 steel core").unwrap());
            for i in 0..12 {
                let at = v3(-12.0, 0.9 + 0.1 * i as f64, 2.0);
                let way = v3(1.0, 0.0, 0.01 * i as f64).unit();
                w.shoot_from(r, Tumbler { at, speed: way * 700.0, axis: way, turn: ZERO });
            }
            measured_work(&mut w, 0.15);
        }
        "grenade" => {
            w.explode(v3(-2.0, 0.1, 6.0), ZERO);
            measured_work(&mut w, 0.25);
        }
        "cover" => {
            w.command(Command::Cover);
            measured_work(&mut w, 0.5);
        }
        "crowd" => measured_work(&mut w, 0.5),
        _ if battle.is_some() => measured_work(&mut w, 8.0),
        _ => panic!("one of {NAMES:?}"),
    }
}
