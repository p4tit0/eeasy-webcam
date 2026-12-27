use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::Duration;

use libloading::Library;

use crate::overlay::{Area, Overlay};
use crate::{load, VendorError};

pub(crate) const SERVICE: &str = "libcam_svc.so";
pub(crate) const VIDEO: &str = "libvideo.so";
pub(crate) const DEVICE: &CStr = c"ippu-0-0-1-0-201001";
const WIDTH: u32 = 2560;
const HEIGHT: u32 = 1440;
const FPS: u32 = 25;

// Offsets in words of the frame structure, see docs/vendor-abi.md.
const FRAME_WIDTH: usize = 0x0c / 4;
const FRAME_HEIGHT: usize = 0x10 / 4;
const FRAME_Y: usize = 0x2c / 4;
const FRAME_UV: usize = 0x30 / 4;
pub const HEADER_WORDS: usize = 32;

#[repr(C)]
pub(crate) struct SourceParameters {
    height: u32,
    width: u32,
    fps: u32,
    fps_float: f32,
    unknown: [u32; 8],
}

impl SourceParameters {
    pub(crate) fn new(width: u32, height: u32, fps: u32) -> Self {
        Self {
            height,
            width,
            fps,
            fps_float: fps as f32,
            unknown: [0; 8],
        }
    }
}

#[repr(C)]
struct FrameCallback {
    kind: c_int,
    context: *mut c_void,
    callback: extern "C" fn(*mut c_void, *mut c_void) -> c_int,
}

pub(crate) type StreamFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type ReturnFn = unsafe extern "C" fn(*mut c_void);

struct Context {
    frames: SyncSender<usize>,
    return_frame: ReturnFn,
}

extern "C" fn on_frame(context: *mut c_void, frame: *mut c_void) -> c_int {
    // SAFETY: the context outlives the stream, which is stopped before it is dropped.
    let context = unsafe { &*context.cast::<Context>() };
    if context.frames.try_send(frame as usize).is_err() {
        // SAFETY: the frame was not kept, so it goes straight back to the pipeline.
        unsafe { (context.return_frame)(frame) };
    }
    0
}

pub fn nv12_len(width: u32, height: u32) -> usize {
    width as usize * height as usize * 3 / 2
}

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub struct Camera {
    stream: *mut c_void,
    stop: StreamFn,
    release: StreamFn,
    deinit: unsafe extern "C" fn() -> c_int,
    return_frame: ReturnFn,
    frames: Receiver<usize>,
    // Boxed so the address handed to the library stays stable.
    _context: Box<Context>,
    _libraries: [Library; 2],
}

pub(crate) fn symbol<T: Copy>(
    library: &Library,
    name: &str,
    symbol: &str,
) -> Result<T, VendorError> {
    // SAFETY: every caller states the signature recorded in docs/vendor-abi.md.
    unsafe { library.get::<T>(symbol.as_bytes()) }
        .map(|found| *found)
        .map_err(|_| VendorError::Symbol {
            library: name.into(),
            symbol: symbol.into(),
        })
}

pub(crate) fn check(function: &'static str, code: c_int) -> Result<(), VendorError> {
    if code == 0 {
        Ok(())
    } else {
        Err(VendorError::Call { function, code })
    }
}

pub(crate) fn stock_app_running() -> bool {
    std::fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            std::fs::read_to_string(entry.path().join("comm"))
                .is_ok_and(|name| name.trim() == "auvc-campan")
        })
    })
}

