//! ⛔⛔ **THE KEYS A LESSON HEARS: WAVELYNE'S OWN MIDI INPUT, ON ITS
//! TRANSPORT** — TASK-401.
//!
//! Handscore caught the learner's keys on its own live ring, each with its
//! clock's tick. ⛔ **Here they are Wavelyne's**: every key either door plays
//! — the hardware keyboard and the on-screen one both go through
//! `midiin::Keys` — is told to [`heard`], which keeps it **only while a lesson
//! listens** ([`KeySource::arm`]), stamped with **where Wavelyne's transport is**
//! (`Controls::position`, what the audio thread last published: a block's
//! accuracy, well inside every lesson's window) — or as played while the
//! transport stood still, which is how Wait mode is played.
//!
//! ⚠ **Off the audio thread**: the MIDI driver's thread and the window's. A
//! key costs one short lock and one push, bounded ([`MOST`]); nothing is kept
//! while no lesson listens, and nothing at all is written anywhere.
//!
//! ⚠ **A source of keys, so a test can play one** ([`KeySource`]): the desk
//! reads the shipped tap through it, and a test hands it keys of its own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use wavelyne_audio::engine::Controls;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;

/// The sustain pedal among a run's caught keys (no MIDI key is above 127).
pub const PEDAL: u8 = 128;
/// A key caught while the transport stood still (Wait mode): no tick.
pub const STILL: u32 = u32::MAX;

/// The most keys held between two of the page's polls: a minute of sixteenth
/// chords. Past it the oldest go.
const MOST: usize = 4_096;

/// ⛔ **One key as a run reads it**: its tick on the run's own clock (from the
/// exercise's first beat), or [`STILL`]; the pedal is [`PEDAL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caught {
    /// Ticks from the exercise's start, or [`STILL`].
    pub tick: u32,
    /// The key, or [`PEDAL`].
    pub pitch: u8,
    /// How hard.
    pub vel: u8,
    /// Down, or up.
    pub down: bool,
}

/// ⛔ **One key as the tap caught it**: where the transport was, in ticks of
/// the project — `None` while it stood still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Struck {
    /// The playhead, in the project's ticks, or `None` while stopped.
    pub at: Option<u64>,
    /// The key, or [`PEDAL`].
    pub pitch: u8,
    /// How hard.
    pub vel: u8,
    /// Down, or up.
    pub down: bool,
}

impl Struck {
    /// ⛔ **As a run reads it**, the exercise starting at `start` in the
    /// project's ticks: a key before it is at its first tick (an early press of
    /// the first note), one while stopped is [`STILL`].
    #[must_use]
    pub fn caught(self, start: u64) -> Caught {
        Caught {
            tick: self.at.map_or(STILL, |at| {
                u32::try_from(at.saturating_sub(start)).unwrap_or(STILL - 1)
            }),
            pitch: self.pitch,
            vel: self.vel,
            down: self.down,
        }
    }
}

/// ⛔ **Where a lesson's keys come from** — the shipped [`Tap`], or a test's.
pub trait KeySource: Send {
    /// Start or stop keeping keys. Stopping lets go of what was kept.
    fn arm(&self, on: bool);
    /// Every key kept since the last call, in order, onto `into`.
    fn drain(&self, into: &mut Vec<Struck>);
}

/// ⛔ **Keys kept while a lesson listens** — the shipped tap's, and a test's
/// ([`Played`]): one rule for both, so a test's keys are kept exactly as the
/// tap's are.
#[derive(Debug, Default)]
struct Kept {
    armed: AtomicBool,
    keys: Mutex<Vec<Struck>>,
}

impl Kept {
    const fn new() -> Self {
        Self {
            armed: AtomicBool::new(false),
            keys: Mutex::new(Vec::new()),
        }
    }

    /// Whether a lesson listens.
    fn armed(&self) -> bool {
        self.armed.load(Ordering::Acquire)
    }

