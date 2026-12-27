mod capture;
mod gadget;

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use protocol::Settings;
use webcam::{load, response, save, Session};

use capture::Capture;
use gadget::{Event, Gadget};

const SETTINGS: &str = "/data/custom/settings.json";
// A slider sends many values; only the last one is worth writing to flash.
const SETTLE: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Saver {
    since: Option<Instant>,
}

impl Saver {
    fn changed(&mut self) {
        self.since = Some(Instant::now());
    }

    fn timeout(&self) -> i32 {
        if self.since.is_some() {
            500
        } else {
            -1
        }
    }

    fn run(&mut self, settings: &Settings) {
        if self.since.is_some_and(|since| since.elapsed() >= SETTLE) {
            self.since = None;
            if let Err(error) = save(Path::new(SETTINGS), settings) {
                println!("settings not saved: {error}");
            }
        }
    }
}

fn start(gadget: &mut Gadget, session: &Session) -> io::Result<Capture> {
    let mode = session.mode();
    println!(
        "start {}x{} at {}",
        mode.width,
        mode.height,
        10_000_000 / mode.interval
    );
    let mut capture = Capture::start(mode)?;
    for change in session.commands() {
        capture.set(change);
    }
    gadget.start(
        u32::from(mode.width),
        u32::from(mode.height),
        mode.frame_bytes(),
        || capture.next(),
    )?;
    Ok(capture)
}

fn stop(gadget: &mut Gadget, capture: &mut Option<Capture>) {
    gadget.stop();
    if capture.take().is_some() {
        println!("stopped");
    }
}

fn run(path: &str) -> io::Result<()> {
    let mut gadget = Gadget::open(path)?;
    let mut session = Session::new();
    session.apply(&load(Path::new(SETTINGS)));
    let mut saver = Saver::default();
    let mut capture: Option<Capture> = None;
    loop {
        let (event, buffer) = gadget.wait(saver.timeout())?;
        saver.run(session.settings());
        if event {
            match gadget.event()? {
                Some(Event::Setup(setup)) => {
                    let reply = session.setup(&setup);
                    // The host may give up on a request before it is answered.
                    if let Err(error) = gadget.respond(response(&reply)) {
                        println!("response: {error}");
                    }
                }
                Some(Event::Data(data)) => {
                    if let Some(change) = session.data(&data) {
                        saver.changed();
                        if let Some(running) = &mut capture {
                            running.set(change);
                        }
                    }
                }
                Some(Event::StreamOn) => {
                    stop(&mut gadget, &mut capture);
                    // Exiting would drop the camera from USB, so a failed start is only logged.
                    match start(&mut gadget, &session) {
                        Ok(started) => capture = Some(started),
                        Err(error) => {
                            println!("start: {error}");
                            gadget.stop();
                        }
                    }
                }
                Some(Event::StreamOff | Event::Disconnect) => stop(&mut gadget, &mut capture),
                Some(Event::Connect) | None => {}
            }
        } else if buffer {
            if let Some(source) = &mut capture {
                if let Err(error) = gadget.send(|| source.next()) {
                    // The queue is already gone when the host has just stopped the stream.
                    if error.raw_os_error() != Some(libc::ENODEV) {
                        println!("send: {error}");
                    }
                    stop(&mut gadget, &mut capture);
                }
            }
        }
    }
}

fn capture_command(arguments: &[String]) -> io::Result<()> {
    let mut values = arguments.iter().map(|value| value.parse());
    match (values.next(), values.next(), values.next()) {
        (Some(Ok(width)), Some(Ok(height)), Some(Ok(fps))) => capture::serve(width, height, fps),
        _ => Err(io::Error::other("usage: webcam capture WIDTH HEIGHT FPS")),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = if arguments.first().map(String::as_str) == Some(capture::COMMAND) {
        capture_command(&arguments[1..])
    } else {
        match std::env::var("UVC_DEVICE") {
            Ok(path) => run(&path),
            Err(_) => Err(io::Error::other("UVC_DEVICE is not set")),
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // In the capture child, stdout is the frame pipe.
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
