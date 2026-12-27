//! Class requests of a USB Video Class 1.1 camera.

mod controls;
mod negotiation;

pub use controls::{Control, Controls, Range};
pub use negotiation::{Mode, Negotiation, MAX_PAYLOAD, MODES};

const SET_CUR: u8 = 0x01;
const GET_CUR: u8 = 0x81;
const GET_MIN: u8 = 0x82;
const GET_MAX: u8 = 0x83;
const GET_RES: u8 = 0x84;
const GET_LEN: u8 = 0x85;
const GET_INFO: u8 = 0x86;
const GET_DEF: u8 = 0x87;
const SUPPORTS_GET_AND_SET: u8 = 0x03;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setup {
    pub request_type: u8,
    pub request: u8,
    pub value: u16,
    pub index: u16,
    pub length: u16,
}

impl Setup {
    pub fn parse(bytes: &[u8; 8]) -> Self {
        let word = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        Self {
            request_type: bytes[0],
            request: bytes[1],
            value: word(2),
            index: word(4),
            length: word(6),
        }
    }

    fn selector(&self) -> u8 {
        (self.value >> 8) as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Data(Vec<u8>),
    /// Receive this many bytes, then handle the same request again with them.
    Accept(u16),
    Stall,
}

/// The host may ask for less than the value holds.
fn data(setup: &Setup, mut bytes: Vec<u8>) -> Reply {
    bytes.truncate(usize::from(setup.length));
    Reply::Data(bytes)
}
