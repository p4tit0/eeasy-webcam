use protocol::{decode, encode, Request, Response};
use webcam::{movement, Command, Session};

#[test]
fn a_movement_has_a_direction_and_steps_per_axis() {
    assert_eq!(movement(200, 50), [0, 200, 3, 50]);
    assert_eq!(movement(-200, -50), [1, 200, 2, 50]);
    assert_eq!(movement(i16::MIN, i16::MAX), [1, 9000, 3, 900]);
}

#[test]
fn motor_requests_become_commands() {
    let mut session = Session::new();
    for (request, command) in [
        (Request::Move { pan: 10, tilt: -5 }, Command::Move(10, -5)),
        (Request::Stop, Command::Stop),
    ] {
        let (response, commands) = session.request(&encode(&request).unwrap());
        assert_eq!(decode::<Response>(&response).unwrap(), Response::Done);
        assert_eq!(commands, [command]);
    }
}
