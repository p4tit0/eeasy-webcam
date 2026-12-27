use uvc::{Reply, MODES};
use webcam::{fits, read_frame, response, write_frame, Session};

const SET_COMMIT: [u8; 8] = [0x21, 0x01, 0x00, 0x02, 0x01, 0x00, 34, 0];
const GET_PROBE: [u8; 8] = [0xa1, 0x81, 0x00, 0x01, 0x01, 0x00, 34, 0];
const GET_BRIGHTNESS: [u8; 8] = [0xa1, 0x81, 0x00, 0x02, 0x00, 0x02, 2, 0];

fn block(frame_index: u8) -> [u8; 34] {
    let mut block = [0; 34];
    block[3] = frame_index;
    block[4..8].copy_from_slice(&400_000u32.to_le_bytes());
    block
}

#[test]
fn committed_data_selects_the_mode() {
    let mut session = Session::new();
    assert_eq!(session.setup(&SET_COMMIT), Reply::Accept(34));
    session.data(&block(1));
    assert_eq!(session.mode(), MODES[0]);
}

#[test]
fn streaming_requests_are_negotiated() {
    let mut session = Session::new();
    match session.setup(&GET_PROBE) {
        Reply::Data(data) => assert_eq!(data.len(), 34),
        other => panic!("{other:?}"),
    }
}

#[test]
fn offered_controls_are_answered() {
    assert_eq!(
        Session::new().setup(&GET_BRIGHTNESS),
        Reply::Data(vec![0, 0])
    );
}

#[test]
fn controls_not_offered_stall() {
    let mut gamma = GET_BRIGHTNESS;
    gamma[3] = 9;
    assert_eq!(Session::new().setup(&gamma), Reply::Stall);
}

#[test]
fn changed_controls_are_remembered() {
    let mut session = Session::new();
    let mut set = GET_BRIGHTNESS;
    set[..2].copy_from_slice(&[0x21, 0x01]);
    for value in [5u8, 7] {
        session.setup(&set);
        session.data(&[value, 0]);
    }
    assert_eq!(session.settings(), [(uvc::Control::Brightness, 7)]);
}

#[test]
fn standard_requests_stall() {
    let mut request = GET_PROBE;
    request[0] = 0x80;
    assert_eq!(Session::new().setup(&request), Reply::Stall);
}

#[test]
fn data_without_a_request_is_ignored() {
    let mut session = Session::new();
    let before = session.mode();
    session.data(&block(3));
    assert_eq!(session.mode(), before);
}

#[test]
fn stall_is_a_negative_length() {
    assert!(response(&Reply::Stall)[0] >> 31 == 1);
    assert_eq!(response(&Reply::Accept(34))[0], 34);
    let reply = response(&Reply::Data(vec![1, 2, 3]));
    assert_eq!(reply[0], 3);
    assert_eq!(reply[1], u32::from_le_bytes([1, 2, 3, 0]));
}

#[test]
fn frames_cross_a_pipe_whole() {
    let mut pipe = Vec::new();
    write_frame(&mut pipe, &[1, 2, 3]).unwrap();
    write_frame(&mut pipe, &[4]).unwrap();
    let mut reader = pipe.as_slice();
    assert_eq!(read_frame(&mut reader).unwrap(), [1, 2, 3]);
    assert_eq!(read_frame(&mut reader).unwrap(), [4]);
    assert!(read_frame(&mut reader).is_err());
}

#[test]
fn absurd_frame_length_is_refused() {
    assert!(read_frame(&mut u32::MAX.to_le_bytes().as_slice()).is_err());
}

#[test]
fn oversized_frame_does_not_fit() {
    assert!(fits(100, 100));
    assert!(!fits(101, 100));
    assert!(!fits(0, 100));
}
