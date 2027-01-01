//! The controllers' battery. A small program of ours on the PS5 reads it. This asks for it, starts that program through
//! Payload Manager when it isn't running, and says when a battery gets low.
use crate::{ps5, Shared};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::{thread, time::Duration};

const FILE: &str = "/controller-battery.elf";
const EVERY: Duration = Duration::from_secs(30);

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Pad {
    pub id: u32,
    pub name: String,
    /// In percent.
    pub level: u8,
    /// 0 on battery, 1 charging, 2 full.
    pub state: u8,
}

pub enum News {
    /// What to show; None while the PS5 doesn't say.
    Now(Option<Vec<Pad>>),
    Low(u8),
}

static LAST: Mutex<Option<Vec<Pad>>> = Mutex::new(None);

pub fn last() -> Option<Vec<Pad>> {
    LAST.lock().unwrap().clone()
}

/// One warning at the limit and one at each lower level, until the controller charges or is above the limit again.
/// Returns the lowest level to warn about.
fn low(pads: &[Pad], limit: u8, warned: &mut HashMap<u32, u8>) -> Option<u8> {
    let mut lowest = None;
    for pad in pads {
        if pad.state != 0 || pad.level > limit {
            warned.remove(&pad.id);
        } else if warned.get(&pad.id).is_none_or(|w| pad.level < *w) {
            warned.insert(pad.id, pad.level);
            lowest = Some(lowest.map_or(pad.level, |l: u8| l.min(pad.level)));
        }
    }
    lowest
}

pub fn watch(shared: Shared, tell: impl Fn(News) + Send + 'static) {
    thread::spawn(move || {
        let (mut warned, mut starts) = (HashMap::new(), 0);
        loop {
            let (host, limit) = {
                let config = shared.read().unwrap();
                (config.host.clone(), config.battery_warning)
            };
            let now = ps5::pads(&host);
            if let Some(pads) = &now {
                starts = 0;
                if let Some(level) = low(pads, limit, &mut warned) {
                    tell(News::Low(level));
                }
            } else if !ps5::is_open(&host, ps5::MANAGER) {
                starts = 0; // the PS5 is off, or its tools aren't loaded yet
            } else if starts < 2 && !ps5::is_open(&host, ps5::BATTERY) {
                starts += 1;
                if ps5::start_named(&host, FILE).is_ok() {
                    thread::sleep(Duration::from_secs(3));
                    continue;
                }
            }
            *LAST.lock().unwrap() = now.clone();
            tell(News::Now(now));
            thread::sleep(EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(id: u32, level: u8, state: u8) -> Pad {
        Pad { id, name: "DualSense".into(), level, state }
    }

    #[test]
    fn warns_once_per_level() {
        let mut warned = HashMap::new();
        let mut at = |level, state| low(&[pad(1, level, state)], 20, &mut warned);
        assert_eq!([at(25, 0), at(20, 0), at(20, 0), at(15, 0), at(15, 0), at(5, 0)], [None, Some(20), None, Some(15), None, Some(5)]);
        assert_eq!([at(5, 1), at(15, 1), at(15, 0), at(15, 0)], [None, None, Some(15), None]); // charged a little, then unplugged
        assert_eq!([at(100, 2), at(20, 0)], [None, Some(20)]);
    }

    #[test]
    fn several_controllers_and_never() {
        let mut warned = HashMap::new();
        assert_eq!(low(&[pad(1, 15, 0), pad(2, 5, 0), pad(3, 80, 0)], 20, &mut warned), Some(5));
        assert_eq!(low(&[pad(1, 15, 0), pad(2, 5, 0)], 20, &mut warned), None);
        assert_eq!(low(&[], 20, &mut warned), None);
        assert_eq!(low(&[pad(9, 1, 0)], 0, &mut HashMap::new()), None);
    }
}
