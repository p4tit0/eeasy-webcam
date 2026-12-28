//! What the camera keeps besides its settings: positions, looks and pictures.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use protocol::{
    Placement, Position, Settings, CHUNK, LOOKS, MAX_NAME, MAX_PICTURE, PICTURES, POSITIONS,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const POSITIONS_FILE: &str = "presets.json";
const LOOKS_FILE: &str = "looks.json";
pub const PICTURES_FILE: &str = "pictures.json";

pub fn picture_file(directory: &Path, slot: usize) -> PathBuf {
    directory.join(format!("picture{slot}.png"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Look {
    pub name: String,
    pub settings: Settings,
}

/// The first versions kept only where the motors were.
#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Position(Position),
    Motors(i32, i32),
}

#[derive(Default)]
pub struct Library {
    /// Without one, as in tests, nothing is kept.
    directory: Option<PathBuf>,
    positions: Vec<Option<Position>>,
    looks: Vec<Look>,
    pictures: [Option<Placement>; PICTURES as usize],
    upload: Vec<u8>,
}

fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read(path)
        .ok()
        .and_then(|bytes| protocol::decode(&bytes).ok())
        .unwrap_or_default()
}

/// Replaces the file whole, so that losing power never leaves half of it.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes)?;
    fs::File::open(&temporary)?.sync_all()?;
    fs::rename(temporary, path)
}

pub fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME)
        .collect()
}

pub fn read_pictures(directory: &Path) -> Vec<Option<Placement>> {
    read(&directory.join(PICTURES_FILE))
}

impl Library {
    pub fn open(directory: &Path) -> Self {
        let stored: Vec<Option<Stored>> = read(&directory.join(POSITIONS_FILE));
        let positions = stored
            .into_iter()
            .take(POSITIONS.into())
            .map(|position| {
                position.map(|position| match position {
                    Stored::Position(position) => position,
                    Stored::Motors(pan, tilt) => Position {
                        pan,
                        tilt,
                        zoom: 100,
                        ..Position::default()
                    },
                })
            })
            .collect();
        let mut pictures = [None; PICTURES as usize];
        for (slot, placement) in pictures.iter_mut().zip(read_pictures(directory)) {
            *slot = placement;
        }
        Self {
            directory: Some(directory.to_path_buf()),
            positions,
            looks: read(&directory.join(LOOKS_FILE)),
            pictures,
            upload: Vec::new(),
        }
    }

    fn store(&self, file: &str, value: &impl Serialize) -> io::Result<()> {
        match &self.directory {
            Some(directory) => replace(&directory.join(file), &protocol::encode(value)?),
            None => Ok(()),
        }
    }

    pub fn positions(&self) -> &[Option<Position>] {
        &self.positions
    }

    pub fn position(&self, number: usize) -> Option<&Position> {
        self.positions.get(number)?.as_ref()
    }

    /// Keeps the name the position already had.
    pub fn save_position(
        &mut self,
        number: usize,
        (pan, tilt): (i32, i32),
        zoom: i16,
    ) -> io::Result<()> {
        if number >= POSITIONS.into() {
            return Err(io::Error::other("no such position"));
        }
        if self.positions.len() <= number {
            self.positions.resize(number + 1, None);
        }
        let name = self.position(number).map(|old| old.name.clone());
        self.positions[number] = Some(Position {
            name: name.unwrap_or_default(),
            pan,
            tilt,
            zoom,
        });
        self.store(POSITIONS_FILE, &self.positions)
    }

    pub fn rename_position(&mut self, number: usize, name: &str) -> io::Result<()> {
        let position = self
            .positions
            .get_mut(number)
            .and_then(Option::as_mut)
            .ok_or_else(|| io::Error::other("save the position first"))?;
        position.name = clean_name(name);
        self.store(POSITIONS_FILE, &self.positions)
    }

    pub fn delete_position(&mut self, number: usize) -> io::Result<()> {
        if let Some(position) = self.positions.get_mut(number) {
            *position = None;
        }
        while self.positions.last().is_some_and(Option::is_none) {
            self.positions.pop();
        }
        self.store(POSITIONS_FILE, &self.positions)
    }

    pub fn look_names(&self) -> Vec<String> {
        self.looks.iter().map(|look| look.name.clone()).collect()
    }

    pub fn look(&self, number: usize) -> Option<&Settings> {
        self.looks.get(number).map(|look| &look.settings)
    }

    /// A look of the same name is replaced.
    pub fn save_look(&mut self, name: &str, settings: Settings) -> io::Result<()> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(io::Error::other("a look needs a name"));
        }
        let look = Look { name, settings };
        match self.looks.iter().position(|old| old.name == look.name) {
            Some(number) => self.looks[number] = look,
            None if self.looks.len() < LOOKS => self.looks.push(look),
            None => return Err(io::Error::other("there is no room for more looks")),
        }
        self.store(LOOKS_FILE, &self.looks)
    }

    pub fn delete_look(&mut self, number: usize) -> io::Result<()> {
        if number < self.looks.len() {
            self.looks.remove(number);
        }
        self.store(LOOKS_FILE, &self.looks)
    }

    pub fn pictures(&self) -> Vec<Option<Placement>> {
        self.pictures.to_vec()
    }

    /// Takes a part of an upload; a part out of order drops it.
    pub fn receive(&mut self, part: usize, data: &[u8]) {
        if part == 0 {
            self.upload.clear();
        }
        if self.upload.len() == part * CHUNK && self.upload.len() + data.len() <= MAX_PICTURE {
            self.upload.extend_from_slice(data);
        } else {
            self.upload.clear();
        }
    }

    pub fn store_picture(
        &mut self,
        slot: usize,
        length: usize,
        placement: Placement,
    ) -> io::Result<()> {
        let upload = std::mem::take(&mut self.upload);
        if slot >= self.pictures.len() {
            return Err(io::Error::other("no such picture"));
        }
        if upload.len() != length || !upload.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(io::Error::other("the upload is incomplete"));
        }
        if let Some(directory) = &self.directory {
            replace(&picture_file(directory, slot), &upload)?;
        }
        self.pictures[slot] = Some(placement);
        self.store(PICTURES_FILE, &self.pictures)
    }

    pub fn place(&mut self, slot: usize, placement: Placement) -> io::Result<()> {
        let old = self
            .pictures
            .get_mut(slot)
            .and_then(Option::as_mut)
            .ok_or_else(|| io::Error::other("no such picture"))?;
        *old = placement;
        self.store(PICTURES_FILE, &self.pictures)
    }

    pub fn remove_picture(&mut self, slot: usize) -> io::Result<()> {
        if let Some(picture) = self.pictures.get_mut(slot) {
            *picture = None;
        }
        if let Some(directory) = &self.directory {
            let _ = fs::remove_file(picture_file(directory, slot));
        }
        self.store(PICTURES_FILE, &self.pictures)
    }
}
