//! The vendor detectors. They open their own video stream, so the pipeline must
//! already be running.

use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::OnceLock;

use libloading::Library;

use crate::capture::symbol;
use crate::{load, VendorError};

const DETECTORS: &str = "libcampan_svc.so";

/// Bytes of one entry in each of the four result lists, see docs/vendor-abi.md.
const ENTRY_SIZES: [usize; 4] = [0x4d8, 0x278, 0x2c, 0x28];
const MAX_ENTRIES: usize = 32;

/// One callback's lists, each entry copied as words.
#[derive(Debug, Default)]
pub struct Detections {
    pub lists: [Vec<Vec<u32>>; 4],
}

// The library takes a plain function, so the destination cannot travel with it.
static RESULTS: OnceLock<SyncSender<Detections>> = OnceLock::new();

/// # Safety
/// `result` is the library's structure of four (entries, count) pairs.
unsafe extern "C" fn on_detections(result: *const usize) {
    if result.is_null() {
        return;
    }
    let mut detections = Detections::default();
    for (index, (list, size)) in detections.lists.iter_mut().zip(ENTRY_SIZES).enumerate() {
        let entries = *result.add(index * 2) as *const u8;
        let count = (*result.add(index * 2 + 1)).min(MAX_ENTRIES);
        if entries.is_null() {
            continue;
        }
        *list = (0..count)
            .map(|entry| {
                (0..size / 4)
                    .map(|word| {
                        entries
                            .add(entry * size + word * 4)
                            .cast::<u32>()
                            .read_unaligned()
                    })
                    .collect()
            })
            .collect();
    }
    if let Some(sender) = RESULTS.get() {
        // A full queue means the reader is behind.
        let _ = sender.try_send(detections);
    }
}

type Deinit = unsafe extern "C" fn(*mut c_void);

/// Must be dropped before the pipeline it reads from.
pub struct Detector {
    context: *mut c_void,
    deinit: Deinit,
    _library: Library,
}

impl Detector {
    pub fn start() -> Result<(Self, Receiver<Detections>), VendorError> {
        let (sender, results) = mpsc::sync_channel(2);
        if RESULTS.set(sender).is_err() {
            return Err(VendorError::Busy);
        }
        let library = load(DETECTORS)?;
        let init: unsafe extern "C" fn() -> *mut c_void =
            symbol(&library, DETECTORS, "campan_svc_init")?;
        type Callback = unsafe extern "C" fn(*const usize);
        let set_callback: unsafe extern "C" fn(Callback) =
            symbol(&library, DETECTORS, "campan_set_det_cb")?;
        let deinit: Deinit = symbol(&library, DETECTORS, "campan_svc_deinit")?;
        // SAFETY: signatures follow docs/vendor-abi.md; the callback is set before
        // the first result can arrive.
        let context = unsafe {
            set_callback(on_detections);
            init()
        };
        if context.is_null() {
            return Err(VendorError::Call {
                function: "campan_svc_init",
                code: 0,
            });
        }
        Ok((
            Self {
                context,
                deinit,
                _library: library,
            },
            results,
        ))
    }
}

impl Drop for Detector {
    fn drop(&mut self) {
        // SAFETY: the context came from init and is not used after this.
        unsafe { (self.deinit)(self.context) };
    }
}
