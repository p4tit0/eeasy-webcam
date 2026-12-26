use serde::{de::DeserializeOwned, Deserialize, Serialize};

pub const VENDOR_ID: u16 = 0x1d6b;
pub const PRODUCT_ID: u16 = 0x0102;
pub const INTERFACE_CLASS: u8 = 0xff;
pub const INTERFACE_SUBCLASS: u8 = 0x42;
pub const MAX_PAYLOAD: usize = 4096;
pub const MAX_FRAME: usize = MAX_PAYLOAD + 4;

/// `None` means unavailable when reading and unchanged when writing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub gestures: Option<bool>,
    pub gesture_zoom: Option<bool>,
    pub tracking: Option<bool>,
    pub human_detection: Option<bool>,
    pub head_detection: Option<bool>,
    pub leds: Option<bool>,
    pub mirror: Option<bool>,
    pub flip: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Info,
    Get,
    Set(Settings),
    Restore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    Info { version: String },
    Settings(Settings),
    Error(String),
}

#[derive(Debug)]
pub enum FrameError {
    Truncated,
    TooLarge,
    Invalid(serde_json::Error),
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => f.write_str("truncated frame"),
            Self::TooLarge => f.write_str("frame too large"),
            Self::Invalid(error) => write!(f, "invalid frame: {error}"),
        }
    }
}

impl std::error::Error for FrameError {}

pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, FrameError> {
    let payload = serde_json::to_vec(message).map_err(FrameError::Invalid)?;
    if payload.len() > MAX_PAYLOAD {
        return Err(FrameError::TooLarge);
    }
    let mut frame = (payload.len() as u32).to_le_bytes().to_vec();
    frame.extend(payload);
    // A transfer that fills whole packets would not be seen as finished.
    if frame.len() % 64 == 0 {
        frame.push(b' ');
    }
    Ok(frame)
}

pub fn decode<T: DeserializeOwned>(frame: &[u8]) -> Result<T, FrameError> {
    let (header, body) = frame.split_first_chunk::<4>().ok_or(FrameError::Truncated)?;
    let length = u32::from_le_bytes(*header) as usize;
    if length > MAX_PAYLOAD {
        return Err(FrameError::TooLarge);
    }
    let payload = body.get(..length).ok_or(FrameError::Truncated)?;
    serde_json::from_slice(payload).map_err(FrameError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_request() {
        let request = Request::Set(Settings { gestures: Some(false), ..Settings::default() });
        let frame = encode(&request).unwrap();
        assert_eq!(decode::<Request>(&frame).unwrap(), request);
    }

    #[test]
    fn rejects_truncated_frame() {
        let frame = encode(&Request::Get).unwrap();
        assert!(decode::<Request>(&frame[..frame.len() - 1]).is_err());
        assert!(decode::<Request>(&frame[..2]).is_err());
    }

    #[test]
    fn never_fills_whole_packets() {
        for length in 0..300 {
            let frame = encode(&Response::Error("x".repeat(length))).unwrap();
            assert_ne!(frame.len() % 64, 0);
            assert!(decode::<Response>(&frame).is_ok());
        }
    }

    #[test]
    fn rejects_length_above_limit() {
        let mut frame = u32::MAX.to_le_bytes().to_vec();
        frame.extend_from_slice(b"{}");
        assert!(matches!(decode::<Request>(&frame), Err(FrameError::TooLarge)));
    }
}
