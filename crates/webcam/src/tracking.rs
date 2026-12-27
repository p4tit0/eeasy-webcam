//! Follows a person or a face with the motors.

use std::time::{Duration, Instant};

use vendor::detector::Detections;

// The detectors' own frame, `rgb_width` and `rgb_height` of the camera.
const FRAME_WIDTH: f32 = 1888.0;
const FRAME_HEIGHT: f32 = 1062.0;
// Where the target should sit, and how far off it may be without a movement.
const AIM_HEIGHT: f32 = 0.45;
const PAN_SLACK: f32 = 0.1;
const TILT_SLACK: f32 = 0.12;
// Motor steps for an error of one frame: about 60% of what would cancel it, so
// that the camera does not overshoot while the results lag behind.
const PAN_GAIN: f32 = 600.0;
const TILT_GAIN: f32 = 350.0;
// The motors have no end sensors, so tracking keeps to a window.
const PAN_WINDOW: i32 = 2000;
const TILT_WINDOW: i32 = 400;
const MANUAL_PAUSE: Duration = Duration::from_secs(3);

const PEOPLE: usize = 0;
const FACES: usize = 1;
const HEADS: usize = 2;
const HANDS: usize = 3;
// The word of a hand's entry that says which gesture it makes.
const GESTURE: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Person,
    Face,
}

impl From<i16> for Mode {
    fn from(value: i16) -> Self {
        match value {
            1 => Self::Person,
            2 => Self::Face,
            _ => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl Target {
    fn area(&self) -> i64 {
        i64::from(self.x2 - self.x1) * i64::from(self.y2 - self.y1)
    }
}

/// Every kind of entry carries its box in words 1 to 4.
fn largest(entries: &[Vec<u32>]) -> Option<Target> {
    entries
        .iter()
        .filter_map(|entry| match entry.get(1..5)? {
            &[x1, y1, x2, y2] => Some(Target {
                x1: x1 as i32,
                y1: y1 as i32,
                x2: x2 as i32,
                y2: y2 as i32,
            }),
            _ => None,
        })
        .max_by_key(Target::area)
}

/// The gesture of the largest hand, 0 without one.
pub fn hand(found: &Detections) -> u32 {
    found.lists[HANDS]
        .iter()
        .max_by_key(|entry| largest(std::slice::from_ref(*entry)).map(|hand| hand.area()))
        .and_then(|entry| entry.get(GESTURE).copied())
        .unwrap_or(0)
}

pub fn select(mode: Mode, found: &Detections) -> Option<Target> {
    match mode {
        Mode::Off => None,
        // A whole body often leaves the frame, so the chest is what gets centred.
        Mode::Person => largest(&found.lists[PEOPLE]).map(|body| {
            let chest = body.y1 + (body.y2 - body.y1) / 5;
            Target {
                y1: chest,
                y2: chest,
                ..body
            }
        }),
        Mode::Face => largest(&found.lists[FACES]).or_else(|| largest(&found.lists[HEADS])),
    }
}

/// Positions are motor steps, positive to the right and up.
pub struct Tracker {
    centre: (i32, i32),
    paused_until: Option<Instant>,
    moving: bool,
}

impl Tracker {
    pub fn new(position: (i32, i32)) -> Self {
        Self {
            centre: position,
            paused_until: None,
            moving: false,
        }
    }

    /// Puts the window around where the camera was sent.
    pub fn recentre(&mut self, position: (i32, i32), now: Instant) {
        self.centre = position;
        self.paused_until = Some(now + MANUAL_PAUSE);
        self.moving = false;
    }

    /// A movement asked for by the PC takes precedence for a while.
    pub fn moved(&mut self, pan: i16, tilt: i16, now: Instant) {
        self.centre.0 += i32::from(pan);
        self.centre.1 += i32::from(tilt);
        self.paused_until = Some(now + MANUAL_PAUSE);
        self.moving = false;
    }

    /// The movement to start, if anything changes. `(0, 0)` stops the motors.
    pub fn update(
        &mut self,
        target: Option<Target>,
        position: (i32, i32),
        now: Instant,
    ) -> Option<(i16, i16)> {
        if self.paused_until.is_some_and(|until| now < until) {
            return None;
        }
        let steps = target.map_or((0, 0), |target| self.steps(target, position));
        if steps == (0, 0) && !self.moving {
            return None;
        }
        self.moving = steps != (0, 0);
        Some(steps)
    }

    fn steps(&self, target: Target, position: (i32, i32)) -> (i16, i16) {
        let right = (target.x1 + target.x2) as f32 / 2.0 / FRAME_WIDTH - 0.5;
        let down = (target.y1 + target.y2) as f32 / 2.0 / FRAME_HEIGHT - AIM_HEIGHT;
        let wanted = |error: f32, slack: f32, gain: f32| {
            if error.abs() > slack {
                (error * gain) as i32
            } else {
                0
            }
        };
        let within = |step: i32, position: i32, centre: i32, window: i32| {
            (position + step).clamp(centre - window, centre + window) - position
        };
        let pan = wanted(right, PAN_SLACK, PAN_GAIN);
        let tilt = wanted(-down, TILT_SLACK, TILT_GAIN);
        (
            within(pan, position.0, self.centre.0, PAN_WINDOW) as i16,
            within(tilt, position.1, self.centre.1, TILT_WINDOW) as i16,
        )
    }
}
