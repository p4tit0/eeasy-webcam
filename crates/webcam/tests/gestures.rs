use webcam::{gesture_action, Action, Gestures};

fn feed(gestures: &mut Gestures, codes: &[u32]) -> Vec<usize> {
    codes
        .iter()
        .filter_map(|&code| gestures.seen(code))
        .collect()
}

#[test]
fn a_held_gesture_acts_once() {
    let mut gestures = Gestures::default();
    assert_eq!(feed(&mut gestures, &[1; 40]), [0]);
}

#[test]
fn every_known_gesture_is_told_apart() {
    for (code, gesture) in [(1, 0), (2, 1), (3, 2), (4, 3), (9, 4)] {
        assert_eq!(feed(&mut Gestures::default(), &[code; 10]), [gesture]);
    }
}

#[test]
fn an_action_can_be_none() {
    assert_eq!(gesture_action(0), None);
    assert_eq!(gesture_action(2), Some(Action::Privacy));
    assert_eq!(gesture_action(200), None);
}

#[test]
fn stray_readings_are_ignored_but_gaps_are_tolerated() {
    let mut gestures = Gestures::default();
    assert_eq!(feed(&mut Gestures::default(), &[5; 20]), [0usize; 0]);
    let stray = [3, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0];
    assert_eq!(feed(&mut gestures, &stray), [0usize; 0]);
    let patchy = [3, 0, 3, 0, 0, 3, 0, 3, 0, 3];
    assert_eq!(feed(&mut gestures, &patchy), [2]);
}

#[test]
fn the_hand_has_to_leave_before_the_next_gesture() {
    let mut gestures = Gestures::default();
    feed(&mut gestures, &[1; 10]);
    let flicker = [1, 0, 0, 0, 1, 1, 1, 1, 1];
    assert_eq!(feed(&mut gestures, &flicker), [0usize; 0]);
    feed(&mut gestures, &[0; 10]);
    assert_eq!(feed(&mut gestures, &[1; 10]), [0]);
}
