//! The vendor pipeline runs in a child process: its teardown leaves the
//! libraries unusable, so every stream needs a fresh one.

use std::fs::File;
use std::io::{self, BufReader};
use std::os::fd::{AsRawFd, FromRawFd};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use uvc::Mode;
use vendor::encoder::{is_jpeg, Encoder};
use webcam::{read_frame, write_frame};

pub const COMMAND: &str = "capture";

const FRAME_TIMEOUT: Duration = Duration::from_secs(2);
// Covers the start of the pipeline as well as a single frame.
const PIPE_TIMEOUT_MS: i32 = 6000;
const EXIT_TIMEOUT: Duration = Duration::from_secs(5);
const BIT_RATE: u32 = 60_000_000;

/// Body of the child: frames go to what was stdout until the parent closes it.
pub fn serve(width: u32, height: u32, fps: u32) -> io::Result<()> {
    // SAFETY: stdout is open, and the duplicate is owned by the File alone.
    let mut output = unsafe {
        let pipe = libc::dup(1);
        if pipe < 0 || libc::dup2(2, 1) < 0 {
            return Err(io::Error::last_os_error());
        }
        File::from_raw_fd(pipe)
    };
    let mut encoder = Encoder::start(width, height, fps, BIT_RATE).map_err(io::Error::other)?;
    loop {
        let frame = encoder.next(FRAME_TIMEOUT).map_err(io::Error::other)?;
        if is_jpeg(&frame) && write_frame(&mut output, &frame).is_err() {
            return Ok(());
        }
    }
}

pub struct Capture {
    child: Child,
    frames: Option<BufReader<ChildStdout>>,
}

impl Capture {
    pub fn start(mode: Mode) -> io::Result<Self> {
        let fps = 10_000_000 / mode.interval;
        let mut child = Command::new("/proc/self/exe")
            .arg(COMMAND)
            .args([mode.width.to_string(), mode.height.to_string()])
            .arg(fps.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let frames = child.stdout.take().map(BufReader::new);
        Ok(Self { child, frames })
    }

    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        let frames = self
            .frames
            .as_mut()
            .ok_or_else(|| io::Error::other("capture is stopped"))?;
        if frames.buffer().is_empty() {
            let mut poll = libc::pollfd {
                fd: frames.get_ref().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd.
            if unsafe { libc::poll(&mut poll, 1, PIPE_TIMEOUT_MS) } <= 0 {
                return Err(io::Error::other("no frame from the capture process"));
            }
        }
        read_frame(frames)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // Closing the pipe asks the child to tear the pipeline down.
        self.frames = None;
        let deadline = Instant::now() + EXIT_TIMEOUT;
        while Instant::now() < deadline {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        println!("capture did not exit, killing it");
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
