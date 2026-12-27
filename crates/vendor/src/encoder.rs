use std::ffi::{c_char, c_int, c_void};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::Duration;

use libloading::Library;

use crate::capture::{
    check, stock_app_running, symbol, SourceParameters, StreamFn, DEVICE, SERVICE, VIDEO,
};
use crate::overlay::{Area, Overlay};
use crate::{load, VendorError};

const RECORDER: &str = "librecorder.so";

// Words of the recorder parameters, see docs/vendor-abi.md.
const PARAMETER_WIDTH: usize = 0;
const PARAMETER_HEIGHT: usize = 1;
const PARAMETER_BIT_RATE: usize = 2;
const PARAMETER_CODEC: usize = 0x14 / 4;
const PARAMETER_CONTAINER: usize = 0x38 / 4;
const CODEC_MJPEG: u32 = 3;
const CONTAINER_RAW: u32 = 2;

type Mirror = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;

#[repr(C)]
struct StreamCallback {
    context: *mut c_void,
    callback: extern "C" fn(*mut c_void, *const Packet) -> c_int,
}

#[repr(C)]
struct Packet {
    unknown: u32,
    data: *const u8,
    size: u32,
}

extern "C" fn on_packet(context: *mut c_void, packet: *const Packet) -> c_int {
    // SAFETY: the sender outlives the recorder, which is stopped before it is dropped,
    // and the packet is valid for the duration of the call.
    unsafe {
        let sender = &*context.cast::<SyncSender<Vec<u8>>>();
        let packet = &*packet;
        if !packet.data.is_null() && packet.size > 0 {
            let jpeg = std::slice::from_raw_parts(packet.data, packet.size as usize);
            // A full queue means the reader is behind, so the frame is dropped.
            let _ = sender.try_send(jpeg.to_vec());
        }
    }
    0
}

pub fn is_jpeg(data: &[u8]) -> bool {
    data.starts_with(&[0xff, 0xd8]) && data.ends_with(&[0xff, 0xd9])
}

pub struct Encoder {
    stream: *mut c_void,
    recorder: *mut c_void,
    stop: StreamFn,
    release_recorder: StreamFn,
    release_stream: StreamFn,
    deinit: unsafe extern "C" fn() -> c_int,
    set_mirror: Mirror,
    frames: Receiver<Vec<u8>>,
    // Boxed so the address handed to the library stays stable.
    _sender: Box<SyncSender<Vec<u8>>>,
    _libraries: [Library; 3],
}

