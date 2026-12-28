use eeasy_app::editor::{self, apply, load, outline, pack, reanchor, Edit, Kept};
use eeasy_app::i18n::Language;
use image::{Rgba, RgbaImage};
use protocol::Placement;

const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

fn pair() -> RgbaImage {
    RgbaImage::from_fn(2, 1, |x, _| if x == 0 { RED } else { BLUE })
}

#[test]
fn no_change_leaves_the_picture_as_it_was() {
    let picture = pair();
    assert_eq!(apply(&picture, &Edit::default()), picture);
}

#[test]
fn geometry_edits_move_the_pixels() {
    let mirrored = apply(
        &pair(),
        &Edit {
            mirror: true,
            ..Edit::default()
        },
    );
    assert_eq!(*mirrored.get_pixel(0, 0), BLUE);
    let turned = apply(
        &pair(),
        &Edit {
            rotation: 90,
            ..Edit::default()
        },
    );
    assert_eq!(turned.dimensions(), (1, 2));
    assert_eq!(*turned.get_pixel(0, 0), RED);
    let cropped = apply(
        &pair(),
        &Edit {
            crop: [50, 0, 0, 0],
            ..Edit::default()
        },
    );
    assert_eq!(cropped.dimensions(), (1, 1));
    assert_eq!(*cropped.get_pixel(0, 0), BLUE);
    let tilted = apply(
        &RgbaImage::from_pixel(10, 10, RED),
        &Edit {
            rotation: 45,
            ..Edit::default()
        },
    );
    assert_eq!(tilted.dimensions(), (15, 15));
    assert_eq!(tilted.get_pixel(0, 0)[3], 0);
    assert_eq!(*tilted.get_pixel(7, 7), RED);
}

#[test]
fn color_edits_change_the_values_and_keep_the_alpha() {
    let picture = RgbaImage::from_pixel(1, 1, Rgba([200, 100, 50, 77]));
    let edited = |edit| *apply(&picture, &edit).get_pixel(0, 0);
    let grey = edited(Edit {
        saturation: -100,
        ..Edit::default()
    });
    assert_eq!((grey[0], grey[1], grey[2], grey[3]), (124, 124, 124, 77));
    let warm = edited(Edit {
        temperature: 100,
        ..Edit::default()
    });
    assert!(warm[0] > 250 && warm[2] < 40);
    let flat = edited(Edit {
        contrast: -100,
        ..Edit::default()
    });
    assert_eq!(flat.0, [128, 128, 128, 77]);
}

#[test]
fn drawings_and_photos_are_read() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#f00"/></svg>"##;
    let drawn = load(svg).unwrap();
    assert_eq!(drawn.dimensions(), (1920, 960));
    assert_eq!(*drawn.get_pixel(100, 100), RED);
    let png = pack(&pair(), 1000).unwrap();
    assert_eq!(load(&png).unwrap(), pair());
    assert!(load(b"not a picture").is_err());
}

#[test]
fn what_is_sent_is_no_wider_than_it_is_shown() {
    let large = RgbaImage::from_pixel(1000, 500, RED);
    let sent = load(&pack(&large, 250).unwrap()).unwrap();
    assert_eq!(sent.dimensions(), (480, 240));
}

#[test]
fn changing_the_anchor_keeps_the_picture_in_place() {
    let placement = Placement::default();
    let size = (100, 100);
    let moved = reanchor(placement, 0, size);
    assert_eq!(moved.anchor, 0);
    for (before, after) in outline(placement, size).iter().zip(outline(moved, size)) {
        assert!((before - after).abs() <= 1.0);
    }
}

#[test]
fn pictures_are_kept_until_forgotten() {
    let directory = tempfile::tempdir().unwrap();
    let kept = Kept {
        name: "logo.svg".to_string(),
        width: 250,
        ..Kept::default()
    };
    editor::keep(directory.path(), 1, b"bytes", &kept).unwrap();
    assert_eq!(
        editor::kept(directory.path(), 1),
        Some((b"bytes".to_vec(), kept))
    );
    editor::forget(directory.path(), 1);
    assert_eq!(editor::kept(directory.path(), 1), None);
}

#[test]
fn the_language_follows_the_locale() {
    assert_eq!(Language::of_locale("pt-BR"), Language::Portuguese);
    assert_eq!(Language::of_locale("de-DE"), Language::English);
    assert_eq!(Language::English.pick("sim", "yes"), "yes");
}
