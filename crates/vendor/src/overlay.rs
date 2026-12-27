use std::ffi::{c_int, c_void};

use libloading::Library;

use crate::capture::{symbol, VIDEO};
use crate::VendorError;

// ARGB8888 in the codes of the vendor library.
const FORMAT: usize = 0x10;
const KIND_BITMAP: usize = 2;

// See docs/vendor-abi.md.
#[repr(C)]
#[derive(Default)]
struct Info {
    data: usize,
    width: usize,
    height: usize,
    x: usize,
    y: usize,
    unused: [usize; 3],
    format: usize,
    layer: usize,
    kind: usize,
    show: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A rectangle drawn by the hardware over the frames of a stream.
pub struct Overlay {
    handle: c_int,
    area: Area,
    layer: usize,
    update: unsafe extern "C" fn(c_int, *const Info) -> c_int,
    close: unsafe extern "C" fn(c_int) -> c_int,
}

impl Overlay {
    /// Only to be called by the owner of the stream, which must outlive the result.
    pub(crate) fn open(
        video: &Library,
        stream: *mut c_void,
        layer: u32,
        area: Area,
    ) -> Result<Self, VendorError> {
        let open: unsafe extern "C" fn(*mut c_void, *const Info) -> c_int =
            symbol(video, VIDEO, "video_stream_rgn_open")?;
        let update = symbol(video, VIDEO, "video_stream_rgn_update")?;
        let close = symbol(video, VIDEO, "video_stream_rgn_close")?;
        let info = Info::new(area, layer as usize);
        // SAFETY: the stream is running and the structure matches docs/vendor-abi.md.
        let handle = unsafe { open(stream, &info) };
        if handle < 0 {
            return Err(VendorError::Call {
                function: "video_stream_rgn_open",
                code: handle,
            });
        }
        Ok(Self {
            handle,
            area,
            layer: layer as usize,
            update,
            close,
        })
    }

    pub fn area(&self) -> Area {
        self.area
    }

    /// One ARGB8888 value per pixel of the area, row by row.
    pub fn draw(&mut self, pixels: &[u32]) -> Result<(), VendorError> {
        let size = self.area.width as usize * self.area.height as usize;
        assert_eq!(pixels.len(), size);
        let mut info = Info::new(self.area, self.layer);
        info.data = pixels.as_ptr() as usize;
        info.show = 1;
        // SAFETY: the pixels cover the area and are copied during the call.
        let code = unsafe { (self.update)(self.handle, &info) };
        if code != 0 {
            return Err(VendorError::Call {
                function: "video_stream_rgn_update",
                code,
            });
        }
        Ok(())
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: the handle is not used after this.
        unsafe { (self.close)(self.handle) };
    }
}

impl Info {
    fn new(area: Area, layer: usize) -> Self {
        Self {
            width: area.width as usize,
            height: area.height as usize,
            x: area.x as usize,
            y: area.y as usize,
            format: FORMAT,
            layer,
            kind: KIND_BITMAP,
            ..Self::default()
        }
    }
}
