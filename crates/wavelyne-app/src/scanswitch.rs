//! ⛔⛔ **A SWITCH FOR THE SCAN: A MIDI NOTE OR CONTROLLER, HEARD** — TASK-448 (Freally
//! Playmaker's plan, its FR-042: *"switch inputs: Space/Enter, any chosen MIDI key/CC"*).
//!
//! ▶ Wavelyne Chord Trigger's face steps through its targets by one switch or two. A key on the
//! computer keyboard is the page's to hear; a foot switch, a big button or an adapted controller
//! that speaks MIDI is heard here: every raw message the MIDI port sends reaches [`hear`]
//! (`MidiIn::listen_raw`, beside Wavelyne Retro Record's foot switch), and the face asks
//! [`Switches::read`] for the switches it is set to.
//!
//! - **A press is counted once**: a note struck, or a controller crossing 64 upward, counts one;
//!   held, it counts nothing more; let go (a note-off, a note-on at velocity 0, a controller
//!   under 64), it is up. ⚠ So a press and release quicker than the face asks are still one press.
//! - **Learn hears the last switch pressed** ([`SwitchReading::last`]) — the face waits for the
//!   count to move, then takes what moved it.
//! - ⚠ **A note is still a note.** The switch is heard beside the keyboard's door, not instead of
//!   it, so a note switch also plays on the armed track; Wavelyne Chord Trigger's control zone
//!   past its seventh key sounds nothing, and a controller the door does not carry (anything but
//!   1, 64, 120 and 123) never reaches a track.
//!
//! ⛔ [`hear`] runs on the port's own thread: atomics only, never a lock or an allocation.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Notes, then controllers: one place each.
const PLACES: usize = 256;

/// ⛔ **What kind of MIDI switch.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum SwitchKind {
    /// A key (note on and off).
    Note,
    /// A controller, down at 64 and above.
    Cc,
}

/// ⛔ **One MIDI switch**: a note or a controller, by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MidiSwitch {
    /// A note or a controller.
    pub kind: SwitchKind,
    /// Its number, 0–127.
    pub number: u8,
}

/// ⛔ **One switch, as the face reads it.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SwitchState {
    /// How many times it has gone down, ever — the face acts on the count moving.
    pub presses: u32,
    /// Whether it is down now.
    pub down: bool,
}

/// ⛔ **What the face asked for**: the last switch pressed (for Learn), and each it named.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SwitchReading {
    /// How many presses there have been, of any switch.
    pub count: u32,
    /// The last switch pressed, if any has been.
    pub last: Option<MidiSwitch>,
    /// Each switch asked for, in the order asked.
    pub switches: Vec<SwitchState>,
}

/// ⛔ **Every note and controller a port has pressed** — atomics only.
pub struct Switches {
    /// Per place, how many presses.
    presses: [AtomicU32; PLACES],
    /// Per place, whether down now.
    down: [AtomicBool; PLACES],
    /// The count of all presses in the high 24 bits, the last place in the low 8.
    last: AtomicU32,
}

