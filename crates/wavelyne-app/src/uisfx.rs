//! ⛔⛔ **THE INTERFACE SOUNDS' BANK, AND THEIR SWITCH.**
//!
//! ▶ Owner, 2026-10-06: the sounds Freally Flipcopy plays for a dialog and a
//! panel, in Wavelyne, with an On/Off in Settings. They are the Freally
//! family's one set — the playbook's (`Freally/blender/ui_sfx.py`), copied into
//! `public/ui/sfx/ui/` byte for byte by `npm run art:ui-sfx` and held there by
//! `scripts/sync-ui-sfx.mjs` — and each is exactly as long as its move in the
//! timing table, `src/components/motion/motion.json`.
//!
//! ⚠ **Here, not in `wavelyne-audio`**, for the reason the preview's buffers
//! are rendered here: the crate whose one rule is that the audio thread touches
//! no file does not decode one. This embeds the WAVs, decodes them and resamples
//! them to the rate the device opened at — with the explorer's windowed-sinc
//! [`Resampler`], the one every clip in a session already goes through — and
//! the engine is handed the result ([`wavelyne_audio::uisfx::UiSounds::load`]).
//!
//! ⚠ **Compiled in.** The page's `public/` is inside the webview's bundle, not
//! on a disk the engine can read, and a sound that could go missing at runtime
//! is a dialog that is silent for no reason anybody can see.

use std::sync::{Arc, Mutex, PoisonError};

use wavelyne_audio::uisfx::{UiSound, UiSoundBank};
use wavelyne_explorer::resample::Resampler;

/// ⛔ **The preference that switches them** — Settings ▸ Appearance ▸
/// *Interface sounds*, `Preferences.interfaceSounds` in
/// `src/state/preferences.ts`.
///
/// ⚠ **The name is load-bearing**, as `update::CHECK_AT_LAUNCH_KEY`'s is: the
/// engine reads this key out of the document itself, at startup and on every
/// write, so renaming the field on one side only would turn the switch into a
/// decoration.
pub const PREFERENCE_KEY: &str = "interfaceSounds";

/// ⛔ **Whether the document says the interface sounds are on.**
///
/// ⚠ **On unless it says, literally, `false`** — the page's `!== false`. On is
/// the default and the safe direction is the default: a missing key (a document
/// from before the switch existed), a missing file, or a hand-edited `"no"`
/// leaves them on, rather than silencing a feature nobody chose to silence.
#[must_use]
pub fn on_in(document: Option<&str>) -> bool {
    document
        .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
        .and_then(|value| {
            value
                .get(PREFERENCE_KEY)
                .and_then(serde_json::Value::as_bool)
        })
        != Some(false)
}

/// Every sound's file, compiled in, in [`UiSound::ALL`]'s order. ⚠ The order
/// and the names are held to the table by this module's tests.
const WAVS: [&[u8]; UiSound::COUNT] = [
    include_bytes!("../../../public/ui/sfx/ui/ui_modal_open.wav"),
    include_bytes!("../../../public/ui/sfx/ui/ui_modal_close.wav"),
    include_bytes!("../../../public/ui/sfx/ui/ui_panel_show.wav"),
    include_bytes!("../../../public/ui/sfx/ui/ui_panel_hide.wav"),
    include_bytes!("../../../public/ui/sfx/ui/ui_panel_pop_out.wav"),
    include_bytes!("../../../public/ui/sfx/ui/ui_panel_pop_in.wav"),
    include_bytes!("../../../public/ui/sfx/ui/ui_tick.wav"),
];

/// The rates whose banks are kept. ⚠ A device changes rate rarely, and a bank
/// is a few hundred kilobytes.
const KEPT_RATES: usize = 4;

/// ⛔ **Every interface sound at `rate`**, decoded and resampled once per rate
/// per process — every device reopen at the same rate shares the bank.
///
/// ⚠ A sound that does not decode is silence rather than a refusal: the
/// embedded files are the playbook's and this module's tests decode every one,
/// so an empty sound here is a defect the tests have already named.
#[must_use]
pub fn bank_at(rate: u32) -> Arc<UiSoundBank> {
    static KEPT: Mutex<Vec<(u32, Arc<UiSoundBank>)>> = Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, bank)) = kept.iter().find(|(at, _)| *at == rate) {
        return Arc::clone(bank);
    }
    let sounds = WAVS.map(|bytes| {
        decode(bytes).map_or_else(Vec::new, |(from, samples)| to_rate(&samples, from, rate))
    });
    let bank = Arc::new(UiSoundBank::new(rate, sounds));
    if kept.len() >= KEPT_RATES {
        // ⚠ Safe even if the engine still plays the evicted one: it holds its
        // own reference, and gives the bank back to the app thread to drop.
        kept.remove(0);
    }
    kept.push((rate, Arc::clone(&bank)));
    bank
}

