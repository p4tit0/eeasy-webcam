//! The V4L2 side of the UVC gadget. Structure layouts are the 32-bit ARM ones.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;

const SUBSCRIBE_EVENT: u32 = 0x4020_565a;
const DEQUEUE_EVENT: u32 = 0x8080_5659;
const SEND_RESPONSE: u32 = 0x4040_5501;
const SET_FORMAT: u32 = 0xc0cc_5605;
const REQUEST_BUFFERS: u32 = 0xc014_5608;
const QUERY_BUFFER: u32 = 0xc044_5609;
const QUEUE_BUFFER: u32 = 0xc044_560f;
const DEQUEUE_BUFFER: u32 = 0xc044_5611;
const STREAM_ON: u32 = 0x4004_5612;
const STREAM_OFF: u32 = 0x4004_5613;

const VIDEO_OUTPUT: u32 = 2;
const MEMORY_MMAP: u32 = 1;
const FIELD_NONE: u32 = 1;
const MJPEG: u32 = u32::from_le_bytes(*b"MJPG");

const FIRST_EVENT: u32 = 0x0800_0000;
const BUFFERS: u32 = 4;

#[derive(Debug)]
pub enum Event {
    Connect,
    Disconnect,
    StreamOn,
    StreamOff,
    Setup([u8; 8]),
    Data(Vec<u8>),
}

struct Buffer {
    address: *mut u8,
    length: usize,
}

pub struct Ready {
    pub event: bool,
    pub buffer: bool,
    pub others: [bool; 2],
}

pub struct Gadget {
    file: File,
    buffers: Vec<Buffer>,
}

