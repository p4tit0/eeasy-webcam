use crate::{
    data, Reply, Setup, GET_CUR, GET_DEF, GET_INFO, GET_LEN, GET_MAX, GET_MIN, GET_RES, SET_CUR,
    SUPPORTS_GET_AND_SET,
};

const PROCESSING_UNIT: u8 = 2;
const CONTROL_INTERFACE: u8 = 0;

/// Processing unit controls, numbered by their UVC selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    BacklightCompensation = 1,
    Brightness = 2,
    Contrast = 3,
    PowerLine = 5,
    Hue = 6,
    Saturation = 7,
    Sharpness = 8,
    WhiteBalance = 10,
    WhiteBalanceAuto = 11,
}

impl Control {
    fn size(self) -> usize {
        match self {
            Self::PowerLine | Self::WhiteBalanceAuto => 1,
            _ => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub min: i16,
    pub max: i16,
    pub default: i16,
}

#[derive(Debug)]
struct Entry {
    control: Control,
    range: Range,
    value: i16,
}

#[derive(Debug)]
pub struct Controls {
    entries: Vec<Entry>,
}

impl Controls {
    /// Controls left out of the list are refused.
    pub fn new(ranges: &[(Control, Range)]) -> Self {
        let entries = ranges
            .iter()
            .map(|&(control, range)| Entry {
                control,
                range,
                value: range.default,
            })
            .collect();
        Self { entries }
    }

    /// Takes a value from outside the host and returns it clamped.
    pub fn set(&mut self, control: Control, value: i16) -> Option<i16> {
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.control == control)?;
        entry.value = value.clamp(entry.range.min, entry.range.max);
        Some(entry.value)
    }

    /// The second value is a new setting to apply to the image.
    pub fn handle(
        &mut self,
        setup: &Setup,
        received: Option<&[u8]>,
    ) -> (Reply, Option<(Control, i16)>) {
        let [interface, unit] = setup.index.to_le_bytes();
        let entry = self
            .entries
            .iter_mut()
            .find(|entry| entry.control as u8 == setup.selector());
        let (Some(entry), PROCESSING_UNIT, CONTROL_INTERFACE) = (entry, unit, interface) else {
            return (Reply::Stall, None);
        };
        let size = entry.control.size();
        let value = |value: i16| data(setup, value.to_le_bytes()[..size].to_vec());
        let reply = match setup.request {
            SET_CUR => {
                let new = received.and_then(|bytes| match bytes {
                    [low] if size == 1 => Some(i16::from(*low)),
                    [low, high] if size == 2 => Some(i16::from_le_bytes([*low, *high])),
                    _ => None,
                });
                let applied = new.map(|new| {
                    entry.value = new.clamp(entry.range.min, entry.range.max);
                    (entry.control, entry.value)
                });
                return (Reply::Accept(size as u16), applied);
            }
            GET_CUR => value(entry.value),
            GET_MIN => value(entry.range.min),
            GET_MAX => value(entry.range.max),
            GET_DEF => value(entry.range.default),
            GET_RES => value(1),
            GET_LEN => data(setup, (size as u16).to_le_bytes().to_vec()),
            GET_INFO => data(setup, vec![SUPPORTS_GET_AND_SET]),
            _ => Reply::Stall,
        };
        (reply, None)
    }
}
