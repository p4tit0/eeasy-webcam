//! The vendor pipeline runs in a child process: its teardown leaves the
//! libraries unusable, so every stream needs a fresh one.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use ab_glyph::FontVec;
use uvc::Mode;
use vendor::detector::{Detections, Detector};
use vendor::encoder::{is_jpeg, Encoder};
use vendor::image::Isp;
use vendor::overlay::{Area, Overlay};
use vendor::zoom::Cropper;
use webcam::{
    decode_picture, format_time, hand, picture_file, place, read_frame, read_pictures, render,
    select, unix_time, write_frame, zoom_rect, Command as Change, Image, Target, TrackingMode,
};

pub const COMMAND: &str = "capture";

const FRAME_TIMEOUT: Duration = Duration::from_secs(2);
// Covers the start of the pipeline as well as a single frame.
const PIPE_TIMEOUT_MS: i32 = 6000;
// Stopping the detectors alone takes about 10 s.
const EXIT_TIMEOUT: Duration = Duration::from_secs(20);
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
    let isp = Isp::open().map_err(io::Error::other)?;
    let cropper = Cropper::open().map_err(io::Error::other)?;
    let mut image = Image::default();
    let changes = receive_changes();
    let mut mode = TrackingMode::Off;
    let mut gestures = false;
    // Declared after the encoder so that they are stopped before the pipeline.
    let mut captions = Captions::new(width, height);
    let mut pictures: Vec<Overlay> = Vec::new();
    let mut detector: Option<(Detector, Receiver<Detections>)> = None;
    loop {
        let frame = encoder.next(FRAME_TIMEOUT).map_err(io::Error::other)?;
        // Applied only once frames flow, so the pipeline start cannot undo them.
        for change in changes.try_iter() {
            let name = change.to_string();
            let result = match change {
                Change::Control(control, value) => match image.apply(control, value) {
                    Some(patch) => isp.apply(&patch),
                    None => Ok(()),
                },
                Change::Mirror(mirror, flip) => encoder.mirror(mirror, flip),
                Change::Zoom(percent) => {
                    cropper.zoom((percent > 100).then(|| zoom_rect(percent, (width, height))))
                }
                Change::Move(..)
                | Change::Stop
                | Change::Pointer(_)
                | Change::Privacy(_)
                | Change::Step(_)
                | Change::Actions(_) => Ok(()),
                Change::Pictures => {
                    pictures.clear();
                    draw_pictures(&encoder, (width, height), &mut pictures)
                }
                Change::Text(text) => {
                    captions.text = text;
                    Ok(())
                }
                Change::ShowText(on) => {
                    captions.show_text = on;
                    Ok(())
                }
                Change::ShowClock(on) => {
                    captions.show_clock = on;
                    Ok(())
                }
                Change::Clock(offset) => {
                    captions.clock = Some(offset);
                    Ok(())
                }
                Change::Tracking(value) => {
                    mode = TrackingMode::from(value);
                    Ok(())
                }
                Change::Gestures(on) => {
                    gestures = on;
                    Ok(())
                }
            };
            if let Err(error) = result {
                eprintln!("{name}: {error}");
            }
        }
        if let Err(error) = captions.update(&encoder) {
            eprintln!("text: {error}");
        }
        if mode != TrackingMode::Off || gestures {
            // Started on first use: it cannot be restarted in this process.
            if detector.is_none() {
                detector = Some(Detector::start().map_err(io::Error::other)?);
            }
            if let Some((_, results)) = &detector {
                for found in results.try_iter() {
                    write_frame(&mut output, &message(select(mode, &found)))?;
                    if gestures {
                        let code = format!("{GESTURE} {}", hand(&found));
                        write_frame(&mut output, code.as_bytes())?;
                    }
                }
            }
        }
        if is_jpeg(&frame) && write_frame(&mut output, &frame).is_err() {
            return Ok(());
        }
    }
}

const DATA: &str = "/data/custom";
const LARGEST_PICTURE: u32 = 1920;

fn draw_pictures(
    encoder: &Encoder,
    frame: (u32, u32),
    overlays: &mut Vec<Overlay>,
) -> Result<(), vendor::VendorError> {
    let directory = Path::new(DATA);
    for (slot, placement) in read_pictures(directory).into_iter().enumerate() {
        let Some(placement) = placement.filter(|placement| placement.shown) else {
            continue;
        };
        let picture = File::open(picture_file(directory, slot))
            .and_then(|file| decode_picture(BufReader::new(file), LARGEST_PICTURE));
        let placed = match picture {
            Ok(picture) => place(&picture, placement, frame),
            Err(error) => {
                eprintln!("picture {slot}: {error}");
                continue;
            }
        };
        let Some(placed) = placed else {
            continue;
        };
        let area = Area {
            x: placed.x,
            y: placed.y,
            width: placed.bitmap.width,
            height: placed.bitmap.height,
        };
        let mut overlay = encoder.overlay(area)?;
        overlay.draw(&placed.bitmap.pixels)?;
        overlays.push(overlay);
    }
    Ok(())
}

const FONT: &str = "/etc/SourceHanSansCN-Normal.ttf";

/// The text at the bottom left and the time at the bottom right.
struct Captions {
    frame: (u32, u32),
    text: String,
    show_text: bool,
    show_clock: bool,
    clock: Option<i64>,
    font: Option<FontVec>,
    shown: [(String, Option<Overlay>); 2],
}

impl Captions {
    fn new(width: u32, height: u32) -> Self {
        Self {
            frame: (width, height),
            text: String::new(),
            show_text: false,
            show_clock: false,
            clock: None,
            font: None,
            shown: Default::default(),
        }
    }