/// ⛔ **A RIFF/WAVE in memory, as its rate and mono samples.**
///
/// ⚠ A small reader rather than the explorer's, because that one reads a FILE
/// (`peaks::open_wave`, behind its path guard) and these are bytes compiled into
/// the binary. It reads exactly what the playbook writes — 16-bit PCM, and
/// 32-bit float for good measure — and every chunk length is checked against
/// the bytes before it is used. ⚠ More than one channel is averaged to one: a
/// cue is the same in both ears (`wavelyne_audio::uisfx`).
fn decode(bytes: &[u8]) -> Option<(u32, Vec<f32>)> {
    let u16_at = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let u32_at = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return None;
    }
    let mut format = None;
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = bytes.get(at..at + 4)?;
        let size = usize::try_from(u32_at(at + 4)?).ok()?;
        let body = at + 8;
        let end = body.checked_add(size)?;
        if id == b"fmt " {
            let tag = u16_at(body)?;
            let channels = usize::from(u16_at(body + 2)?);
            let rate = u32_at(body + 4)?;
            let bits = u16_at(body + 14)?;
            format = Some((tag, channels, rate, bits));
        } else if id == b"data" {
            let (tag, channels, rate, bits) = format?;
            let data = bytes.get(body..end.min(bytes.len()))?;
            let width = match (tag, bits) {
                (1, 16) => 2,
                (3, 32) => 4,
                _ => return None,
            };
            if channels == 0 || rate == 0 {
                return None;
            }
            let frame = width * channels;
            #[allow(clippy::cast_precision_loss)]
            let scale = 1.0 / channels as f32;
            let samples = data
                .chunks_exact(frame)
                .map(|frame| {
                    frame
                        .chunks_exact(width)
                        .map(|sample| match width {
                            2 => f32::from(i16::from_le_bytes([sample[0], sample[1]])) / 32_768.0,
                            _ => f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]),
                        })
                        .sum::<f32>()
                        * scale
                })
                .collect();
            return Some((rate, samples));
        }
        // ⚠ RIFF chunks are padded to an even length.
        at = end.checked_add(size & 1)?;
    }
    None
}

