use std::ffi::c_int;

use libloading::Library;

use crate::capture::symbol;
use crate::{load, VendorError};

const ISP: &str = "libisp.so";

// enable, channel, x, y, width, height and two words left as read.
pub type Crop = [u32; 8];

const VIDEO_CHANNEL: c_int = 0;

type Function = unsafe extern "C" fn(c_int, c_int, *mut Crop) -> c_int;

pub struct Cropper {
    library: Library,
}

impl Cropper {
    pub fn open() -> Result<Self, VendorError> {
        Ok(Self {
            library: load(ISP)?,
        })
    }

    /// Shows only the given left, top, width and height of the sensor.
    pub fn zoom(&self, rect: Option<[u32; 4]>) -> Result<(), VendorError> {
        let mut crop = [0; 8];
        if let Some(rect) = rect {
            crop[0] = 1;
            crop[2..6].copy_from_slice(&rect);
        }
        self.set(VIDEO_CHANNEL, crop)
    }

    pub fn get(&self, channel: c_int) -> Result<Crop, VendorError> {
        let mut crop = [0; 8];
        self.call("EI_MI_IPPU_GetChnCrop", channel, &mut crop)?;
        Ok(crop)
    }

    pub fn set(&self, channel: c_int, mut crop: Crop) -> Result<(), VendorError> {
        self.call("EI_MI_IPPU_SetChnCrop", channel, &mut crop)
    }

    fn call(
        &self,
        function: &'static str,
        channel: c_int,
        crop: &mut Crop,
    ) -> Result<(), VendorError> {
        let pointer: Function = symbol(&self.library, ISP, function)?;
        // SAFETY: the structure is the 32 bytes both functions copy.
        let code = unsafe { pointer(0, channel, crop) };
        if code < 0 {
            return Err(VendorError::Call { function, code });
        }
        Ok(())
    }
}
