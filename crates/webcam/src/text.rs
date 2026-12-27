//! Draws a line of text as ARGB pixels: white letters with a black edge.

use ab_glyph::{point, Font, ScaleFont};

// Overlay areas of multiples of this are known to work.
const ALIGN: u32 = 16;

pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

/// Characters that would pass `max_width` are left out.
pub fn render(font: &impl Font, text: &str, size: f32, max_width: u32) -> Option<Bitmap> {
    let scaled = font.as_scaled(size);
    let radius = (size / 18.0).round().max(1.0) as u32;
    let mut caret = radius as f32;
    let mut glyphs = Vec::new();
    for character in text.chars() {
        let mut glyph = scaled.scaled_glyph(character);
        let next = caret + scaled.h_advance(glyph.id);
        if next + radius as f32 > max_width as f32 {
            break;
        }
        glyph.position = point(caret, radius as f32 + scaled.ascent());
        glyphs.push(glyph);
        caret = next;
    }
    if glyphs.is_empty() {
        return None;
    }
    let aligned = |length: f32| (length.ceil() as u32).next_multiple_of(ALIGN);
    let width = aligned(caret + radius as f32).min(max_width / ALIGN * ALIGN);
    let height = aligned(scaled.height() + 2.0 * radius as f32);
    let mut coverage = vec![0u8; (width * height) as usize];
    for glyph in glyphs {
        let Some(outline) = scaled.outline_glyph(glyph) else {
            continue;
        };
        let bounds = outline.px_bounds();
        outline.draw(|x, y, value| {
            let x = bounds.min.x as i32 + x as i32;
            let y = bounds.min.y as i32 + y as i32;
            if (0..width as i32).contains(&x) && (0..height as i32).contains(&y) {
                let pixel = &mut coverage[(y as u32 * width + x as u32) as usize];
                *pixel = pixel.saturating_add((value.clamp(0.0, 1.0) * 255.0) as u8);
            }
        });
    }
    Some(Bitmap {
        width,
        height,
        pixels: outlined(&coverage, width, radius),
    })
}

/// The edge is the coverage spread `radius` pixels around.
pub fn outlined(coverage: &[u8], width: u32, radius: u32) -> Vec<u32> {
    let (width, radius) = (width as isize, radius as isize);
    let height = coverage.len() as isize / width;
    let mut pixels = Vec::with_capacity(coverage.len());
    for y in 0..height {
        for x in 0..width {
            let mut edge = 0;
            for near_y in (y - radius).max(0)..=(y + radius).min(height - 1) {
                for near_x in (x - radius).max(0)..=(x + radius).min(width - 1) {
                    edge = edge.max(coverage[(near_y * width + near_x) as usize]);
                }
            }
            let ink = u32::from(coverage[(y * width + x) as usize]);
            let alpha = u32::from(edge).max(ink);
            let gray = (ink * 255).checked_div(alpha).unwrap_or(0);
            pixels.push(alpha << 24 | gray << 16 | gray << 8 | gray);
        }
    }
    pixels
}
