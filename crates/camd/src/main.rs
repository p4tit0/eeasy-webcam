mod ffs;
mod ini;
mod server;
mod store;

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use protocol::{Request, Response};

use crate::store::Store;

const APP: &str = "auvc-campan";

fn main() -> io::Result<()> {
    let mount = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/dev/usb-ffs/camd".into()));
    let store = Store::new("/data");
    let (mut control, mut out, mut input) = ffs::open(&mount)?;

    thread::spawn(move || {
        let mut events = [0; 12 * 4];
        while control.read(&mut events).is_ok() {}
    });

    let mut buffer = [0; 8192];
    loop {
        let length = match out.read(&mut buffer) {
            Ok(length) if length > 0 => length,
            // The endpoint errors while the cable is unplugged.
            _ => {
                thread::sleep(Duration::from_millis(200));
                continue;
            }
        };
        let response = match protocol::decode::<Request>(&buffer[..length]) {
            Ok(request) => server::handle(&store, request, &mut restart_app),
            Err(error) => Response::Error(error.to_string()),
        };
        match protocol::encode(&response) {
            Ok(frame) => {
                if let Err(error) = input.write_all(&frame) {
                    eprintln!("reply failed: {error}");
                }
            }
            Err(error) => eprintln!("encode failed: {error}"),
        }
    }
}

fn restart_app() {
    let run = |program: &str, args: &[&str]| Command::new(program).args(args).status();
    let _ = run("killall", &[APP]);
    let running = || run("pidof", &[APP]).is_ok_and(|status| status.success());
    for _ in 0..50 {
        if !running() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    if running() {
        let _ = run("killall", &["-9", APP]);
        thread::sleep(Duration::from_secs(1));
    }
    let spawned = Command::new(APP)
        .env("LD_PRELOAD", "/usr/lib/libdebugger.so")
        .stdin(Stdio::null())
        .spawn();
    match spawned {
        // Reaped in the background so it never lingers as a zombie.
        Ok(mut child) => {
            thread::spawn(move || child.wait());
        }
        Err(error) => eprintln!("could not start {APP}: {error}"),
    }
}
