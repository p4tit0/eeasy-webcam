use std::time::{Duration, Instant};

use vendor::detector::Detections;
use webcam::{select, Target, Tracker, TrackingMode as Mode};

fn entry(words: usize, x1: u32, y1: u32, x2: u32, y2: u32) -> Vec<u32> {
    let mut entry = vec![0; words];
    entry[1..5].copy_from_slice(&[x1, y1, x2, y2]);
    entry
}

fn centred(x: i32, y: i32) -> Option<Target> {
    Some(Target {
        x1: x - 100,
        y1: y - 100,
        x2: x + 100,
        y2: y + 100,
    })
}

#[test]
fn each_mode_follows_the_largest_of_its_kind() {
    let mut found = Detections::default();
    found.lists[0] = vec![entry(12, 0, 0, 100, 500), entry(12, 200, 100, 800, 1000)];
    found.lists[2] = vec![entry(11, 900, 300, 1200, 600)];
    assert_eq!(select(Mode::Off, &found), None);
    assert_eq!(
        select(Mode::Person, &found),
        Some(Target {
            x1: 200,
            y1: 280,
            x2: 800,
            y2: 280
        })
    );
    // Without a face, the head stands in for it.
    assert_eq!(
        select(Mode::Face, &found),
        Some(Target {
            x1: 900,
            y1: 300,
            x2: 1200,
            y2: 600
        })
    );
}

#[test]
fn the_camera_turns_towards_the_target() {
    let now = Instant::now();
    let mut tracker = Tracker::new((0, 0));
    assert_eq!(tracker.update(centred(944, 480), (0, 0), now), None);
    let (pan, tilt) = tracker.update(centred(1700, 900), (0, 0), now).unwrap();
    assert!(pan > 0 && tilt < 0, "{pan} {tilt}");
    let (pan, tilt) = tracker.update(centred(100, 120), (0, 0), now).unwrap();
    assert!(pan < 0 && tilt > 0, "{pan} {tilt}");
}

#[test]
fn it_stops_once_when_the_target_is_centred_or_gone() {
    let now = Instant::now();
    let mut tracker = Tracker::new((0, 0));
    tracker.update(centred(1700, 480), (0, 0), now);
    assert_eq!(
        tracker.update(centred(944, 480), (90, 0), now),
        Some((0, 0))
    );
    assert_eq!(tracker.update(None, (90, 0), now), None);
}

#[test]
fn it_stays_near_where_it_was_pointed() {
    let now = Instant::now();
    let mut tracker = Tracker::new((0, 0));
    let (pan, _) = tracker.update(centred(1800, 480), (1990, 0), now).unwrap();
    assert_eq!(pan, 10);
}

#[test]
fn a_manual_movement_pauses_and_moves_the_window() {
    let now = Instant::now();
    let mut tracker = Tracker::new((0, 0));
    tracker.moved(3000, 0, now);
    assert_eq!(tracker.update(centred(1800, 480), (3000, 0), now), None);
    let later = now + Duration::from_secs(4);
    assert!(
        tracker
            .update(centred(1800, 480), (3000, 0), later)
            .unwrap()
            .0
            > 0
    );
}
