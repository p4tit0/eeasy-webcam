//! Turns the stick and the held arrow keys into short movements of the motors.

use std::time::{Duration, Instant};

use protocol::Request;

/// How often a new movement is sent while the stick is away from the middle.
pub const TICK: Duration = Duration::from_millis(100);
// A bit more than the motors do in a tick, so that they do not pause at full tilt.
const FULL: f32 = 60.0;
const DEAD: f32 = 0.15;
// Longer than this and a key is being held, not tapped.
const HOLD: Duration = Duration::from_millis(350);

/// The movement for a position of the stick, each axis from -1 to 1 with up positive.
pub fn stick((x, y): (f32, f32)) -> Option<Request> {
    let steps = |value: f32| {
        let beyond = (value.abs().min(1.0) - DEAD).max(0.0) / (1.0 - DEAD);
        (beyond * FULL).copysign(value).round() as i16
    };
    let (pan, tilt) = (steps(x), steps(y));
    (pan != 0 || tilt != 0).then_some(Request::Move { pan, tilt })
}

/// Sends the stick at a steady pace and stops the motors when it is let go.
#[derive(Default)]
pub struct Driver {
    sent: Option<Instant>,
}

impl Driver {
    pub fn update(&mut self, position: (f32, f32), now: Instant) -> Option<Request> {
        match stick(position) {
            Some(request) => {
                if self.sent.is_some_and(|sent| now - sent < TICK) {
                    return None;
                }
                self.sent = Some(now);
                Some(request)
            }
            None => self.sent.take().map(|_| Request::Stop),
        }
    }
}

/// A tap of an arrow key moves one step; holding it moves like the stick.
#[derive(Default)]
pub struct Arrows {
    since: Option<Instant>,
}

impl Arrows {
    /// `direction` is what is down now. Returns the step to make, if it was just
    /// pressed, and the position to give the stick.
    pub fn update(
        &mut self,
        direction: (i16, i16),
        step: i16,
        now: Instant,
    ) -> (Option<Request>, (f32, f32)) {
        if direction == (0, 0) {
            self.since = None;
            return (None, (0.0, 0.0));
        }
        let Some(since) = self.since else {
            self.since = Some(now);
            let request = Request::Move {
                pan: direction.0 * step,
                tilt: direction.1 * (step / 2),
            };
            return (Some(request), (0.0, 0.0));
        };
        if now - since < HOLD {
            return (None, (0.0, 0.0));
        }
        (None, (f32::from(direction.0), f32::from(direction.1)))
    }
}
