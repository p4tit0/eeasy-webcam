use std::io;

use installer::{install, Disk, Outcome};

const SIZE: usize = 1 << 20;
const LENGTH: usize = 300 * 1024;

fn original() -> Vec<u8> {
    (0..SIZE).map(|index| (index % 251) as u8).collect()
}

fn image() -> Vec<u8> {
    vec![0xaa; LENGTH]
}

#[derive(Default)]
struct Faults {
    unreadable: bool,
    failed_writes: usize,
    corrupt_image: bool,
    corrupt_everything: bool,
}

struct Memory {
    data: Vec<u8>,
    faults: Faults,
    writes: usize,
}

impl Memory {
    fn new(faults: Faults) -> Self {
        Self {
            data: original(),
            faults,
            writes: 0,
        }
    }
}

impl Disk for Memory {
    fn read(&mut self, offset: u64, buffer: &mut [u8]) -> io::Result<()> {
        if self.faults.unreadable {
            return Err(io::Error::other("read"));
        }
        let start = offset as usize;
        let source = self
            .data
            .get(start..start + buffer.len())
            .ok_or_else(|| io::Error::other("out of range"))?;
        buffer.copy_from_slice(source);
        Ok(())
    }

    fn write(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        self.writes += 1;
        if self.faults.failed_writes > 0 {
            self.faults.failed_writes -= 1;
            return Err(io::Error::other("write"));
        }
        let start = offset as usize;
        self.data[start..start + data.len()].copy_from_slice(data);
        let bad = self.faults.corrupt_everything
            || (self.faults.corrupt_image && data.first() == Some(&0xaa));
        if bad {
            self.data[start] ^= 0xff;
        }
        Ok(())
    }

    fn settle(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn writes_the_image_and_leaves_the_rest_alone() {
    let mut disk = Memory::new(Faults::default());
    assert_eq!(install(&mut disk, &image(), 3).unwrap(), Outcome::Installed);
    assert_eq!(disk.data[..LENGTH], image()[..]);
    assert_eq!(disk.data[LENGTH..], original()[LENGTH..]);
}

#[test]
fn retries_a_write_that_fails_once() {
    let mut disk = Memory::new(Faults {
        failed_writes: 1,
        ..Faults::default()
    });
    assert_eq!(install(&mut disk, &image(), 3).unwrap(), Outcome::Installed);
    assert_eq!(disk.data[..LENGTH], image()[..]);
}

#[test]
fn restores_the_original_when_the_image_never_verifies() {
    let mut disk = Memory::new(Faults {
        corrupt_image: true,
        ..Faults::default()
    });
    assert_eq!(install(&mut disk, &image(), 3).unwrap(), Outcome::Restored);
    assert_eq!(disk.data, original());
}

#[test]
fn reports_damage_when_the_original_cannot_be_restored() {
    let mut disk = Memory::new(Faults {
        corrupt_everything: true,
        ..Faults::default()
    });
    assert_eq!(install(&mut disk, &image(), 3).unwrap(), Outcome::Damaged);
}

#[test]
fn does_not_write_when_the_original_cannot_be_read() {
    let mut disk = Memory::new(Faults {
        unreadable: true,
        ..Faults::default()
    });
    assert!(install(&mut disk, &image(), 3).is_err());
    assert_eq!(disk.writes, 0);
}

#[test]
fn does_not_write_an_image_larger_than_the_disk() {
    let mut disk = Memory::new(Faults::default());
    assert!(install(&mut disk, &vec![0; SIZE + 1], 3).is_err());
    assert_eq!(disk.writes, 0);
}
