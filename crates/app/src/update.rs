//! Replaces the application with a newer release, after checking its signature.

use std::io::Read;
use std::path::PathBuf;
use std::{env, fs};

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;

const LATEST: &str = "https://api.github.com/repos/p4tit0/eeasy-webcam/releases/latest";
const KEY: &str = include_str!("../release.pub");
// Far above the size of the program.
const LIMIT: u64 = 100 << 20;

pub const ASSET: &str = if cfg!(windows) {
    "eeasy-app-windows-x86_64.exe"
} else {
    "eeasy-app-linux-x86_64"
};

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

impl Release {
    pub fn newer_than(&self, current: &str) -> bool {
        let version = |text: &str| Version::parse(text.trim_start_matches('v')).ok();
        matches!((version(&self.tag_name), version(current)), (Some(new), Some(old)) if new > old)
    }

    fn address(&self, name: &str) -> Result<&str, String> {
        self.assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.as_str())
            .ok_or_else(|| format!("a versão {} não tem {name}", self.tag_name))
    }
}

fn download(address: &str) -> Result<Vec<u8>, String> {
    let mut response = ureq::get(address)
        .header("User-Agent", "eeasy-app")
        .call()
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(LIMIT)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// The signature covers the file and, in its comment, the version, so that an old
/// release cannot be offered as a new one.
pub fn verify(program: &[u8], signature: &str, tag: &str, key: &str) -> Result<(), String> {
    let invalid = |_| "assinatura inválida".to_string();
    let key = PublicKey::decode(key.trim()).map_err(invalid)?;
    let signature = Signature::decode(signature).map_err(invalid)?;
    key.verify(program, &signature, false).map_err(invalid)?;
    if signature.trusted_comment() != tag {
        return Err("a assinatura é de outra versão".to_string());
    }
    Ok(())
}

/// Installs a newer release over `program` and returns its version, if there is one.
pub fn run(program: &PathBuf) -> Result<Option<String>, String> {
    let release: Release = match download(LATEST) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string())?,
        // Without any release GitHub answers 404.
        Err(error) if error.contains("404") => return Ok(None),
        Err(error) => return Err(error),
    };
    if !release.newer_than(env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let bytes = download(release.address(ASSET)?)?;
    let signature = download(release.address(&format!("{ASSET}.minisig"))?)?;
    verify(
        &bytes,
        &String::from_utf8_lossy(&signature),
        &release.tag_name,
        KEY,
    )?;
    install(program, &bytes).map_err(|error| format!("não foi possível instalar: {error}"))?;
    Ok(Some(release.tag_name))
}

fn install(program: &PathBuf, bytes: &[u8]) -> std::io::Result<()> {
    let downloaded = program.with_extension("new");
    fs::write(&downloaded, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&downloaded, fs::Permissions::from_mode(0o755))?;
    }
    let result = if env::current_exe().is_ok_and(|running| running == *program) {
        self_replace::self_replace(&downloaded)
    } else {
        fs::copy(&downloaded, program).map(|_| ())
    };
    fs::remove_file(&downloaded)?;
    result
}