impl Gadget {
    pub fn open(path: &str) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)?;
        let gadget = Self {
            file,
            buffers: Vec::new(),
        };
        for offset in 0..6 {
            let mut subscription = [FIRST_EVENT + offset, 0, 0, 0, 0, 0, 0, 0u32];
            gadget.ioctl(SUBSCRIBE_EVENT, &mut subscription)?;
        }
        Ok(gadget)
    }

    fn ioctl<T>(&self, request: u32, argument: &mut T) -> io::Result<()> {
        // SAFETY: each request number is paired with a buffer of the size it encodes.
        let code = unsafe {
            libc::ioctl(
                self.file.as_raw_fd(),
                request as _,
                std::ptr::from_mut(argument),
            )
        };
        if code < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// Waits for a video event, a free buffer while streaming, or input on `others`,
    /// where a negative descriptor is ignored.
    pub fn wait(&self, others: [RawFd; 2], timeout_ms: i32) -> io::Result<Ready> {
        let buffer = if self.streaming() { libc::POLLOUT } else { 0 };
        let mut polls = [
            (self.file.as_raw_fd(), libc::POLLPRI | buffer),
            (others[0], libc::POLLIN),
            (others[1], libc::POLLIN),
        ]
        .map(|(fd, events)| libc::pollfd {
            fd,
            events,
            revents: 0,
        });
        // SAFETY: the array holds as many entries as stated.
        if unsafe { libc::poll(polls.as_mut_ptr(), polls.len() as _, timeout_ms) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Ready {
            event: polls[0].revents & libc::POLLPRI != 0,
            buffer: polls[0].revents & libc::POLLOUT != 0,
            others: [polls[1].revents != 0, polls[2].revents != 0],
        })
    }

    pub fn event(&self) -> io::Result<Option<Event>> {
        let mut raw = [0u64; 16];
        self.ioctl(DEQUEUE_EVENT, &mut raw)?;
        let bytes: Vec<u8> = raw.iter().flat_map(|word| word.to_ne_bytes()).collect();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default());
        let payload = &bytes[8..72];
        Ok(match word(0).wrapping_sub(FIRST_EVENT) {
            0 => Some(Event::Connect),
            1 => Some(Event::Disconnect),
            2 => Some(Event::StreamOn),
            3 => Some(Event::StreamOff),
            4 => payload[..8].try_into().ok().map(Event::Setup),
            5 => {
                let length = (word(8) as usize).min(60);
                Some(Event::Data(payload[4..4 + length].to_vec()))
            }
            _ => None,
        })
    }

    pub fn respond(&self, mut response: [u32; 16]) -> io::Result<()> {
        self.ioctl(SEND_RESPONSE, &mut response)
    }

    pub fn streaming(&self) -> bool {
        !self.buffers.is_empty()
    }

    /// Allocates the output queue and fills it, then starts sending.
    pub fn start(
        &mut self,
        width: u32,
        height: u32,
        size: u32,
        mut frame: impl FnMut() -> io::Result<Vec<u8>>,
    ) -> io::Result<()> {
        let mut format = [0u32; 51];
        format[..7].copy_from_slice(&[VIDEO_OUTPUT, width, height, MJPEG, FIELD_NONE, 0, size]);
        self.ioctl(SET_FORMAT, &mut format)?;

        let mut request = [BUFFERS, VIDEO_OUTPUT, MEMORY_MMAP, 0, 0];
        self.ioctl(REQUEST_BUFFERS, &mut request)?;
        for index in 0..request[0] {
            let mut buffer = Self::descriptor(index);
            self.ioctl(QUERY_BUFFER, &mut buffer)?;
            let (offset, length) = (buffer[13], buffer[14] as usize);
            // SAFETY: the offset and length come from the driver for this buffer.
            let address = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    length,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    self.file.as_raw_fd(),
                    offset as _,
                )
            };
            if address == libc::MAP_FAILED {
                return Err(io::Error::last_os_error());
            }
            self.buffers.push(Buffer {
                address: address.cast(),
                length,
            });
        }
        for index in 0..self.buffers.len() as u32 {
            self.fill(index, &mut frame)?;
        }
        let mut kind = VIDEO_OUTPUT;
        self.ioctl(STREAM_ON, &mut kind)
    }

    /// Refills one buffer the host has consumed.
    pub fn send(&mut self, mut frame: impl FnMut() -> io::Result<Vec<u8>>) -> io::Result<()> {
        let mut buffer = Self::descriptor(0);
        self.ioctl(DEQUEUE_BUFFER, &mut buffer)?;
        self.fill(buffer[0], &mut frame)
    }

    pub fn stop(&mut self) {
        if !self.streaming() {
            return;
        }
        let mut kind = VIDEO_OUTPUT;
        let _ = self.ioctl(STREAM_OFF, &mut kind);
        for buffer in self.buffers.drain(..) {
            // SAFETY: mapped in start and not used again.
            unsafe { libc::munmap(buffer.address.cast(), buffer.length) };
        }
        let mut request = [0, VIDEO_OUTPUT, MEMORY_MMAP, 0, 0];
        let _ = self.ioctl(REQUEST_BUFFERS, &mut request);
    }

    fn descriptor(index: u32) -> [u32; 17] {
        let mut buffer = [0; 17];
        buffer[0] = index;
        buffer[1] = VIDEO_OUTPUT;
        buffer[12] = MEMORY_MMAP;
        buffer
    }

    fn fill(
        &mut self,
        index: u32,
        frame: &mut impl FnMut() -> io::Result<Vec<u8>>,
    ) -> io::Result<()> {
        let target = self
            .buffers
            .get(index as usize)
            .ok_or_else(|| io::Error::other("unknown buffer"))?;
        let mut data = frame()?;
        while !webcam::fits(data.len(), target.length) {
            eprintln!("dropped a frame of {} bytes", data.len());
            data = frame()?;
        }
        // SAFETY: the data fits in the mapping, checked above.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), target.address, data.len()) };
        let mut buffer = Self::descriptor(index);
        buffer[2] = data.len() as u32;
        self.ioctl(QUEUE_BUFFER, &mut buffer)
    }
}