    /// The keys kept so far.
    fn keys(&self) -> MutexGuard<'_, Vec<Struck>> {
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Start or stop keeping keys. Stopping lets go of what was kept.
    fn arm(&self, on: bool) {
        self.armed.store(on, Ordering::Release);
        if !on {
            self.keys().clear();
        }
    }

    /// Every key kept since the last call, in order, onto `into`.
    fn drain(&self, into: &mut Vec<Struck>) {
        into.append(&mut self.keys());
    }
}

/// ⛔ **The shipped tap**: one for the process, as there is one MIDI input.
struct Tap {
    kept: Kept,
    clock: OnceLock<Arc<Controls>>,
}

/// The process's one tap.
static TAP: Tap = Tap {
    kept: Kept::new(),
    clock: OnceLock::new(),
};

/// ⛔ **The transport the tap stamps keys with** — the engine's own controls,
/// handed over once at startup (`src-tauri`). ⚠ Without it every key is
/// [`STILL`]: Wait mode still works, a take is judged as played off the beat.
pub fn attach_clock(controls: Arc<Controls>) {
    let _ = TAP.clock.set(controls);
}

/// ⛔ **A key either door played** (`midiin::Keys`): kept only while a lesson
/// listens. ⚠ Called on the MIDI driver's thread and the window's, never the
/// audio thread's.
pub fn heard(pitch: u8, vel: u8, down: bool) {
    if !TAP.kept.armed() {
        return;
    }
    let at = TAP.clock.get().and_then(|controls| {
        controls
            .state()
            .is_rolling()
            .then(|| controls.position() / SUBTICKS_PER_TICK)
    });
    let mut caught = TAP.kept.keys();
    if caught.len() >= MOST {
        caught.remove(0);
    }
    caught.push(Struck {
        at,
        pitch,
        vel,
        down,
    });
}

/// The shipped tap, as a [`KeySource`].
#[derive(Debug, Default, Clone, Copy)]
pub struct Shipped;

impl KeySource for Shipped {
    fn arm(&self, on: bool) {
        TAP.kept.arm(on);
    }

    fn drain(&self, into: &mut Vec<Struck>) {
        TAP.kept.drain(into);
    }
}

/// ⚠ **A test's keys**: what [`Self::play`] is given, drained as the tap's are.
#[derive(Debug, Default, Clone)]
pub struct Played {
    kept: Arc<Kept>,
}

impl Played {
    /// Plays `keys`, as if a keyboard had — kept only while armed, as the
    /// tap's are.
    pub fn play(&self, keys: &[Struck]) {
        if self.kept.armed() {
            self.kept.keys().extend_from_slice(keys);
        }
    }

    /// Whether a lesson listens.
    #[must_use]
    pub fn armed(&self) -> bool {
        self.kept.armed()
    }
}

impl KeySource for Played {
    fn arm(&self, on: bool) {
        self.kept.arm(on);
    }

    fn drain(&self, into: &mut Vec<Struck>) {
        self.kept.drain(into);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_from_the_exercises_start() {
        let struck = |at| Struck {
            at,
            pitch: 60,
            vel: 90,
            down: true,
        };
        assert_eq!(struck(Some(3_840 + 480)).caught(3_840).tick, 480);
        // ⚠ Early on the first note: its first tick, never a wrapped number.
        assert_eq!(struck(Some(3_000)).caught(3_840).tick, 0);
        assert_eq!(struck(None).caught(3_840).tick, STILL);
    }

    #[test]
    fn a_tests_keys_are_kept_only_while_armed() {
        let keys = Played::default();
        let one = Struck {
            at: None,
            pitch: 60,
            vel: 90,
            down: true,
        };
        keys.play(&[one]);
        let mut got = Vec::new();
        keys.drain(&mut got);
        assert!(got.is_empty(), "nothing is kept while no lesson listens");
        keys.arm(true);
        keys.play(&[one]);
        keys.drain(&mut got);
        assert_eq!(got, vec![one]);
    }
}
