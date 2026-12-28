use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use protocol::Settings;
use uvc::Control;

use crate::Action;

/// A change to apply to the running pipeline or to the motors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Control(Control, i16),
    Mirror(bool, bool),
    Move(i16, i16),
    Stop,
    /// A movement to a known place, handled like the remote's.
    Pointer(Action),
    Tracking(i16),
    Privacy(bool),
    Gestures(bool),
    Zoom(i16),
    /// Without control characters, so that it fits in one line.
    Text(String),
    ShowText(bool),
    ShowClock(bool),
    /// Seconds to add to the camera's time to get the local time.
    Clock(i64),
    /// Only kept, for the arrows of the remote.
    Step(i16),
    /// Only kept, for the gestures.
    Actions([u8; 5]),
    /// The pictures or their places changed.
    Pictures,
}

impl fmt::Display for Command {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Text(ref text) => write!(formatter, "text {text}"),
            Self::ShowText(on) => write!(formatter, "show-text {}", u8::from(on)),
            Self::ShowClock(on) => write!(formatter, "show-clock {}", u8::from(on)),
            Self::Actions(actions) => {
                formatter.write_str("actions")?;
                actions
                    .iter()
                    .try_for_each(|action| write!(formatter, " {action}"))
            }
            Self::Pictures => formatter.write_str("pictures"),
            Self::Step(steps) => write!(formatter, "step {steps}"),
            Self::Clock(offset) => write!(formatter, "clock {offset}"),
            Self::Control(control, value) => write!(formatter, "{} {value}", control as u8),
            Self::Mirror(mirror, flip) => {
                write!(formatter, "mirror {} {}", u8::from(mirror), u8::from(flip))
            }
            // The motors are driven by the main process, never sent to the pipeline.
            Self::Move(pan, tilt) => write!(formatter, "move {pan} {tilt}"),
            Self::Stop => formatter.write_str("stop"),
            Self::Pointer(action) => write!(formatter, "pointer {action:?}"),
            Self::Tracking(mode) => write!(formatter, "tracking {mode}"),
            Self::Privacy(on) => write!(formatter, "privacy {}", u8::from(on)),
            Self::Gestures(on) => write!(formatter, "gestures {}", u8::from(on)),
            Self::Zoom(percent) => write!(formatter, "zoom {percent}"),
        }
    }
}

impl Command {
    pub fn parse(line: &str) -> Option<Self> {
        let mut words = line.split(' ');
        let first = words.next()?;
        if first == "mirror" {
            let mirror = words.next()? == "1";
            let flip = words.next()? == "1";
            return Some(Self::Mirror(mirror, flip));
        }
        if first == "tracking" {
            return Some(Self::Tracking(words.next()?.parse().ok()?));
        }
        if first == "privacy" {
            return Some(Self::Privacy(words.next()? == "1"));
        }
        if first == "gestures" {
            return Some(Self::Gestures(words.next()? == "1"));
        }
        if let Some(text) = line.strip_prefix("text ") {
            return Some(Self::Text(text.to_string()));
        }
        if first == "show-text" {
            return Some(Self::ShowText(words.next()? == "1"));
        }
        if first == "show-clock" {
            return Some(Self::ShowClock(words.next()? == "1"));
        }
        if first == "pictures" {
            return Some(Self::Pictures);
        }
        if first == "actions" {
            let actions: Vec<u8> = words.map(|word| word.parse().ok()).collect::<Option<_>>()?;
            return Some(Self::Actions(actions.try_into().ok()?));
        }
        if first == "step" {
            return Some(Self::Step(words.next()?.parse().ok()?));
        }
        if first == "clock" {
            return Some(Self::Clock(words.next()?.parse().ok()?));
        }
        if first == "zoom" {
            return Some(Self::Zoom(words.next()?.parse().ok()?));
        }
        let selector: u8 = first.parse().ok()?;
        let control = crate::CONTROLS
            .iter()
            .map(|&(control, _)| control)
            .find(|&control| control as u8 == selector)?;
        Some(Self::Control(control, words.next()?.parse().ok()?))
    }
}

/// Backlight compensation is not a setting: it only accepts "off".
pub fn field(settings: &mut Settings, control: Control) -> Option<&mut Option<i16>> {
    Some(match control {
        Control::Brightness => &mut settings.brightness,
        Control::Contrast => &mut settings.contrast,
        Control::Saturation => &mut settings.saturation,
        Control::Hue => &mut settings.hue,
        Control::Sharpness => &mut settings.sharpness,
        Control::PowerLine => &mut settings.power_line,
        Control::WhiteBalance => &mut settings.white_balance,
        Control::WhiteBalanceAuto => &mut settings.white_balance_auto,
        Control::BacklightCompensation => return None,
    })
}

/// A missing or damaged file means the defaults.
pub fn load(path: &Path) -> Settings {
    fs::read(path)
        .ok()
        .and_then(|bytes| protocol::decode(&bytes).ok())
        .unwrap_or_default()
}

/// Replaces the file whole, so that losing power never leaves half of it.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(&protocol::encode(settings)?)?;
    file.sync_all()?;
    fs::rename(temporary, path)?;
    match path.parent() {
        Some(directory) => File::open(directory)?.sync_all(),
        None => Ok(()),
    }
}
