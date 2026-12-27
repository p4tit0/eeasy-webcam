mod capture;
mod gadget;

use std::io;
use std::process::ExitCode;

use webcam::{response, Session};

use capture::Capture;
use gadget::{Event, Gadget};

fn start(gadget: &mut Gadget, session: &Session) -> io::Result<Capture> {
    let mode = session.mode();
    println!(
        "start {}x{} at {}",
        mode.width,
        mode.height,
        10_000_000 / mode.interval
    );
    let mut capture = Capture::start(mode)?;
    for &(control, value) in session.settings() {
        capture.set(control, value);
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
    let mut capture: Option<Capture> = None;
    loop {
        let (event, buffer) = gadget.wait()?;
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
                    if let (Some((control, value)), Some(running)) =
                        (session.data(&data), &mut capture)
                    {
                        running.set(control, value);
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
