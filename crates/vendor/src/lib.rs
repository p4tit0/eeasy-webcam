pub mod capture;
pub mod detector;
pub mod encoder;
pub mod image;
pub mod overlay;
pub mod zoom;

use libloading::os::unix::{Library as UnixLibrary, RTLD_GLOBAL, RTLD_LAZY};
use libloading::Library;

#[derive(Debug)]
pub enum VendorError {
    Load { library: String, reason: String },
    Symbol { library: String, symbol: String },
    Call { function: &'static str, code: i32 },
    Busy,
    Timeout,
}

impl std::fmt::Display for VendorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Load { library, reason } => write!(f, "cannot load {library}: {reason}"),
            Self::Symbol { library, symbol } => write!(f, "{library} has no symbol {symbol}"),
            Self::Call { function, code } => write!(f, "{function} failed with code {code}"),
            Self::Busy => f.write_str("the camera is in use; stop auvc-campan first"),
            Self::Timeout => f.write_str("no frame arrived in time"),
        }
    }
}

impl std::error::Error for VendorError {}

pub fn load(name: &str) -> Result<Library, VendorError> {
    // SAFETY: the vendor libraries run only their own initialisers, as in the stock app.
    unsafe { UnixLibrary::open(Some(name), RTLD_LAZY | RTLD_GLOBAL) }
        .map(Library::from)
        .map_err(|error| VendorError::Load {
            library: name.into(),
            reason: error.to_string(),
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn missing_library_is_named() {
        let error = crate::load("libabsent.so").unwrap_err();
        assert!(error.to_string().contains("libabsent.so"));
    }
}
