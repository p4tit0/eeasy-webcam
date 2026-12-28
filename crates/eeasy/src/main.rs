use std::process::ExitCode;

use eeasy::{describe, parse, Camera, Error, NAMES};
use protocol::{Request, Response, POSITIONS};

fn usage() -> String {
    format!(
        "usage: eeasy info | get | set NAME=VALUE... | restore | move PAN TILT | stop | centre | goto N | save N\nnames: {}",
        NAMES.join(", ")
    )
}

/// Positions are numbered from 1, as on the remote.
fn preset(position: &str) -> Result<u8, Error> {
    match position.parse() {
        Ok(number @ 1..=POSITIONS) => Ok(number - 1),
        _ => Err(format!("positions are numbered 1 to {POSITIONS}").into()),
    }
}

fn request(arguments: &[String]) -> Result<Request, Error> {
    let (command, rest) = arguments.split_first().ok_or_else(usage)?;
    Ok(match (command.as_str(), rest) {
        ("info", []) => Request::Info,
        ("get", []) => Request::Get,
        ("restore", []) => Request::Restore,
        ("move", [pan, tilt]) => Request::Move {
            pan: pan.parse()?,
            tilt: tilt.parse()?,
        },
        ("stop", []) => Request::Stop,
        ("centre", []) => Request::Centre,
        ("goto", [position]) => Request::Recall(preset(position)?),
        ("save", [position]) => Request::Save(preset(position)?),
        ("set", [_, ..]) => Request::Set(parse(rest)?),
        _ => return Err(usage().into()),
    })
}

fn run() -> Result<(), Error> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let request = request(&arguments)?;
    match Camera::open()?.request(&request)? {
        Response::Info { version } => println!("camera program {version}"),
        Response::Settings(settings) => print!("{}", describe(&settings)),
        Response::Done => {}
        Response::Positions(positions) => println!("{positions:?}"),
        Response::Looks(looks) => println!("{looks:?}"),
        Response::Pictures(pictures) => println!("{pictures:?}"),
        Response::Error(error) => return Err(error.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
