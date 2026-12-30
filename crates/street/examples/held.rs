//! Lists what holds each part of the car and the loose parts of the house.
use street::{scene::SolidId, World};

fn main() {
    let f = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let t = std::time::Instant::now();
    let w = World::new(&f("materials"), &f("ammo"), &f("weapons"), &f("holds"), &f("street_car"), &f("street_house")).unwrap();
    println!("built in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    let s = &w.scene;
    let (mut links, mut lost) = (0, 0);
    for (i, o) in s.solids.iter().enumerate() {
        links += o.links.len();
        if o.liquid_of.is_some() {
            continue;
        }
        if s.held(SolidId(i)).is_some() {
            lost += 1;
            if lost < 30 { println!("NOT HELD {} {:?}", o.name, o.low); }
        }
        if !["brick", "mortar"].contains(&&o.name[..]) {
            let mut to: Vec<String> = vec![];
            for l in &o.links {
                let n = &s.solids[l.to.0].name;
                if !to.contains(n) { to.push(n.clone()); }
            }
            println!("{}{}: {}", o.name, if o.grounded { " (ground)" } else { "" }, to.join(", "));
        }
    }
    println!("{links} links, {lost} not held");
}
