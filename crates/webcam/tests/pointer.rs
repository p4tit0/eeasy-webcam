use protocol::{decode, encode, Request, Response};
use webcam::{Action, Command, Session};

fn ask(request: &Request) -> (Response, Vec<Command>) {
    let (response, commands) = Session::new().request(&encode(request).unwrap());
    (decode(&response).unwrap(), commands)
}

#[test]
fn places_become_pointer_commands() {
    assert_eq!(
        ask(&Request::Centre),
        (Response::Done, vec![Command::Pointer(Action::Centre)])
    );
    assert_eq!(
        ask(&Request::Save(1)),
        (Response::Done, vec![Command::Pointer(Action::Save(1))])
    );
}

#[test]
fn unknown_positions_are_refused() {
    let (response, commands) = ask(&Request::Recall(2));
    assert!(matches!(response, Response::Error(_)));
    assert!(commands.is_empty());
}
