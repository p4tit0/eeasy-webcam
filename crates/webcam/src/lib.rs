//! Request handling of the webcam, independent of the camera hardware.

use std::io::{self, Read, Write};

use uvc::{Control, Controls, Mode, Negotiation, Reply, Setup};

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
}

impl Session {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            negotiation: Negotiation::default(),
            controls: Controls::new(&[]),
            pending: None,
        }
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
        self.handle(&setup, Some(received)).1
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

/// A frame is sent whole or not at all.
pub fn fits(frame: usize, buffer: usize) -> bool {
    frame > 0 && frame <= buffer
}
