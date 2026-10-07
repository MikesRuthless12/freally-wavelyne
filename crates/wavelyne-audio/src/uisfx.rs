//! ⛔⛔ **THE INTERFACE SOUNDS** — a dialog opening and closing, a docked panel
//! shown and hidden, a panel popped out into a window of its own and back, and
//! the tick reduced motion plays instead.
//!
//! ▶ Owner, 2026-10-06: *"steal the sounds for the panels opening and hiding and
//! the modals for opening and hiding too from Freally Flipcopy … and ensure that
//! in the Settings modal you have a toggle for On & Off"*. The sounds are the
//! Freally family's one set, made once by the playbook (`Freally/blender/
//! ui_sfx.py`) from one timing table and copied in byte for byte
//! (`scripts/sync-ui-sfx.mjs`); each is exactly as long as its move.
//!
//! ## ⛔ Through the engine's output, never the webview's
//!
//! A webview's `<audio>` plays on the OS default device rather than the one the
//! producer chose, at its own latency, and not at all while the engine holds the
//! device exclusively. So the page only NAMES a sound (`ui_sound_play`), the
//! command sets one atomic bit, and this voice mixes it into the stream —
//! exactly as Flipcopy's plugin does with the same set.
//!
//! ## ⛔ Monitoring only: never a bounce, an export, a freeze or a take
//!
//! - **The voice is owned by the live stream's render body and by nothing
//!   else** — `Engine::start`, after [`crate::engine::render_block`]. An offline
//!   render never builds one, so there is nothing for it to mix;
//!   `tests/the_interface_sounds_stay_live.rs` holds that to one construction
//!   site in the whole workspace.
//! - **After the graph**, like the metronome and the preview: never through a
//!   fader, a meter, the masking radar's taps or the master.
//! - **Never into a take.** A take is written from the INPUT, so the sound
//!   cannot reach the file by any wire — and while a take is being written the
//!   voice is silent anyway (`allowed`), so a microphone in the room cannot
//!   catch one off the monitors either.
//!
//! ## ⚠ What the audio thread may and may not do here
//!
//! It reads two atomics per block and, when something is sounding, adds into
//! the output. It never allocates, never logs, never touches a file, and never
//! frees: the decoded sounds are made up in the app (`wavelyne_app::uisfx`,
//! which decodes the embedded WAVs and resamples them to the stream's rate) and
//! handed down as an [`Arc`] — and the bank a voice was playing is **swapped
//! back** into the hand-over slot rather than dropped, so the app thread frees
//! it. ⚠ That hand-over is the one `try_lock` in this file, taken only on the
//! block after a new bank arrives (once per device open) and never waited on —
//! [`crate::preview`]'s arrangement for the same reason.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// ⛔ **One interface sound, as the page names it** — the Freally timing
/// table's ids (`src/components/motion/motion.json`), so the page's `SoundId`
/// and this enum are one list (`src/lib/interfaceSounds.ts` checks it at
/// compile time, `wavelyne_app::uisfx` against the table itself).
///
/// ⚠ The discriminant is the trigger bit and the bank's index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum UiSound {
    /// A dialog opening.
    #[serde(rename = "modal.open")]
    ModalOpen,
    /// A dialog closing.
    #[serde(rename = "modal.close")]
    ModalClose,
    /// A docked panel shown.
    #[serde(rename = "panel.show")]
    PanelShow,
    /// A docked panel hidden.
    #[serde(rename = "panel.hide")]
    PanelHide,
    /// A panel popped out into a window of its own.
    #[serde(rename = "panel.popOut")]
    PanelPopOut,
    /// A popped-out panel popped back in.
    #[serde(rename = "panel.popIn")]
    PanelPopIn,
    /// ⚠ Reduced motion has no move, so this tick plays in place of any of the
    /// above.
    #[serde(rename = "still")]
    Still,
}

impl UiSound {
    /// Every sound, in bank order.
    pub const ALL: [Self; 7] = [
        Self::ModalOpen,
        Self::ModalClose,
        Self::PanelShow,
        Self::PanelHide,
        Self::PanelPopOut,
        Self::PanelPopIn,
        Self::Still,
    ];

    /// How many there are.
    pub const COUNT: usize = Self::ALL.len();

