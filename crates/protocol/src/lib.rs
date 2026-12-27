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
        };
        assert!(encode(&Request::Set(full.clone())).unwrap().len() <= MAX_MESSAGE);
        assert!(encode(&Response::Settings(full)).unwrap().len() <= MAX_MESSAGE);
    }
}
