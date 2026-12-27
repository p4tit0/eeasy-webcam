use uvc::{Control, Controls, Negotiation, Range, Reply, Setup};

const SET_CUR: u8 = 0x01;
const GET_CUR: u8 = 0x81;
const GET_MAX: u8 = 0x83;
const GET_INFO: u8 = 0x86;
const PROBE: u16 = 0x0100;
const COMMIT: u16 = 0x0200;

fn streaming(request: u8, value: u16) -> Setup {
    Setup {
        request_type: if request == SET_CUR { 0x21 } else { 0xa1 },
        request,
        value,
        index: 1,
        length: 34,
    }
}

fn processing(request: u8, selector: u16, length: u16) -> Setup {
    Setup {
        request_type: if request == SET_CUR { 0x21 } else { 0xa1 },
        request,
        value: selector << 8,
        index: 0x0200,
        length,
    }
}

fn block(frame: u8, interval: u32) -> [u8; 34] {
    let mut block = [0; 34];
    block[2] = 1;
    block[3] = frame;
    block[4..8].copy_from_slice(&interval.to_le_bytes());
    block
}

fn current(negotiation: &mut Negotiation) -> Vec<u8> {
    match negotiation.handle(&streaming(GET_CUR, PROBE), None) {
        Reply::Data(data) => data,
        other => panic!("unexpected: {other:?}"),
    }
}

fn controls() -> Controls {
    Controls::new(&[
        (
            Control::Brightness,
            Range {
                min: -64,
                max: 64,
                default: 0,
            },
        ),
        (
            Control::WhiteBalanceAuto,
            Range {
                min: 0,
                max: 1,
                default: 1,
            },
        ),
    ])
}

#[test]
fn parses_get_info_for_brightness() {
    let setup = Setup::parse(&[0xa1, 0x86, 0x00, 0x02, 0x00, 0x02, 0x01, 0x00]);
    assert_eq!(setup, processing(GET_INFO, 2, 1));
}

#[test]
fn probe_reports_the_default_mode_with_its_limits() {
    let data = current(&mut Negotiation::default());
    assert_eq!(data.len(), 34);
    assert_eq!((data[2], data[3]), (1, 2));
    assert_eq!(data[4..8], 400_000u32.to_le_bytes());
    assert_eq!(data[18..22], 3_110_400u32.to_le_bytes());
    assert_eq!(data[22..26], 3072u32.to_le_bytes());
}

#[test]
fn probe_with_unknown_frame_index_returns_a_valid_mode() {
    for index in [0, 99] {
        let mut negotiation = Negotiation::default();
        negotiation.handle(&streaming(SET_CUR, PROBE), Some(&block(index, 400_000)));
        assert!((1..=3).contains(&current(&mut negotiation)[3]));
    }
}

#[test]
fn probe_with_unsupported_interval_picks_the_closest() {
    let mut negotiation = Negotiation::default();
    negotiation.handle(&streaming(SET_CUR, PROBE), Some(&block(1, 333_333)));
    assert_eq!(current(&mut negotiation)[4..8], 400_000u32.to_le_bytes());
}

#[test]
fn commit_stores_the_mode() {
    let mut negotiation = Negotiation::default();
    negotiation.handle(&streaming(SET_CUR, COMMIT), Some(&block(3, 666_666)));
    let mode = negotiation.committed();
    assert_eq!(
        (mode.width, mode.height, mode.interval),
        (2560, 1440, 666_666)
    );
}

#[test]
fn set_request_asks_for_the_data_and_short_data_is_ignored() {
    let mut negotiation = Negotiation::default();
    let setup = streaming(SET_CUR, COMMIT);
    assert_eq!(negotiation.handle(&setup, None), Reply::Accept(34));
    negotiation.handle(&setup, Some(&[1, 2, 3]));
    assert_eq!(negotiation.committed().width, 1920);
}

#[test]
fn set_above_maximum_is_clamped() {
    let (_, applied) = controls().handle(&processing(SET_CUR, 2, 2), Some(&1000i16.to_le_bytes()));
    assert_eq!(applied, Some((Control::Brightness, 64)));
}

#[test]
fn control_values_are_reported_with_their_size() {
    let mut controls = controls();
    let (max, _) = controls.handle(&processing(GET_MAX, 2, 2), None);
    assert_eq!(max, Reply::Data(vec![64, 0]));
    let (auto, _) = controls.handle(&processing(GET_CUR, 11, 1), None);
    assert_eq!(auto, Reply::Data(vec![1]));
}

#[test]
fn unknown_selector_stalls() {
    let mut controls = controls();
    for setup in [processing(GET_CUR, 4, 2), processing(GET_CUR, 3, 2)] {
        assert_eq!(controls.handle(&setup, None), (Reply::Stall, None));
    }
    let camera_terminal = Setup {
        index: 0x0100,
        ..processing(GET_CUR, 2, 2)
    };
    assert_eq!(controls.handle(&camera_terminal, None).0, Reply::Stall);
}
