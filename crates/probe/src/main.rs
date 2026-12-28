use std::time::Duration;

use vendor::capture::Camera;
use vendor::encoder::{is_jpeg, Encoder};
use vendor::overlay::Area;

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

/// Draws white rectangles, kept open together, and tells how white each place
/// of the video is after every one. Cases are `width,height,x,y`.
fn overlay() -> Result<(), Box<dyn std::error::Error>> {
    let mut encoder = Encoder::start(1920, 1080, 25, 60_000_000)?;
    let mut cases = Vec::new();
    for case in std::env::args().skip(2) {
        let words: Vec<u32> = case
            .split(',')
            .filter_map(|word| word.parse().ok())
            .collect();
        let [width, height, x, y] = words[..] else {
            return Err("expected width,height,x,y".into());
        };
        cases.push((width, height, x, y));
    }
    // Numbers only: the frames are never kept.
    let report = |encoder: &mut Encoder, label: String| -> Result<(), Box<dyn std::error::Error>> {
        for _ in 0..15 {
            encoder.next(TIMEOUT)?;
        }
        let frame = encoder.next(TIMEOUT)?;
        let mut decoder = jpeg_decoder::Decoder::new(frame.as_slice());
        let pixels = decoder.decode()?;
        let shares: Vec<String> = cases
            .iter()
            .map(|&(width, height, x, y)| {
                let white = (y..y + height)
                    .flat_map(|row| (x..x + width).map(move |column| (row * 1920 + column) * 3))
                    .filter(|&at| pixels[at as usize..][..3].iter().all(|&value| value >= 225))
                    .count();
                format!("{}", white * 100 / (width * height) as usize)
            })
            .collect();
        println!("{label}: {}", shares.join(" "));
        Ok(())
    };
    report(&mut encoder, "plain".to_string())?;
    let mut overlays = Vec::new();
    for (index, &(width, height, x, y)) in cases.iter().enumerate() {
        let area = Area {
            x,
            y,
            width,
            height,
        };
        let mut overlay = encoder.overlay(area)?;
        overlay.draw(&vec![u32::MAX; (width * height) as usize])?;
        overlays.push(overlay);
        report(&mut encoder, format!("{} opened", index + 1))?;
    }
    drop(overlays);
    Ok(())
}

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => libraries().map_err(Into::into),
        Some("header") => header().map_err(Into::into),
        Some("frame") => frame(),
        Some("jpeg") => jpeg(),
        Some("overlay") => overlay(),
        Some(other) => Err(format!("unknown command {other}").into()),
    };
    if let Err(error) = result {
        println!("{error}");
        std::process::exit(1);
    }
}
