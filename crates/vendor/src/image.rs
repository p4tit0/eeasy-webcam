use std::ffi::c_int;

use libloading::Library;

use crate::capture::symbol;
use crate::{load, VendorError};

const ISP: &str = "libisp.so";
const DEVICE_ID: c_int = 0;
// The largest structure is the exposure one, about 0x138 bytes.
const ATTRIBUTES: usize = 1024;

type Function = unsafe extern "C" fn(c_int, *mut u8) -> c_int;

#[repr(C, align(8))]
struct Block([u8; ATTRIBUTES]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    Effect,
    WhiteBalance,
    Exposure,
}

impl Attribute {
    fn functions(self) -> (&'static str, &'static str) {
        match self {
            Self::Effect => ("EI_MI_ISP_GetEffectAttr", "EI_MI_ISP_SetEffectAttr"),
            Self::WhiteBalance => ("EI_MI_ISP_GetAwbAttr", "EI_MI_ISP_SetAwbAttr"),
            Self::Exposure => ("EI_MI_ISP_GetAeAttr", "EI_MI_ISP_SetAeAttr"),
        }
    }
}

/// Bytes to replace inside an attribute structure.
#[derive(Debug, PartialEq, Eq)]
pub struct Patch {
    pub attribute: Attribute,
    pub offset: usize,
    pub bytes: Vec<u8>,
}

/// Image attributes of a running pipeline.
pub struct Isp {
    library: Library,
}

impl Isp {
    pub fn open() -> Result<Self, VendorError> {
        Ok(Self {
            library: load(ISP)?,
        })
    }

    /// Reads the structure, changes the patched bytes and writes it back.
    pub fn apply(&self, patch: &Patch) -> Result<(), VendorError> {
        let (get, set) = patch.attribute.functions();
        let mut block = Block([0; ATTRIBUTES]);
        self.call(get, &mut block)?;
        block
            .0
            .get_mut(patch.offset..patch.offset + patch.bytes.len())
            .ok_or(VendorError::Call {
                function: set,
                code: -1,
            })?
            .copy_from_slice(&patch.bytes);
        self.call(set, &mut block)
    }

    fn call(&self, function: &'static str, block: &mut Block) -> Result<(), VendorError> {
        let pointer: Function = symbol(&self.library, ISP, function)?;
        // SAFETY: the buffer is larger than any of the attribute structures.
        let code = unsafe { pointer(DEVICE_ID, block.0.as_mut_ptr()) };
        if code < 0 {
            return Err(VendorError::Call { function, code });
        }
        Ok(())
    }
}
