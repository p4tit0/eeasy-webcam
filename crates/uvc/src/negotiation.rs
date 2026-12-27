use crate::{
    data, Reply, Setup, GET_CUR, GET_DEF, GET_INFO, GET_LEN, GET_MAX, GET_MIN, GET_RES, SET_CUR,
    SUPPORTS_GET_AND_SET,
};

const PROBE: u8 = 1;
const COMMIT: u8 = 2;
const BLOCK: usize = 34;
const INTERVALS: [u32; 2] = [400_000, 666_666];
const DEFAULT: Mode = MODES[1];

pub const MAX_PAYLOAD: u32 = 3072;

/// Frame size and interval in units of 100 ns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    pub width: u16,
    pub height: u16,
    pub interval: u32,
}

/// In frame index order, starting at 1; must match camera/gadget.sh.
pub const MODES: [Mode; 3] = [
    Mode {
        width: 1280,
        height: 720,
        interval: INTERVALS[0],
    },
    Mode {
        width: 1920,
        height: 1080,
        interval: INTERVALS[0],
    },
    Mode {
        width: 2560,
        height: 1440,
        interval: INTERVALS[0],
    },
];

impl Mode {
    pub fn frame_bytes(&self) -> u32 {
        u32::from(self.width) * u32::from(self.height) * 3 / 2
    }

    fn index(&self) -> u8 {
        let found = MODES.iter().position(|mode| mode.width == self.width);
        found.map_or(2, |position| position as u8 + 1)
    }

    fn block(&self) -> Vec<u8> {
        let mut block = vec![0; BLOCK];
        block[0] = 1;
        block[2] = 1;
        block[3] = self.index();
        block[4..8].copy_from_slice(&self.interval.to_le_bytes());
        block[18..22].copy_from_slice(&self.frame_bytes().to_le_bytes());
        block[22..26].copy_from_slice(&MAX_PAYLOAD.to_le_bytes());
        block[30] = 3;
        block[31] = 1;
        block[33] = 1;
        block
    }

    /// The offered mode closest to what the host asked for.
    fn requested(block: &[u8], fallback: Mode) -> Mode {
        let Some(fields) = block.get(2..8) else {
            return fallback;
        };
        let mut mode = MODES[usize::from(fields[1].clamp(1, 3)) - 1];
        let wanted = u32::from_le_bytes([fields[2], fields[3], fields[4], fields[5]]);
        mode.interval = INTERVALS
            .into_iter()
            .min_by_key(|interval| interval.abs_diff(wanted))
            .unwrap_or(mode.interval);
        mode
    }
}

#[derive(Debug)]
pub struct Negotiation {
    probe: Mode,
    commit: Mode,
}

impl Default for Negotiation {
    fn default() -> Self {
        Self {
            probe: DEFAULT,
            commit: DEFAULT,
        }
    }
}

impl Negotiation {
    pub fn committed(&self) -> Mode {
        self.commit
    }

    pub fn handle(&mut self, setup: &Setup, received: Option<&[u8]>) -> Reply {
        let selector = setup.selector();
        if selector != PROBE && selector != COMMIT {
            return Reply::Stall;
        }
        let current = if selector == PROBE {
            &mut self.probe
        } else {
            &mut self.commit
        };
        match setup.request {
            SET_CUR => {
                if let Some(block) = received {
                    *current = Mode::requested(block, *current);
                }
                Reply::Accept(setup.length.min(BLOCK as u16))
            }
            GET_CUR => data(setup, current.block()),
            GET_DEF => data(setup, DEFAULT.block()),
            GET_MIN => data(setup, MODES[0].block()),
            GET_MAX => data(setup, MODES[2].block()),
            GET_RES => data(setup, vec![0; BLOCK]),
            GET_LEN => data(setup, (BLOCK as u16).to_le_bytes().to_vec()),
            GET_INFO => data(setup, vec![SUPPORTS_GET_AND_SET]),
            _ => Reply::Stall,
        }
    }
}
