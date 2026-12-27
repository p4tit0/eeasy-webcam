use protocol::{decode, encode, Request, Response, Settings};
use uvc::Control;
use webcam::{functionfs, Command, Session};

fn exchange(session: &mut Session, request: &Request) -> (Response, Vec<Command>) {
    let (response, commands) = session.request(&encode(request).unwrap());
    (decode(&response).unwrap(), commands)
}

#[test]
fn set_answers_with_the_values_in_use() {
    let mut session = Session::new();
    let wanted = Settings {
        contrast: Some(999),
        mirror: Some(true),
        ..Settings::default()
    };
    let (response, commands) = exchange(&mut session, &Request::Set(wanted));
    let Response::Settings(effective) = response else {
        panic!("{response:?}");
    };
    assert_eq!(effective.contrast, Some(255));
    assert_eq!(effective.mirror, Some(true));
    assert_eq!(effective.brightness, Some(0));
    assert_eq!(
        commands,
        [
            Command::Control(Control::Contrast, 255),
            Command::Mirror(true, false)
        ]
    );
}

#[test]
fn get_changes_nothing() {
    let mut session = Session::new();
    let (response, commands) = exchange(&mut session, &Request::Get);
    assert_eq!(response, Response::Settings(session.effective()));
    assert!(commands.is_empty());
}

#[test]
fn info_and_restore() {
    let mut session = Session::new();
    let (info, _) = exchange(&mut session, &Request::Info);
    assert!(matches!(info, Response::Info { .. }));
    let (_, commands) = exchange(&mut session, &Request::Restore);
    assert!(commands.contains(&Command::Mirror(false, false)));
}

#[test]
fn garbage_is_an_error() {
    let (response, commands) = Session::new().request(b"{");
    assert!(matches!(decode(&response), Ok(Response::Error(_))));
    assert!(commands.is_empty());
}

#[test]
fn descriptor_lengths_match_their_headers() {
    for bytes in [functionfs::descriptors(), functionfs::strings()] {
        let length = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        assert_eq!(length as usize, bytes.len());
    }
}
