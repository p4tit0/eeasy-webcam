use std::time::Duration;

use vendor::capture::Camera;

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

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => libraries().map_err(Into::into),
        Some("header") => header().map_err(Into::into),
        Some("frame") => frame(),
        Some(other) => Err(format!("unknown command {other}").into()),
    };
    if let Err(error) = result {
        println!("{error}");
        std::process::exit(1);
    }
}
