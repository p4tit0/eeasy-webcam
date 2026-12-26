//! FunctionFS descriptors and endpoint files.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use protocol::{INTERFACE_CLASS, INTERFACE_SUBCLASS};

const DESCRIPTORS_MAGIC_V2: u32 = 3;
const STRINGS_MAGIC: u32 = 2;
const HAS_FS: u32 = 1;
const HAS_HS: u32 = 2;
const HAS_MS_OS: u32 = 8;

const INTERFACE_GUID: &str = "{6F1C2B9A-3D4E-4A57-9C1F-2B8E7A5D0C31}";

/// Returns the control, host-to-device and device-to-host endpoints.
pub fn open(dir: &Path) -> io::Result<(File, File, File)> {
    let mut control = OpenOptions::new().read(true).write(true).open(dir.join("ep0"))?;
    control.write_all(&descriptors())?;
    control.write_all(&strings())?;
    let out = File::open(dir.join("ep1"))?;
    let input = OpenOptions::new().write(true).open(dir.join("ep2"))?;
    Ok((control, out, input))
}

fn interface(packet: u16) -> Vec<u8> {
    let mut bytes = vec![9, 4, 0, 0, 2, INTERFACE_CLASS, INTERFACE_SUBCLASS, 0, 1];
    for address in [0x01, 0x81] {
        bytes.extend([7, 5, address, 2]);
        bytes.extend(packet.to_le_bytes());
        bytes.push(0);
    }
    bytes
}

fn os_descriptor(index: u16, count: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0];
    bytes.extend((11 + body.len() as u32).to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(index.to_le_bytes());
    bytes.extend(count.to_le_bytes());
    bytes.extend(body);
    bytes
}

fn compatible_id() -> Vec<u8> {
    let mut body = vec![0, 0];
    body.extend(b"WINUSB\0\0");
    body.extend([0; 14]);
    os_descriptor(4, 1, &body)
}

fn interface_guid() -> Vec<u8> {
    let name = b"DeviceInterfaceGUID\0";
    let value = [INTERFACE_GUID.as_bytes(), b"\0"].concat();
    let mut body = Vec::new();
    body.extend((14 + name.len() as u32 + value.len() as u32).to_le_bytes());
    body.extend(1u32.to_le_bytes());
    body.extend((name.len() as u16).to_le_bytes());
    body.extend(name);
    body.extend((value.len() as u32).to_le_bytes());
    body.extend(value);
    os_descriptor(5, 1, &body)
}

fn descriptors() -> Vec<u8> {
    let body = [interface(64), interface(512), compatible_id(), interface_guid()].concat();
    let header = [
        DESCRIPTORS_MAGIC_V2,
        24 + body.len() as u32,
        HAS_FS | HAS_HS | HAS_MS_OS,
        3,
        3,
        2,
    ];
    let mut bytes: Vec<u8> = header.iter().flat_map(|word| word.to_le_bytes()).collect();
    bytes.extend(body);
    bytes
}

fn strings() -> Vec<u8> {
    let text = b"Webcam Control\0";
    let header = [STRINGS_MAGIC, 18 + text.len() as u32, 1, 1];
    let mut bytes: Vec<u8> = header.iter().flat_map(|word| word.to_le_bytes()).collect();
    bytes.extend(0x0409u16.to_le_bytes());
    bytes.extend(text);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_length_matches_header() {
        for bytes in [descriptors(), strings()] {
            let length = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
            assert_eq!(length as usize, bytes.len());
        }
    }
}
