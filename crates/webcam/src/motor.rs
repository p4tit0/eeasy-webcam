//! The pan and tilt driver behind /dev/ptz.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;

use std::thread;
use std::time::{Duration, Instant};

use webcam::{bounded, movement};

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

// Longer than the travel, so that both axes reach a stop from anywhere, and the
// way from there to the front with the lens level.
const TO_STOP: (i16, i16) = (-5000, -900);
const FROM_STOP: (i16, i16) = (2400, 560);
const HOMING_TIMEOUT: Duration = Duration::from_secs(30);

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
        motor.set_origin()?;
        motor.ioctl(SET_SPEED, SPEED)?;
        Ok(motor)
    }

    /// Finds the front by way of the stops; takes up to 20 s.
    pub fn home(self) -> io::Result<Self> {
        for (pan, tilt) in [TO_STOP, FROM_STOP] {
            self.start(pan, tilt)?;
            self.wait()?;
        }
        self.set_origin()?;
        Ok(self)
    }

    pub fn run(&self, pan: i16, tilt: i16) -> io::Result<()> {
        match bounded(pan, tilt, self.position()?) {
            (0, 0) => self.stop(),
            (pan, tilt) => self.start(pan, tilt),
        }
    }

    /// Steps from the front once homed, positive to the right and up.
    pub fn position(&self) -> io::Result<(i32, i32)> {
        let mut position = [0u32; 2];
        self.ioctl(GET_POSITION, position.as_mut_ptr() as libc::c_ulong)?;
        let steps = |axis: usize| position[axis].wrapping_sub(MIDDLE[axis]) as i32;
        Ok((steps(0), steps(1)))
    }

    fn start(&self, pan: i16, tilt: i16) -> io::Result<()> {
        let movement = movement(pan, tilt);
        self.ioctl(RUN, movement.as_ptr() as libc::c_ulong)
    }

    fn set_origin(&self) -> io::Result<()> {
        self.ioctl(SET_POSITION, MIDDLE.as_ptr() as libc::c_ulong)
    }

    /// Until the step counters stand still.
    fn wait(&self) -> io::Result<()> {
        let deadline = Instant::now() + HOMING_TIMEOUT;
        let mut last = None;
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(300));
            let position = self.position()?;
            if last.replace(position) == Some(position) {
                return Ok(());
            }
        }
        Err(io::Error::other("the motors did not stop"))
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
