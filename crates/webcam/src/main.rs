mod capture;
mod control;
mod gadget;
mod motor;

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use protocol::Settings;
use webcam::{blank_jpeg, load, response, save, Command, Session, Target, Tracker};

use capture::Capture;
use control::ControlInterface;
use gadget::{Event, Gadget};
use motor::Motor;

const SETTINGS: &str = "/data/custom/settings.json";
// A slider sends many values; only the last one is worth writing to flash.
const SETTLE: Duration = Duration::from_secs(3);
const FILLER_INTERVAL: Duration = Duration::from_millis(40);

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

/// The motors and what they are following. Without motors the camera still
/// works, so their failures are only logged.
struct Pointing {
    motor: Option<Motor>,
    tracker: Tracker,
}

impl Pointing {
    fn open() -> Self {
        let motor = Motor::open()
            .inspect_err(|error| println!("motors: {error}"))
            .ok();
        Self {
            motor,
            tracker: Tracker::new((0, 0)),
        }
    }

    fn run(&self, pan: i16, tilt: i16) {
        if let Some(Err(error)) = self.motor.as_ref().map(|motor| motor.run(pan, tilt)) {
            println!("move: {error}");
        }
    }

    fn command(&mut self, command: Command) {
        match command {
            Command::Move(pan, tilt) => {
                self.tracker.moved(pan, tilt, Instant::now());
                self.run(pan, tilt);
            }
            Command::Stop => {
                self.tracker.moved(0, 0, Instant::now());
                self.run(0, 0);
            }
            // Turning it on makes where the camera points now the middle of its window.
            Command::Tracking(mode) => match self.motor.as_ref().map(Motor::position) {
                Some(Ok(position)) if mode != 0 => self.tracker = Tracker::new(position),
                _ => self.run(0, 0),
            },
            _ => {}
        }
    }

    fn follow(&mut self, target: Option<Target>) {
        let Some(Ok(position)) = self.motor.as_ref().map(Motor::position) else {
            return;
        };
        if let Some((pan, tilt)) = self.tracker.update(target, position, Instant::now()) {
            self.run(pan, tilt);
        }
    }
}

/// Stopping a capture process can take 10 s with the detectors running, too long
/// to leave USB requests unanswered.
#[derive(Default)]
struct Retiring(Option<JoinHandle<()>>);

impl Retiring {
    fn retire(&mut self, capture: Capture) {
        self.0 = Some(std::thread::spawn(move || drop(capture)));
    }

    fn done(&self) -> bool {
        self.0.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

/// The capture process that is waiting, if any, or a new one, with the settings.
fn open(session: &Session, waiting: Option<Capture>) -> io::Result<Capture> {
    let mode = session.mode();
    println!(
        "start {}x{} at {}",
        mode.width,
        mode.height,
        10_000_000 / mode.interval
    );
    let mut capture = match waiting {
        Some(capture) => capture,
        None => Capture::start(mode)?,
    };
    for change in session.commands() {
        capture.set(change);
    }
    Ok(capture)
}

fn stream(
    gadget: &mut Gadget,
    session: &Session,
    frame: impl FnMut() -> io::Result<Vec<u8>>,
) -> io::Result<()> {
    let mode = session.mode();
    gadget.start(
        u32::from(mode.width),
        u32::from(mode.height),
        mode.frame_bytes(),
        frame,
    )
}

fn stop(gadget: &mut Gadget, capture: &mut Option<Capture>) {
    gadget.stop();
    if capture.as_ref().is_some_and(|capture| !capture.detecting()) {
        *capture = None;
        println!("stopped");
    }
}

/// The video node only exists once the gadget is bound, which the script does
/// after the control interface has its descriptors.
fn video_node(path: &str) -> io::Result<String> {
    for _ in 0..150 {
        if let Ok(node) = std::fs::read_to_string(path) {
            return Ok(node.trim().to_string());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(io::Error::other("no video node"))
}

fn run(control: &str, ready_file: &str, node_file: &str) -> io::Result<()> {
    let mut control = ControlInterface::open(Path::new(control))?;
    std::fs::write(ready_file, "")?;
    let mut gadget = Gadget::open(&video_node(node_file)?)?;
    let mut session = Session::new();
    session.apply(&load(Path::new(SETTINGS)));
    let mut saver = Saver::default();
    let mut pointing = Pointing::open();
    let mut capture: Option<Capture> = None;
    let mut retiring = Retiring::default();
    // The host asked for video and the capture process is not running yet.
    let mut starting = false;
    loop {
        let timeout = if starting { 100 } else { saver.timeout() };
        let ready = gadget.wait(control.descriptor(), timeout)?;
        saver.run(session.settings());
        if ready.other {
            let changes = control
                .serve(&mut session)
                .inspect_err(|error| println!("control: {error}"))
                .unwrap_or_default();
            for change in changes {
                pointing.command(change);
                if !matches!(change, Command::Move(..) | Command::Stop) {
                    saver.changed();
                    if let Some(running) = &mut capture {
                        running.set(change);
                    }
                }
            }
        }
        if ready.event {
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
                    gadget.stop();
                    // A process in another mode has to be gone before the pipeline is free.
                    if let Some(old) = capture.take_if(|old| !old.matches(session.mode())) {
                        retiring.retire(old);
                    }
                    starting = true;
                }
                Some(Event::StreamOff | Event::Disconnect) => {
                    starting = false;
                    stop(&mut gadget, &mut capture);
                    pointing.command(Command::Stop);
                }
                Some(Event::Connect) | None => {}
            }
        } else if ready.buffer {
            let sent = match &mut capture {
                _ if starting => {
                    std::thread::sleep(FILLER_INTERVAL);
                    let mode = session.mode();
                    Some(gadget.send(|| Ok(blank_jpeg(mode.width, mode.height))))
                }
                Some(source) => Some(gadget.send(|| source.next())),
                None => None,
            };
            if let Some(Err(error)) = sent {
                // The queue is already gone when the host has just stopped the stream.
                if error.raw_os_error() != Some(libc::ENODEV) {
                    println!("send: {error}");
                    capture = None;
                }
                stop(&mut gadget, &mut capture);
            }
            if let Some(target) = capture.as_mut().and_then(Capture::take_target) {
                if session.settings().tracking.is_some_and(|mode| mode != 0) {
                    pointing.follow(target);
                }
            }
        }
        if starting {
            let mode = session.mode();
            // Exiting would drop the camera from USB, so a failed start is only logged.
            let result = if retiring.done() {
                starting = false;
                open(&session, capture.take()).and_then(|mut opened| {
                    if !gadget.streaming() {
                        stream(&mut gadget, &session, || opened.next())?;
                    }
                    capture = Some(opened);
                    Ok(())
                })
            } else if !gadget.streaming() {
                // The host gives up on a stream that takes more than 5 s to start.
                stream(&mut gadget, &session, || {
                    Ok(blank_jpeg(mode.width, mode.height))
                })
            } else {
                Ok(())
            };
            if let Err(error) = result {
                println!("start: {error}");
                starting = false;
                gadget.stop();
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
        let variable = |name| std::env::var(name);
        match (
            variable("CONTROL_DIR"),
            variable("READY_FILE"),
            variable("UVC_NODE_FILE"),
        ) {
            (Ok(control), Ok(ready_file), Ok(node_file)) => run(&control, &ready_file, &node_file),
            _ => Err(io::Error::other("the program is started by gadget.sh")),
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
