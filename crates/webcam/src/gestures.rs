//! Turns the detector's hand readings, about five a second, into actions.

use std::collections::VecDeque;

use protocol::{action, GESTURES};

use crate::Action;

// The detector misses a held gesture in up to half of its readings.
const WINDOW: usize = 10;
const NEEDED: usize = 4;

#[derive(Default)]
pub struct Gestures {
    recent: VecDeque<u32>,
    /// Set after acting, until no gesture has been read for a whole window.
    done: bool,
}

impl Gestures {
    /// The position in `GESTURES` of a gesture that has just been made.
    pub fn seen(&mut self, code: u32) -> Option<usize> {
        if self.recent.len() == WINDOW {
            self.recent.pop_front();
        }
        self.recent.push_back(code);
        if self.done {
            self.done = self.recent.len() < WINDOW || self.recent.iter().any(|&code| code != 0);
            return None;
        }
        let gesture = GESTURES.iter().position(|&known| known == code)?;
        if self.recent.iter().filter(|&&seen| seen == code).count() < NEEDED {
            return None;
        }
        self.done = true;
        self.recent.clear();
        Some(gesture)
    }
}

/// What a gesture set to `chosen` does.
pub fn gesture_action(chosen: u8) -> Option<Action> {
    Some(match chosen {
        action::TRACKING => Action::ToggleTracking,
        action::PRIVACY => Action::Privacy,
        action::CENTRE => Action::Centre,
        action::FIRST_POSITION => Action::Recall(0),
        action::SECOND_POSITION => Action::Recall(1),
        action::ZOOM_IN => Action::Zoom(50),
        action::ZOOM_OUT => Action::Zoom(-50),
        action::CAPTIONS => Action::Text,
        _ => return None,
    })
}