impl Encoder {
    pub fn start(width: u32, height: u32, fps: u32, bit_rate: u32) -> Result<Self, VendorError> {
        if stock_app_running() {
            return Err(VendorError::Busy);
        }
        let service = load(SERVICE)?;
        let video = load(VIDEO)?;
        let record = load(RECORDER)?;

        type Plain = unsafe extern "C" fn() -> c_int;
        type Create = unsafe extern "C" fn() -> *mut c_void;
        type Pointer = unsafe extern "C" fn(*mut c_void, *const c_void) -> c_int;

        let load_conf: Plain = symbol(&service, SERVICE, "camera_load_conf")?;
        let pool_init: Plain = symbol(&service, SERVICE, "buf_pool_init")?;
        let deinit: Plain = symbol(&service, SERVICE, "mdp_sys_deinit")?;
        let create_stream: Create = symbol(&video, VIDEO, "video_stream_create")?;
        let set_source: unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int =
            symbol(&video, VIDEO, "video_stream_set_camera_source")?;
        let set_source_parameters: Pointer = symbol(&video, VIDEO, "video_stream_set_src_para")?;
        let release_stream: StreamFn = symbol(&video, VIDEO, "video_stream_release")?;
        let set_mirror: Mirror = symbol(&video, VIDEO, "video_stream_set_mirror")?;
        let create_recorder: Create = symbol(&record, RECORDER, "video_rec_creat")?;
        let set_stream: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int =
            symbol(&record, RECORDER, "video_rec_set_video_stream")?;
        let set_parameters: Pointer = symbol(&record, RECORDER, "video_rec_set_para")?;
        let set_callback: Pointer = symbol(&record, RECORDER, "video_rec_set_stream_cb")?;
        let start: StreamFn = symbol(&record, RECORDER, "video_rec_start")?;
        let stop: StreamFn = symbol(&record, RECORDER, "video_rec_stop")?;
        let release_recorder: StreamFn = symbol(&record, RECORDER, "video_rec_release")?;

        let (sender, frames) = mpsc::sync_channel(2);
        let sender = Box::new(sender);

        // SAFETY: signatures and call order follow docs/vendor-abi.md.
        unsafe {
            load_conf();
            pool_init();
            let stream = create_stream();
            let recorder = if stream.is_null() {
                std::ptr::null_mut()
            } else {
                create_recorder()
            };
            if recorder.is_null() {
                if !stream.is_null() {
                    release_stream(stream);
                }
                deinit();
                return Err(VendorError::Call {
                    function: "video_rec_creat",
                    code: 0,
                });
            }
            // Built before configuring so that any failure below releases the pipeline.
            let encoder = Self {
                stream,
                recorder,
                stop,
                release_recorder,
                release_stream,
                deinit,
                set_mirror,
                frames,
                _sender: sender,
                _libraries: [service, video, record],
            };
            check("video_rec_set_video_stream", set_stream(recorder, stream))?;
            check(
                "video_stream_set_camera_source",
                set_source(stream, DEVICE.as_ptr()),
            )?;
            let source = SourceParameters::new(width, height, fps);
            check(
                "video_stream_set_src_para",
                set_source_parameters(stream, std::ptr::from_ref(&source).cast()),
            )?;
            let mut parameters = [0u32; 32];
            parameters[PARAMETER_WIDTH] = width;
            parameters[PARAMETER_HEIGHT] = height;
            parameters[PARAMETER_BIT_RATE] = bit_rate;
            parameters[PARAMETER_CODEC] = CODEC_MJPEG;
            parameters[PARAMETER_CONTAINER] = CONTAINER_RAW;
            check(
                "video_rec_set_para",
                set_parameters(recorder, parameters.as_ptr().cast()),
            )?;
            let callback = StreamCallback {
                context: std::ptr::from_ref::<SyncSender<Vec<u8>>>(&encoder._sender)
                    .cast_mut()
                    .cast(),
                callback: on_packet,
            };
            check(
                "video_rec_set_stream_cb",
                set_callback(recorder, std::ptr::from_ref(&callback).cast()),
            )?;
            check("video_rec_start", start(recorder))?;
            Ok(encoder)
        }
    }

    pub fn mirror(&mut self, mirror: bool, flip: bool) -> Result<(), VendorError> {
        // SAFETY: the stream is valid for as long as the encoder.
        let code = unsafe { (self.set_mirror)(self.stream, mirror.into(), flip.into()) };
        check("video_stream_set_mirror", code)
    }

    /// The overlay must be dropped before the encoder.
    pub fn overlay(&self, layer: u32, area: Area) -> Result<Overlay, VendorError> {
        Overlay::open(&self._libraries[1], self.stream, layer, area)
    }

    /// The next compressed frame.
    pub fn next(&mut self, timeout: Duration) -> Result<Vec<u8>, VendorError> {
        self.frames
            .recv_timeout(timeout)
            .map_err(|_| VendorError::Timeout)
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: both handles are valid and are not used after this.
        unsafe {
            (self.stop)(self.recorder);
            (self.release_recorder)(self.recorder);
            (self.release_stream)(self.stream);
            (self.deinit)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_is_complete() {
        assert!(is_jpeg(&[0xff, 0xd8, 0x00, 0xff, 0xd9]));
        assert!(!is_jpeg(&[0xff, 0xd8, 0x00]));
        assert!(!is_jpeg(&[0x00, 0x00, 0xff, 0xd9]));
        assert!(!is_jpeg(&[]));
    }
}
