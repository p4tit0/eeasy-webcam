use protocol::Settings;
use uvc::Control;
use webcam::{load, save, Command, Session};

fn settings(brightness: i16, mirror: bool) -> Settings {
    Settings {
        brightness: Some(brightness),
        mirror: Some(mirror),
        ..Settings::default()
    }
}

#[test]
fn applied_settings_are_clamped_and_reported() {
    let mut session = Session::new();
    let commands = session.apply(&settings(500, true));
    assert_eq!(
        commands,
        [
            Command::Control(Control::Brightness, 64),
            Command::Mirror(true, false)
        ]
    );
    assert_eq!(session.settings(), &settings(64, true));
    let effective = session.effective();
    assert_eq!(effective.contrast, Some(128));
    assert_eq!(effective.flip, Some(false));
}

#[test]
fn host_reads_back_a_loaded_value() {
    let mut session = Session::new();
    session.apply(&settings(-5, false));
    let get_brightness = [0xa1, 0x81, 0x00, 0x02, 0x00, 0x02, 2, 0];
    assert_eq!(
        session.setup(&get_brightness),
        uvc::Reply::Data(vec![0xfb, 0xff])
    );
}

#[test]
fn restore_returns_every_default() {
    let mut session = Session::new();
    session.apply(&settings(20, true));
    let commands = session.restore();
    assert!(commands.contains(&Command::Control(Control::Brightness, 0)));
    assert!(commands.contains(&Command::Mirror(false, false)));
    assert_eq!(session.settings(), &Settings::default());
    assert_eq!(session.effective().brightness, Some(0));
}

#[test]
fn commands_cross_the_pipe_as_text() {
    for command in [
        Command::Control(Control::Sharpness, 8),
        Command::Control(Control::Hue, -90),
        Command::Mirror(true, false),
    ] {
        assert_eq!(Command::parse(&command.to_string()), Some(command));
    }
    assert_eq!(Command::parse("99 1"), None);
    assert_eq!(Command::parse("mirror 1"), None);
}

#[test]
fn settings_survive_a_save() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    assert_eq!(load(&path), Settings::default());
    save(&path, &settings(9, true)).unwrap();
    assert_eq!(load(&path), settings(9, true));
    std::fs::write(&path, "{broken").unwrap();
    assert_eq!(load(&path), Settings::default());
}
