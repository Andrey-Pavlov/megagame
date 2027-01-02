//! The invisible simulation server. It listens only on this PC.
//!   ship-sim <port> <content folder> [scene] [folder for its log]
//! Scenes: gel (the default), crash, street, slice and ships.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod crash_session;
mod journal;
mod session;
mod ships_session;
mod slice_session;
mod wire;
mod pack;
mod crowd;
mod street_session;

use crash_session::CrashSession;
use session::Session;
use sim::content::Content;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(16);
/// The screen is not coming back with a beat soon: go on without it.
const LATE_BEAT: Duration = Duration::from_millis(500);
const WAIT_FOR_CLIENT: Duration = Duration::from_secs(30);
const LONGEST_LINE: usize = 1000;

/// One demo or game: takes lines from the screen, and tells it what changed.
pub trait Scene {
    fn receive(&mut self, line: &str, out: &mut String);
    fn advance(&mut self, seconds: f64, out: &mut String);
}

impl Scene for Session {
    fn receive(&mut self, line: &str, out: &mut String) {
        Session::receive(self, line, out)
    }
    fn advance(&mut self, seconds: f64, out: &mut String) {
        Session::advance(self, seconds, out)
    }
}

impl Scene for CrashSession {
    fn receive(&mut self, line: &str, out: &mut String) {
        CrashSession::receive(self, line, out)
    }
    fn advance(&mut self, seconds: f64, out: &mut String) {
        CrashSession::advance(self, seconds, out)
    }
}

/// Breaks at once, to check that the log tells about it.
struct Broken;

impl Scene for Broken {
    fn receive(&mut self, _: &str, _: &mut String) {
        panic!("this scene always breaks");
    }
    fn advance(&mut self, _: f64, _: &mut String) {}
}

fn load(folder: &str, scene: &str) -> Result<Box<dyn Scene>, String> {
    let file = |n: &str| {
        let path = format!("{folder}/{n}.txt");
        std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
    };
    match scene {
        "" | "gel" => Ok(Box::new(Session::new(Content::load(&file("materials")?, &file("ammo")?, &file("weapons")?)?)?)),
        "street" => {
            let texts = street_session::FILES.iter().map(|n| file(n)).collect::<Result<Vec<_>, _>>()?;
            Ok(Box::new(street_session::StreetSession::new(texts)?))
        }
        "battle" => {
            let texts = street_session::FILES.iter().chain(&street_session::BATTLE).map(|n| file(n)).collect::<Result<Vec<_>, _>>()?;
            Ok(Box::new(street_session::StreetSession::new(texts)?))
        }
        "ships" => Ok(Box::new(ships_session::ShipsSession::new(ships::Content::load(&file("ships")?)?, &file("ships_words")?, ships::drill::Training::load(&file("training")?)?))),
        "crash" => {
            let content = crash::Content::load(&file("solids")?, &file("structures")?, &file("vehicles")?)?;
            Ok(Box::new(CrashSession::new(&content)))
        }
        "slice" => {
            let content = sword::Content::load(&file("materials")?, &file("slicing_car")?, &file("slicing")?, &file("handbook")?)?;
            Ok(Box::new(slice_session::SliceSession::new(content)))
        }
        "break_on_purpose" => Ok(Box::new(Broken)),
        _ => Err(format!("there is no scene called {scene}")),
    }
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let port = args.get(1).and_then(|p| p.parse::<u16>().ok()).unwrap_or(47103);
    let folder = args.get(2).map_or("content", String::as_str);
    let scene = args.get(3).map_or("", String::as_str);
    if let Some(place) = args.get(4).filter(|p| !p.is_empty()) {
        journal::open(place, scene);
    }
    let played = play(port, folder, scene);
    journal::note(&match &played {
        Ok(()) => "Ended normally.".to_string(),
        // The screen closed while something was still on its way to it.
        Err(e) if matches!(e.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted) => "Ended normally: the screen closed.".to_string(),
        Err(e) => format!("ERROR: ended by {e}"),
    });
    played
}

/// Waits for the screen, then runs the scene until the screen goes away.
fn play(port: u16, folder: &str, scene: &str) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    let start = Instant::now();
    let client = loop {
        match listener.accept() {
            Ok((client, _)) => break client,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                if start.elapsed() > WAIT_FOR_CLIENT {
                    return Ok(());
                }
                std::thread::sleep(FRAME);
            }
            Err(e) => return Err(e),
        }
    };
    client.set_nodelay(true)?;
    client.set_nonblocking(false)?;
    match load(folder, scene) {
        Ok(session) => serve(client, session),
        Err(problem) => {
            journal::note(&format!("ERROR: {problem}"));
            let mut client = client;
            // Spaces separate values, so the text travels with underscores.
            client.write_all(format!("problem {}\n", problem.replace(' ', "_")).as_bytes())
        }
    }
}

/// Runs until the client goes away, then the whole program ends.
fn serve(mut client: TcpStream, mut session: Box<dyn Scene>) -> std::io::Result<()> {
    let mut reader = client.try_clone()?;
    let (send, lines) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let (mut held, mut buffer) = (Vec::new(), [0u8; 512]);
        while let Ok(n) = reader.read(&mut buffer) {
            if n == 0 || held.len() > LONGEST_LINE {
                return;
            }
            held.extend_from_slice(&buffer[..n]);
            while let Some(end) = held.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = held.drain(..=end).collect();
                if send.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                    return;
                }
            }
        }
    });
    let mut last = Instant::now();
    // A screen that sends a beat for every picture sets the time: then every
    // picture gets exactly one fresh state, and nothing depends on how exactly
    // this PC can sleep. Without beats it goes by the clock.
    let mut frame = FRAME;
    loop {
        // Sleeps until a command arrives or the frame is over.
        let mut out = String::new();
        let mut beat = None;
        let frame_end = last + frame;
        loop {
            let left = frame_end.saturating_duration_since(Instant::now());
            match lines.recv_timeout(left) {
                Ok(line) if line.starts_with("beat ") => {
                    frame = LATE_BEAT;
                    beat = line[5..].trim().parse::<f64>().ok().filter(|s| (0.0..=1.0).contains(s));
                    // Whatever came in while the last frame was worked out is old.
                    while let Ok(line) = lines.try_recv() {
                        if !line.starts_with("beat ") {
                            journal::command(&line);
                            session.receive(&line, &mut out);
                        }
                    }
                    break;
                }
                Ok(line) => {
                    journal::command(&line);
                    session.receive(&line, &mut out);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                Err(_) => return Ok(()),
            }
        }
        let now = Instant::now();
        session.advance(beat.unwrap_or((now - last).as_secs_f64()), &mut out);
        journal::step(now.elapsed().as_secs_f64() * 1000.0);
        last = now;
        client.write_all(out.as_bytes())?;
    }
}
