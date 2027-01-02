//! Writes down what the simulation does while somebody plays, in
//! `simulation.txt` in the folder of this run. When it breaks, the file says
//! where, and what the player did just before.

use std::backtrace::Backtrace;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

/// So many commands from before a failure are kept.
const REMEMBER: usize = 200;
/// A step that takes longer than this (milliseconds) is worth a line.
const SLOW: f64 = 100.0;
const MOST_LINES: usize = 2000;

static JOURNAL: Mutex<Option<Journal>> = Mutex::new(None);

struct Journal {
    file: File,
    start: Instant,
    last: VecDeque<(f64, String)>,
    lines: usize,
}

impl Journal {
    fn write(&mut self, text: &str) {
        self.lines += 1;
        if self.lines <= MOST_LINES {
            // A full disk may not stop the game.
            let _ = writeln!(self.file, "{:9.2}  {text}", self.start.elapsed().as_secs_f64());
        }
    }
}

/// Starts the file. Without a folder nothing is written down.
pub fn open(folder: &str, scene: &str) {
    let Ok(file) = OpenOptions::new().create(true).append(true).open(Path::new(folder).join("simulation.txt")) else { return };
    let mut j = Journal { file, start: Instant::now(), last: VecDeque::new(), lines: 0 };
    j.write(&format!("Started scene '{scene}', version {}", option_env!("GAME_VERSION").unwrap_or("of a developer")));
    *JOURNAL.lock().unwrap() = Some(j);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Never wait here: the thread that broke may hold the journal itself.
        if let Ok(mut held) = JOURNAL.try_lock() {
            if let Some(j) = held.as_mut() {
                let now = j.start.elapsed().as_secs_f64();
                let mut text = format!("BROKEN at {now:.2} s: {info}\n\nWhere:\n{}\nLast commands:\n", Backtrace::force_capture());
                for (time, line) in &j.last {
                    text += &format!("{time:9.2}  {line}\n");
                }
                let _ = j.file.write_all(text.as_bytes());
            }
        }
        before(info);
    }));
}

pub fn note(text: &str) {
    if let Some(j) = JOURNAL.lock().unwrap().as_mut() {
        j.write(text);
    }
}

/// Remembers what the player asked for, in case it breaks.
pub fn command(line: &str) {
    if let Some(j) = JOURNAL.lock().unwrap().as_mut() {
        if j.last.len() == REMEMBER {
            j.last.pop_front();
        }
        j.last.push_back((j.start.elapsed().as_secs_f64(), line.trim().to_string()));
    }
}

/// How long one step took.
pub fn step(milliseconds: f64) {
    if milliseconds > SLOW {
        note(&format!("Slow: one step took {milliseconds:.0} ms"));
    }
}
