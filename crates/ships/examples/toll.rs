//! What fixed pieces of work cost on the ships, for the speed ratchet (tools/ratchet.py). Only the
//! work inside `measured_work` is counted.
//! toll <name>   or   toll list   or, to see whether a change keeps a crash the same to the last digit,   toll same
use ships::rescue::{Order, Rescue};
use ships::{Content, Start, World, START};

const NAMES: [&str; 4] = ["ships_collide", "ships_shelled", "ships_crew", "ships_computer"];

/// Valgrind counts only while this runs.
#[inline(never)]
#[no_mangle]
pub fn measured_work(w: &mut World, g: &mut Rescue, seconds: f64) {
    let end = w.time() + seconds;
    while w.time() < end {
        w.step();
        g.step(w);
        // What the screen asks for, ten times per second.
        if g.laws && w.steps % 100 == 0 {
            std::hint::black_box((g.tips(w), w.ships[0].standing()));
        }
    }
    if g.laws {
        std::hint::black_box(g.outcome(w));
    }
}

fn main() {
    let name = std::env::args().nth(1).unwrap_or_default();
    if name == "list" {
        return println!("{}", NAMES.join(" "));
    }
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let mut g = Rescue::new(0);
    let attack = |which, level| World::new(&content, Start { attack: Some((which, level)), aim: -0.45, height: 0.0, ..START }).unwrap();
    let until = |w: &mut World, after: f64| while w.cruising || w.time() < w.first_hit + after { w.step() };
    match name.as_str() {
        // Two ships crush each other, metal and contact. Valgrind sees only one of the two threads.
        "ships_collide" => {
            let mut w = World::new(&content, START).unwrap();
            until(&mut w, 0.1);
            measured_work(&mut w, &mut g, 0.3);
        }
        // Many small holes, splinters and wounded.
        "ships_shelled" => {
            let mut w = attack(4, 1);
            until(&mut w, 0.3);
            measured_work(&mut w, &mut g, 0.5);
        }
        // Only people, air, fire and lines: the metal rests.
        "ships_crew" => {
            let mut w = World::alone(&content).unwrap();
            let s = &mut w.ships[0];
            for (n, r) in (0..s.kinds.len() as u32).filter(|r| s.kinds[*r as usize].kind == "living").collect::<Vec<_>>().into_iter().enumerate() {
                if n % 3 == 0 { s.wound(r, 2, 0.7) } else if n % 5 == 0 { s.kindle(r, 1.0, 0.2) }
            }
            let sent = s.named("Q7").unwrap();
            g.lasts = Some(1e3);
            g.order(&w, Order::Medics(sent));
            measured_work(&mut w, &mut g, 5.0);
        }
        // What the computer works out for the player, under the three laws, and the report.
        "ships_computer" => {
            let mut w = attack(3, 1);
            g.laws = true;
            until(&mut w, 1.0);
            measured_work(&mut w, &mut g, 0.5);
        }
        "same" => {
            let mut w = World::new(&content, START).unwrap();
            until(&mut w, 1.0);
            let sum: f64 = w.ships.iter().flat_map(|s| &s.built.shell.joints).map(|j| j.at.x + j.at.y * 3.0 + j.speed.z).sum();
            println!("{} steps, {sum}", w.steps);
        }
        _ => panic!("one of {NAMES:?}"),
    }
}
