//! The renderer can be replaced: the simulation does not know who draws, and
//! whoever draws decides nothing.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// All files below a folder with one of these endings, and what is in them.
/// Libraries that are downloaded into `addons` are not ours to check.
fn texts(folder: &Path, endings: &[&str]) -> Vec<(PathBuf, String)> {
    let mut all = vec![];
    for f in fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
        if f.is_dir() {
            if f.ends_with("client/addons") {
                continue;
            }
            all.extend(texts(&f, endings));
        } else if f.extension().is_some_and(|e| endings.iter().any(|x| e == *x)) {
            let text = fs::read_to_string(&f).unwrap();
            all.push((f, text));
        }
    }
    all
}

/// Files in which one of these words is found.
fn mention(files: &[(PathBuf, String)], words: &[&str]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in files {
        let text = text.to_lowercase();
        found.extend(words.iter().filter(|w| text.contains(&w.to_lowercase())).map(|w| format!("{}: {w}", path.display())));
    }
    found
}

/// A second screen that has nothing to do with Godot can show all six scenes.
#[test]
fn another_screen_can_show_every_scene() {
    let content = root().join("content");
    for scene in sketch::SCENES {
        let picture = sketch::sketch(Path::new(env!("CARGO_BIN_EXE_server")), &content, scene, 320, 180)
            .unwrap_or_else(|e| panic!("{scene}: {e}"));
        let share = picture.drawn as f64 / (320.0 * 180.0);
        println!("{scene}: things cover {:.0}% of the picture", share * 100.0);
        assert!(share > 0.03, "{scene}: almost nothing to see");
    }
}

/// The second screen is built from nothing but the messages: no part of the
/// simulation and no library.
#[test]
fn the_second_screen_depends_on_nothing() {
    let text = fs::read_to_string(root().join("crates/sketch/Cargo.toml")).unwrap();
    assert!(!text.contains("dependencies"));
    assert!(mention(&texts(&root().join("crates/sketch/src"), &["rs"]), &["include_str!", "include!"]).is_empty());
}

/// The simulation, its content and the messages never mention a graphics engine.
#[test]
fn the_simulation_does_not_know_who_draws() {
    let engines = ["godot", "gdscript", "unreal", "unity3d", "bevy", "shader", "opengl", "vulkan", "directx", "wgpu"];
    let mut files = vec![];
    for c in fs::read_dir(root().join("crates")).unwrap().map(|c| c.unwrap().path()).filter(|c| !c.ends_with("sketch")) {
        files.extend(texts(&c.join("src"), &["rs"]));
        files.push((c.join("Cargo.toml"), fs::read_to_string(c.join("Cargo.toml")).unwrap()));
    }
    files.extend(texts(&root().join("content"), &["txt"]));
    files.extend(texts(&root().join("protocol"), &["txt"]));
    assert!(files.len() > 60);
    let found = mention(&files, &engines);
    assert!(found.is_empty(), "{found:#?}");
}

/// The Godot screen does no physics of its own and never looks into the content
/// files, so nothing of the game is lost when it is replaced. It may write a report.
#[test]
fn the_godot_screen_decides_nothing() {
    let files = texts(&root().join("client"), &["gd", "tscn"]);
    assert!(files.len() > 30);
    let found = mention(&files, &["RigidBody", "CharacterBody", "StaticBody", "Area3D", "CollisionShape", "RayCast", "intersect_ray",
        "PhysicsServer", "move_and_", "_physics_process", "FileAccess.READ", "FileAccess.get_file_as", "content/ships.txt\"", "res://../content"]);
    assert!(found.is_empty(), "{found:#?}");
}

/// Every command the Godot screen sends is in the message list, so another
/// screen can send it too.
#[test]
fn every_command_is_in_the_list() {
    let list = fs::read_to_string(root().join("protocol/messages.txt")).unwrap();
    let known: Vec<&str> = list.lines().filter_map(|l| l.strip_prefix("up ")?.split(' ').next()).collect();
    let (mut count, mut missing) = (0, vec![]);
    for (path, text) in texts(&root().join("client"), &["gd"]) {
        for part in text.split("send(\"").skip(1) {
            let word = part.split([' ', '"']).next().unwrap();
            count += 1;
            if !known.contains(&word) {
                missing.push(format!("{}: {word}", path.display()));
            }
        }
    }
    assert!(count > 80, "only {count} found");
    assert!(missing.is_empty(), "{missing:#?}");
}
