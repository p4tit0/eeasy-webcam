//! The entry in the application menu of Linux desktops.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn data_directory() -> io::Result<PathBuf> {
    match env::var_os("XDG_DATA_HOME") {
        Some(directory) => Ok(PathBuf::from(directory)),
        None => env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".local/share"))
            .ok_or_else(|| io::Error::other("no home directory")),
    }
}

fn entry(program: &Path) -> String {
    let program = program.display().to_string().replace('"', "\\\"");
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Webcam eeasy\n\
         Exec=\"{program}\"\n\
         Icon=eeasy\n\
         StartupWMClass=eeasy\n\
         Categories=AudioVideo;Video;\n"
    )
}

pub fn add(program: &Path, icon: &[u8]) -> io::Result<()> {
    let data = data_directory()?;
    let icons = data.join("icons/hicolor/256x256/apps");
    let applications = data.join("applications");
    fs::create_dir_all(&icons)?;
    fs::create_dir_all(&applications)?;
    fs::write(icons.join("eeasy.png"), icon)?;
    fs::write(applications.join("eeasy.desktop"), entry(program))
}
