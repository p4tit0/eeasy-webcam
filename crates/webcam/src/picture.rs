//! Lays a picture out on the video as the pixels of an overlay.

use std::io::{self, Read};

use protocol::Placement;

use crate::Bitmap;

// Overlay areas of multiples of this are known to work.
const ALIGN: i64 = 16;

/// Pixels as ARGB, row by row.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

/// Where the overlay goes and what it shows.
pub struct Placed {
    pub x: u32,
    pub y: u32,
    pub bitmap: Bitmap,
}

pub fn decode(input: impl Read, limit: u32) -> io::Result<Picture> {
    let mut decoder = png::Decoder::new(input);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(io::Error::other)?;
    let (width, height) = reader.info().size();
    if width == 0 || height == 0 || width > limit || height > limit {
        return Err(io::Error::other("the picture is too large"));
    }
    let mut bytes = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut bytes).map_err(io::Error::other)?;
    bytes.truncate(frame.buffer_size());
    let channels = frame.color_type.samples();
    let pixels = bytes
        .chunks_exact(channels)
        .map(|pixel| {
            let [red, green, blue, alpha] = match *pixel {
                [gray] => [gray, gray, gray, 255],
                [gray, alpha] => [gray, gray, gray, alpha],
                [red, green, blue] => [red, green, blue, 255],
                [red, green, blue, alpha, ..] => [red, green, blue, alpha],
                _ => [0; 4],
            };
            u32::from_be_bytes([alpha, red, green, blue])
        })
        .collect();
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

/// Averages the pixels of the source that fall on each pixel of the result.
fn scaled(picture: &Picture, column: i64, row: i64, width: i64, height: i64) -> u32 {
    let span = |at: i64, size: i64, source: u32| {
        let source = i64::from(source);
        let from = at * source / size;
        from..((at + 1) * source / size).max(from + 1)
    };
    let (mut alpha, mut colors, mut count) = (0u64, [0u64; 3], 0u64);
    for y in span(row, height, picture.height) {
        for x in span(column, width, picture.width) {
            let pixel = picture.pixels[(y * i64::from(picture.width) + x) as usize];
            let [a, rgb @ ..] = pixel.to_be_bytes();
            alpha += u64::from(a);
            for (sum, color) in colors.iter_mut().zip(rgb) {
                // Weighted, so that transparent pixels do not tint the edges.
                *sum += u64::from(color) * u64::from(a);
            }
            count += 1;
        }
    }
    if alpha == 0 {
        return 0;
    }
    let [red, green, blue] = colors.map(|sum| (sum / alpha) as u8);
    u32::from_be_bytes([(alpha / count) as u8, red, green, blue])
}

/// `None` when nothing of the picture would be on the video.
pub fn place(picture: &Picture, placement: Placement, frame: (u32, u32)) -> Option<Placed> {
    let (frame_width, frame_height) = (i64::from(frame.0), i64::from(frame.1));
    let width = (frame_width * i64::from(placement.width.clamp(10, 1000)) / 1000).max(1);
    let height = (width * i64::from(picture.height) / i64::from(picture.width)).max(1);
    let anchor = i64::from(placement.anchor.min(8));
    let left = frame_width * i64::from(placement.x.min(1000)) / 1000 - width * (anchor % 3) / 2;
    let top = frame_height * i64::from(placement.y.min(1000)) / 1000 - height * (anchor / 3) / 2;
    // The part that is on the video, in an area aligned as the hardware wants.
    let start = |edge: i64| edge.max(0) / ALIGN * ALIGN;
    let end = |edge: i64, limit: i64| (edge.min(limit) + ALIGN - 1) / ALIGN * ALIGN;
    let (x, y) = (start(left), start(top));
    let right = end(left + width, frame_width).min(frame_width / ALIGN * ALIGN);
    let bottom = end(top + height, frame_height).min(frame_height / ALIGN * ALIGN);
    if right <= x || bottom <= y {
        return None;
    }
    let (area_width, area_height) = (right - x, bottom - y);
    let mut pixels = vec![0; (area_width * area_height) as usize];
    for row in (y - top).max(0)..(bottom - top).min(height) {
        for column in (x - left).max(0)..(right - left).min(width) {
            let at = (row + top - y) * area_width + column + left - x;
            pixels[at as usize] = scaled(picture, column, row, width, height);
        }
    }
    Some(Placed {
        x: x as u32,
        y: y as u32,
        bitmap: Bitmap {
            width: area_width as u32,
            height: area_height as u32,
            pixels,
        },
    })
}