    /// ⛔ **The WAV the playbook made for it** — the table's `sound` column, in
    /// `public/ui/sfx/ui/`.
    #[must_use]
    pub const fn file(self) -> &'static str {
        match self {
            Self::ModalOpen => "ui_modal_open.wav",
            Self::ModalClose => "ui_modal_close.wav",
            Self::PanelShow => "ui_panel_show.wav",
            Self::PanelHide => "ui_panel_hide.wav",
            Self::PanelPopOut => "ui_panel_pop_out.wav",
            Self::PanelPopIn => "ui_panel_pop_in.wav",
            Self::Still => "ui_tick.wav",
        }
    }

    /// Its trigger bit.
    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// ⛔ **How loud they are: −18 dB under the file** — the Freally family's
/// default level for these (Flipcopy's `sfx::DEFAULT_DB`).
///
/// ⚠ The playbook's WAVs peak at −6 dBFS, so a sound lands at about −24 dBFS:
/// a cue under the session, never over it. Like the metronome's `PEAK`, a
/// sound that competes with the music is one a producer turns off.
pub const LEVEL: f32 = 0.125_893;

/// Sounds that may play at once. ⚠ Eight, as in Flipcopy: a quick pop-out then
/// a close overlap, and the ninth steals the one furthest along.
const VOICES: usize = 8;

/// ⛔ **Every interface sound, decoded at ONE rate, mono, in [`UiSound`]
/// order.**
///
/// ⚠ Built in the app — this crate reads no files and decodes no WAVs — and
/// handed down by [`UiSounds::load`].
#[derive(Debug)]
pub struct UiSoundBank {
    rate: u32,
    sounds: [Box<[f32]>; UiSound::COUNT],
}

impl UiSoundBank {
    /// A bank of `sounds` at `rate`, in [`UiSound::ALL`]'s order.
    #[must_use]
    pub fn new(rate: u32, sounds: [Vec<f32>; UiSound::COUNT]) -> Self {
        Self {
            rate,
            sounds: sounds.map(Vec::into_boxed_slice),
        }
    }

    /// The rate every sound in it is at.
    #[must_use]
    pub const fn rate(&self) -> u32 {
        self.rate
    }

    /// One sound's samples.
    #[must_use]
    pub fn sound(&self, sound: UiSound) -> &[f32] {
        &self.sounds[sound as usize]
    }
}

/// ⛔ **What the app thread writes and the audio thread reads.**
///
/// ⚠ It lives on [`crate::engine::Controls`], the one thing both threads
/// already hold, beside the preview it is modelled on.
#[derive(Debug)]
pub struct UiSounds {
    /// Bit *i* set: start sound *i* at the next block.
    pending: AtomicU32,
    /// ⛔ **The producer's switch** — Settings ▸ Appearance ▸ *Interface
    /// sounds*, the preference `interfaceSounds`. On by default.
    on: AtomicBool,
    /// A bank waiting for the audio thread — or, after a hand-over, the one it
    /// gave back, waiting to be freed HERE rather than there.
    incoming: Mutex<Option<Arc<UiSoundBank>>>,
    /// Whether `incoming` holds a bank the audio thread has not taken yet.
    arrived: AtomicBool,
}

impl Default for UiSounds {
    fn default() -> Self {
        Self {
            pending: AtomicU32::new(0),
            on: AtomicBool::new(true),
            incoming: Mutex::new(None),
            arrived: AtomicBool::new(false),
        }
    }
}

impl UiSounds {
    /// ⛔ **Asks for a sound**, from any thread. Lock-free: one `fetch_or`.
    ///
    /// ⚠ **Switched off, it is dropped here and answers `false`** — never kept
    /// for later, so turning the switch back on cannot replay a backlog.
    pub fn play(&self, sound: UiSound) -> bool {
        if !self.on.load(Ordering::Acquire) {
            return false;
        }
        self.pending.fetch_or(sound.bit(), Ordering::AcqRel);
        true
    }

