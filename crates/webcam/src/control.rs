//! Serves the control interface on the FunctionFS control endpoint.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::path::Path;

use protocol::{CHUNK, DATA, MAX_MESSAGE, RECEIVE, SEND};
use webcam::{functionfs, Command, Session};

const EVENT_SIZE: usize = 12;
const EVENT_SETUP: u8 = 4;
const VENDOR_OUT: u8 = 0x41;
const VENDOR_IN: u8 = 0xc1;

pub struct ControlInterface {
    endpoint: File,
    response: Vec<u8>,
}

impl ControlInterface {
    /// The gadget can only be bound after this.
    pub fn open(directory: &Path) -> io::Result<Self> {
        let mut endpoint = OpenOptions::new()
            .read(true)
            .write(true)
            .open(directory.join("ep0"))?;
        endpoint.write_all(&functionfs::descriptors())?;
        endpoint.write_all(&functionfs::strings())?;
        Ok(Self {
            endpoint,
            response: Vec::new(),
        })
    }

    pub fn descriptor(&self) -> RawFd {
        self.endpoint.as_raw_fd()
    }

    /// Handles one event and returns what to apply to the pipeline.
    pub fn serve(&mut self, session: &mut Session) -> io::Result<Vec<Command>> {
        let mut event = [0; EVENT_SIZE];
        if self.endpoint.read(&mut event)? != EVENT_SIZE || event[8] != EVENT_SETUP {
            return Ok(Vec::new());
        }
        let (request_type, request) = (event[0], event[1]);
        let value = u16::from_le_bytes([event[2], event[3]]);
        let length = usize::from(u16::from_le_bytes([event[6], event[7]]));
        match (request_type, request) {
            (VENDOR_OUT, SEND) if (1..=MAX_MESSAGE).contains(&length) => {
                let mut data = vec![0; length];
                let received = self.endpoint.read(&mut data)?;
                let (response, commands) = session.request(&data[..received]);
                self.response = response;
                return Ok(commands);
            }
            (VENDOR_OUT, DATA) if (1..=CHUNK).contains(&length) => {
                let mut data = vec![0; length];
                let received = self.endpoint.read(&mut data)?;
                session.library.receive(value.into(), &data[..received]);
            }
            (VENDOR_IN, RECEIVE) => {
                let count = self.response.len().min(length);
                // The host may give up before reading.
                let _ = self.endpoint.write(&self.response[..count]);
            }
            // A transfer against the request's direction stalls it, and reports an error.
            _ if request_type & 0x80 != 0 => {
                let _ = self.endpoint.read(&mut []);
            }
            _ => {
                let _ = self.endpoint.write(&[]);
            }
        }
        Ok(Vec::new())
    }
}
