use std::time::{Duration, Instant};

use webcam::{key_event, Action, Remote};

fn event(kind: u16, code: u16, value: i32) -> [u8; 16] {
    let mut event = [0; 16];
    event[8..10].copy_from_slice(&kind.to_le_bytes());
    event[10..12].copy_from_slice(&code.to_le_bytes());
    event[12..16].copy_from_slice(&value.to_le_bytes());
    event
}

#[test]
fn only_key_events_are_read() {
    assert_eq!(key_event(&event(1, 103, 1)), Some((103, 1)));
    assert_eq!(key_event(&event(0, 0, 0)), None);
}

#[test]
fn a_tap_of_an_arrow_is_one_step() {
    let now = Instant::now();
    let mut remote = Remote::default();
    assert_eq!(remote.key(105, 1, now), Some(Action::Step(-1, 0)));
    assert_eq!(remote.key(105, 0, now), None);
}

#[test]
fn a_held_arrow_moves_until_released() {
    let now = Instant::now();
    let mut remote = Remote::default();
    assert_eq!(remote.key(103, 1, now), Some(Action::Step(0, 1)));
    assert_eq!(remote.key(103, 2, now), Some(Action::Move(0, 900)));
    assert_eq!(remote.key(103, 2, now), None);
    assert_eq!(remote.key(103, 0, now), Some(Action::Release));
}

#[test]
fn other_keys_act_once_when_pressed() {
    let now = Instant::now();
    let mut remote = Remote::default();
    for (code, action) in [
        (28, Action::Centre),
        (30, Action::Tracking),
        (128, Action::Privacy),
        (15, Action::Mirror),
        (114, Action::Brightness(-8)),
        (115, Action::Brightness(8)),
    ] {
        assert_eq!(remote.key(code, 1, now), Some(action), "{code}");
        assert_eq!(remote.key(code, 0, now), None, "{code}");
    }
}

#[test]
fn holding_volume_keeps_changing_the_brightness() {
    let now = Instant::now();
    let mut remote = Remote::default();
    assert_eq!(remote.key(115, 2, now), Some(Action::Brightness(8)));
    assert_eq!(remote.key(30, 2, now), None);
}

#[test]
fn a_short_press_recalls_a_preset_and_a_long_one_saves_it() {
    let now = Instant::now();
    let mut remote = Remote::default();
    assert_eq!(remote.key(2, 1, now), None);
    let soon = now + Duration::from_millis(200);
    assert_eq!(remote.key(2, 0, soon), Some(Action::Recall(0)));
    remote.key(3, 1, now);
    let later = now + Duration::from_secs(3);
    assert_eq!(remote.key(3, 0, later), Some(Action::Save(1)));
    // A release without its press is ignored.
    assert_eq!(remote.key(3, 0, later), None);
}

#[test]
fn the_magnifier_keys_zoom_while_held() {
    let now = Instant::now();
    let mut remote = Remote::default();
    assert_eq!(remote.key(418, 1, now), Some(Action::Zoom(25)));
    assert_eq!(remote.key(418, 2, now), Some(Action::Zoom(25)));
    assert_eq!(remote.key(419, 1, now), Some(Action::Zoom(-25)));
    assert_eq!(remote.key(419, 0, now), None);
}