impl Switches {
    /// Nothing heard yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            presses: [const { AtomicU32::new(0) }; PLACES],
            down: [const { AtomicBool::new(false) }; PLACES],
            last: AtomicU32::new(0),
        }
    }

    /// ⛔ **One raw message**, on the port's thread.
    pub fn hear(&self, data: &[u8]) {
        let [status, number, value] = match data {
            [status, number, value, ..] => [*status, *number & 0x7F, *value & 0x7F],
            _ => return,
        };
        let (place, down) = match status & 0xF0 {
            0x90 => (usize::from(number), value > 0),
            0x80 => (usize::from(number), false),
            0xB0 => (128 + usize::from(number), value >= 64),
            _ => return,
        };
        if !down {
            self.down[place].store(false, Ordering::Relaxed);
            return;
        }
        if self.down[place].swap(true, Ordering::Relaxed) {
            return;
        }
        self.presses[place].fetch_add(1, Ordering::Relaxed);
        let last = self.last.load(Ordering::Relaxed);
        #[allow(clippy::cast_possible_truncation)]
        let stamp = ((last >> 8).wrapping_add(1) << 8) | (place as u32 & 0xFF);
        self.last.store(stamp, Ordering::Relaxed);
    }

    /// ⛔ **The switches `asked` for**, and the last pressed.
    #[must_use]
    pub fn read(&self, asked: &[MidiSwitch]) -> SwitchReading {
        let last = self.last.load(Ordering::Relaxed);
        let count = last >> 8;
        let place = |switch: &MidiSwitch| {
            usize::from(switch.number & 0x7F)
                + match switch.kind {
                    SwitchKind::Note => 0,
                    SwitchKind::Cc => 128,
                }
        };
        let at = last & 0xFF;
        SwitchReading {
            count,
            last: (count > 0).then(|| MidiSwitch {
                kind: if at >= 128 {
                    SwitchKind::Cc
                } else {
                    SwitchKind::Note
                },
                number: u8::try_from(at % 128).unwrap_or(0),
            }),
            switches: asked
                .iter()
                .map(|switch| SwitchState {
                    presses: self.presses[place(switch)].load(Ordering::Relaxed),
                    down: self.down[place(switch)].load(Ordering::Relaxed),
                })
                .collect(),
        }
    }
}

impl Default for Switches {
    fn default() -> Self {
        Self::new()
    }
}

/// ⛔ The one set the MIDI port feeds and the face reads.
pub static SWITCHES: Switches = Switches::new();

/// ⛔ **A raw message from the port** — what `main.rs` hands every message to.
pub fn hear(data: &[u8]) {
    SWITCHES.hear(data);
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: MidiSwitch = MidiSwitch {
        kind: SwitchKind::Note,
        number: 103,
    };
    const PEDAL: MidiSwitch = MidiSwitch {
        kind: SwitchKind::Cc,
        number: 85,
    };

    /// ⛔⛔ A press is counted once however long it is held, and its release is heard — a note
    /// (its note-off, or a note-on at velocity 0) and a controller crossing 64.
    #[test]
    fn a_switch_press_is_counted_once_and_its_release_heard() {
        let switches = Switches::new();
        switches.hear(&[0x90, 103, 90]);
        switches.hear(&[0x90, 103, 90]);
        assert_eq!(
            switches.read(&[NOTE]).switches,
            vec![SwitchState {
                presses: 1,
                down: true
            }]
        );
        switches.hear(&[0x90, 103, 0]);
        assert_eq!(
            switches.read(&[NOTE]).switches,
            vec![SwitchState {
                presses: 1,
                down: false
            }]
        );
        switches.hear(&[0x93, 103, 70]);
        switches.hear(&[0x83, 103, 0]);
        assert_eq!(switches.read(&[NOTE]).switches[0].presses, 2, "any channel");
        switches.hear(&[0xB0, 85, 127]);
        switches.hear(&[0xB0, 85, 100]);
        switches.hear(&[0xB0, 85, 10]);
        assert_eq!(
            switches.read(&[NOTE, PEDAL]).switches,
            vec![
                SwitchState {
                    presses: 2,
                    down: false
                },
                SwitchState {
                    presses: 1,
                    down: false
                }
            ]
        );
        // ⚠ A clock tick, a short message, a pitch bend: no switch.
        switches.hear(&[0xF8]);
        switches.hear(&[0x90, 103]);
        switches.hear(&[0xE0, 0, 64]);
        assert_eq!(switches.read(&[]).count, 3);
    }

    /// ⛔ Learn hears the last switch pressed, note or controller.
    #[test]
    fn the_last_switch_pressed_is_what_learn_hears() {
        let switches = Switches::new();
        assert_eq!(switches.read(&[]).last, None);
        switches.hear(&[0xB2, 85, 127]);
        let reading = switches.read(&[]);
        assert_eq!(reading.count, 1);
        assert_eq!(reading.last, Some(PEDAL));
        switches.hear(&[0x90, 103, 1]);
        assert_eq!(switches.read(&[]).last, Some(NOTE));
    }
}
