use std::fs;
use std::io;
use std::path::PathBuf;

use protocol::Settings;

use crate::ini;

const DETECTION: &str = "campan_det.conf";
const CAMERA: &str = "camera.conf";

type Field = fn(&mut Settings) -> &mut Option<bool>;

const KEYS: [(&str, &str, &str, Field); 8] = [
    (DETECTION, "svc", "gesture_det_en", |s| &mut s.gestures),
    (DETECTION, "svc", "track_enable", |s| &mut s.tracking),
    (DETECTION, "svc", "human_det_en", |s| &mut s.human_detection),
    (DETECTION, "svc", "head_det_en", |s| &mut s.head_detection),
    (DETECTION, "led", "led_enable", |s| &mut s.leds),
    (CAMERA, "focus", "focus_enable", |s| &mut s.gesture_zoom),
    (CAMERA, "channel", "main_channel_mirror", |s| &mut s.mirror),
    (CAMERA, "channel", "main_channel_flip", |s| &mut s.flip),
];

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn read(&self) -> io::Result<Settings> {
        let mut settings = Settings::default();
        for (file, section, key, field) in KEYS {
            let text = fs::read_to_string(self.dir.join(file))?;
            *field(&mut settings) = ini::get(&text, section, key).map(|value| value != "0");
        }
        Ok(settings)
    }

    /// Returns whether any file changed.
    pub fn apply(&self, settings: &Settings) -> io::Result<bool> {
        let mut wanted = settings.clone();
        let mut changed = false;
        for name in [DETECTION, CAMERA] {
            let original = fs::read_to_string(self.dir.join(name))?;
            let mut text = original.clone();
            for (file, section, key, field) in KEYS {
                if let (true, Some(on)) = (file == name, *field(&mut wanted)) {
                    let same = ini::get(&text, section, key).map(|value| value != "0") == Some(on);
                    if !same {
                        if let Some(next) = ini::set(&text, section, key, if on { "1" } else { "0" }) {
                            text = next;
                        }
                    }
                }
            }
            if text != original {
                let backup = self.dir.join(format!("{name}.orig"));
                if !backup.exists() {
                    self.write(&format!("{name}.orig"), &original)?;
                }
                self.write(name, &text)?;
                changed = true;
            }
        }
        Ok(changed)
    }

    pub fn restore(&self) -> io::Result<bool> {
        let mut changed = false;
        for name in [DETECTION, CAMERA] {
            let Ok(original) = fs::read_to_string(self.dir.join(format!("{name}.orig"))) else {
                continue;
            };
            if fs::read_to_string(self.dir.join(name))? != original {
                self.write(name, &original)?;
                changed = true;
            }
        }
        Ok(changed)
    }

    fn write(&self, name: &str, text: &str) -> io::Result<()> {
        let temporary = self.dir.join(format!("{name}.tmp"));
        let mut file = fs::File::create(&temporary)?;
        io::Write::write_all(&mut file, text.as_bytes())?;
        file.sync_all()?;
        fs::rename(temporary, self.dir.join(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(DETECTION), "[svc]\ntrack_enable = 1\ngesture_det_en = 1\n[led]\nled_enable = 1\n").unwrap();
        fs::write(dir.path().join(CAMERA), "[focus]\nfocus_enable                   = 1\n").unwrap();
        let store = Store::new(dir.path());
        (dir, store)
    }

    #[test]
    fn apply_keeps_original_backup() {
        let (dir, store) = fixture();
        let off = Settings { gestures: Some(false), mirror: Some(true), ..Settings::default() };
        assert!(store.apply(&off).unwrap());
        assert!(!store.apply(&off).unwrap());
        assert_eq!(store.read().unwrap().gestures, Some(false));
        assert_eq!(store.read().unwrap().mirror, None);
        let backup = fs::read_to_string(dir.path().join("campan_det.conf.orig")).unwrap();
        assert!(backup.contains("gesture_det_en = 1"));
    }

    #[test]
    fn restore_brings_back_original() {
        let (_dir, store) = fixture();
        store.apply(&Settings { gesture_zoom: Some(false), ..Settings::default() }).unwrap();
        assert!(store.restore().unwrap());
        assert_eq!(store.read().unwrap().gesture_zoom, Some(true));
    }
}
