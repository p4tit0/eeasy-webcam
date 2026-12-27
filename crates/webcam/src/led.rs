//! The camera's one light: blue with GPIO 19 driven low, red otherwise.

use std::fs;

const GPIO: &str = "/sys/class/gpio";
const PIN: &str = "19";

#[derive(Default)]
pub struct Led {
    blue: Option<bool>,
}

impl Led {
    pub fn show(&mut self, blue: bool) {
        if self.blue == Some(blue) {
            return;
        }
        // Fails when the pin is already exported.
        let _ = fs::write(format!("{GPIO}/export"), PIN);
        let level = if blue { "low" } else { "high" };
        if let Err(error) = fs::write(format!("{GPIO}/gpio{PIN}/direction"), level) {
            println!("led: {error}");
        }
        self.blue = Some(blue);
    }
}
