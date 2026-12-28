mod capture;
mod control;
mod gadget;
mod infrared;
mod led;
mod motor;

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use protocol::{Settings, DEFAULT_ACTIONS, DEFAULT_STEP};
use webcam::{
    blank_jpeg, gesture_action, load, response, save, Action, Command, Gestures, Library, Session,
    Target, Tracker,
};

use capture::Capture;
use control::ControlInterface;
use gadget::{Event, Gadget};
use infrared::Infrared;
use led::Led;
use motor::Motor;

const SETTINGS: &str = "/data/custom/settings.json";
const DATA: &str = "/data/custom";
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
    /// Missing until homing ends.
    motor: Option<Motor>,
    homing: Option<JoinHandle<io::Result<Motor>>>,
    tracker: Tracker,
}

impl Pointing {
    fn open() -> Self {
        Self {
            motor: None,
            // Homing takes long enough for USB requests to time out.
            homing: Some(std::thread::spawn(|| Motor::open()?.home())),
            tracker: Tracker::new((0, 0)),
        }
    }

    fn collect(&mut self) {
        if !self.homing.as_ref().is_some_and(JoinHandle::is_finished) {
            return;
        }
        match self.homing.take().map(JoinHandle::join) {
            Some(Ok(Ok(motor))) => self.motor = Some(motor),
            Some(Ok(Err(error))) => println!("motors: {error}"),
            _ => println!("motors: homing failed"),
        }
    }

    fn position(&self) -> Option<(i32, i32)> {
        self.motor.as_ref()?.position().ok()
    }

    fn go_to(&mut self, target: (i32, i32)) {
        let Some(position) = self.position() else {
            return;
        };
        let steps = |to: i32, from: i32| (to - from).clamp(-9000, 9000) as i16;
        self.tracker.recentre(target, Instant::now());
        self.run(steps(target.0, position.0), steps(target.1, position.1));
    }

    /// The remote's movements; the rest of its actions are settings.
    fn remote(&mut self, action: Action) {
        match action {
            Action::Move(pan, tilt) => {
                self.tracker.moved(0, 0, Instant::now());
                self.run(pan, tilt);
            }
            Action::Release => {
                self.run(0, 0);
                if let Some(position) = self.position() {
                    self.tracker.recentre(position, Instant::now());
                }
            }
            Action::Centre => self.go_to((0, 0)),
            _ => {}
        }
    }

    fn run(&self, pan: i16, tilt: i16) {
        if let Some(Err(error)) = self.motor.as_ref().map(|motor| motor.run(pan, tilt)) {
            println!("move: {error}");
        }
    }

    fn command(&mut self, command: &Command) {
        match *command {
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
            Command::Privacy(true) => self.run(0, 0),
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

/// Positions keep the zoom; returns the setting to change to go back to one.
fn position(action: Action, pointing: &mut Pointing, session: &mut Session) -> Option<Settings> {
    match action {
        Action::Save(number) => {
            let zoom = session.effective().zoom?;
            let at = pointing.position()?;
            if let Err(error) = session.library.save_position(number, at, zoom) {
                println!("position not saved: {error}");
            }
            None
        }
        Action::Recall(number) => {
            let saved = session.library.position(number)?;
            let (at, zoom) = ((saved.pan, saved.tilt), saved.zoom);
            pointing.go_to(at);
            Some(Settings {
                zoom: Some(zoom),
                ..Settings::default()
            })
        }
        _ => None,
    }
}

/// The setting a key of the remote changes, if it changes one.
fn pressed(action: Action, session: &Session) -> Option<Settings> {
    let now = session.effective();
    let mut change = Settings::default();
    match action {
        Action::Tracking => change.tracking = now.tracking.map(|mode| (mode + 1) % 3),
        Action::ToggleTracking => {
            change.tracking = now.tracking.map(|mode| if mode == 0 { 2 } else { 0 });
        }
        Action::Privacy => change.privacy = now.privacy.map(|on| !on),
        Action::Mirror => change.mirror = now.mirror.map(|on| !on),
        Action::Text => {
            let shown = now.show_text == Some(true) || now.show_clock == Some(true);
            change.show_text = Some(!shown);
            change.show_clock = Some(!shown);
        }
        Action::Brightness(step) => change.brightness = now.brightness.map(|value| value + step),
        Action::Zoom(step) => change.zoom = now.zoom.map(|value| value + step),
        _ => return None,
    }
    Some(change)
}

fn private(session: &Session) -> bool {
    session.settings().privacy == Some(true)
}

/// Plain grey instead of the picture in privacy mode.
fn shown(frame: io::Result<Vec<u8>>, session: &Session) -> io::Result<Vec<u8>> {
    let mode = session.mode();
    frame.map(|frame| {
        if private(session) {
            blank_jpeg(mode.width, mode.height)
        } else {
            frame
        }
    })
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
        capture.set(&change);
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
    session.library = Library::open(Path::new(DATA));
    session.apply(&load(Path::new(SETTINGS)));
    let mut saver = Saver::default();
    let mut pointing = Pointing::open();
    let mut capture: Option<Capture> = None;
    let mut infrared = Infrared::open();
    let mut led = Led::default();
    let mut gestures = Gestures::default();
    let mut retiring = Retiring::default();
    // The host asked for video and the capture process is not running yet.
    let mut starting = false;
    loop {
        let timeout = if starting { 100 } else { saver.timeout() };
        led.show(gadget.streaming() && !starting && !private(&session));
        let ready = gadget.wait([control.descriptor(), infrared.descriptor()], timeout)?;
        saver.run(session.settings());
        pointing.collect();
        let mut changes = Vec::new();
        if ready.others[0] {
            changes = control
                .serve(&mut session)
                .inspect_err(|error| println!("control: {error}"))
                .unwrap_or_default();
        }
        let mut actions = Vec::new();
        if ready.others[1] {
            actions = infrared.actions();
        }
        if let Some(running) = &mut capture {
            let codes = running.take_gestures();
            let chosen = session.effective().actions.unwrap_or(DEFAULT_ACTIONS);
            actions.extend(codes.into_iter().filter_map(|code| {
                let gesture = gestures.seen(code)?;
                gesture_action(chosen[gesture])
            }));
        }
        // Movements asked for by the computer go the same way as the remote's.
        changes.retain(|change| match change {
            Command::Pointer(action) => {
                actions.push(*action);
                false
            }
            _ => true,
        });
        for action in actions {
            if let Action::Step(pan, tilt) = action {
                let step = session.effective().step.unwrap_or(DEFAULT_STEP);
                pointing.command(&Command::Move(pan * step, tilt * (step / 2)));
            }
            pointing.remote(action);
            let change =
                pressed(action, &session).or_else(|| position(action, &mut pointing, &mut session));
            if let Some(change) = change {
                changes.extend(session.apply(&change));
            }
        }
        for change in changes {
            pointing.command(&change);
            if !matches!(change, Command::Move(..) | Command::Stop) {
                saver.changed();
                if let Some(running) = &mut capture {
                    running.set(&change);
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
                            running.set(&change);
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
                    pointing.command(&Command::Stop);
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
                Some(source) => Some(gadget.send(|| shown(source.next(), &session))),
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
                if session.settings().tracking.is_some_and(|mode| mode != 0) && !private(&session) {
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
                        stream(&mut gadget, &session, || shown(opened.next(), &session))?;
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
