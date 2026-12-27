//! Descriptors of the control interface: vendor class, control endpoint only.

use protocol::{INTERFACE_CLASS, INTERFACE_SUBCLASS};

const DESCRIPTORS_MAGIC: u32 = 3;
const STRINGS_MAGIC: u32 = 2;
const HAS_FS: u32 = 1;
const HAS_HS: u32 = 2;
const HAS_MS_OS: u32 = 8;

/// Lets Windows applications find the interface.
const INTERFACE_GUID: &str = "{6F1C2B9A-3D4E-4A57-9C1F-2B8E7A5D0C31}";

const INTERFACE: [u8; 9] = [9, 4, 0, 0, 0, INTERFACE_CLASS, INTERFACE_SUBCLASS, 0, 1];

fn os_descriptor(index: u16, count: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0];
    bytes.extend((11 + body.len() as u32).to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(index.to_le_bytes());
    bytes.extend(count.to_le_bytes());
    bytes.extend(body);
    bytes
}

/// Makes Windows load WinUSB without an installer.
fn compatible_id() -> Vec<u8> {
    let mut body = vec![0, 1];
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

pub fn descriptors() -> Vec<u8> {
    let body = [
        INTERFACE.to_vec(),
        INTERFACE.to_vec(),
        compatible_id(),
        interface_guid(),
    ]
    .concat();
    let header = [
        DESCRIPTORS_MAGIC,
        24 + body.len() as u32,
        HAS_FS | HAS_HS | HAS_MS_OS,
        1,
        1,
        2,
    ];
    let mut bytes: Vec<u8> = header.iter().flat_map(|word| word.to_le_bytes()).collect();
    bytes.extend(body);
    bytes
}

pub fn strings() -> Vec<u8> {
    let text = b"Webcam Control\0";
    let header = [STRINGS_MAGIC, 18 + text.len() as u32, 1, 1];
    let mut bytes: Vec<u8> = header.iter().flat_map(|word| word.to_le_bytes()).collect();
    bytes.extend(0x0409u16.to_le_bytes());
    bytes.extend(text);
    bytes
}
