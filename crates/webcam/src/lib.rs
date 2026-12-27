//! Request handling of the webcam, independent of the camera hardware.

use std::io::{self, Read, Write};

use uvc::{Control, Controls, Mode, Negotiation, Range, Reply, Setup};

mod image;

pub use image::Image;

const fn range(min: i16, max: i16, default: i16) -> Range {
    Range { min, max, default }
}

/// Values are the sensor's own scales. Backlight compensation is advertised by
/// the kernel but blackens the image, so it only accepts "off".
const CONTROLS: [(Control, Range); 9] = [
    (Control::BacklightCompensation, range(0, 0, 0)),
    (Control::Brightness, range(-64, 64, 0)),
    (Control::Contrast, range(0, 255, 128)),
    (Control::PowerLine, range(0, 2, 1)),
    (Control::Hue, range(-90, 90, 0)),
    (Control::Saturation, range(0, 255, 128)),
    (Control::Sharpness, range(0, 8, 4)),
    (Control::WhiteBalance, range(2800, 6500, 4600)),
    (Control::WhiteBalanceAuto, range(0, 1, 1)),
];

const CLASS_REQUEST: u8 = 0x20;
const REQUEST_TYPE_MASK: u8 = 0x60;
const STREAMING_INTERFACE: u8 = 1;
// Any negative length stalls; the kernel's gadget examples use this one.
const STALL: i32 = -51;
const RESPONSE_DATA: usize = 60;

pub struct Session {
    negotiation: Negotiation,
    controls: Controls,
    pending: Option<Setup>,
    settings: Vec<(Control, i16)>,
}

impl Session {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            negotiation: Negotiation::default(),
            controls: Controls::new(&CONTROLS),
            pending: None,
            settings: Vec::new(),
        }
    }

    /// Controls the host has changed, to apply to every new pipeline.
    pub fn settings(&self) -> &[(Control, i16)] {
        &self.settings
    }

    pub fn mode(&self) -> Mode {
        self.negotiation.committed()
    }

    pub fn setup(&mut self, bytes: &[u8; 8]) -> Reply {
        let setup = Setup::parse(bytes);
        self.pending = None;
        if setup.request_type & REQUEST_TYPE_MASK != CLASS_REQUEST {
            return Reply::Stall;
        }
        let reply = self.handle(&setup, None).0;
        if matches!(reply, Reply::Accept(_)) {
            self.pending = Some(setup);
        }
        reply
    }

    /// The data stage of the last accepted request.
    pub fn data(&mut self, received: &[u8]) -> Option<(Control, i16)> {
        let setup = self.pending.take()?;
        let changed = self.handle(&setup, Some(received)).1;
        if let Some((control, value)) = changed {
            self.settings.retain(|&(other, _)| other != control);
            self.settings.push((control, value));
        }
        changed
    }

    fn handle(
        &mut self,
        setup: &Setup,
        received: Option<&[u8]>,
    ) -> (Reply, Option<(Control, i16)>) {
        if setup.index.to_le_bytes()[0] == STREAMING_INTERFACE {
            (self.negotiation.handle(setup, received), None)
        } else {
            self.controls.handle(setup, received)
        }
    }
}

/// `struct uvc_request_data` as words: the length followed by the bytes.
pub fn response(reply: &Reply) -> [u32; 1 + RESPONSE_DATA / 4] {
    let mut words = [0; 1 + RESPONSE_DATA / 4];
    match reply {
        Reply::Data(data) => {
            let data = &data[..data.len().min(RESPONSE_DATA)];
            words[0] = data.len() as u32;
            for (word, part) in words[1..].iter_mut().zip(data.chunks(4)) {
                let mut bytes = [0; 4];
                bytes[..part.len()].copy_from_slice(part);
                *word = u32::from_le_bytes(bytes);
            }
        }
        Reply::Accept(length) => words[0] = u32::from(*length),
        Reply::Stall => words[0] = STALL as u32,
    }
    words
}

const MAX_FRAME: u32 = 8 << 20;

pub fn write_frame(output: &mut impl Write, frame: &[u8]) -> io::Result<()> {
    output.write_all(&(frame.len() as u32).to_le_bytes())?;
    output.write_all(frame)
}

pub fn read_frame(input: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length);
    if length > MAX_FRAME {
        return Err(io::Error::other("frame length out of range"));
    }
    let mut frame = vec![0; length as usize];
    input.read_exact(&mut frame)?;
    Ok(frame)
}

/// A "selector value" line, as sent to the capture process.
pub fn parse_setting(line: &str) -> Option<(Control, i16)> {
    let (selector, value) = line.split_once(' ')?;
    let selector: u8 = selector.parse().ok()?;
    let control = CONTROLS
        .iter()
        .map(|&(control, _)| control)
        .find(|&control| control as u8 == selector)?;
    Some((control, value.parse().ok()?))
}

/// A frame is sent whole or not at all.
pub fn fits(frame: usize, buffer: usize) -> bool {
    frame > 0 && frame <= buffer
}
