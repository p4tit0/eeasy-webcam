//! The pan and tilt driver behind /dev/ptz.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;

use webcam::movement;

const SET_PAN_LIMIT: u32 = 0x4004_5000;
const SET_TILT_LIMIT: u32 = 0x4004_5001;
const RUN: u32 = 0x4004_5003;
const STOP: u32 = 0x5005;
const SET_POSITION: u32 = 0x4004_5007;
const SET_SPEED: u32 = 0x4004_5008;
const GET_POSITION: u32 = 0x8004_5006;

// The driver only counts steps, so these follow the vendor application: limits
// far away and the start in the middle.
const LIMIT: libc::c_ulong = 99_999;
const MIDDLE: [u32; 2] = [50_000, 50_000];
const SPEED: libc::c_ulong = 2;

pub struct Motor {
    device: File,
}

impl Motor {
    pub fn open() -> io::Result<Self> {
        let motor = Self {
            device: OpenOptions::new().read(true).write(true).open("/dev/ptz")?,
        };
        motor.ioctl(SET_PAN_LIMIT, LIMIT)?;
        motor.ioctl(SET_TILT_LIMIT, LIMIT)?;
        motor.ioctl(SET_POSITION, MIDDLE.as_ptr() as libc::c_ulong)?;
        motor.ioctl(SET_SPEED, SPEED)?;
        Ok(motor)
    }

    pub fn run(&self, pan: i16, tilt: i16) -> io::Result<()> {
        if (pan, tilt) == (0, 0) {
            return self.stop();
        }
        let movement = movement(pan, tilt);
        self.ioctl(RUN, movement.as_ptr() as libc::c_ulong)
    }

    /// Steps from where the program started, positive to the right and up.
    pub fn position(&self) -> io::Result<(i32, i32)> {
        let mut position = [0u32; 2];
        self.ioctl(GET_POSITION, position.as_mut_ptr() as libc::c_ulong)?;
        // The pan counter decreases to the right.
        Ok((
            MIDDLE[0].wrapping_sub(position[0]) as i32,
            position[1].wrapping_sub(MIDDLE[1]) as i32,
        ))
    }

    fn stop(&self) -> io::Result<()> {
        self.ioctl(STOP, 0)
    }

    fn ioctl(&self, request: u32, argument: libc::c_ulong) -> io::Result<()> {
        // SAFETY: pointers passed here outlive the call and have the size the driver reads.
        let code = unsafe { libc::ioctl(self.device.as_raw_fd(), request as _, argument) };
        if code < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}
