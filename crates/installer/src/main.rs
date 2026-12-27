use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::process::ExitCode;
use std::time::Duration;

use installer::{install, Disk, Outcome};
use sha2::{Digest, Sha256};

const USAGE: &str = "usage: installer TARGET SOURCE LENGTH TARGET_SHA256 SOURCE_SHA256";
const LOG: &str = "/data/custom/install.log";
const SECTOR: usize = 2048;
const BLOCK: usize = 256 * 1024;
const ALIGN: usize = 4096;
const BLKFLSBUF: u32 = 0x1261;

/// Direct I/O, so that reading back never returns what is only cached in RAM.
struct Device {
    file: File,
    bounce: Vec<u8>,
}

impl Device {
    fn open(path: &str) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_DIRECT)
            .open(path)?;
        Ok(Self {
            file,
            bounce: vec![0; BLOCK + ALIGN],
        })
    }

    fn aligned(&self) -> usize {
        self.bounce.as_ptr().align_offset(ALIGN)
    }

    fn size(&mut self) -> io::Result<u64> {
        self.file.seek(SeekFrom::End(0))
    }
}

impl Disk for Device {
    fn read(&mut self, offset: u64, buffer: &mut [u8]) -> io::Result<()> {
        let start = self.aligned();
        for (index, part) in buffer.chunks_mut(BLOCK).enumerate() {
            let bounce = &mut self.bounce[start..start + part.len()];
            self.file
                .read_exact_at(bounce, offset + (index * BLOCK) as u64)?;
            part.copy_from_slice(bounce);
        }
        Ok(())
    }

    fn write(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        let start = self.aligned();
        for (index, part) in data.chunks(BLOCK).enumerate() {
            let bounce = &mut self.bounce[start..start + part.len()];
            bounce.copy_from_slice(part);
            self.file
                .write_all_at(bounce, offset + (index * BLOCK) as u64)?;
        }
        Ok(())
    }

    fn settle(&mut self) -> io::Result<()> {
        self.file.sync_all()?;
        // Only block devices know this request.
        unsafe { libc::ioctl(self.file.as_raw_fd(), BLKFLSBUF as _, 0) };
        Ok(())
    }
}

struct Log(Option<File>);

