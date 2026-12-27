use std::time::{SystemTime, UNIX_EPOCH};

use protocol::{Request, Response, Settings};
use webcam::{format_time, outlined, Command, Session};

#[test]
fn the_time_is_written_as_in_brazil() {
    assert_eq!(format_time(0), "01/01/1970 00:00:00");
    assert_eq!(format_time(1_798_416_000 - 1), "27/12/2026 23:59:59");
    assert_eq!(format_time(1_835_395_200), "29/02/2028 00:00:00");
}

#[test]
fn letters_get_a_black_edge() {
    let mut coverage = [0; 25];
    coverage[12] = 255;
    let pixels = outlined(&coverage, 5, 1);
    assert_eq!(pixels[12], 0xffff_ffff);
    assert_eq!(pixels[6], 0xff00_0000);
    assert_eq!(pixels[0], 0);
}

#[test]
fn text_is_cleaned_and_shortened() {
    let mut session = Session::new();
    let commands = session.apply(&Settings {
        text: Some(format!("a\nb{}", "é".repeat(100))),
        show_text: Some(true),
        ..Settings::default()
    });
    let text = format!("a b{}", "é".repeat(61));
    assert_eq!(commands, [Command::Text(text), Command::ShowText(true)]);
    for command in commands {
        assert_eq!(Command::parse(&command.to_string()), Some(command));
    }
}

#[test]
fn the_clock_is_kept_as_an_offset() {
    let mut session = Session::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let message = protocol::encode(&Request::Clock(now + 1000)).unwrap();
    let (response, commands) = session.request(&message);
    assert_eq!(
        protocol::decode::<Response>(&response).unwrap(),
        Response::Done
    );
    let [Command::Clock(offset)] = commands[..] else {
        panic!("no clock: {commands:?}");
    };
    assert!((999..=1000).contains(&offset));
    assert!(session.commands().contains(&Command::Clock(offset)));
}
