use uvc::Control;
use vendor::image::{Attribute, Patch};
use webcam::Image;

fn patch(image: &mut Image, control: Control, value: i16) -> Patch {
    image.apply(control, value).expect("a patch")
}

fn gains(patch: &Patch) -> (f32, f32) {
    let gain = |at: usize| f32::from_le_bytes(patch.bytes[at..at + 4].try_into().unwrap());
    (gain(4), gain(16))
}

#[test]
fn effect_controls_go_to_their_field() {
    let mut image = Image::default();
    for (control, value, offset, bytes) in [
        (Control::Contrast, 200, 0, vec![200]),
        (Control::Saturation, 0, 1, vec![0]),
        (Control::Brightness, -10, 2, vec![0xf6]),
        (Control::Hue, -90, 3, vec![0xa6]),
        (Control::Sharpness, 2, 4, vec![0x00, 0xfe]),
        (Control::Sharpness, 8, 4, vec![0xff, 0x03]),
    ] {
        let patch = patch(&mut image, control, value);
        assert_eq!(patch.attribute, Attribute::Effect);
        assert_eq!((patch.offset, patch.bytes), (offset, bytes), "{control:?}");
    }
}

#[test]
fn power_line_goes_to_exposure() {
    let patch = patch(&mut Image::default(), Control::PowerLine, 2);
    assert_eq!(patch.attribute, Attribute::Exposure);
    assert_eq!((patch.offset, patch.bytes), (8, vec![2, 0, 0, 0]));
}

#[test]
fn backlight_compensation_changes_nothing() {
    assert!(Image::default()
        .apply(Control::BacklightCompensation, 0)
        .is_none());
}

#[test]
fn temperature_is_kept_while_balance_is_automatic() {
    let patch = patch(&mut Image::default(), Control::WhiteBalance, 6500);
    assert_eq!(patch.attribute, Attribute::WhiteBalance);
    assert_eq!(patch.bytes, [1, 0, 0, 0]);
}

#[test]
fn manual_balance_follows_the_temperature() {
    let mut image = Image::default();
    let start = patch(&mut image, Control::WhiteBalanceAuto, 0);
    assert_eq!(start.bytes.len(), 20);
    assert_eq!(start.bytes[..4], [0; 4]);

    let warm = gains(&patch(&mut image, Control::WhiteBalance, 2800));
    let cold = gains(&patch(&mut image, Control::WhiteBalance, 6500));
    assert!(warm.0 < gains(&start).0 && gains(&start).0 < cold.0);
    assert!(warm.1 > gains(&start).1 && gains(&start).1 > cold.1);

    assert_eq!(
        patch(&mut image, Control::WhiteBalanceAuto, 1).bytes,
        [1, 0, 0, 0]
    );
}
