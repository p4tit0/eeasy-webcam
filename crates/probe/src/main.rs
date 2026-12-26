const LIBRARIES: [&str; 4] = ["libisp.so", "libvideo.so", "libomx.so", "libcampan.so"];

fn main() {
    let mut failed = false;
    for name in LIBRARIES {
        match vendor::load(name) {
            Ok(library) => {
                println!("{name}: ok");
                std::mem::forget(library);
            }
            Err(error) => {
                println!("{error}");
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
