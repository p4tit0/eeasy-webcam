use protocol::{decode, Response, Settings};
use webcam::{zoom_rect, Command, Session};

#[test]
fn the_crop_stays_centred_and_inside_the_frame() {
    assert_eq!(zoom_rect(200, (2560, 1440)), [640, 360, 1280, 720]);
    assert_eq!(zoom_rect(200, (1920, 1080)), [480, 272, 960, 536]);
    for frame in [(1280, 720), (1920, 1080), (2560, 1440)] {
        for percent in 100..=400 {
            let [left, top, width, height] = zoom_rect(percent, frame);
            assert!(left + width <= frame.0 && top + height <= frame.1);
        }
        assert_eq!(zoom_rect(i16::MAX, frame), zoom_rect(400, frame));
    }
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