    fn update(&mut self, encoder: &Encoder) -> io::Result<()> {
        let text = if self.show_text {
            self.text.clone()
        } else {
            String::new()
        };
        let time = match self.clock {
            Some(offset) if self.show_clock => format_time(unix_time() + offset),
            _ => String::new(),
        };
        for (slot, wanted) in [text, time].into_iter().enumerate() {
            if self.shown[slot].0 != wanted {
                // Kept even on failure, so that it is not retried on every frame.
                self.shown[slot].0.clone_from(&wanted);
                self.draw(encoder, slot, &wanted)?;
            }
        }
        Ok(())
    }

    fn draw(&mut self, encoder: &Encoder, slot: usize, text: &str) -> io::Result<()> {
        if text.is_empty() {
            self.shown[slot].1 = None;
            return Ok(());
        }
        if self.font.is_none() {
            let data = std::fs::read(FONT)?;
            self.font = Some(FontVec::try_from_vec(data).map_err(io::Error::other)?);
        }
        let Some(font) = &self.font else {
            return Ok(());
        };
        let (width, height) = self.frame;
        let margin = (height / 40).next_multiple_of(16);
        // The time has the right third to itself.
        let room = if slot == 0 {
            width * 2 / 3 - margin
        } else {
            width / 2
        };
        let Some(bitmap) = render(font, text, height as f32 / 24.0, room) else {
            self.shown[slot].1 = None;
            return Ok(());
        };
        let left = if slot == 0 {
            margin
        } else {
            (width - margin - bitmap.width) & !15
        };
        let area = Area {
            x: left,
            y: (height - margin - bitmap.height) & !15,
            width: bitmap.width,
            height: bitmap.height,
        };
        if self.shown[slot]
            .1
            .as_ref()
            .is_none_or(|overlay| overlay.area() != area)
        {
            self.shown[slot].1 = None;
            let overlay = encoder.overlay(area).map_err(io::Error::other)?;
            self.shown[slot].1 = Some(overlay);
        }
        if let Some(overlay) = &mut self.shown[slot].1 {
            overlay.draw(&bitmap.pixels).map_err(io::Error::other)?;
        }
        Ok(())
    }
}

/// Changes arrive on stdin, one per line.
fn receive_changes() -> Receiver<Change> {
    let (sender, changes) = mpsc::channel();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if let Some(change) = Change::parse(&line) {
                if sender.send(change).is_err() {
                    break;
                }
            }
        }
    });
    changes
}

const TARGET: &str = "target";
const GESTURE: &str = "gesture";

fn message(target: Option<Target>) -> Vec<u8> {
    match target {
        Some(Target { x1, y1, x2, y2 }) => format!("{TARGET} {x1} {y1} {x2} {y2}"),
        None => TARGET.to_string(),
    }
    .into_bytes()
}

fn parse_message(message: &[u8]) -> Option<Option<Target>> {
    let words = std::str::from_utf8(message).ok()?.strip_prefix(TARGET)?;
    let numbers: Vec<i32> = words
        .split(' ')
        .filter_map(|word| word.parse().ok())
        .collect();
    Some(match numbers[..] {
        [x1, y1, x2, y2] => Some(Target { x1, y1, x2, y2 }),
        _ => None,
    })
}

fn parse_gesture(message: &[u8]) -> Option<u32> {
    let message = std::str::from_utf8(message).ok()?;
    message.strip_prefix(GESTURE)?.trim().parse().ok()
}

pub struct Capture {
    child: Child,
    frames: Option<BufReader<ChildStdout>>,
    target: Option<Option<Target>>,
    gestures: Vec<u32>,
    mode: Mode,
    detecting: bool,
}

impl Capture {
    pub fn start(mode: Mode) -> io::Result<Self> {
        let fps = 10_000_000 / mode.interval;
        let mut child = Command::new("/proc/self/exe")
            .arg(COMMAND)
            .args([mode.width.to_string(), mode.height.to_string()])
            .arg(fps.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let frames = child.stdout.take().map(BufReader::new);
        Ok(Self {
            child,
            frames,
            target: None,
            gestures: Vec::new(),
            mode,
            detecting: false,
        })
    }

    pub fn matches(&self, mode: Mode) -> bool {
        (self.mode.width, self.mode.height, self.mode.interval)
            == (mode.width, mode.height, mode.interval)
    }

    /// The detectors are slow to stop, so a process running them is worth keeping
    /// between streams.
    pub fn detecting(&self) -> bool {
        self.detecting
    }

    pub fn set(&mut self, change: &Change) {
        if matches!(change, Change::Tracking(mode) if *mode != 0)
            || *change == Change::Gestures(true)
        {
            self.detecting = true;
        }
        if let Some(input) = &mut self.child.stdin {
            // A dead child is noticed when its frames stop.
            let _ = writeln!(input, "{change}");
        }
    }

    /// Where the detectors last saw the target, if they have reported since the
    /// last call.
    pub fn take_target(&mut self) -> Option<Option<Target>> {
        self.target.take()
    }

    /// The hand codes read since the last call.
    pub fn take_gestures(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.gestures)
    }

    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        loop {
            let data = self.receive()?;
            if let Some(target) = parse_message(&data) {
                self.target = Some(target);
            } else if let Some(code) = parse_gesture(&data) {
                self.gestures.push(code);
            } else {
                return Ok(data);
            }
        }
    }

    fn receive(&mut self) -> io::Result<Vec<u8>> {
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
