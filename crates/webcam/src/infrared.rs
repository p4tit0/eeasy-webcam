//! Reads the remote's receiver.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::time::Instant;

use webcam::{key_event, Action, Remote};

const DEVICE: &str = "/dev/input/event1";

pub struct Infrared {
    device: Option<File>,
    remote: Remote,
}

impl Infrared {
    /// Without the receiver the camera still works, so this only logs.
    pub fn open() -> Self {
        let device = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(DEVICE)
            .inspect_err(|error| println!("remote: {error}"))
            .ok();
        Self {
            device,
            remote: Remote::default(),
        }
    }

    pub fn descriptor(&self) -> RawFd {
        self.device.as_ref().map_or(-1, AsRawFd::as_raw_fd)
    }

    pub fn actions(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        let mut event = [0; 16];
        while let Some(device) = &mut self.device {
            if !matches!(device.read(&mut event), Ok(16)) {
                break;
            }
            if let Some((code, value)) = key_event(&event) {
                actions.extend(self.remote.key(code, value, Instant::now()));
            }
        }
        actions
    }
}
