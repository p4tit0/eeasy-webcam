//! Request handling of the webcam, independent of the camera hardware.

use std::io::{self, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use protocol::{range as limits, Request, Response, Settings, DEFAULT_STEP, MAX_TEXT, PRESETS};
use uvc::{Control, Controls, Mode, Negotiation, Range, Reply, Setup};

mod blank;
mod clock;
pub mod functionfs;
mod gestures;
mod image;
mod remote;
mod settings;
mod text;
mod tracking;

pub use blank::blank_jpeg;
pub use clock::format_time;
pub use gestures::Gestures;
pub use image::Image;
pub use remote::{key_event, Action, Remote};
pub use settings::{load, save, Command};
pub use text::{outlined, render, Bitmap};
pub use tracking::{hand, select, Mode as TrackingMode, Target, Tracker};

use settings::field;

const fn range((min, max): (i16, i16), default: i16) -> Range {
    Range { min, max, default }
}

/// Values are the sensor's own scales. Backlight compensation is advertised by
/// the kernel but blackens the image, so it only accepts "off".
const CONTROLS: [(Control, Range); 9] = [
    (Control::BacklightCompensation, range((0, 0), 0)),
    (Control::Brightness, range(limits::BRIGHTNESS, 0)),
    (Control::Contrast, range(limits::CONTRAST, 128)),
    (Control::PowerLine, range(limits::POWER_LINE, 1)),
    (Control::Hue, range(limits::HUE, 0)),
    (Control::Saturation, range(limits::SATURATION, 128)),
    (Control::Sharpness, range(limits::SHARPNESS, 4)),
    (Control::WhiteBalance, range(limits::WHITE_BALANCE, 4600)),
    (Control::WhiteBalanceAuto, range((0, 1), 1)),
];

const CLASS_REQUEST: u8 = 0x20;
const REQUEST_TYPE_MASK: u8 = 0x60;
const STREAMING_INTERFACE: u8 = 1;
// Any negative length stalls; the kernel's gadget examples use this one.
const STALL: i32 = -51;
const RESPONSE_DATA: usize = 60;

pub struct Session {
    negotiation: Negotiation,
    controls: Controls,
    pending: Option<Setup>,
    settings: Settings,
    /// Kept only until the camera restarts.
    clock: Option<i64>,
}

impl Session {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            negotiation: Negotiation::default(),
            controls: Controls::new(&CONTROLS),
            pending: None,
            settings: Settings::default(),
            clock: None,
        }
    }

    /// Only what was changed from the defaults.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Every setting with the value in use.
    pub fn effective(&self) -> Settings {
        let mut all = self.settings.clone();
        for (control, range) in CONTROLS {
            if let Some(value) = field(&mut all, control) {
                value.get_or_insert(range.default);
            }
        }
        all.mirror.get_or_insert(false);
        all.flip.get_or_insert(false);
        all.tracking.get_or_insert(0);
        all.privacy.get_or_insert(false);
        all.gestures.get_or_insert(false);
        all.zoom.get_or_insert(limits::ZOOM.0);
        all.text.get_or_insert_with(String::new);
        all.show_text.get_or_insert(false);
        all.show_clock.get_or_insert(false);
        all.step.get_or_insert(DEFAULT_STEP);
        all
    }

    /// What a new pipeline needs to match the settings.
    pub fn commands(&self) -> Vec<Command> {
        let mut settings = self.settings.clone();
        let mut commands: Vec<Command> = CONTROLS
            .iter()
            .filter_map(|&(control, _)| {
                let value = (*field(&mut settings, control)?)?;
                Some(Command::Control(control, value))
            })
            .collect();
        if settings.mirror.is_some() || settings.flip.is_some() {
            commands.push(Command::Mirror(
                settings.mirror.unwrap_or(false),
                settings.flip.unwrap_or(false),
            ));
        }
        commands.extend(settings.tracking.map(Command::Tracking));
        commands.extend(settings.privacy.map(Command::Privacy));
        commands.extend(settings.gestures.map(Command::Gestures));
        commands.extend(settings.zoom.map(Command::Zoom));
        commands.extend(self.clock.map(Command::Clock));
        commands.extend(settings.text.map(Command::Text));
        commands.extend(settings.show_text.map(Command::ShowText));
        commands.extend(settings.show_clock.map(Command::ShowClock));
        commands.extend(settings.step.map(Command::Step));
        commands
    }

    /// Takes the given values, clamped, and returns what to apply.
    pub fn apply(&mut self, new: &Settings) -> Vec<Command> {
        let mut new = new.clone();
        let mut commands = Vec::new();
        for (control, _) in CONTROLS {
            let Some(&mut Some(value)) = field(&mut new, control) else {
                continue;
            };
            if let Some(value) = self.controls.set(control, value) {
                self.remember(control, value);
                commands.push(Command::Control(control, value));
            }
        }
        if new.mirror.is_some() || new.flip.is_some() {
            self.settings.mirror = new.mirror.or(self.settings.mirror);
            self.settings.flip = new.flip.or(self.settings.flip);
            commands.push(Command::Mirror(
                self.settings.mirror.unwrap_or(false),
                self.settings.flip.unwrap_or(false),
            ));
        }
        if let Some(mode) = new.tracking {
            let mode = mode.clamp(0, 2);
            self.settings.tracking = Some(mode);
            commands.push(Command::Tracking(mode));
        }
        if let Some(on) = new.privacy {
            self.settings.privacy = Some(on);
            commands.push(Command::Privacy(on));
        }
        if let Some(on) = new.gestures {
            self.settings.gestures = Some(on);
            commands.push(Command::Gestures(on));
        }
        if let Some(percent) = new.zoom {
            let percent = percent.clamp(limits::ZOOM.0, limits::ZOOM.1);
            self.settings.zoom = Some(percent);
            commands.push(Command::Zoom(percent));
        }
        if let Some(text) = new.text {
            let text: String = text
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .take(MAX_TEXT)
                .collect();
            self.settings.text = Some(text.clone());
            commands.push(Command::Text(text));
        }
        if let Some(on) = new.show_text {
            self.settings.show_text = Some(on);
            commands.push(Command::ShowText(on));
        }
        if let Some(on) = new.show_clock {
            self.settings.show_clock = Some(on);
            commands.push(Command::ShowClock(on));
        }
        if let Some(steps) = new.step {
            let steps = steps.clamp(limits::STEP.0, limits::STEP.1);
            self.settings.step = Some(steps);
            commands.push(Command::Step(steps));
        }
        commands
    }

    pub fn restore(&mut self) -> Vec<Command> {
        self.settings = Settings::default();
        self.controls = Controls::new(&CONTROLS);
        CONTROLS
            .iter()
            .filter(|&&(control, _)| control != Control::BacklightCompensation)
            .map(|&(control, range)| Command::Control(control, range.default))
            .chain([
                Command::Mirror(false, false),
                Command::Tracking(0),
                Command::Privacy(false),
                Command::Gestures(false),
                Command::Zoom(limits::ZOOM.0),
                Command::Text(String::new()),
                Command::ShowText(false),
                Command::ShowClock(false),
                Command::Step(DEFAULT_STEP),
            ])
            .collect()
    }

    /// A message from the control interface: the response and what to apply.
    pub fn request(&mut self, message: &[u8]) -> (Vec<u8>, Vec<Command>) {
        let mut commands = Vec::new();
        let response = match protocol::decode(message) {
            Ok(Request::Info) => Response::Info {
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            Ok(Request::Get) => Response::Settings(self.effective()),
            Ok(Request::Set(settings)) => {
                commands = self.apply(&settings);
                Response::Settings(self.effective())
            }
            Ok(Request::Restore) => {
                commands = self.restore();
                Response::Settings(self.effective())
            }
            Ok(Request::Move { pan, tilt }) => {
                commands = vec![Command::Move(pan, tilt)];
                Response::Done
            }
            Ok(Request::Stop) => {
                commands = vec![Command::Stop];
                Response::Done
            }
            Ok(Request::Centre) => {
                commands = vec![Command::Pointer(Action::Centre)];
                Response::Done
            }
            Ok(Request::Recall(preset)) if preset < PRESETS => {
                commands = vec![Command::Pointer(Action::Recall(preset.into()))];
                Response::Done
            }
            Ok(Request::Save(preset)) if preset < PRESETS => {
                commands = vec![Command::Pointer(Action::Save(preset.into()))];
                Response::Done
            }
            Ok(Request::Recall(_) | Request::Save(_)) => {
                Response::Error("no such position".to_string())
            }
            Ok(Request::Clock(local)) => {
                let offset = local.saturating_sub(unix_time());
                self.clock = Some(offset);
                commands = vec![Command::Clock(offset)];
                Response::Done
            }
            Err(error) => Response::Error(error.to_string()),
        };
        (protocol::encode(&response).unwrap_or_default(), commands)
    }

    fn remember(&mut self, control: Control, value: i16) {
        if let Some(setting) = field(&mut self.settings, control) {
            *setting = Some(value);
        }
    }

    pub fn mode(&self) -> Mode {
        self.negotiation.committed()
    }

    pub fn setup(&mut self, bytes: &[u8; 8]) -> Reply {
        let setup = Setup::parse(bytes);
        self.pending = None;
        if setup.request_type & REQUEST_TYPE_MASK != CLASS_REQUEST {
            return Reply::Stall;
        }
        let reply = self.handle(&setup, None).0;
        if matches!(reply, Reply::Accept(_)) {
            self.pending = Some(setup);
        }
        reply
    }

    /// The data stage of the last accepted request.
    pub fn data(&mut self, received: &[u8]) -> Option<Command> {
        let setup = self.pending.take()?;
        let (control, value) = self.handle(&setup, Some(received)).1?;
        self.remember(control, value);
        Some(Command::Control(control, value))
    }

    fn handle(
        &mut self,
        setup: &Setup,
        received: Option<&[u8]>,
    ) -> (Reply, Option<(Control, i16)>) {
        if setup.index.to_le_bytes()[0] == STREAMING_INTERFACE {
            (self.negotiation.handle(setup, received), None)
        } else {
            self.controls.handle(setup, received)
        }
    }
}

