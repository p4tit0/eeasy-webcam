use protocol::{decode, Response, Settings};
use webcam::{zoom_rect, Command, Session};

#[test]
fn the_crop_stays_centred() {
    assert_eq!(zoom_rect(100), [0, 0, 2560, 1440]);
    assert_eq!(zoom_rect(200), [640, 360, 1280, 720]);
    assert_eq!(zoom_rect(400), [960, 540, 640, 360]);
    assert_eq!(zoom_rect(i16::MAX), zoom_rect(400));
}

#[test]
fn zoom_is_clamped_and_kept() {
    let mut session = Session::new();
    let commands = session.apply(&Settings {
        zoom: Some(900),
        ..Settings::default()
    });
    assert_eq!(commands, [Command::Zoom(400)]);
    assert!(session.commands().contains(&Command::Zoom(400)));
    assert_eq!(Command::parse("zoom 400"), Some(Command::Zoom(400)));
    let (response, _) = session.request(br#""Get""#);
    let Ok(Response::Settings(settings)) = decode(&response) else {
        panic!("no settings");
    };
    assert_eq!(settings.zoom, Some(400));
    assert!(session.restore().contains(&Command::Zoom(100)));
}
