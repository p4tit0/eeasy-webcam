//! UVC controls as changes to the sensor attributes, see docs/vendor-abi.md.

use uvc::Control;
use vendor::image::{Attribute, Patch};

const AUTOMATIC: i32 = 1;
const MANUAL: i32 = 0;
/// Temperature, red gain, blue gain. Approximate, green stays at 1.
const GAINS: [(i16, f32, f32); 3] = [(2800, 1.1, 2.8), (4600, 1.6, 2.0), (6500, 2.0, 1.55)];

#[derive(Debug)]
pub struct Image {
    automatic: bool,
    temperature: i16,
}

impl Default for Image {
    fn default() -> Self {
        Self {
            automatic: true,
            temperature: 4600,
        }
    }
}

impl Image {
    pub fn apply(&mut self, control: Control, value: i16) -> Option<Patch> {
        let effect = |offset, size: usize| Patch {
            attribute: Attribute::Effect,
            offset,
            bytes: value.to_le_bytes()[..size].to_vec(),
        };
        Some(match control {
            Control::Contrast => effect(0, 1),
            Control::Saturation => effect(1, 1),
            Control::Brightness => effect(2, 1),
            Control::Hue => effect(3, 1),
            // The host treats sharpness as unsigned; the sensor's neutral value is 0.
            Control::Sharpness => Patch {
                attribute: Attribute::Effect,
                offset: 4,
                bytes: ((value - 4) * 256).min(1023).to_le_bytes().to_vec(),
            },
            Control::PowerLine => Patch {
                attribute: Attribute::Exposure,
                offset: 8,
                bytes: i32::from(value).to_le_bytes().to_vec(),
            },
            Control::WhiteBalanceAuto => {
                self.automatic = value != 0;
                self.balance()
            }
            Control::WhiteBalance => {
                self.temperature = value;
                self.balance()
            }
            Control::BacklightCompensation => return None,
        })
    }

    fn balance(&self) -> Patch {
        let bytes = if self.automatic {
            AUTOMATIC.to_le_bytes().to_vec()
        } else {
            let (red, blue) = gains(self.temperature);
            let mut bytes = MANUAL.to_le_bytes().to_vec();
            for gain in [red, 1.0, 1.0, blue] {
                bytes.extend_from_slice(&gain.to_le_bytes());
            }
            bytes
        };
        Patch {
            attribute: Attribute::WhiteBalance,
            offset: 0,
            bytes,
        }
    }
}

fn gains(temperature: i16) -> (f32, f32) {
    let temperature = temperature.clamp(GAINS[0].0, GAINS[2].0);
    let upper = usize::from(temperature > GAINS[1].0) + 1;
    let (low, high) = (GAINS[upper - 1], GAINS[upper]);
    let part = f32::from(temperature - low.0) / f32::from(high.0 - low.0);
    let between = |from: f32, to: f32| from + (to - from) * part;
    (between(low.1, high.1), between(low.2, high.2))
}
