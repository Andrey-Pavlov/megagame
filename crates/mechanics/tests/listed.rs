//! The list of reusable mechanics is complete.

use std::fs;

/// Every mechanic in the engine is written down in MECHANICS.md.
#[test]
fn every_mechanic_is_written_down() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let list = fs::read_to_string(format!("{root}/MECHANICS.md")).unwrap();
    let missing: Vec<String> = fs::read_dir(format!("{root}/crates/mechanics/src"))
        .unwrap()
        .filter_map(|f| f.unwrap().path().file_stem()?.to_str().map(String::from))
        .filter(|name| name != "lib" && !list.contains(&format!("`{name}`")))
        .collect();
    assert!(missing.is_empty(), "not in MECHANICS.md: {missing:?}");
}

/// Everything a player can do is written down in GAMEPLAY.md.
#[test]
fn every_player_command_is_written_down() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let list = fs::read_to_string(format!("{root}/GAMEPLAY.md")).unwrap();
    let messages = fs::read_to_string(format!("{root}/protocol/messages.txt")).unwrap();
    let commands: Vec<&str> =
        messages.lines().filter_map(|l| l.strip_prefix("up ")?.split_whitespace().next()).collect();
    assert!(commands.len() > 20);
    let missing: Vec<&&str> = commands.iter().filter(|c| !list.contains(&format!("`{c}`"))).collect();
    assert!(missing.is_empty(), "not in GAMEPLAY.md: {missing:?}");
}
