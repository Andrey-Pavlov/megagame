//! How many of the crew are saved for every attack, without orders and with the
//! built-in computer. Shows which attack is fair for a first game.
//!   cargo run --release -p ships --example odds
use ships::rescue::{with_computer, without_help};
use ships::{Content, Start, World};

fn main() {
    let content = Content::load(include_str!("../../../content/ships.txt")).unwrap();
    // With any word behind it somebody commands the ship and the attacks go on.
    let captain = std::env::args().len() > 1;
    let mut jobs = vec![];
    for which in (0..content.attacks.len()).filter(|w| captain || content.attacks[*w].ahead.is_none()) {
        for level in 0..2 {
            for aim in [-0.45, 0.1, 0.5] {
                jobs.push((which, level, aim));
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |c| c.get()) {
            s.spawn(|| loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&(which, level, aim)) = jobs.get(n) else { return };
                let start = Start { speed: 0.0, other_speed: 15.0, angle: std::f64::consts::FRAC_PI_2, aim, height: 0.0, fine: 1, attack: Some((which, level)), captain: if captain { Some(3) } else { None } };
                let world = World::new(&content, start).unwrap();
                let (a, b) = (without_help(world.clone(), 0, 20.0), with_computer(world, 0));
                println!("{:16} size {} at {aim:5.2}: nobody {:3} saved, computer {:3} saved", content.attacks[which].name, level + 1, a.with_air + a.escaped, b.with_air + b.escaped);
            });
        }
    });
}