const PAN_STEPS: u16 = 9000;
const TILT_STEPS: u16 = 900;

// Measured from the front with the lens level, short of the mechanical stops.
const PAN_RANGE: (i32, i32) = (-2300, 2300);
const TILT_RANGE: (i32, i32) = (-550, 300);

/// Shortens a movement so that the motors never run into their stops, where they
/// would keep counting steps without moving.
pub fn bounded(pan: i16, tilt: i16, position: (i32, i32)) -> (i16, i16) {
    let within = |step: i16, from: i32, (low, high): (i32, i32)| {
        if step == 0 {
            0
        } else {
            ((from + i32::from(step)).clamp(low, high) - from) as i16
        }
    };
    (
        within(pan, position.0, PAN_RANGE),
        within(tilt, position.1, TILT_RANGE),
    )
}

pub fn unix_time() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// The centred part of a frame, as left, top, width and height, that shows the view
/// magnified to `percent`. A crop that leaves the frame stops the video.
pub fn zoom_rect(percent: i16, (frame_width, frame_height): (u32, u32)) -> [u32; 4] {
    let percent = percent.clamp(limits::ZOOM.0, limits::ZOOM.1) as u32;
    let width = (frame_width * 100 / percent) & !15;
    let height = (width * frame_height / frame_width) & !7;
    [
        ((frame_width - width) / 2) & !1,
        ((frame_height - height) / 2) & !1,
        width,
        height,
    ]
}

