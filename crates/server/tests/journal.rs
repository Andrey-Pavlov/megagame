//! When the simulation breaks while somebody plays, its log says why.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Plays a scene for a moment and gives back its log.
fn play(scene: &str, hang_up: bool) -> String {
    let folder: PathBuf = std::env::temp_dir().join(format!("journal-{}-{scene}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut program = Command::new(env!("CARGO_BIN_EXE_server")).arg(port.to_string()).arg(content).arg(scene).arg(&folder).spawn().unwrap();
    let mut screen = (0..100)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            TcpStream::connect(("127.0.0.1", port)).ok()
        })
        .expect("no answer");
    screen.write_all(b"fire 1 2 3\n").unwrap();
    if hang_up {
        std::thread::sleep(Duration::from_millis(300));
        drop(screen);
    } else {
        let _ = screen.read_to_end(&mut vec![]);
    }
    program.wait().unwrap();
    let text = std::fs::read_to_string(folder.join("simulation.txt")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    text
}

#[test]
fn a_crash_is_explained_in_the_log() {
    let text = play("break_on_purpose", false);
    assert!(text.contains("BROKEN") && text.contains("this scene always breaks"), "{text}");
    assert!(text.contains("main.rs"), "where it broke is missing: {text}");
    assert!(text.contains("fire 1 2 3"), "the last command is missing: {text}");
    assert!(!text.contains("Ended normally"), "{text}");
}

#[test]
fn a_normal_end_is_in_the_log() {
    let text = play("gel", true);
    assert!(text.contains("Started scene 'gel'") && text.contains("Ended normally"), "{text}");
    assert!(!text.contains("BROKEN"), "{text}");
}

#[test]
fn a_scene_that_cannot_start_is_in_the_log() {
    assert!(play("nowhere", false).contains("there is no scene called nowhere"));
}
