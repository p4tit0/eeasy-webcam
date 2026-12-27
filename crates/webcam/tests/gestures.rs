use webcam::{Action, Gestures};

fn feed(gestures: &mut Gestures, codes: &[u32]) -> Vec<Action> {
    codes
        .iter()
        .filter_map(|&code| gestures.seen(code))
        .collect()
}

#[test]
fn a_held_gesture_acts_once() {
    let mut gestures = Gestures::default();
    assert_eq!(feed(&mut gestures, &[1; 40]), [Action::ToggleTracking]);
}

#[test]
fn each_gesture_has_its_action() {
    for (code, action) in [(1, Action::ToggleTracking), (3, Action::Privacy)] {
        assert_eq!(feed(&mut Gestures::default(), &[code; 10]), [action]);
    }
}

#[test]
fn stray_readings_are_ignored_but_gaps_are_tolerated() {
    let mut gestures = Gestures::default();
    assert_eq!(feed(&mut Gestures::default(), &[2; 20]), []);
    let stray = [3, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0];
    assert_eq!(feed(&mut gestures, &stray), []);
    let patchy = [3, 0, 3, 0, 0, 3, 0, 3, 0, 3];
    assert_eq!(feed(&mut gestures, &patchy), [Action::Privacy]);
}

#[test]
fn the_hand_has_to_leave_before_the_next_gesture() {
    let mut gestures = Gestures::default();
    feed(&mut gestures, &[1; 10]);
    let flicker = [1, 0, 0, 0, 1, 1, 1, 1, 1];
    assert_eq!(feed(&mut gestures, &flicker), []);
    feed(&mut gestures, &[0; 10]);
    assert_eq!(feed(&mut gestures, &[1; 10]), [Action::ToggleTracking]);
}
