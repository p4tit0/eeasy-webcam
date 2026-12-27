//! Turns the detector's hand readings, about five a second, into actions.

use std::collections::VecDeque;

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
    pub fn seen(&mut self, code: u32) -> Option<Action> {
        if self.recent.len() == WINDOW {
            self.recent.pop_front();
        }
        self.recent.push_back(code);
        if self.done {
            self.done = self.recent.len() < WINDOW || self.recent.iter().any(|&code| code != 0);
            return None;
        }
        // "OK" sign and thumbs up. A fist (2) is left out: it often reads as thumbs up.
        let action = match code {
            1 => Action::ToggleTracking,
            3 => Action::Privacy,
            _ => return None,
        };
        if self.recent.iter().filter(|&&seen| seen == code).count() < NEEDED {
            return None;
        }
        self.done = true;
        self.recent.clear();
        Some(action)
    }
}
