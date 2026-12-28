//! Pictures to be drawn over the video: reading, adjusting and keeping them.

use std::io::{self, Cursor};
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use protocol::{Placement, MAX_PICTURE};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};

/// The video the camera composes on, and the largest side it accepts.
pub const FRAME: (u32, u32) = (1920, 1080);
const LARGEST: u32 = FRAME.0;
/// Percent of a side that cropping always leaves.
const LEAST_KEPT: u8 = 5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    /// Percent cut from the left, top, right and bottom.
    pub crop: [u8; 4],
    /// Degrees clockwise.
    pub rotation: i16,
    pub mirror: bool,
    pub flip: bool,
    /// The adjustments are from -100 to 100, except hue in degrees and sharpness
    /// from 0; all neutral at 0.
    pub brightness: i16,
    pub contrast: i16,
    pub saturation: i16,
    pub hue: i16,
    pub sharpness: i16,
    pub temperature: i16,
}

/// Reads a PNG, JPEG, WebP or SVG.
pub fn load(bytes: &[u8]) -> io::Result<RgbaImage> {
    let picture = match image::guess_format(bytes) {
        Ok(_) => image::load_from_memory(bytes)
            .map_err(io::Error::other)?
            .into_rgba8(),
        Err(_) => draw_svg(bytes)?,
    };
    Ok(shrink(picture, LARGEST))
}

