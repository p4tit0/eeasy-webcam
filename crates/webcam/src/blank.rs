/// A black JPEG, in the 4:2:0 layout of the real frames: players drop a frame whose
/// layout changes and keep showing the last picture.
pub fn blank_jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut jpeg = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
    jpeg.extend([128; 64]);
    jpeg.extend([0xff, 0xc0, 0, 17, 8]);
    jpeg.extend(height.to_be_bytes());
    jpeg.extend(width.to_be_bytes());
    jpeg.extend([3, 1, 0x22, 0, 2, 0x11, 0, 3, 0x11, 0]);
    // DC: code 0 means no change, code 10 a four-bit change. AC: code 0 ends a block.
    jpeg.extend([0xff, 0xc4, 0, 21, 0x00, 1, 1]);
    jpeg.extend([0; 14]);
    jpeg.extend([0, 4]);
    jpeg.extend([0xff, 0xc4, 0, 20, 0x10, 1]);
    jpeg.extend([0; 16]);
    jpeg.extend([0xff, 0xda, 0, 12, 3, 1, 0, 2, 0, 3, 0, 0, 63, 0]);
    let units = usize::from(width.div_ceil(16)) * usize::from(height.div_ceil(16));
    // The first block steps the brightness down to black: 10, -8 as 0111, end.
    // Every other block then takes two zero bits.
    let bits = 7 + 2 * (6 * units - 1);
    let data = jpeg.len();
    jpeg.resize(data + bits.div_ceil(8), 0);
    jpeg[data] = 0b1001_1100;
    if bits % 8 != 0 {
        *jpeg.last_mut().expect("just extended") |= 0xff >> (bits % 8);
    }
    jpeg.extend([0xff, 0xd9]);
    jpeg
}
