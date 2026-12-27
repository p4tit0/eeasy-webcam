use webcam::bounded;

#[test]
fn movements_stop_at_the_measured_limits() {
    assert_eq!(bounded(3000, 900, (0, 0)), (2300, 300));
    assert_eq!(bounded(-3000, -900, (0, 0)), (-2300, -550));
    assert_eq!(bounded(100, -100, (0, 0)), (100, -100));
    assert_eq!(bounded(500, 0, (2300, 0)), (0, 0));
    // From outside the limits it can only come back.
    assert_eq!(bounded(100, 0, (2400, 0)), (-100, 0));
    assert_eq!(bounded(0, 0, (2400, 0)), (0, 0));
}
