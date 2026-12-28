//! What the application remembers between runs, unlike the settings of the camera.

use std::path::PathBuf;
use std::{env, fs, io};

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The side menu shows names besides the icons.
    pub wide: bool,
    pub auto_update: bool,
    /// None follows the system.
    pub language: Option<Language>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            wide: true,
            auto_update: true,
            language: None,
        }
    }
}

/// Where the application keeps its files.
pub fn directory() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(env::var_os("APPDATA")?)
    } else {
        match env::var_os("XDG_CONFIG_HOME") {
            Some(directory) => PathBuf::from(directory),
            None => PathBuf::from(env::var_os("HOME")?).join(".config"),
        }
    };
    Some(base.join("eeasy"))
}

fn path() -> Option<PathBuf> {
    Some(directory()?.join("app.json"))
}

impl Config {
    /// A missing or damaged file means the defaults.
    pub fn load() -> Self {
        path()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = path().ok_or_else(|| io::Error::other("no configuration directory"))?;
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory)?;
        }
        fs::write(path, serde_json::to_vec_pretty(self)?)
    }
}
