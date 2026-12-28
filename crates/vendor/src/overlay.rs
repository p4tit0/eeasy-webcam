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

// Only the first layer is shown, and a region only up to about 1040 pixels of
// width, so wider areas are made of several regions.
const LAYER: usize = 0;
const WIDEST: u32 = 960;

/// A rectangle drawn by the hardware over the frames of a stream.
pub struct Overlay {
    handles: Vec<c_int>,
    area: Area,
    update: unsafe extern "C" fn(c_int, *const Info) -> c_int,
    close: unsafe extern "C" fn(c_int) -> c_int,
}

fn columns(area: Area) -> impl Iterator<Item = Area> {
    (0..area.width)
        .step_by(WIDEST as usize)
        .map(move |left| Area {
            x: area.x + left,
            width: (area.width - left).min(WIDEST),
            ..area
        })
}

impl Overlay {
    /// Only to be called by the owner of the stream, which must outlive the result.
    pub(crate) fn open(
        video: &Library,
        stream: *mut c_void,
        area: Area,
    ) -> Result<Self, VendorError> {
        let open: unsafe extern "C" fn(*mut c_void, *const Info) -> c_int =
            symbol(video, VIDEO, "video_stream_rgn_open")?;
        let mut overlay = Self {
            handles: Vec::new(),
            area,
            update: symbol(video, VIDEO, "video_stream_rgn_update")?,
            close: symbol(video, VIDEO, "video_stream_rgn_close")?,
        };
        for column in columns(area) {
            // SAFETY: the stream is running and the structure matches docs/vendor-abi.md.
            let handle = unsafe { open(stream, &Info::new(column)) };
            if handle < 0 {
                return Err(VendorError::Call {
                    function: "video_stream_rgn_open",
                    code: handle,
                });
            }
            overlay.handles.push(handle);
        }
        Ok(overlay)
    }

    pub fn area(&self) -> Area {
        self.area
    }

    /// One ARGB8888 value per pixel of the area, row by row.
    pub fn draw(&mut self, pixels: &[u32]) -> Result<(), VendorError> {
        let stride = self.area.width as usize;
        assert_eq!(pixels.len(), stride * self.area.height as usize);
        for (column, &handle) in columns(self.area).zip(&self.handles) {
            let (left, width) = ((column.x - self.area.x) as usize, column.width as usize);
            let part: Vec<u32> = pixels
                .chunks_exact(stride)
                .flat_map(|row| &row[left..left + width])
                .copied()
                .collect();
            let mut info = Info::new(column);
            info.data = part.as_ptr() as usize;
            info.show = 1;
            // SAFETY: the pixels cover the region and are copied during the call.
            let code = unsafe { (self.update)(handle, &info) };
            if code != 0 {
                return Err(VendorError::Call {
                    function: "video_stream_rgn_update",
                    code,
                });
            }
        }
        Ok(())
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        for &handle in &self.handles {
            // SAFETY: the handle is not used after this.
            unsafe { (self.close)(handle) };
        }
    }
}

impl Info {
    fn new(area: Area) -> Self {
        Self {
            width: area.width as usize,
            height: area.height as usize,
            x: area.x as usize,
            y: area.y as usize,
            format: FORMAT,
            layer: LAYER,
            kind: KIND_BITMAP,
            ..Self::default()
        }
    }
}
