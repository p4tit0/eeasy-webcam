//! Talks to the camera over its vendor interface.

use std::time::Duration;

use nusb::transfer::{ControlIn, ControlOut, ControlType, Recipient};
use nusb::{Interface, MaybeFuture};
use protocol::{
    Request, Response, Settings, CHUNK, DATA, INTERFACE_CLASS, INTERFACE_SUBCLASS, MAX_MESSAGE,
    PRODUCT_ID, RECEIVE, SEND, VENDOR_ID,
};

const TIMEOUT: Duration = Duration::from_secs(5);

const TRACKING: [&str; 3] = ["off", "person", "face"];

pub const NAMES: [&str; 18] = [
    "brightness",
    "contrast",
    "saturation",
    "hue",
    "sharpness",
    "power-line",
    "white-balance",
    "white-balance-auto",
    "mirror",
    "flip",
    "tracking",
    "privacy",
    "gestures",
    "zoom",
    "text",
    "show-text",
    "show-clock",
    "step",
];

pub type Error = Box<dyn std::error::Error + Send + Sync>;

pub struct Camera {
    interface: Interface,
}

impl Camera {
    pub fn open() -> Result<Self, Error> {
        let info = nusb::list_devices()
            .wait()?
            .find(|device| device.vendor_id() == VENDOR_ID && device.product_id() == PRODUCT_ID)
            .ok_or("camera not found")?;
        let number = info
            .interfaces()
            .find(|interface| {
                interface.class() == INTERFACE_CLASS && interface.subclass() == INTERFACE_SUBCLASS
            })
            .ok_or("this camera has no control interface, update its program")?
            .interface_number();
        let device = info.open().wait().map_err(|error| {
            format!("cannot open the camera: {error} (on Linux, install the udev rule)")
        })?;
        let camera = Self {
            interface: device.claim_interface(number).wait()?,
        };
        // The camera has no clock; an older program just answers with an error.
        camera.request(&Request::Clock(local_time()))?;
        Ok(camera)
    }

    /// Sends the bytes of a picture; a `Request::StorePicture` then keeps them.
    pub fn upload(&self, data: &[u8]) -> Result<(), Error> {
        let index = u16::from(self.interface.interface_number());
        for (part, chunk) in data.chunks(CHUNK).enumerate() {
            self.interface
                .control_out(
                    ControlOut {
                        control_type: ControlType::Vendor,
                        recipient: Recipient::Interface,
                        request: DATA,
                        value: part as u16,
                        index,
                        data: chunk,
                    },
                    TIMEOUT,
                )
                .wait()?;
        }
        Ok(())
    }

    pub fn request(&self, request: &Request) -> Result<Response, Error> {
        let index = u16::from(self.interface.interface_number());
        self.interface
            .control_out(
                ControlOut {
                    control_type: ControlType::Vendor,
                    recipient: Recipient::Interface,
                    request: SEND,
                    value: 0,
                    index,
                    data: &protocol::encode(request)?,
                },
                TIMEOUT,
            )
            .wait()?;
        let response = self
            .interface
            .control_in(
                ControlIn {
                    control_type: ControlType::Vendor,
                    recipient: Recipient::Interface,
                    request: RECEIVE,
                    value: 0,
                    index,
                    length: MAX_MESSAGE as u16,
                },
                TIMEOUT,
            )
            .wait()?;
        Ok(protocol::decode(&response)?)
    }
}

/// Seconds since 1970 as the local clock reads them.
fn local_time() -> i64 {
    chrono::Local::now().naive_local().and_utc().timestamp()
}

fn number<'a>(settings: &'a mut Settings, name: &str) -> Option<&'a mut Option<i16>> {
    Some(match name {
        "brightness" => &mut settings.brightness,
        "contrast" => &mut settings.contrast,
        "saturation" => &mut settings.saturation,
        "hue" => &mut settings.hue,
        "sharpness" => &mut settings.sharpness,
        "power-line" => &mut settings.power_line,
        "white-balance" => &mut settings.white_balance,
        "white-balance-auto" => &mut settings.white_balance_auto,
        "zoom" => &mut settings.zoom,
        "step" => &mut settings.step,
        _ => return None,
    })
}

fn switch<'a>(settings: &'a mut Settings, name: &str) -> Option<&'a mut Option<bool>> {
    match name {
        "mirror" => Some(&mut settings.mirror),
        "flip" => Some(&mut settings.flip),
        "privacy" => Some(&mut settings.privacy),
        "show-text" => Some(&mut settings.show_text),
        "show-clock" => Some(&mut settings.show_clock),
        "gestures" => Some(&mut settings.gestures),
        _ => None,
    }
}

/// Builds the settings to write from `name=value` words.
pub fn parse(words: &[String]) -> Result<Settings, String> {
    let mut settings = Settings::default();
    for word in words {
        let (name, value) = word
            .split_once('=')
            .ok_or_else(|| format!("expected name=value, got {word}"))?;
        let invalid = || format!("invalid value for {name}: {value}");
        let on_off = match value {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        if name == "text" {
            settings.text = Some(value.to_string());
        } else if name == "tracking" {
            let mode = TRACKING.iter().position(|&mode| mode == value);
            settings.tracking = Some(mode.ok_or_else(invalid)? as i16);
        } else if let Some(field) = switch(&mut settings, name) {
            *field = Some(on_off.ok_or_else(invalid)?);
        } else if let Some(field) = number(&mut settings, name) {
            *field = Some(match on_off {
                Some(on) => i16::from(on),
                None => value.parse().map_err(|_| invalid())?,
            });
        } else {
            return Err(format!("unknown setting: {name}"));
        }
    }
    Ok(settings)
}

/// One `name=value` line per setting that has a value.
pub fn describe(settings: &Settings) -> String {
    let mut settings = settings.clone();
    NAMES
        .iter()
        .filter_map(|&name| {
            let value = if name == "text" {
                settings.text.clone()?
            } else if name == "tracking" {
                let mode = usize::try_from(settings.tracking?).ok()?;
                (*TRACKING.get(mode)?).to_string()
            } else if let Some(field) = switch(&mut settings, name) {
                if (*field)? { "on" } else { "off" }.to_string()
            } else {
                (*number(&mut settings, name)?)?.to_string()
            };
            Some(format!("{name}={value}\n"))
        })
        .collect()
}