impl Camera {
    pub fn open() -> Result<Self, VendorError> {
        if stock_app_running() {
            return Err(VendorError::Busy);
        }
        let service = load(SERVICE)?;
        let video = load(VIDEO)?;

        let load_conf: unsafe extern "C" fn() -> c_int =
            symbol(&service, SERVICE, "camera_load_conf")?;
        let pool_init: unsafe extern "C" fn() -> c_int =
            symbol(&service, SERVICE, "buf_pool_init")?;
        let deinit: unsafe extern "C" fn() -> c_int = symbol(&service, SERVICE, "mdp_sys_deinit")?;
        let create: unsafe extern "C" fn() -> *mut c_void =
            symbol(&video, VIDEO, "video_stream_create")?;
        let set_source: unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int =
            symbol(&video, VIDEO, "video_stream_set_camera_source")?;
        let set_parameters: unsafe extern "C" fn(*mut c_void, *const SourceParameters) -> c_int =
            symbol(&video, VIDEO, "video_stream_set_src_para")?;
        let start: StreamFn = symbol(&video, VIDEO, "video_stream_start_camera")?;
        let set_callback: unsafe extern "C" fn(*mut c_void, *const FrameCallback) -> c_int =
            symbol(&video, VIDEO, "video_stream_set_frame_cb")?;
        let stop: StreamFn = symbol(&video, VIDEO, "video_stream_stop_camera")?;
        let release: StreamFn = symbol(&video, VIDEO, "video_stream_release")?;
        let return_frame: ReturnFn = symbol(&video, VIDEO, "video_stream_return_frame")?;

        let (sender, frames) = mpsc::sync_channel(1);
        let context = Box::new(Context {
            frames: sender,
            return_frame,
        });

        // SAFETY: signatures and call order follow docs/vendor-abi.md.
        unsafe {
            // Their return values are not known to report errors.
            load_conf();
            pool_init();
            let stream = create();
            if stream.is_null() {
                deinit();
                return Err(VendorError::Call {
                    function: "video_stream_create",
                    code: 0,
                });
            }
            // Built before configuring so that any failure below releases the pipeline.
            let camera = Self {
                stream,
                stop,
                release,
                deinit,
                return_frame,
                frames,
                _context: context,
                _libraries: [service, video],
            };
            check(
                "video_stream_set_camera_source",
                set_source(stream, DEVICE.as_ptr()),
            )?;
            let parameters = SourceParameters::new(WIDTH, HEIGHT, FPS);
            check(
                "video_stream_set_src_para",
                set_parameters(stream, &parameters),
            )?;
            check("video_stream_start_camera", start(stream))?;
            let callback = FrameCallback {
                kind: 2,
                context: std::ptr::from_ref::<Context>(&camera._context)
                    .cast_mut()
                    .cast(),
                callback: on_frame,
            };
            check("video_stream_set_frame_cb", set_callback(stream, &callback))?;
            Ok(camera)
        }
    }

    fn receive(&mut self, timeout: Duration) -> Result<*mut u32, VendorError> {
        match self.frames.recv_timeout(timeout) {
            Ok(frame) => Ok(frame as *mut u32),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                Err(VendorError::Timeout)
            }
        }
    }

    /// The overlay must be dropped before the camera.
    pub fn overlay(&self, layer: u32, area: Area) -> Result<Overlay, VendorError> {
        Overlay::open(&self._libraries[1], self.stream, layer, area)
    }

    /// First words of the next frame structure, to check the assumed layout.
    pub fn header(&mut self, timeout: Duration) -> Result<[u32; HEADER_WORDS], VendorError> {
        let frame = self.receive(timeout)?;
        // SAFETY: the structure is larger than these words and stays valid until returned.
        unsafe {
            let header = frame.cast::<[u32; HEADER_WORDS]>().read();
            (self.return_frame)(frame.cast());
            Ok(header)
        }
    }

    pub fn frame(&mut self, timeout: Duration) -> Result<Frame, VendorError> {
        let header = self.receive(timeout)?;
        // SAFETY: the frame stays valid until it is returned at the end of this block.
        unsafe {
            let width = *header.add(FRAME_WIDTH);
            let height = *header.add(FRAME_HEIGHT);
            let y = *header.add(FRAME_Y) as usize as *const u8;
            let uv = *header.add(FRAME_UV) as usize as *const u8;
            let result = if width != WIDTH || height != HEIGHT || y.is_null() || uv.is_null() {
                Err(VendorError::Call {
                    function: "frame layout check",
                    code: width as c_int,
                })
            } else {
                let luma = width as usize * height as usize;
                let mut data = Vec::with_capacity(nv12_len(width, height));
                data.extend_from_slice(std::slice::from_raw_parts(y, luma));
                data.extend_from_slice(std::slice::from_raw_parts(uv, luma / 2));
                Ok(Frame {
                    width,
                    height,
                    data,
                })
            };
            (self.return_frame)(header.cast());
            result
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        // SAFETY: the stream is valid and is not used after this.
        unsafe {
            (self.stop)(self.stream);
            (self.release)(self.stream);
            while let Ok(frame) = self.frames.try_recv() {
                (self.return_frame)(frame as *mut c_void);
            }
            (self.deinit)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nv12_length() {
        assert_eq!(nv12_len(2560, 1440), 5_529_600);
    }

    #[test]
    fn open_without_libraries_names_the_library() {
        match Camera::open() {
            Err(crate::VendorError::Load { library, .. }) => assert_eq!(library, "libcam_svc.so"),
            other => panic!("unexpected: {:?}", other.err()),
        }
    }
}