/// The driver's movement: pan direction and steps, then tilt direction and steps.
/// The limits are the longest movements of the vendor application.
pub fn movement(pan: i16, tilt: i16) -> [u32; 4] {
    [
        u32::from(pan < 0),
        u32::from(pan.unsigned_abs().min(PAN_STEPS)),
        if tilt > 0 { 3 } else { 2 },
        u32::from(tilt.unsigned_abs().min(TILT_STEPS)),
    ]
}

/// `struct uvc_request_data` as words: the length followed by the bytes.
pub fn response(reply: &Reply) -> [u32; 1 + RESPONSE_DATA / 4] {
    let mut words = [0; 1 + RESPONSE_DATA / 4];
    match reply {
        Reply::Data(data) => {
            let data = &data[..data.len().min(RESPONSE_DATA)];
            words[0] = data.len() as u32;
            for (word, part) in words[1..].iter_mut().zip(data.chunks(4)) {
                let mut bytes = [0; 4];
                bytes[..part.len()].copy_from_slice(part);
                *word = u32::from_le_bytes(bytes);
            }
        }
        Reply::Accept(length) => words[0] = u32::from(*length),
        Reply::Stall => words[0] = STALL as u32,
    }
    words
}

const MAX_FRAME: u32 = 8 << 20;

pub fn write_frame(output: &mut impl Write, frame: &[u8]) -> io::Result<()> {
    output.write_all(&(frame.len() as u32).to_le_bytes())?;
    output.write_all(frame)
}

pub fn read_frame(input: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length);
    if length > MAX_FRAME {
        return Err(io::Error::other("frame length out of range"));
    }
    let mut frame = vec![0; length as usize];
    input.read_exact(&mut frame)?;
    Ok(frame)
}

/// A frame is sent whole or not at all.
pub fn fits(frame: usize, buffer: usize) -> bool {
    frame > 0 && frame <= buffer
}
