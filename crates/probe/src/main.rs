use std::time::Duration;

use vendor::capture::Camera;
use vendor::encoder::{is_jpeg, Encoder};

const LIBRARIES: [&str; 4] = ["libisp.so", "libvideo.so", "libomx.so", "libcampan.so"];
const TIMEOUT: Duration = Duration::from_secs(3);

fn libraries() -> Result<(), vendor::VendorError> {
    for name in LIBRARIES {
        std::mem::forget(vendor::load(name)?);
        println!("{name}: ok");
    }
    Ok(())
}

fn header() -> Result<(), vendor::VendorError> {
    let words = Camera::open()?.header(TIMEOUT)?;
    for (index, chunk) in words.chunks(4).enumerate() {
        println!("{:02x}: {chunk:08x?}", index * 16);
    }
    Ok(())
}

fn frame() -> Result<(), Box<dyn std::error::Error>> {
    let mut camera = Camera::open()?;
    // The first frames come out before exposure and white balance settle.
    for _ in 0..30 {
        camera.frame(TIMEOUT)?;
    }
    let frame = camera.frame(TIMEOUT)?;
    std::fs::write("/tmp/frame.nv12", &frame.data)?;
    println!(
        "{}x{} {} bytes",
        frame.width,
        frame.height,
        frame.data.len()
    );
    Ok(())
}

fn jpeg() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(2).map(|value| value.parse());
    let width = arguments.next().unwrap_or(Ok(1920))?;
    let height = arguments.next().unwrap_or(Ok(1080))?;
    let mut encoder = Encoder::start(width, height, 25, 60_000_000)?;
    for _ in 0..30 {
        encoder.next(TIMEOUT)?;
    }
    let started = std::time::Instant::now();
    let mut bytes = 0;
    for _ in 0..50 {
        bytes += encoder.next(TIMEOUT)?.len();
    }
    let seconds = started.elapsed().as_secs_f32();
    let frame = encoder.next(TIMEOUT)?;
    std::fs::write("/tmp/frame.jpg", &frame)?;
    println!(
        "{:.1} fps, mean {} bytes, saved {} bytes, complete: {}",
        50.0 / seconds,
        bytes / 50,
        frame.len(),
        is_jpeg(&frame)
    );
    Ok(())
}

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => libraries().map_err(Into::into),
        Some("header") => header().map_err(Into::into),
        Some("frame") => frame(),
        Some("jpeg") => jpeg(),
        Some(other) => Err(format!("unknown command {other}").into()),
    };
    if let Err(error) = result {
        println!("{error}");
        std::process::exit(1);
    }
}
