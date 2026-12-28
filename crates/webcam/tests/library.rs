use std::io::Cursor;

use protocol::{Placement, Settings, CHUNK};
use webcam::{decode_picture, place, Library, Picture};

#[test]
fn positions_keep_their_names_and_survive_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("presets.json"), "[[10,-20],null]").unwrap();
    let mut library = Library::open(directory.path());
    let old = library.position(0).unwrap();
    assert_eq!((old.pan, old.tilt, old.zoom), (10, -20, 100));
    library.rename_position(0, "Mesa\n").unwrap();
    library.save_position(0, (1, 2), 250).unwrap();
    library.save_position(4, (3, 4), 100).unwrap();
    assert!(library.rename_position(2, "vazia").is_err());
    assert!(library.save_position(8, (0, 0), 100).is_err());

    let mut library = Library::open(directory.path());
    let first = library.position(0).unwrap();
    assert_eq!(
        (first.name.as_str(), first.pan, first.zoom),
        ("Mesa", 1, 250)
    );
    library.delete_position(4).unwrap();
    assert_eq!(library.positions().len(), 1);
}

#[test]
fn looks_are_replaced_by_name_and_limited() {
    let mut library = Library::default();
    for name in ["a", "b", "c", "d", "e", "f", "a"] {
        library.save_look(name, Settings::default()).unwrap();
    }
    assert_eq!(library.look_names().len(), 6);
    assert!(library.save_look("g", Settings::default()).is_err());
    assert!(library.save_look("", Settings::default()).is_err());
    library.delete_look(0).unwrap();
    assert_eq!(library.look_names()[0], "b");
}

fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(rgba)
        .unwrap();
    bytes
}

#[test]
fn a_picture_is_stored_only_when_it_arrives_whole() {
    let directory = tempfile::tempdir().unwrap();
    let mut library = Library::open(directory.path());
    let mut picture = png(1, 1, &[1, 2, 3, 4]);
    picture.resize(CHUNK + 10, 0);
    let length = picture.len();
    let send = |library: &mut Library| {
        for (part, data) in picture.chunks(CHUNK).enumerate() {
            library.receive(part, data);
        }
    };
    library.receive(1, &picture[CHUNK..]);
    assert!(library
        .store_picture(0, length, Placement::default())
        .is_err());
    send(&mut library);
    library
        .store_picture(0, length, Placement::default())
        .unwrap();
    assert_eq!(
        Library::open(directory.path()).pictures()[0],
        Some(Placement::default())
    );
    send(&mut library);
    assert!(library
        .store_picture(3, length, Placement::default())
        .is_err());
    library.remove_picture(0).unwrap();
    assert_eq!(library.pictures()[0], None);
}

#[test]
fn pictures_are_decoded_as_argb() {
    let bytes = png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 128]);
    let picture = decode_picture(Cursor::new(bytes.clone()), 16).unwrap();
    assert_eq!(picture.pixels, [0xffff_0000, 0x8000_00ff]);
    assert!(decode_picture(Cursor::new(bytes), 1).is_err());
}

#[test]
fn a_picture_goes_where_its_anchor_is_put() {
    let white = Picture {
        width: 10,
        height: 10,
        pixels: vec![u32::MAX; 100],
    };
    let at = |x, y, anchor| Placement {
        x,
        y,
        anchor,
        width: 100,
        shown: true,
    };
    let frame = (1920, 1080);
    let top_left = place(&white, at(0, 0, 0), frame).unwrap();
    assert_eq!((top_left.x, top_left.y), (0, 0));
    assert_eq!((top_left.bitmap.width, top_left.bitmap.height), (192, 192));

    let bottom_right = place(&white, at(1000, 1000, 8), frame).unwrap();
    assert!(bottom_right.x + bottom_right.bitmap.width <= 1920);
    assert!(bottom_right.y + bottom_right.bitmap.height <= 1080);
    assert_eq!(bottom_right.x, 1728);

    // Half of it is off the video.
    let half = place(&white, at(0, 500, 4), frame).unwrap();
    assert_eq!((half.x, half.bitmap.width), (0, 96));
    assert!(place(&white, at(0, 0, 8), frame).is_none());
}

#[test]
fn the_part_of_the_area_outside_the_picture_is_clear() {
    let white = Picture {
        width: 1,
        height: 1,
        pixels: vec![u32::MAX],
    };
    let placement = Placement {
        x: 10,
        y: 10,
        anchor: 0,
        width: 25,
        shown: true,
    };
    let placed = place(&white, placement, (1000, 1000)).unwrap();
    assert_eq!((placed.x, placed.y), (0, 0));
    assert_eq!(placed.bitmap.pixels[0], 0);
    let inside = 10 * placed.bitmap.width + 10;
    assert_eq!(placed.bitmap.pixels[inside as usize], u32::MAX);
}
