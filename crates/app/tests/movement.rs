use std::time::{Duration, Instant};

use eeasy_app::movement::{stick, Arrows, Driver, TICK};
use protocol::Request;

#[test]
fn the_stick_is_proportional_outside_its_middle() {
    assert_eq!(stick((0.1, -0.1)), None);
    assert_eq!(stick((1.0, 0.0)), Some(Request::Move { pan: 60, tilt: 0 }));
    assert_eq!(
        stick((0.0, -1.0)),
        Some(Request::Move { pan: 0, tilt: -60 })
    );
    let Some(Request::Move { pan, .. }) = stick((0.5, 0.0)) else {
        panic!("no movement");
    };
    assert!((20..30).contains(&pan));
}

#[test]
fn the_motors_are_stopped_when_the_stick_is_let_go() {
    let now = Instant::now();
    let mut driver = Driver::default();
    assert_eq!(driver.update((0.0, 0.0), now), None);
    assert!(driver.update((1.0, 0.0), now).is_some());
    assert_eq!(driver.update((1.0, 0.0), now + TICK / 2), None);
    assert!(driver.update((1.0, 0.0), now + TICK).is_some());
    assert_eq!(driver.update((0.0, 0.0), now + TICK), Some(Request::Stop));
    assert_eq!(driver.update((0.0, 0.0), now + TICK * 2), None);
}

#[test]
fn a_tap_is_one_step_and_holding_moves_like_the_stick() {
    let now = Instant::now();
    let later = now + Duration::from_millis(500);
    let mut arrows = Arrows::default();
    let step = Some(Request::Move { pan: 0, tilt: 100 });
    assert_eq!(arrows.update((0, 1), 200, now), (step, (0.0, 0.0)));
    assert_eq!(arrows.update((0, 1), 200, now + TICK), (None, (0.0, 0.0)));
    assert_eq!(arrows.update((0, 1), 200, later), (None, (0.0, 1.0)));
    assert_eq!(arrows.update((0, 0), 200, later), (None, (0.0, 0.0)));
}