/// ⛔ **One sound at another rate**, through the explorer's [`Resampler`] —
/// the filter every clip in a session is already read through.
///
/// ⚠ The whole sound in one pass: frames before its start and past its end are
/// silence, which is what the resampler reads outside its input.
fn to_rate(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    let Some(resampler) = Resampler::new(from, to) else {
        // Equal rates — or a ratio no device has — need no conversion.
        return samples.to_vec();
    };
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let frames = (samples.len() as f64 / resampler.ratio()).round() as usize;
    let mut out = vec![0.0_f32; frames];
    resampler.run(samples, 0, 1, 0, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::{Path, PathBuf};

    /// The repository's root, from this crate.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
    }

    /// The timing table the page's moves read.
    fn table() -> serde_json::Value {
        let path = root().join("src/components/motion/motion.json");
        serde_json::from_slice(&std::fs::read(path).expect("the table is in the tree"))
            .expect("the table is JSON")
    }

    /// The name the page sends for a sound.
    fn id(sound: UiSound) -> String {
        serde_json::to_value(sound)
            .expect("a sound serialises")
            .as_str()
            .expect("as a string")
            .to_owned()
    }

    /// A sound's row: its id's under `moves`, or `still`.
    fn row(table: &serde_json::Value, sound: UiSound) -> &serde_json::Value {
        match id(sound).as_str() {
            "still" => &table["still"],
            name => &table["moves"][name],
        }
    }

    /// ⛔ **A readout that can lie will:** the engine's sounds are exactly the
    /// table's rows, each embeds its row's own file byte for byte, and the page
    /// cannot name a sound the engine would play as another.
    #[test]
    fn the_sounds_are_the_tables_rows_and_embed_their_own_files() {
        let table = table();
        let moves = table["moves"].as_object().expect("moves");
        assert_eq!(UiSound::COUNT, moves.len() + 1, "every move, and the tick");
        let mut ids: Vec<String> = UiSound::ALL.iter().map(|&sound| id(sound)).collect();
        ids.sort();
        let mut rows: Vec<String> = moves.keys().cloned().chain(["still".to_owned()]).collect();
        rows.sort();
        assert_eq!(ids, rows);

        let dir = root().join("public/ui/sfx/ui");
        for (sound, embedded) in UiSound::ALL.iter().zip(WAVS) {
            let file = row(&table, *sound)["sound"]
                .as_str()
                .unwrap_or_else(|| panic!("{sound:?} is not a row of the table"));
            assert_eq!(sound.file(), file, "{sound:?}");
            assert_eq!(
                std::fs::read(dir.join(file)).expect("the shipped WAV"),
                embedded,
                "{sound:?} embeds {file}"
            );
        }
        // ⚠ And the page sends them under exactly these names.
        let named: UiSound = serde_json::from_str(r#""panel.popOut""#).expect("a table id");
        assert_eq!(named, UiSound::PanelPopOut);
        assert!(serde_json::from_str::<UiSound>(r#""sfx_beep""#).is_err());
    }

    /// ⛔ **Each sound ends when its move does**: decoded at the table's rate,
    /// it is exactly the row's length.
    #[test]
    fn every_sound_decodes_at_exactly_its_moves_length() {
        let table = table();
        let rate = u32::try_from(table["sampleRate"].as_u64().expect("a rate")).expect("u32");
        let bank = bank_at(rate);
        for sound in UiSound::ALL {
            let ms = row(&table, sound)["ms"].as_f64().expect("ms");
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frames = (ms * f64::from(rate) / 1000.0).round() as usize;
            assert_eq!(bank.sound(sound).len(), frames, "{sound:?}");
            assert!(
                bank.sound(sound).iter().any(|sample| sample.abs() > 0.01),
                "{sound:?} decoded to silence"
            );
        }
    }

    #[test]
    fn resampled_to_the_devices_rate() {
        let at_48 = bank_at(48_000);
        for (rate, ratio) in [(44_100_u32, 44_100.0 / 48_000.0), (96_000, 2.0)] {
            let bank = bank_at(rate);
            assert_eq!(bank.rate(), rate);
            for sound in UiSound::ALL {
                #[allow(clippy::cast_precision_loss)]
                let (from, to) = (
                    at_48.sound(sound).len() as f64,
                    bank.sound(sound).len() as f64,
                );
                assert!(
                    (to - from * ratio).abs() <= 1.0,
                    "{sound:?}: {from} → {to} at {rate}"
                );
            }
        }
        // ⚠ Not merely the right length: the same loudness, not a smear.
        let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
        let (a, b) = (
            peak(at_48.sound(UiSound::PanelShow)),
            peak(bank_at(44_100).sound(UiSound::PanelShow)),
        );
        assert!((a - b).abs() < 0.1 * a, "{a} at 48 kHz, {b} at 44.1 kHz");
    }

    #[test]
    fn a_bank_is_made_once_per_rate() {
        assert!(Arc::ptr_eq(&bank_at(88_200), &bank_at(88_200)));
    }

    #[test]
    fn a_wave_that_is_not_one_is_refused_rather_than_read() {
        assert!(decode(b"").is_none());
        assert!(
            decode(b"RIFF\0\0\0\0WAVEdata\x04\0\0\0\0\0\0\0").is_none(),
            "data before fmt"
        );
        let mut eight_bit = WAVS[6].to_vec();
        eight_bit[34] = 8; // bits per sample
        assert!(decode(&eight_bit).is_none());
        let mut huge = WAVS[6].to_vec();
        huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            decode(&huge).is_none(),
            "a chunk claiming more than the bytes"
        );
    }

    /// ⛔ **On unless the document says, literally, `false`.**
    #[test]
    fn the_switch_is_on_unless_it_was_turned_off() {
        assert!(on_in(None), "no file: a first run");
        assert!(on_in(Some("{}")), "a document from before the switch");
        assert!(on_in(Some("not json")));
        assert!(on_in(Some(r#"{"interfaceSounds":"no"}"#)));
        assert!(on_in(Some(r#"{"interfaceSounds":true}"#)));
        assert!(!on_in(Some(r#"{"interfaceSounds":false}"#)));
        assert_eq!(PREFERENCE_KEY, "interfaceSounds");
    }
}
