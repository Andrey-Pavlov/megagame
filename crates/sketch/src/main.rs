//! sketch <scene> <picture.png> [folder with ship-sim and content]

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [scene, picture, rest @ ..] = &args[..] else {
        eprintln!("sketch <{}> <picture.png> [folder with ship-sim and content]", sketch::SCENES.join("|"));
        std::process::exit(2);
    };
    let folder = PathBuf::from(rest.first().map_or("target/dev", String::as_str));
    let program = folder.join(if cfg!(windows) { "ship-sim.exe" } else { "ship-sim" });
    let result = sketch::sketch(&program, &folder.join("content"), scene, 1280, 720)
        .and_then(|c| std::fs::write(picture, c.png()).map_err(|e| e.to_string()));
    if let Err(problem) = result {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}
