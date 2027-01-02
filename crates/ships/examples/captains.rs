//! What different captains make of the same danger, with and without an engine.
//!   cargo run --release -p ships --example captains -- <attack> <level> <aim> <how many captains> [1 = tell all, 2 = stop at the hit]
use ships::rescue::{Order, Rescue};
use ships::{Content, Kind, Start, World};

fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (which, level, aim, many, tell) = (a[0] as usize, a[1] as usize, a[2], a[3] as u64, a.get(4).copied().unwrap_or(0.0));
    let jobs: Vec<(u64, u8)> = (0..many).flat_map(|s| (0..3).map(move |m| (s, m))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |c| c.get()) {
            s.spawn(|| while let Some(&(seed, mode)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let start = Start { speed: 0.0, other_speed: 15.0, angle: std::f64::consts::FRAC_PI_2, aim, height: 0.0, fine: 1, attack: Some((which, level)), captain: Some(seed) };
                let begin = std::time::Instant::now();
                let mut w = World::new(&content, start).unwrap();
                let mut g = Rescue::new(0);
                g.listens = false;
                let mut waited = 0.0;
                if mode == 2 {
                    g.order(&w, Order::FuelValve);
                }
                while g.left(&w) > 0.0 && (tell != 2.0 || w.cruising) {
                    w.step();
                    g.step(&mut w);
                    if mode == 1 { g.advise(&mut w); }
                    if w.cruising { waited = begin.elapsed().as_secs_f64(); }
                }
                let o = g.outcome(&w);
                let v = &w.ships[0];
                let b = v.bridge.as_ref().unwrap();
                let c = v.craft();
                let mut text = format!("captain {seed} hit {} at {:.0} m/s, years {:.2} {}: {:3} saved of {}, engine {}, pieces {:.2?}, {:.0}s ({waited:.1}+{:.1} s work)", !w.cruising, c.speed.length(), b.captain.years, ["nobody ", "computer", "valve shut"][mode as usize],
                    o.with_air + o.escaped, o.people, o.engine as u8, v.pieces, w.time(), begin.elapsed().as_secs_f64() - waited);
                for c in v.decisions() {
                    text += &format!("\n      {:.1}: {:?} {:.2}, best {:?} {:.2}", c.time, c.given, c.harm, c.best, c.best_harm);
                }
                if tell == 1.0 {
                    for e in w.events.iter().filter(|e| matches!(e.kind, Kind::Spotted | Kind::Helm | Kind::NoAnswer | Kind::HelmCut | Kind::CaptainFreezes | Kind::CaptainGone | Kind::TakesOver | Kind::MoreComes | Kind::Missed | Kind::EngineStopped | Kind::Split)) {
                        text += &format!("\n   {:.2} {:?} {:.1}", e.time, e.kind, e.value);
                    }
                }
                println!("{text}");
            });
        }
    });
}