impl Log {
    fn line(&mut self, message: &str) {
        let _ = writeln!(io::stderr(), "installer: {message}");
        if let Some(file) = &mut self.0 {
            let _ = writeln!(file, "{message}");
            let _ = file.sync_data();
        }
    }
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn fail(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

fn load(target: &mut Device, args: &[String]) -> io::Result<Vec<u8>> {
    let length: usize = args[2].parse().map_err(|_| fail(USAGE))?;
    let size = target.size()?;
    if length == 0
        || !length.is_multiple_of(SECTOR)
        || length as u64 > size
        || !size.is_multiple_of(SECTOR as u64)
    {
        return Err(fail("length does not fit the target"));
    }

    let mut image = vec![0; length];
    File::open(&args[1])?.read_exact(&mut image)?;
    if hex(&Sha256::digest(&image)) != args[4] {
        return Err(fail("source hash differs"));
    }

    let mut hasher = Sha256::new();
    let mut block = vec![0; BLOCK];
    let mut offset = 0;
    while offset < size {
        let part = &mut block[..(size - offset).min(BLOCK as u64) as usize];
        target.read(offset, part)?;
        hasher.update(&part[..]);
        offset += part.len() as u64;
    }
    if hex(&hasher.finalize()) != args[3] {
        return Err(fail("target is not what was expected"));
    }
    Ok(image)
}

/// Keeps every mapped file in RAM: once the root filesystem is overwritten,
/// a page read again from it is garbage, and init dying stops the kernel.
fn pin_memory() -> io::Result<usize> {
    if unsafe { libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let mut paths = BTreeSet::new();
    for process in processes()? {
        let Ok(maps) = fs::read_to_string(format!("/proc/{process}/maps")) else {
            continue;
        };
        for line in maps.lines() {
            if let Some(path) = line.split_whitespace().nth(5) {
                if path.starts_with('/') && !path.starts_with("/dev/") {
                    paths.insert(path.to_owned());
                }
            }
        }
    }
    for path in &paths {
        let file = File::open(path).map_err(|error| fail(format!("{path}: {error}")))?;
        let length = file.metadata()?.len() as usize;
        if length == 0 {
            continue;
        }
        // The mapping is left in place for the life of the process.
        let address = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                file.as_raw_fd(),
                0,
            )
        };
        if address == libc::MAP_FAILED || unsafe { libc::mlock(address, length) } != 0 {
            return Err(fail(format!("{path}: {}", io::Error::last_os_error())));
        }
    }
    Ok(paths.len())
}

fn processes() -> io::Result<Vec<i32>> {
    Ok(fs::read_dir("/proc")?
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
        .collect())
}

/// Stops everything that could touch the root filesystem during the write.
fn stop_others() -> io::Result<Vec<i32>> {
    let own = std::process::id() as i32;
    let mut stopped = Vec::new();
    for pid in processes()? {
        // Kernel threads have no executable.
        let user = fs::read_link(format!("/proc/{pid}/exe")).is_ok();
        if pid != 1 && pid != own && user && unsafe { libc::kill(pid, libc::SIGSTOP) } == 0 {
            stopped.push(pid);
        }
    }
    Ok(stopped)
}

fn resume(stopped: &[i32]) {
    for &pid in stopped {
        unsafe { libc::kill(pid, libc::SIGCONT) };
    }
}

/// Survives the death of the shell and of the terminal that started it.
fn detach() -> io::Result<()> {
    for signal in [
        libc::SIGHUP,
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGTERM,
        libc::SIGPIPE,
        libc::SIGTTOU,
    ] {
        unsafe { libc::signal(signal, libc::SIG_IGN) };
    }
    match unsafe { libc::fork() } {
        -1 => Err(io::Error::last_os_error()),
        0 => {
            unsafe { libc::setsid() };
            fs::write("/proc/self/oom_score_adj", "-1000")
        }
        _ => std::process::exit(0),
    }
}

fn run(args: &[String], log: &mut Log) -> io::Result<Outcome> {
    // Stopping every process is only acceptable on the camera.
    if !args[0].starts_with("/dev/nandblk") {
        return Err(fail("target is not a camera flash partition"));
    }
    let mut target = Device::open(&args[0])?;
    let image = load(&mut target, args)?;
    log.line("source and target match");
    let pinned = pin_memory()?;
    log.line(&format!("{pinned} mapped files pinned in RAM"));
    let stopped = stop_others()?;
    log.line(&format!("{} processes stopped, writing", stopped.len()));

    let outcome = install(&mut target, &image, 3);
    if !matches!(outcome, Ok(Outcome::Installed)) {
        resume(&stopped);
    }
    outcome
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 5 {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }
    if let Err(error) = detach() {
        eprintln!("installer: {error}");
        return ExitCode::FAILURE;
    }
    let _ = fs::create_dir_all("/data/custom");
    let mut log = Log(OpenOptions::new().create(true).append(true).open(LOG).ok());
    log.line(&format!("writing {} to {}", args[1], args[0]));

    match run(&args, &mut log) {
        Ok(Outcome::Installed) => {
            log.line("installed and verified, rebooting in 10 s");
            unsafe { libc::sync() };
            std::thread::sleep(Duration::from_secs(10));
            unsafe { libc::reboot(libc::RB_AUTOBOOT) };
            log.line("reboot failed, power cycle the camera");
        }
        Ok(Outcome::Restored) => log.line("write failed, original content restored"),
        Ok(Outcome::Damaged) => log.line("TARGET DAMAGED, do not power off"),
        Err(error) => log.line(&format!("refused, nothing written: {error}")),
    }
    ExitCode::FAILURE
}