fn draw_svg(bytes: &[u8]) -> io::Result<RgbaImage> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_data(bytes, &options).map_err(io::Error::other)?;
    let size = tree.size();
    let scale = LARGEST as f32 / size.width().max(size.height());
    let (width, height) = (
        (size.width() * scale).round().max(1.0) as u32,
        (size.height() * scale).round().max(1.0) as u32,
    );
    let mut pixmap =
        tiny_skia::Pixmap::new(width, height).ok_or_else(|| io::Error::other("empty drawing"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    RgbaImage::from_raw(width, height, pixels).ok_or_else(|| io::Error::other("empty drawing"))
}

/// Scales down, keeping the shape, until neither side is longer than `side`.
pub fn shrink(picture: RgbaImage, side: u32) -> RgbaImage {
    let longest = picture.width().max(picture.height());
    if longest <= side {
        return picture;
    }
    let scaled = |length: u32| (length * side / longest).max(1);
    imageops::resize(
        &picture,
        scaled(picture.width()),
        scaled(picture.height()),
        FilterType::Triangle,
    )
}

pub fn apply(source: &RgbaImage, edit: &Edit) -> RgbaImage {
    let mut picture = crop(source, edit.crop);
    if edit.mirror {
        imageops::flip_horizontal_in_place(&mut picture);
    }
    if edit.flip {
        imageops::flip_vertical_in_place(&mut picture);
    }
    picture = rotate(picture, edit.rotation);
    color(&mut picture, edit);
    if edit.sharpness > 0 {
        sharpen(&picture, f32::from(edit.sharpness) / 100.0)
    } else {
        picture
    }
}

fn crop(source: &RgbaImage, [left, top, right, bottom]: [u8; 4]) -> RgbaImage {
    let span = |length: u32, start: u8, end: u8| {
        let most = 100 - LEAST_KEPT;
        let start = start.min(most);
        let end = end.min(most - start);
        let from = length * u32::from(start) / 100;
        let to = length - length * u32::from(end) / 100;
        (from, (to - from).max(1))
    };
    let (x, width) = span(source.width(), left, right);
    let (y, height) = span(source.height(), top, bottom);
    imageops::crop_imm(source, x, y, width, height).to_image()
}

fn rotate(picture: RgbaImage, degrees: i16) -> RgbaImage {
    match degrees.rem_euclid(360) {
        0 => picture,
        90 => imageops::rotate90(&picture),
        180 => imageops::rotate180(&picture),
        270 => imageops::rotate270(&picture),
        degrees => rotate_freely(&picture, f32::from(degrees).to_radians()),
    }
}

/// The result is as large as the turned picture needs, clear around it.
fn rotate_freely(picture: &RgbaImage, angle: f32) -> RgbaImage {
    let (sin, cos) = angle.sin_cos();
    let (width, height) = (picture.width() as f32, picture.height() as f32);
    let turned = |a: f32, b: f32| (a * cos.abs() + b * sin.abs()).ceil().max(1.0) as u32;
    let (new_width, new_height) = (turned(width, height), turned(height, width));
    RgbaImage::from_fn(new_width, new_height, |x, y| {
        let dx = x as f32 + 0.5 - new_width as f32 / 2.0;
        let dy = y as f32 + 0.5 - new_height as f32 / 2.0;
        let from_x = dx * cos + dy * sin + width / 2.0 - 0.5;
        let from_y = dy * cos - dx * sin + height / 2.0 - 0.5;
        sample(picture, from_x, from_y)
    })
}

/// Between the four nearest pixels, weighted by how opaque they are.
fn sample(picture: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let (left, top) = (x.floor(), y.floor());
    let mut color = [0.0; 3];
    let mut alpha = 0.0;
    for (column, weight_x) in [(left, 1.0 - (x - left)), (left + 1.0, x - left)] {
        for (row, weight_y) in [(top, 1.0 - (y - top)), (top + 1.0, y - top)] {
            let inside = column >= 0.0
                && row >= 0.0
                && column < picture.width() as f32
                && row < picture.height() as f32;
            if !inside {
                continue;
            }
            let pixel = picture.get_pixel(column as u32, row as u32);
            let weight = weight_x * weight_y * f32::from(pixel[3]);
            for (sum, &value) in color.iter_mut().zip(&pixel.0) {
                *sum += f32::from(value) * weight;
            }
            alpha += weight;
        }
    }
    if alpha < 0.5 {
        return Rgba([0, 0, 0, 0]);
    }
    let [red, green, blue] = color.map(|sum| (sum / alpha).round() as u8);
    Rgba([red, green, blue, alpha.round() as u8])
}

fn color(picture: &mut RgbaImage, edit: &Edit) {
    let part = |value: i16| f32::from(value) / 100.0;
    let brightness = part(edit.brightness) * 255.0;
    let contrast = 1.0 + part(edit.contrast);
    let saturation = 1.0 + part(edit.saturation);
    let warmth = part(edit.temperature) * 0.3;
    let (sin, cos) = f32::from(edit.hue).to_radians().sin_cos();
    for pixel in picture.pixels_mut() {
        let [red, green, blue] = [pixel[0], pixel[1], pixel[2]].map(f32::from);
        // Hue and saturation act on the colour part of YIQ.
        let luma = 0.299 * red + 0.587 * green + 0.114 * blue;
        let i = 0.596 * red - 0.274 * green - 0.322 * blue;
        let q = 0.211 * red - 0.523 * green + 0.312 * blue;
        let (i, q) = (
            (i * cos - q * sin) * saturation,
            (i * sin + q * cos) * saturation,
        );
        let channels = [
            (luma + 0.956 * i + 0.621 * q) * (1.0 + warmth),
            luma - 0.272 * i - 0.647 * q,
            (luma - 1.106 * i + 1.703 * q) * (1.0 - warmth),
        ];
        for (target, value) in pixel.0.iter_mut().zip(channels) {
            let value = (value - 128.0) * contrast + 128.0 + brightness;
            *target = value.round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn sharpen(picture: &RgbaImage, amount: f32) -> RgbaImage {
    let (width, height) = picture.dimensions();
    RgbaImage::from_fn(width, height, |x, y| {
        let pixel = *picture.get_pixel(x, y);
        let near = [
            picture.get_pixel(x.saturating_sub(1), y),
            picture.get_pixel((x + 1).min(width - 1), y),
            picture.get_pixel(x, y.saturating_sub(1)),
            picture.get_pixel(x, (y + 1).min(height - 1)),
        ];
        let mut result = pixel;
        for channel in 0..3 {
            let around: f32 = near.iter().map(|other| f32::from(other[channel])).sum();
            let center = f32::from(pixel[channel]);
            let value = center + amount * (4.0 * center - around);
            result[channel] = value.round().clamp(0.0, 255.0) as u8;
        }
        result
    })
}

/// The PNG to send for a picture drawn `width` thousandths of the video wide.
pub fn pack(picture: &RgbaImage, width: u16) -> io::Result<Vec<u8>> {
    let wanted = (FRAME.0 * u32::from(width) / 1000).clamp(1, LARGEST);
    let mut picture = if picture.width() > wanted {
        let height = (picture.height() * wanted / picture.width()).max(1);
        imageops::resize(picture, wanted, height, FilterType::Triangle)
    } else {
        picture.clone()
    };
    picture = shrink(picture, LARGEST);
    loop {
        let mut bytes = Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .map_err(io::Error::other)?;
        let bytes = bytes.into_inner();
        if bytes.len() <= MAX_PICTURE {
            return Ok(bytes);
        }
        let side = picture.width().max(picture.height()) * 4 / 5;
        picture = shrink(picture, side.max(1));
    }
}

/// Where a picture of the given size shows: left, top, width and height, in
/// thousandths of the video.
pub fn outline(placement: Placement, (width, height): (u32, u32)) -> [f32; 4] {
    let wide = f32::from(placement.width);
    let tall = wide * height as f32 / width.max(1) as f32 * FRAME.0 as f32 / FRAME.1 as f32;
    let anchor = |index: u8| f32::from(index) / 2.0;
    [
        f32::from(placement.x) - wide * anchor(placement.anchor % 3),
        f32::from(placement.y) - tall * anchor(placement.anchor / 3),
        wide,
        tall,
    ]
}

/// The same place on the video described from another point of the picture.
pub fn reanchor(placement: Placement, anchor: u8, size: (u32, u32)) -> Placement {
    let [left, top, width, height] = outline(placement, size);
    let at = |start: f32, length: f32, index: u8| {
        (start + length * f32::from(index) / 2.0)
            .round()
            .clamp(0.0, 1000.0) as u16
    };
    Placement {
        x: at(left, width, anchor % 3),
        y: at(top, height, anchor / 3),
        anchor,
        ..placement
    }
}

/// What the PC keeps of the picture of a slot, so that it can be edited again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub name: String,
    pub edit: Edit,
    /// Width it was last sent for.
    pub width: u16,
}

fn files(directory: &Path, slot: u8) -> (PathBuf, PathBuf) {
    let base = directory.join("pictures");
    (
        base.join(format!("{slot}.original")),
        base.join(format!("{slot}.json")),
    )
}

pub fn keep(directory: &Path, slot: u8, original: &[u8], kept: &Kept) -> io::Result<()> {
    let (source, details) = files(directory, slot);
    std::fs::create_dir_all(directory.join("pictures"))?;
    std::fs::write(source, original)?;
    std::fs::write(details, serde_json::to_vec(kept)?)
}

pub fn kept(directory: &Path, slot: u8) -> Option<(Vec<u8>, Kept)> {
    let (source, details) = files(directory, slot);
    let kept = serde_json::from_slice(&std::fs::read(details).ok()?).ok()?;
    Some((std::fs::read(source).ok()?, kept))
}

pub fn forget(directory: &Path, slot: u8) {
    let (source, details) = files(directory, slot);
    // Missing files are what is wanted.
    let _ = std::fs::remove_file(source);
    let _ = std::fs::remove_file(details);
}
