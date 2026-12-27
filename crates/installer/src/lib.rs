use std::io;

const CHUNK: usize = 256 * 1024;

pub trait Disk {
    fn read(&mut self, offset: u64, buffer: &mut [u8]) -> io::Result<()>;
    fn write(&mut self, offset: u64, data: &[u8]) -> io::Result<()>;
    /// Persists written data and drops caches, so the next read hits the device.
    fn settle(&mut self) -> io::Result<()>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Installed,
    Restored,
    Damaged,
}

/// Returns an error only when nothing has been written.
pub fn install(disk: &mut dyn Disk, image: &[u8], attempts: usize) -> io::Result<Outcome> {
    let mut original = vec![0; image.len()];
    disk.read(0, &mut original)?;
    Ok(if write_verified(disk, image, attempts) {
        Outcome::Installed
    } else if write_verified(disk, &original, attempts * 3) {
        Outcome::Restored
    } else {
        Outcome::Damaged
    })
}

fn write_verified(disk: &mut dyn Disk, data: &[u8], attempts: usize) -> bool {
    let mut readback = vec![0; CHUNK];
    let mut pending: Vec<usize> = (0..data.len()).step_by(CHUNK).collect();
    for _ in 0..attempts {
        for &start in &pending {
            let _ = disk.write(start as u64, chunk(data, start));
        }
        // A full second pass so the comparison never reads what is still cached.
        if disk.settle().is_err() {
            continue;
        }
        pending = (0..data.len())
            .step_by(CHUNK)
            .filter(|&start| {
                let expected = chunk(data, start);
                let actual = &mut readback[..expected.len()];
                disk.read(start as u64, actual).is_err() || actual != expected
            })
            .collect();
        if pending.is_empty() {
            return true;
        }
    }
    false
}

fn chunk(data: &[u8], start: usize) -> &[u8] {
    &data[start..data.len().min(start + CHUNK)]
}
