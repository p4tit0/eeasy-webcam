use protocol::Settings;
use webcam::{Command, Session};

#[test]
fn privacy_is_a_setting_that_restore_turns_off() {
    let mut session = Session::new();
    assert_eq!(session.effective().privacy, Some(false));
    let on = Settings {
        privacy: Some(true),
        ..Settings::default()
    };
    assert_eq!(session.apply(&on), [Command::Privacy(true)]);
    assert_eq!(session.settings().privacy, Some(true));
    assert!(session.restore().contains(&Command::Privacy(false)));
    assert_eq!(session.settings().privacy, None);
}
