//! How hard an attack jolts the ship and how hard people are thrown about.
use ships::{Content, Start, World, START};
fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    for level in 0..2 {
        let mut w = World::new(&content, Start { attack: Some((0, level)), aim: -0.45, height: 0.0, ..START }).unwrap();
        let mut next = 0.0;
        while w.cruising || w.time() < w.first_hit + 3.0 {
            w.step();
            let t = w.time() - w.first_hit;
            if !w.cruising && t >= next {
                let s = &w.ships[0];
                let loose = s.crew.iter().filter(|b| s.things[b.thing as usize].floor.is_none() && !b.lost()).count();
                let worst = s.crew.iter().map(|b| b.thrown).fold(0.0, f64::max);
                let hurt = s.crew.iter().filter(|b| b.wound.any()).count();
                // Mean speed along, up and across of three parts of the ship.
                let j = &s.built.shell.joints;
                let mut by: Vec<_> = (0..s.homes.len()).filter(|i| j[*i].plates > 0).collect();
                by.sort_by(|a, b| s.homes[*a].x.total_cmp(&s.homes[*b].x));
                let part: Vec<String> = by.chunks(by.len() / 4 + 1).map(|c| { let v = c.iter().fold(mechanics::space::ZERO, |v, i| v + j[*i].speed) * (1.0 / c.len() as f64); format!("{:.1} {:.1} {:.1}", v.x, v.y, v.z) }).collect();
                println!("{level} {t:.2} loose {loose} hurt {hurt} worst thrown {worst:.1} | {}", part.join(" | "));
                next = if t < 0.2 { t + 0.05 } else { t + 0.5 };
            }
        }
    }
}
