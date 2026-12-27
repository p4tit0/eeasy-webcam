//! Messages between the camera and the PC, sent as vendor control transfers.

use serde::{de::DeserializeOwned, Deserialize, Serialize};

pub const VENDOR_ID: u16 = 0x1d6b;
pub const PRODUCT_ID: u16 = 0x0102;
pub const INTERFACE_CLASS: u8 = 0xff;
pub const INTERFACE_SUBCLASS: u8 = 0x42;
/// Vendor request that carries a `Request`.
pub const SEND: u8 = 1;
/// Vendor request that reads the `Response` to the last `Request`.
pub const RECEIVE: u8 = 2;
pub const MAX_MESSAGE: usize = 1024;

/// Lowest and highest value of each numeric setting, on the sensor's own scales.
pub mod range {
    pub const BRIGHTNESS: (i16, i16) = (-64, 64);
    pub const CONTRAST: (i16, i16) = (0, 255);
    pub const SATURATION: (i16, i16) = (0, 255);
    pub const HUE: (i16, i16) = (-90, 90);
    pub const SHARPNESS: (i16, i16) = (0, 8);
    pub const POWER_LINE: (i16, i16) = (0, 2);
    pub const WHITE_BALANCE: (i16, i16) = (2800, 6500);
    /// Motor steps of one tap of an arrow to the side; up and down take half.
    pub const STEP: (i16, i16) = (10, 1000);
    /// Percent of the full view.
    pub const ZOOM: (i16, i16) = (100, 400);
}

pub const DEFAULT_STEP: i16 = 200;

/// Characters of the text drawn on the video.
pub const MAX_TEXT: usize = 64;

/// The number of positions the camera can save.
pub const PRESETS: u8 = 2;

/// `None` means unchanged when writing. Values are those of the UVC controls.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub brightness: Option<i16>,
    pub contrast: Option<i16>,
    pub saturation: Option<i16>,
    pub hue: Option<i16>,
    pub sharpness: Option<i16>,
    pub power_line: Option<i16>,
    pub white_balance: Option<i16>,
    pub white_balance_auto: Option<i16>,
    pub mirror: Option<bool>,
    pub flip: Option<bool>,
    /// 0 off, 1 person, 2 face.
    pub tracking: Option<i16>,
    /// The picture is replaced by plain grey.
    pub privacy: Option<bool>,
    /// Hand gestures control the camera while video is being captured.
    pub gestures: Option<bool>,
    pub zoom: Option<i16>,
    pub text: Option<String>,
    pub show_text: Option<bool>,
    pub show_clock: Option<bool>,
    pub step: Option<i16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Info,
    Get,
    Set(Settings),
    Restore,
    /// Steps relative to where the camera is, positive to the right and up.
    Move {
        pan: i16,
        tilt: i16,
    },
    Stop,
    /// Faces the front, level.
    Centre,
    /// Goes to a saved position, counted from 0.
    Recall(u8),
    Save(u8),
    /// Seconds since 1970 of the local time; the camera has no clock of its own.
    Clock(i64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    Info { version: String },
    Settings(Settings),
    Done,
    Error(String),
}

pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(message)
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, serde_json::Error> {
    serde_json::from_slice(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_request() {
        let request = Request::Set(Settings {
            mirror: Some(true),
            ..Settings::default()
        });
        let bytes = encode(&request).unwrap();
        assert_eq!(decode::<Request>(&bytes).unwrap(), request);
    }

    #[test]
    fn largest_messages_fit_a_control_transfer() {
        let full = Settings {
            brightness: Some(i16::MIN),
            contrast: Some(i16::MIN),
            saturation: Some(i16::MIN),
            hue: Some(i16::MIN),
            sharpness: Some(i16::MIN),
            power_line: Some(i16::MIN),
            white_balance: Some(i16::MIN),
            white_balance_auto: Some(i16::MIN),
            mirror: Some(false),
            flip: Some(false),
            tracking: Some(i16::MIN),
            privacy: Some(false),
            gestures: Some(false),
            zoom: Some(i16::MIN),
            // Each takes six bytes once escaped.
            text: Some("\u{1}".repeat(MAX_TEXT)),
            show_text: Some(false),
            show_clock: Some(false),
            step: Some(i16::MIN),
        };
        assert!(encode(&Request::Set(full.clone())).unwrap().len() <= MAX_MESSAGE);
        assert!(encode(&Response::Settings(full)).unwrap().len() <= MAX_MESSAGE);
    }
}
