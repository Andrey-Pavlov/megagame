use sword::*;
fn main() {
    let f = |n: &str| std::fs::read_to_string(format!("content/{n}.txt")).unwrap();
    let mut w = World::new(Content::load(&f("materials"), &f("slicing_car"), &f("slicing")).unwrap());
    w.begin(Start { speed: 70.0 / 3.6, ..Start::default() });
    let hood = |w: &World| { let mut v = std::collections::BTreeMap::new();
        for c in w.car.cells.iter().filter(|c| c.alive) { for s in &c.scraps { if w.name(s.part) == "bonnet" { *v.entry(c.spot).or_insert(0.0) += s.shape.volume() * 1e3; } } } v };
    let first = hood(&w);
    let mut known = 0;
    while w.time() < 0.36 {
        w.step();
        let now = hood(&w);
        let lost: Vec<_> = first.iter().filter(|(k, v)| now.get(*k).copied().unwrap_or(0.0) < 0.7 * **v).map(|(k, v)| (*k, *v, now.get(k).copied())).collect();
        if lost.len() != known { known = lost.len(); println!("{:.4} {lost:?} loose {}", w.time(), w.car.cells.iter().filter(|c| c.loose && c.alive).count()); }
    }
    for c in w.car.cells.iter().filter(|c| c.alive && c.scraps.iter().any(|s| w.name(s.part) == "bonnet")) {
        let shown = c.shown(0.012, w.gives());
        let v: f64 = c.scraps.iter().map(|s| s.shape.volume()).sum();
        println!("{:?} loose {} sides {} creases {} mass {:.2} scraps {} shown {} vol {:.4} {:.4}", c.spot, c.loose, c.sides.len(), c.creases.len(), c.mass, c.scraps.len(), shown.len(), v, shown.iter().map(|s| s.0.shape.volume()).sum::<f64>());
    }
}