    /// ⛔ **The producer's switch.** Off silences these sounds and nothing
    /// else: the metronome and the preview are not interface sounds.
    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::Release);
    }

    /// Whether they are on.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    /// ⛔ **Hands a bank to the audio thread** — app thread, once per device
    /// open, at the rate the device opened at.
    ///
    /// ⚠ Whatever was waiting in the slot — a bank never taken, or the one the
    /// audio thread gave back — is dropped HERE, on this thread.
    pub fn load(&self, bank: Arc<UiSoundBank>) {
        let mut slot = self.incoming.lock().unwrap_or_else(PoisonError::into_inner);
        *slot = Some(bank);
        // ⚠ Set while the slot is held, so the flag and the slot cannot
        // disagree: the audio thread clears it under the same lock.
        self.arrived.store(true, Ordering::Release);
    }
}

/// One sound playing.
#[derive(Clone, Copy, Debug)]
struct Voice {
    sound: usize,
    at: usize,
    active: bool,
}

impl Voice {
    const IDLE: Self = Self {
        sound: 0,
        at: 0,
        active: false,
    };
}

/// ⛔⛔ **THE AUDIO SIDE — owned by the live stream's render body, and by
/// nothing else.** See the module note: an offline render never has one.
#[derive(Debug)]
pub struct UiSoundVoice {
    bank: Option<Arc<UiSoundBank>>,
    voices: [Voice; VOICES],
}

impl Default for UiSoundVoice {
    fn default() -> Self {
        Self::new()
    }
}

