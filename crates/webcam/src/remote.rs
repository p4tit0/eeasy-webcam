//! The infrared remote that comes with the camera.

use std::time::{Duration, Instant};

const EV_KEY: u16 = 1;
const PRESSED: i32 = 1;
const RELEASED: i32 = 0;
// Sent every 140 ms or so while a key stays down.
const REPEATED: i32 = 2;

// How far a held arrow goes if its release is lost; the motors have no end sensors.
const PAN_STEPS: i16 = 3000;
const TILT_STEPS: i16 = 900;
const BRIGHTNESS_STEP: i16 = 8;
const ZOOM_STEP: i16 = 25;
const HOLD_TO_SAVE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Move(i16, i16),
    /// A tap of an arrow: the direction of one step.
    Step(i16, i16),
    Release,
    Centre,
    Tracking,
    /// Only asked for by a gesture.
    ToggleTracking,
    Privacy,
    Mirror,
    Text,
    Brightness(i16),
    Zoom(i16),
    Recall(usize),
    Save(usize),
}

/// The key and what happened to it, from a 32-bit `struct input_event`.
pub fn key_event(event: &[u8; 16]) -> Option<(u16, i32)> {
    let kind = u16::from_le_bytes([event[8], event[9]]);
    let code = u16::from_le_bytes([event[10], event[11]]);
    let value = i32::from_le_bytes([event[12], event[13], event[14], event[15]]);
    (kind == EV_KEY).then_some((code, value))
}

/// Which preset keys are down, and since when.
#[derive(Default)]
pub struct Remote {
    held: [Option<Instant>; 2],
    /// The arrow that is being held, not just tapped.
    moving: Option<u16>,
}

impl Remote {
    pub fn key(&mut self, code: u16, value: i32, now: Instant) -> Option<Action> {
        // The preset keys, "1" and "2", act on release: its timing picks the action.
        if let Some(preset) = [2, 3].iter().position(|&key| key == code) {
            return match value {
                PRESSED => {
                    self.held[preset] = Some(now);
                    None
                }
                RELEASED => self.held[preset].take().map(|since| {
                    if now.duration_since(since) >= HOLD_TO_SAVE {
                        Action::Save(preset)
                    } else {
                        Action::Recall(preset)
                    }
                }),
                _ => None,
            };
        }
        let arrow = match code {
            103 => Some((0, 1)),
            108 => Some((0, -1)),
            105 => Some((-1, 0)),
            106 => Some((1, 0)),
            _ => None,
        };
        if let Some((pan, tilt)) = arrow {
            return match value {
                PRESSED => Some(Action::Step(pan, tilt)),
                REPEATED if self.moving != Some(code) => {
                    self.moving = Some(code);
                    Some(Action::Move(pan * PAN_STEPS, tilt * TILT_STEPS))
                }
                RELEASED => self
                    .moving
                    .take_if(|held| *held == code)
                    .map(|_| Action::Release),
                _ => None,
            };
        }
        let action = match code {
            28 => Action::Centre,
            30 => Action::Tracking,
            128 => Action::Privacy,
            15 => Action::Mirror,
            113 => Action::Text,
            114 => Action::Brightness(-BRIGHTNESS_STEP),
            115 => Action::Brightness(BRIGHTNESS_STEP),
            419 => Action::Zoom(-ZOOM_STEP),
            418 => Action::Zoom(ZOOM_STEP),
            _ => return None,
        };
        match value {
            PRESSED => Some(action),
            REPEATED if matches!(action, Action::Brightness(_) | Action::Zoom(_)) => Some(action),
            _ => None,
        }
    }
}
