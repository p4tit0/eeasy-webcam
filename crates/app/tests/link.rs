use eeasy_app::coalesce;
use protocol::{Request, Settings};

fn set(brightness: Option<i16>, mirror: Option<bool>) -> Request {
    Request::Set(Settings {
        brightness,
        mirror,
        ..Settings::default()
    })
}

#[test]
fn waiting_changes_are_sent_together_with_the_newest_values() {
    let waiting = vec![
        set(Some(1), None),
        set(None, Some(true)),
        set(Some(9), None),
    ];
    assert_eq!(coalesce(waiting), [set(Some(9), Some(true))]);
}

#[test]
fn other_requests_keep_their_place() {
    let waiting = vec![set(Some(1), None), Request::Restore, set(Some(2), None)];
    assert_eq!(coalesce(waiting.clone()), waiting);
}