impl UiSoundVoice {
    /// A silent voice with no bank. ⚠ `const`, so it is made before the
    /// stream opens, like the metronome's.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bank: None,
            voices: [Voice::IDLE; VOICES],
        }
    }

    /// Whether anything is still sounding.
    #[must_use]
    pub fn sounding(&self) -> bool {
        self.voices.iter().any(|voice| voice.active)
    }

    /// Stops everything.
    fn silence(&mut self) {
        for voice in &mut self.voices {
            voice.active = false;
        }
    }

    /// ⛔ **Takes a bank that has arrived** — a swap, never a drop.
    fn take_bank(&mut self, shared: &UiSounds) {
        if !shared.arrived.load(Ordering::Acquire) {
            return;
        }
        // ⚠ Never waited on: if the app thread holds it, next block.
        let Ok(mut slot) = shared.incoming.try_lock() else {
            return;
        };
        std::mem::swap(&mut self.bank, &mut *slot);
        shared.arrived.store(false, Ordering::Release);
        // ⚠ A position belongs to the bank's rate; nothing carries over.
        self.silence();
    }

    /// ⛔⛔ **ADDS THE INTERFACE SOUNDS INTO THE OUTPUT. AUDIO THREAD.**
    ///
    /// `out` is interleaved with `channels` channels and is *added into*: the
    /// graph, the click and the preview are already in it. Every channel gets
    /// the same sound — a cue in one ear is a cue nobody trusts.
    ///
    /// ⛔ **`allowed` is false while a take is being written**: a sound asked
    /// for then is dropped — never saved for later — and anything sounding
    /// stops. So does everything when the switch goes off.
    pub fn mix(&mut self, shared: &UiSounds, out: &mut [f32], channels: usize, allowed: bool) {
        self.take_bank(shared);
        let asked = shared.pending.swap(0, Ordering::AcqRel);
        if !allowed || !shared.on.load(Ordering::Acquire) {
            self.silence();
            return;
        }
        // ⛔ **Nothing to do is nothing done** — the overwhelmingly common
        // block costs the two atomics above.
        if asked == 0 && !self.sounding() {
            return;
        }
        // ⚠ No bank yet (the first blocks after a device opens): dropped.
        let Some(bank) = self.bank.as_deref() else {
            return;
        };

        let mut bits = asked;
        while bits != 0 {
            let index = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            if index >= UiSound::COUNT {
                continue;
            }
            // A free voice, or steal the one furthest along.
            let slot = self
                .voices
                .iter()
                .position(|voice| !voice.active)
                .or_else(|| {
                    (0..VOICES).max_by_key(|&at| self.voices.get(at).map_or(0, |voice| voice.at))
                })
                .unwrap_or(0);
            if let Some(voice) = self.voices.get_mut(slot) {
                *voice = Voice {
                    sound: index,
                    at: 0,
                    active: true,
                };
            }
        }

        if channels == 0 {
            return;
        }
        let frames = out.len() / channels;
        for voice in self.voices.iter_mut().filter(|voice| voice.active) {
            let sound = bank
                .sounds
                .get(voice.sound)
                .map_or(&[][..], |sound| &sound[..]);
            let left = sound.len().saturating_sub(voice.at);
            let count = frames.min(left);
            if let Some(span) = sound.get(voice.at..voice.at + count) {
                for (frame, sample) in span.iter().enumerate() {
                    let value = sample * LEVEL;
                    let base = frame * channels;
                    // ⚠ One bounds check per frame, not one per lane — the
                    // metronome's reason.
                    if let Some(lanes) = out.get_mut(base..base + channels) {
                        for lane in lanes {
                            *lane += value;
                        }
                    }
                }
            }
            voice.at += count;
            if voice.at >= sound.len() {
                voice.active = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bank whose every sound is a constant `0.5 + index` for `frames`
    /// frames, so which sound is playing is obvious from one sample.
    fn bank(frames: usize) -> Arc<UiSoundBank> {
        #[allow(clippy::cast_precision_loss)]
        let sounds = std::array::from_fn(|index| vec![1.0 + index as f32; frames]);
        Arc::new(UiSoundBank::new(48_000, sounds))
    }

    fn loaded(frames: usize) -> (UiSounds, UiSoundVoice) {
        let shared = UiSounds::default();
        shared.load(bank(frames));
        let mut voice = UiSoundVoice::new();
        // ⚠ The hand-over happens on the first block, as in the stream.
        voice.mix(&shared, &mut [0.0; 8], 2, true);
        (shared, voice)
    }

    fn block(
        voice: &mut UiSoundVoice,
        shared: &UiSounds,
        frames: usize,
        allowed: bool,
    ) -> Vec<f32> {
        let mut out = vec![0.0_f32; frames * 2];
        voice.mix(shared, &mut out, 2, allowed);
        let (left, right): (Vec<f32>, Vec<f32>) =
            out.chunks_exact(2).map(|pair| (pair[0], pair[1])).unzip();
        assert_eq!(left, right, "every channel gets the same sound");
        left
    }

    fn silent(samples: &[f32]) -> bool {
        samples.iter().all(|&sample| sample == 0.0)
    }

    #[test]
    fn a_sound_plays_once_at_the_level_and_ends() {
        let (shared, mut voice) = loaded(100);
        assert!(shared.play(UiSound::PanelShow));
        let first = block(&mut voice, &shared, 64, true);
        let expected = (1.0 + UiSound::PanelShow as usize as f32) * LEVEL;
        assert!(
            first.iter().all(|&sample| (sample - expected).abs() < 1e-6),
            "{first:?}"
        );
        assert!(voice.sounding());
        let second = block(&mut voice, &shared, 64, true);
        assert!(second[..36].iter().all(|&sample| sample != 0.0));
        assert!(silent(&second[36..]), "it ended where the sound does");
        assert!(!voice.sounding());
        assert!(
            silent(&block(&mut voice, &shared, 64, true)),
            "and does not repeat"
        );
    }

    #[test]
    fn two_sounds_overlap_rather_than_cut_each_other() {
        let (shared, mut voice) = loaded(100);
        shared.play(UiSound::ModalOpen);
        shared.play(UiSound::Still);
        let out = block(&mut voice, &shared, 4, true);
        let both = (1.0 + 7.0) * LEVEL;
        assert!(
            out.iter().all(|&sample| (sample - both).abs() < 1e-6),
            "{out:?}"
        );
    }

    #[test]
    fn a_ninth_sound_steals_the_one_furthest_along() {
        let (shared, mut voice) = loaded(1_000);
        for _ in 0..8 {
            shared.play(UiSound::ModalOpen);
            let _ = block(&mut voice, &shared, 10, true);
        }
        assert!(voice.voices.iter().all(|playing| playing.active));
        shared.play(UiSound::Still);
        let _ = block(&mut voice, &shared, 1, true);
        let still = voice
            .voices
            .iter()
            .filter(|playing| playing.sound == UiSound::Still as usize)
            .count();
        assert_eq!(still, 1);
        assert!(voice.voices.iter().all(|playing| playing.at <= 71));
    }

    /// ⛔ **Off means off — and only for these sounds.**
    #[test]
    fn switched_off_nothing_plays_and_nothing_is_kept_for_later() {
        let (shared, mut voice) = loaded(100);
        shared.set_on(false);
        assert!(!shared.play(UiSound::ModalOpen), "dropped at the door");
        assert!(silent(&block(&mut voice, &shared, 64, true)));
        shared.set_on(true);
        assert!(
            silent(&block(&mut voice, &shared, 64, true)),
            "⛔ a sound asked for while off played once the switch came back"
        );

        // ⚠ Switched off mid-sound: it stops at once.
        shared.play(UiSound::PanelHide);
        assert!(!silent(&block(&mut voice, &shared, 8, true)));
        shared.set_on(false);
        assert!(silent(&block(&mut voice, &shared, 8, true)));
        assert!(!voice.sounding());
    }

    /// ⛔ **Never into a take.**
    #[test]
    fn while_a_take_is_written_nothing_plays_and_nothing_waits() {
        let (shared, mut voice) = loaded(100);
        shared.play(UiSound::PanelPopOut);
        assert!(silent(&block(&mut voice, &shared, 64, false)));
        assert!(
            silent(&block(&mut voice, &shared, 64, true)),
            "⛔ the dropped sound came back when the take ended"
        );
        shared.play(UiSound::PanelPopIn);
        assert!(!silent(&block(&mut voice, &shared, 8, true)));
        assert!(
            silent(&block(&mut voice, &shared, 8, false)),
            "a take starting stops it"
        );
    }

    #[test]
    fn nothing_plays_before_a_bank_arrives_and_nothing_waits_for_one() {
        let shared = UiSounds::default();
        let mut voice = UiSoundVoice::new();
        shared.play(UiSound::ModalClose);
        assert!(silent(&block(&mut voice, &shared, 64, true)));
        shared.load(bank(100));
        assert!(
            silent(&block(&mut voice, &shared, 64, true)),
            "⛔ a sound from before the device opened played late"
        );
        shared.play(UiSound::ModalClose);
        assert!(!silent(&block(&mut voice, &shared, 8, true)));
    }

    /// ⛔ **A new bank is a swap: the old one goes back to the app thread.**
    #[test]
    fn a_new_bank_gives_the_old_one_back_rather_than_freeing_it() {
        let (shared, mut voice) = loaded(100);
        let first = voice.bank.clone().expect("the first bank was taken");
        shared.play(UiSound::PanelShow);
        let _ = block(&mut voice, &shared, 8, true);

        shared.load(bank(50));
        let _ = block(&mut voice, &shared, 8, true);
        assert!(
            !voice.sounding(),
            "a position belongs to the old bank's rate"
        );
        let parked = shared.incoming.lock().expect("unpoisoned").clone();
        assert!(
            parked.is_some_and(|parked| Arc::ptr_eq(&parked, &first)),
            "⛔ the old bank was not handed back — the audio thread freed it"
        );
        assert_eq!(
            voice
                .bank
                .as_ref()
                .map(|bank| bank.sound(UiSound::Still).len()),
            Some(50)
        );
    }

    #[test]
    fn every_channel_of_any_layout_is_fed() {
        let (shared, mut voice) = loaded(100);
        shared.play(UiSound::Still);
        let mut out = vec![0.0_f32; 6 * 4];
        voice.mix(&shared, &mut out, 6, true);
        assert!(out.iter().all(|&sample| sample != 0.0), "{out:?}");
        // ⚠ And no channels at all is no work, not a panic.
        shared.play(UiSound::Still);
        voice.mix(&shared, &mut [], 0, true);
    }

    /// ⚠ The bit, the bank's index and `ALL`'s order are one number. The names
    /// against the table itself: `wavelyne_app::uisfx`, which has the JSON.
    #[test]
    fn every_sound_is_its_own_bit_and_slot() {
        for (at, sound) in UiSound::ALL.iter().enumerate() {
            assert_eq!(*sound as usize, at);
            assert_eq!(sound.bit(), 1 << at);
        }
        let files: std::collections::HashSet<_> = UiSound::ALL.iter().map(|s| s.file()).collect();
        assert_eq!(files.len(), UiSound::COUNT, "two sounds share a file");
    }
}
