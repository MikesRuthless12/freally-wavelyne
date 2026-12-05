//! What one generator's sound is, and how it is tweaked (TASK-171).
//!
//! ⛔⛔ **Mike, 2026-08-22, and the second sentence is the hard half:** *"there
//! needs to be a way to tweak the samples/my own instruments within the
//! generators, not just inside of the editors for each, and the editor's window
//! and the tweaks in the generator's window need to match up perfectly."*
//!
//! ▶ **"Match up perfectly" is a rule about where the numbers live rather than
//! about layout.** There is **one** [`PartSound`] per part, held here, and both
//! surfaces write it: the knob row on the generator page and the per-part editor
//! in the rail. The moment either held its own idea of the reverb amount they
//! would disagree the first time a producer moved one while the other was open —
//! and the bug would look like a rendering fault rather than like two sources of
//! truth.
//!
//! ⚠ **[`crate::pad_tweaks::PadTweaks`] is the precedent and the shape is
//! copied deliberately**, including the thing that is easy to leave out:
//! `#[serde(default)]` on **the nested container as well as its parent**. That
//! is not tidiness — a bridge test caught it on `Adsr`, where one absent field
//! refused a producer's whole envelope with `missing field attackMs`.

use serde::{Deserialize, Serialize};

use crate::pad_tweaks::Adsr;
use synth::patch::EnvParams;

/// The four parts that can carry a sound of their own.
///
/// ⛔ **Drums is not one of them and Song is not one of them**, which is Mike's
/// own line: *"you can tweak any samples that are in any of the generators,
/// except the drums and song tabs."* A drum lane is tweaked per *lane* through
/// `PadTweaks`, which already exists and is a different shape — eight pads, not
/// one voice — and an arrangement is five parts at once with no single sound to
/// set.
pub const TWEAKABLE: [&str; 4] = ["melody", "counter", "bass", "chords"];

/// Whether a part is one this module speaks for.
///
/// ⚠ **Checked rather than assumed, because the part name arrives from a
/// webview.** An unknown name is refused; it is not defaulted to melody, which
/// would silently write a producer's edit onto a part they were not looking at.
pub fn is_tweakable(part: &str) -> bool {
    TWEAKABLE.contains(&part)
}

/// Which engine a part's notes and patch belong to, or `None` if it has none.
///
/// ⛔ **One mapping, because the audio thread addresses engines by index and the
/// page names parts by string.** Two spellings of that correspondence is how a
/// producer's melody ends up playing the bass's instrument.
pub fn part_index(part: &str) -> Option<u8> {
    TWEAKABLE
        .iter()
        .position(|&known| known == part)
        .map(|at| at as u8)
}

/// The name of the part at `index`, for the reverse trip.
pub fn part_name(index: u8) -> Option<&'static str> {
    TWEAKABLE.get(usize::from(index)).copied()
}

/// One generator's voice, and the controls that belong to *it* rather than to
/// its lane.
///
/// ⛔⛔ **GAIN, PAN AND THE ENVELOPE ARE DELIBERATELY NOT HERE, AND THAT IS A
/// DECISION RATHER THAN AN OMISSION.** They used to be, and they reached no
/// sound at all: they persisted, survived save and reopen, and changed nothing —
/// while [`crate::pad_tweaks::PadTweaks`] held *the same three numbers for the
/// same lane* and did reach the audio path, through `Kit::with_tweaks`, for a
/// producer's own sample. Two homes for three numbers over one lane, and which
/// one a producer's edit landed in depended on invisible state.
///
/// ▶ **`PadTweaks` is the owner now, for every lane including these four.** Gain,
/// pan and the envelope are properties of what a *lane* puts out rather than of
/// whatever is rendering it — so they keep working when a producer swaps a
/// factory sound for their own one-shot on the same part, which is the whole
/// shape of TASK-131B. What stays here is what has no `PadTweaks` counterpart:
/// the assigned sound and its three sends. [`PartControls`] is what the two
/// surfaces actually draw, and it joins the halves back together.
///
/// ⚠ **`#[serde(default)]` on every field.** This rides in the project blob, so
/// a project written by an older build arrives with fields missing — and a
/// missing field must mean "untouched", never zero where zero is a change. The
/// three fields this struct *lost* arrive from such a project as unknown keys,
/// which serde ignores; nothing audible goes with them, because they never made
/// a sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartSound {
    /// The factory sound assigned to this part, as `library::format_id` writes
    /// it, or `None` for "whatever the producer's own sample is".
    ///
    /// ⛔ **An address, not a patch.** Storing the built `Patch` would freeze
    /// 410,688 procedurally generated sounds into every project file that used
    /// one — and would silently keep an old rendering of a sound after the
    /// generator was improved. Five integers re-resolve.
    pub preset: Option<String>,
    /// The three-band tone control on this part (TASK-202).
    ///
    /// ⛔ **A tone control, not a send.** The three fields below are *amounts of
    /// an effect*; this shapes the part's own output, which is why it lands on the
    /// patch's `fx.eq` and runs **last** in `SynthEngine::process` — after the
    /// drive, where a channel strip's tone section sits.
    ///
    /// ⚠ **`#[serde(default)]` is what keeps every project ever saved loading**:
    /// an absent `eq` is a flat one, and a flat one is bypassed outright, so this
    /// changed nobody's existing sound.
    #[serde(default)]
    pub eq: synth::patch::EqParams,
    /// Reverb send, 0..=1.
    ///
    /// ⚠ **A send, not an insert.** One reverb per generator rather than one per
    /// voice: a four-note chord through per-voice reverbs pays for four of them
    /// and sounds four times as wet as the same patch on Melody.
    pub reverb: f32,
    /// Delay send, 0..=1. A send for the same reason.
    pub delay: f32,
    /// Drive, 0..=1.
    pub drive: f32,
    /// The Pitch Mod knob, 0..=1 — Lift, Grain and Air (see `synth::pitch_fx`).
    ///
    /// ⛔⛔ **A NEW NAME ON DISK, AND THE OLD ONE IS LEFT BEHIND ON PURPOSE.**
    /// Until 2026-09-24 this was `pitchMod`, a vibrato depth centred at 0.5 —
    /// and every instrument assignment wrote that 0.5 into the project. Reading
    /// the old key as the new knob would open every older project at half
    /// effect. As `pitchFx` it reads absent, which is zero, which is the
    /// instrument untouched: exactly how those projects sounded at centre.
    pub pitch_fx: f32,
}

/// ⚠ **Hand-written** so each default is stated where it is chosen.
/// `#[serde(default)]` on the container routes every missing field through here.
impl Default for PartSound {
    fn default() -> Self {
        Self {
            preset: None,
            reverb: 0.0,
            delay: 0.0,
            drive: 0.0,
            // ⛔ Zero is the instrument untouched — see the field.
            pitch_fx: 0.0,
            // ⚠ Flat, which `SynthEngine` bypasses outright — so every session
            // saved before this existed sounds exactly as it did.
            eq: synth::patch::EqParams::default(),
        }
    }
}

/// Everything the knob row and the per-part editor draw for one part — the two
/// halves joined, which is the only shape either surface has ever seen.
///
/// ⛔ **A wire type, and nothing stores one.** [`Self::split`] takes it apart on
/// the way in and [`Self::join`] rebuilds it on the way out, so the page keeps
/// one shape while the project file keeps one owner per number. Reshaping the
/// page to match the storage instead would have meant a producer setting a gain
/// on the generator page and then finding it in a different editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PartControls {
    pub preset: Option<String>,
    /// The three-band tone control on this part (TASK-202).
    ///
    /// ⛔ **A tone control, not a send.** The three fields below are *amounts of
    /// an effect*; this shapes the part's own output, which is why it lands on the
    /// patch's `fx.eq` and runs **last** in `SynthEngine::process` — after the
    /// drive, where a channel strip's tone section sits.
    ///
    /// ⚠ **`#[serde(default)]` is what keeps every project ever saved loading**:
    /// an absent `eq` is a flat one, and a flat one is bypassed outright, so this
    /// changed nobody's existing sound.
    #[serde(default)]
    pub eq: synth::patch::EqParams,
    pub reverb: f32,
    pub delay: f32,
    pub drive: f32,
    /// The Pitch Mod knob, 0..=1, drawn as 0–100%. Zero is the instrument
    /// untouched.
    ///
    /// ⚠ **Still `pitchMod` on the wire**, because nothing stores this type — the
    /// page, the phone and the web tab keep their name, and only the project
    /// file's key moved (see [`PartSound::pitch_fx`]).
    pub pitch_mod: f32,
    /// Trim, in dB. ⚠ **`PadTweaks`' range, not one of this module's own** — see
    /// [`crate::pad_tweaks::MIN_GAIN_DB`]. A wider knob here would show a number
    /// the store then clamped, which is a readout that lies.
    pub gain_db: f32,
    /// -1 hard left, 0 centre, +1 hard right.
    pub pan: f32,
    /// The amplitude envelope, drawn by the per-part editor.
    pub adsr: Adsr,
}

/// ⚠ **Hand-written for `PartSound`'s reason**, one level up.
impl Default for PartControls {
    fn default() -> Self {
        Self {
            preset: None,
            reverb: 0.0,
            delay: 0.0,
            drive: 0.0,
            pitch_mod: 0.0,
            eq: synth::patch::EqParams::default(),
            gain_db: 0.0,
            pan: 0.0,
            adsr: Adsr::default(),
        }
    }
}

impl PartControls {
    /// Take the controls apart into the two things that own them.
    ///
    /// ⚠ Clamped here rather than by either owner, so a value out of range is
    /// refused once at the boundary it arrived through rather than twice, or
    /// once and once not.
    pub fn split(mut self) -> (PartSound, crate::pad_tweaks::PadTweaks) {
        self.clamp();
        let sound = PartSound {
            preset: self.preset,
            reverb: self.reverb,
            delay: self.delay,
            drive: self.drive,
            pitch_fx: self.pitch_mod,
            eq: self.eq,
        };
        let tweaks = crate::pad_tweaks::PadTweaks {
            gain_db: self.gain_db,
            pan: self.pan,
            adsr: self.adsr,
            ..crate::pad_tweaks::PadTweaks::default()
        };
        (sound, tweaks)
    }

    /// Put them back together for the page.
    pub fn join(sound: PartSound, tweaks: &crate::pad_tweaks::PadTweaks) -> Self {
        PartControls {
            preset: sound.preset,
            reverb: sound.reverb,
            delay: sound.delay,
            drive: sound.drive,
            pitch_mod: sound.pitch_fx,
            eq: sound.eq,
            gain_db: tweaks.gain_db,
            pan: tweaks.pan,
            adsr: tweaks.adsr,
        }
    }

    /// Bring every field inside its range.
    ///
    /// ⛔⛔ **One place, and that is the finding this repo has already recorded
    /// once.** The reverse rule was written at three call sites with the
    /// mechanism left open — the one-of-N-doors failure — and clamping in the
    /// setter is what makes a future caller get it for free. Every one of these
    /// arrives from a webview, where `NaN` and `1e30` are both a `JSON.stringify`
    /// away.
    pub fn clamp(&mut self) {
        // ⚠ `NaN` fails every comparison, so `clamp` alone would let it through
        // and a `NaN` gain silences the part with nothing on screen saying why.
        self.reverb = sane(self.reverb, 0.0, 1.0, 0.0);
        self.delay = sane(self.delay, 0.0, 1.0, 0.0);
        self.drive = sane(self.drive, 0.0, 1.0, 0.0);
        self.pitch_mod = sane(self.pitch_mod, 0.0, 1.0, 0.0);
        self.gain_db = sane(
            self.gain_db,
            crate::pad_tweaks::MIN_GAIN_DB,
            crate::pad_tweaks::MAX_GAIN_DB,
            0.0,
        );
        self.pan = sane(self.pan, -1.0, 1.0, 0.0);
        self.adsr = self.adsr.clamped();
        // ⛔ **The tone control too** (found by the RC mark, 2026-11-12): it is
        // stored, and an infinity stored here was a `null` in the project file
        // and a session that would not reopen. `apply_sound` clamped it only on
        // its way to the patch.
        self.eq = self.eq.clamped();
    }
}

/// Shape a patch's amplitude envelope with the lane's own, field by field.
///
/// ⛔⛔ **A ZERO MEANS "LEAVE IT", NEVER "SET IT TO ZERO", AND THE SAMPLER
/// ALREADY SAYS SO.** `sampler::Voice::release_step` reads a `release_ms` of 0 as
/// *"the 5 ms de-click this always had"* rather than as an instant cut. Copying
/// that rule here is what stops a producer who set only an attack from also
/// getting a release of zero — a click on every note-off — on an instrument whose
/// own patch had a 350 ms tail.
///
/// ⚠ **It shapes every engine kind, including the modelled ones.** `voice.rs`
/// takes `amp_env.max(ringing)` for those, so a slow attack is heard on a piano
/// model and the model's own decaying tail is still never cut short.
pub fn shape_envelope(adsr: &Adsr, env: &mut EnvParams) {
    if adsr.attack_ms > 0.0 {
        env.attack = adsr.attack_ms / 1000.0;
    }
    if adsr.decay_ms > 0.0 {
        env.decay = adsr.decay_ms / 1000.0;
    }
    // ⚠ 0 dB is unity and therefore "untouched"; the control only attenuates.
    if adsr.sustain_db < 0.0 {
        env.sustain = crate::pad_tweaks::db_to_linear(adsr.sustain_db);
    }
    if adsr.release_ms > 0.0 {
        env.release = adsr.release_ms / 1000.0;
    }
}

/// One part's output trim as a linear multiplier per channel.
///
/// ⛔ **At the mix rather than in the patch, because the patch has nowhere to put
/// it.** `Patch::master_gain` could carry the trim, but there is no patch-level
/// pan at all — only a per-oscillator one the modelled engines never read — so
/// panning through the patch would work on wavetable instruments and silently do
/// nothing on the other twelve engines. Both numbers are applied where the part's
/// two channels are summed into the bus, which is one rule for every engine kind.
///
/// ⚠ **Constant power, so panning does not also change the loudness** — and
/// **normalised to unity at the centre**, which is the half that is easy to get
/// wrong. The textbook `cos`/`sin` law hands back 0.707 in both channels at dead
/// centre, so simply adopting it would have made every untouched part 3 dB
/// quieter than it is today, on a change whose entire purpose was that a control
/// nobody moved changes nothing. Scaled by √2 instead: centre is unity, hard over
/// is √2 in the one channel, and `L² + R²` is 2 everywhere — the constant the
/// law is named for.
pub fn mix_gains(gain_db: f32, pan: f32) -> (f32, f32) {
    let gain = crate::pad_tweaks::db_to_linear(gain_db) * std::f32::consts::SQRT_2;
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (gain * angle.cos(), gain * angle.sin())
}

impl PartSound {
    /// Does this change anything at all?
    ///
    /// ⛔ **What the knob row's visibility is NOT allowed to depend on.** A part
    /// with every control at its default still has a sound if something is
    /// assigned to it — see this module's note on `canSound`. This answers a
    /// narrower question: whether the project needs to store it.
    ///
    /// ⚠ **Gain, pan and the envelope are not asked about**, because they are
    /// not stored here any more — `PadTweaks::is_identity` answers for those, on
    /// the lane, and drops them from the project file by the same rule.
    ///
    /// ⛔ **The EQ is** (found by the RC mark, 2026-11-12): left out, a part
    /// whose only edit was its tone control was removed from the session as it
    /// was set, and the knob went back to flat.
    pub fn is_identity(&self) -> bool {
        self.preset.is_none()
            && self.reverb == 0.0
            && self.delay == 0.0
            && self.drive == 0.0
            && self.pitch_fx == 0.0
            && self.eq == synth::patch::EqParams::default()
    }

    /// Bring the three sends inside their range.
    ///
    /// ⛔⛔ **THE SPLIT TOOK THIS AWAY AND THE RESTORE PATH NEEDED IT.**
    /// `PartControls::clamp` guards everything arriving through the two bridge
    /// commands, but a `PluginSession` reaches the store two other ways — a
    /// whole session posted by `save_session_state`, and a project file the host
    /// deserializes straight into the `#[persist]` field without any command at
    /// all. `PluginSession::migrate` is where both are caught, and it needs this.
    ///
    /// ⚠ `NaN` fails every comparison, so `clamp` alone would pass it through —
    /// and a `NaN` drive is silence with nothing on screen saying why.
    pub fn clamp(&mut self) {
        self.reverb = sane(self.reverb, 0.0, 1.0, 0.0);
        self.delay = sane(self.delay, 0.0, 1.0, 0.0);
        self.drive = sane(self.drive, 0.0, 1.0, 0.0);
        self.pitch_fx = sane(self.pitch_fx, 0.0, 1.0, 0.0);
        // ⛔ See `PartControls::clamp`: the restore path stores the EQ as well.
        self.eq = self.eq.clamped();
    }
}

/// Clamp, replacing a non-finite value with `fallback` rather than passing it on.
fn sane(value: f32, low: f32, high: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_part_is_refused_rather_than_defaulted() {
        // ⛔ The name comes from a webview. Defaulting it to melody would write a
        // producer's edit onto a part they were not looking at.
        assert!(is_tweakable("melody"));
        assert!(is_tweakable("chords"));
        assert!(
            !is_tweakable("drums"),
            "drums is tweaked per lane, not per part"
        );
        assert!(!is_tweakable("song"), "an arrangement has no single sound");
        assert!(!is_tweakable(""));
        assert!(!is_tweakable("../../etc/passwd"));
    }

    #[test]
    fn a_fresh_sound_changes_nothing() {
        assert!(PartSound::default().is_identity());
    }

    #[test]
    fn assigning_a_preset_is_a_change() {
        let sound = PartSound {
            preset: Some("1.2.3.0.0".to_owned()),
            ..PartSound::default()
        };
        assert!(!sound.is_identity());
    }

    #[test]
    fn every_control_is_clamped_into_range() {
        let mut controls = PartControls {
            reverb: 9.0,
            delay: -4.0,
            drive: 1.5,
            gain_db: 400.0,
            pan: -8.0,
            ..PartControls::default()
        };
        controls.clamp();
        assert_eq!(controls.reverb, 1.0);
        assert_eq!(controls.delay, 0.0);
        assert_eq!(controls.drive, 1.0);
        assert_eq!(controls.gain_db, crate::pad_tweaks::MAX_GAIN_DB);
        assert_eq!(controls.pan, -1.0);
    }

    #[test]
    fn a_non_finite_value_falls_back_rather_than_passing_through() {
        // ⛔⛔ **`NaN` fails every comparison, so `clamp` alone lets it through** —
        // and a `NaN` gain silences the part with nothing on screen saying why.
        // Both are one `JSON.stringify` away from a page.
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut controls = PartControls {
                reverb: bad,
                gain_db: bad,
                pan: bad,
                ..PartControls::default()
            };
            controls.clamp();
            assert!(controls.reverb.is_finite(), "reverb survived {bad}");
            assert!(controls.gain_db.is_finite(), "gain survived {bad}");
            assert!(controls.pan.is_finite(), "pan survived {bad}");
        }
    }

    /// ⛔⛔ **The tone control is stored, so it is clamped at the door too**
    /// (found by the RC mark, 2026-11-12). Both clamps left `eq` out: an
    /// ordinary JSON `1e39` is `f32::INFINITY` after serde, it reached the
    /// stored `PartSound`, the save wrote it as `null` and the reopen refused
    /// the session — `pad_tweaks`' `MAX_FADE_S` failure, one field over.
    #[test]
    fn a_non_finite_eq_never_reaches_the_stored_sound() {
        let wild = synth::patch::EqParams {
            low_db: f32::INFINITY,
            mid_hz: f32::NAN,
            high_db: f32::NEG_INFINITY,
            ..synth::patch::EqParams::default()
        };
        let (sound, _) = PartControls {
            eq: wild,
            ..PartControls::default()
        }
        .split();
        let reopens = |sound: &PartSound| {
            let written = serde_json::to_string(sound).expect("a sound serializes");
            serde_json::from_str::<PartSound>(&written)
                .map(|_| ())
                .map_err(|why| format!("{written}: {why}"))
        };
        assert_eq!(
            reopens(&sound),
            Ok(()),
            "the bridge stored a sound that does not reopen"
        );

        // ⚠ And the restore path, which reaches the store without a command.
        let mut restored = PartSound {
            eq: wild,
            ..PartSound::default()
        };
        restored.clamp();
        assert_eq!(
            reopens(&restored),
            Ok(()),
            "a restore kept a sound that does not reopen"
        );
    }

    /// ⛔ **An EQ is a change the project must store** (found by the RC mark,
    /// 2026-11-12). `is_identity` asked about the preset and the four sends and
    /// not the tone control, so a part whose only edit was its EQ was removed
    /// from the session as it was set, and the knob went back to flat.
    #[test]
    fn a_part_whose_only_change_is_its_eq_is_stored() {
        let sound = PartSound {
            eq: synth::patch::EqParams {
                low_db: 3.0,
                ..synth::patch::EqParams::default()
            },
            ..PartSound::default()
        };
        assert!(!sound.is_identity(), "the EQ was dropped from the project");
    }

    #[test]
    fn an_older_project_keeps_the_fields_it_did_carry() {
        // ⛔⛔ **The defect a bridge test caught on `Adsr`.** Without
        // `#[serde(default)]` on the *nested* container as well as its parent, a
        // blob carrying only one stage is refused whole with
        // `missing field attackMs` — losing the producer's entire envelope
        // rather than the one field that was absent.
        let partial = r#"{"reverb":0.4,"adsr":{"attackMs":12.0}}"#;
        let controls: PartControls =
            serde_json::from_str(partial).expect("a partial blob must load");
        assert_eq!(controls.reverb, 0.4);
        assert_eq!(controls.adsr.attack_ms, 12.0);
        // And everything absent came back as its default rather than refusing.
        assert_eq!(controls.delay, 0.0);
        assert!(controls.preset.is_none());
    }

    #[test]
    fn a_project_written_before_the_split_still_loads() {
        // ⛔⛔ **The three fields `PartSound` LOST arrive as unknown keys**, and
        // serde must read past them rather than refusing the part's whole sound.
        // Those three never reached the audio path, so nothing audible goes with
        // them — but the assigned instrument and its sends must survive.
        let older = r#"{"preset":"7.3.2.0.1","reverb":0.5,"delay":0.25,"drive":0.1,
                        "gainDb":-3.0,"pan":0.4,"adsr":{"attackMs":12.0}}"#;
        let sound: PartSound =
            serde_json::from_str(older).expect("an older project must still open");
        assert_eq!(sound.preset.as_deref(), Some("7.3.2.0.1"));
        assert_eq!(sound.reverb, 0.5);
        assert_eq!(sound.drive, 0.1);
    }

    #[test]
    fn a_sound_round_trips_through_json() {
        let mut controls = PartControls {
            preset: Some("7.3.2.0.1".to_owned()),
            reverb: 0.5,
            delay: 0.25,
            drive: 0.1,
            gain_db: -3.0,
            pan: 0.4,
            ..PartControls::default()
        };
        controls.clamp();
        let text = serde_json::to_string(&controls).unwrap();
        assert_eq!(
            serde_json::from_str::<PartControls>(&text).unwrap(),
            controls
        );
    }

    #[test]
    fn the_two_halves_come_apart_and_go_back_together_unchanged() {
        // ⛔ The split is the whole point of the type, so a value that does not
        // survive the round trip is a producer's edit lost between two surfaces.
        let controls = PartControls {
            eq: synth::patch::EqParams::default(),
            pitch_mod: 0.6,
            preset: Some("7.3.2.0.1".to_owned()),
            reverb: 0.5,
            delay: 0.25,
            drive: 0.1,
            gain_db: -3.0,
            pan: 0.4,
            adsr: Adsr {
                attack_ms: 40.0,
                decay_ms: 120.0,
                sustain_db: -6.0,
                release_ms: 200.0,
            },
        };

        let (sound, tweaks) = controls.clone().split();
        assert_eq!(PartControls::join(sound, &tweaks), controls);
    }

    #[test]
    fn a_lanes_own_trim_and_fades_are_read_past_rather_than_reset() {
        // ⛔⛔ **A melodic lane's `PadTweaks` may already hold a one-shot's trim,
        // fades and tuning.** This surface does not draw them, and a `join` that
        // rebuilt the tweaks from what it *does* draw would silently discard
        // them the first time a producer moved the reverb knob.
        let tweaks = crate::pad_tweaks::PadTweaks {
            gain_db: -3.0,
            pan: 0.4,
            semis: 5,
            cents: -12,
            trim_start: 0.1,
            trim_end: 0.9,
            fade_in_s: 0.2,
            ..crate::pad_tweaks::PadTweaks::default()
        };
        let controls = PartControls::join(PartSound::default(), &tweaks);
        let (_, back) = controls.split();

        assert_eq!(back.gain_db, -3.0, "what it draws survives");
        assert_eq!(
            back.semis, 0,
            "and what it does not draw is NOT carried in this type — the caller \
             must merge it onto the lane's stored tweaks"
        );
    }

    #[test]
    fn a_zero_envelope_stage_leaves_the_patchs_own_alone() {
        // ⛔⛔ **The rule `sampler::Voice::release_step` already follows.** A
        // producer who sets only an attack must not also get a release of zero —
        // a click on every note-off — on an instrument whose own patch had a
        // 350 ms tail.
        let mut env = EnvParams::amp_default();
        let untouched = env;
        shape_envelope(&Adsr::default(), &mut env);
        assert_eq!(env.attack, untouched.attack);
        assert_eq!(env.decay, untouched.decay);
        assert_eq!(env.sustain, untouched.sustain);
        assert_eq!(env.release, untouched.release);

        shape_envelope(
            &Adsr {
                attack_ms: 50.0,
                ..Adsr::default()
            },
            &mut env,
        );
        assert_eq!(env.attack, 0.05, "the stage that was set is set");
        assert_eq!(
            env.release, untouched.release,
            "and the three that were not are the patch's own"
        );
    }

    /// ⛔ **The envelope is heard on a modelled instrument as far as the
    /// producer shaped it** (Mike, 2026-11-15, his pick): untouched, the model
    /// as it is; an attack, decay or sustain, the held note; a release, the
    /// whole note (`synth::patch::ModelEnvelope`).
    #[test]
    fn the_lanes_envelope_says_how_much_of_a_modelled_sound_it_shapes() {
        use synth::patch::ModelEnvelope;
        let shaped = |adsr: Adsr| {
            let mut patch = synth::patch::Patch::init_sound();
            apply_sound(&mut patch, &PartSound::default(), &adsr);
            patch.model_envelope
        };
        assert_eq!(shaped(Adsr::default()), ModelEnvelope::Gate);
        for held in [
            Adsr {
                attack_ms: 1200.0,
                ..Adsr::default()
            },
            Adsr {
                decay_ms: 90.0,
                ..Adsr::default()
            },
            Adsr {
                sustain_db: -6.0,
                ..Adsr::default()
            },
        ] {
            assert_eq!(shaped(held), ModelEnvelope::Held, "{held:?}");
        }
        assert_eq!(
            shaped(Adsr {
                attack_ms: 40.0,
                release_ms: 20.0,
                ..Adsr::default()
            }),
            ModelEnvelope::Whole
        );
        // Absolute, as the sends are: an envelope put back is the model again.
        let mut patch = synth::patch::Patch::init_sound();
        let sound = PartSound::default();
        let release = Adsr {
            release_ms: 20.0,
            ..Adsr::default()
        };
        apply_sound(&mut patch, &sound, &release);
        apply_sound(&mut patch, &sound, &Adsr::default());
        assert_eq!(patch.model_envelope, ModelEnvelope::Gate);
    }

    #[test]
    fn the_envelope_converts_milliseconds_and_decibels() {
        let mut env = EnvParams::amp_default();
        shape_envelope(
            &Adsr {
                attack_ms: 40.0,
                decay_ms: 120.0,
                sustain_db: -6.0,
                release_ms: 200.0,
            },
            &mut env,
        );
        assert_eq!(env.attack, 0.04);
        assert_eq!(env.decay, 0.12);
        assert_eq!(env.release, 0.2);
        // -6 dB is a little over half amplitude.
        assert!(
            (env.sustain - 0.5012).abs() < 0.001,
            "sustain came out {}",
            env.sustain
        );
    }

    #[test]
    fn a_part_nobody_panned_is_left_exactly_as_loud_as_it_was() {
        // ⛔⛔ **The trap in adopting a textbook pan law.** `cos`/`sin` hands back
        // 0.707 in both channels at dead centre, so a straight adoption would
        // have made every untouched part 3 dB quieter — on a change whose whole
        // purpose was that a control nobody moved changes nothing.
        let (l, r) = mix_gains(0.0, 0.0);
        assert!((l - 1.0).abs() < 1e-5, "centre must be unity, got {l}");
        assert!((r - 1.0).abs() < 1e-5, "centre must be unity, got {r}");
    }

    #[test]
    fn the_centre_of_the_pan_is_not_a_volume_dip() {
        // ⚠ Constant power: `L² + R²` holds across the travel, so a part panned
        // hard over is as loud as the same part centred.
        let centre = mix_gains(0.0, 0.0);
        let power = |(l, r): (f32, f32)| l * l + r * r;
        for pan in [-1.0, -0.5, 0.0, 0.25, 1.0] {
            let at = mix_gains(0.0, pan);
            assert!(
                (power(at) - power(centre)).abs() < 1e-4,
                "power moved at pan {pan}: {:?} against {centre:?}",
                at
            );
        }

        let (hard_l, hard_r) = mix_gains(0.0, -1.0);
        assert!(hard_r.abs() < 1e-6, "hard left must be silent on the right");
        assert!((hard_l - std::f32::consts::SQRT_2).abs() < 1e-5);
    }

    #[test]
    fn a_pan_past_the_ends_is_clamped_rather_than_folded_back() {
        // ⛔ The number arrives from a webview. Past ±1 the raw angle walks back
        // round the circle, so 2.0 would pan a part *left* — a control that
        // reverses when it is pushed too far.
        assert_eq!(mix_gains(0.0, -4.0), mix_gains(0.0, -1.0));
        assert_eq!(mix_gains(0.0, 9.0), mix_gains(0.0, 1.0));
    }

    #[test]
    fn the_trim_is_decibels_rather_than_a_multiplier() {
        let centre = mix_gains(0.0, 0.0).0;
        let half = mix_gains(-6.0, 0.0).0;
        assert!(
            (half / centre - 0.5012).abs() < 0.001,
            "-6 dB came out {}",
            half / centre
        );

        let loud = mix_gains(crate::pad_tweaks::MAX_GAIN_DB, 0.0).0;
        assert!(loud > centre, "positive headroom must actually be louder");

        let floor = mix_gains(crate::pad_tweaks::MIN_GAIN_DB, 0.0).0;
        assert!(floor < 0.002, "the floor must be effectively off: {floor}");
    }
}

/// Whether this engine has a vibrato of its own.
///
/// ⚠ **The instrument browser's Modulated / Struck filter, and no longer the
/// Pitch Mod knob's gate.** Since 2026-09-24 the knob is a stage after the
/// voices (`synth::pitch_fx`) and reaches every engine; this still answers the
/// question the filter asks — does the instrument itself sing in pitch.
pub fn has_pitch_mod(engine: synth::engine_kind::EngineKind) -> bool {
    use synth::engine_kind::EngineKind;
    matches!(
        engine,
        EngineKind::Bowed
            | EngineKind::Wind
            | EngineKind::Vocal
            | EngineKind::Reed
            | EngineKind::Wavetable
    )
}

/// The third-octave centres the analyser reports, in Hz.
///
/// ⛔ **Logarithmic, because that is how the ear and every graphic EQ divide the
/// spectrum.** Linear bins would spend three quarters of the display above 5 kHz,
/// where almost nothing a producer wants to duck lives.
pub const SPECTRUM_BANDS: [f32; 27] = [
    31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0,
    800.0, 1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0, 4_000.0, 5_000.0, 6_300.0,
    8_000.0, 10_000.0, 12_500.0,
];

/// The quietest band the display draws, in dB. Anything below reads as silence.
pub const SPECTRUM_FLOOR_DB: f32 = -72.0;

/// Each band's level in dB, for one window of a part's output (TASK-202).
///
/// ⛔⛔ **HERE RATHER THAN IN THE PLUGIN BECAUSE BOTH SURFACES ANSWER THE SAME
/// COMMAND.** `part_spectrum` is served by the plugin from a real ring and by the
/// tab as a stated absence, and the *scale* — which bands, what floor — has to be
/// identical or the EQ's display means two different things depending on where a
/// producer opened it.
///
/// ⛔ **Runs on the editor thread and nowhere else.** Twenty-seven band-pass
/// filters over four thousand samples is a few hundred thousand multiplies: an
/// eyeblink here, and a dropout inside an audio callback.
pub fn spectrum_of(window: &[f32], rate: f32) -> Vec<f32> {
    SPECTRUM_BANDS
        .iter()
        .map(|&hz| band_db(window, hz, rate))
        .collect()
}

/// One band's RMS level, in dB relative to full scale.
///
/// ⚠ **Q of 4.3 is the third-octave width** — wider and neighbouring bands smear
/// into each other, narrower and a tone between two centres reads as a dip that
/// is the filter's rather than the music's.
fn band_db(window: &[f32], hz: f32, rate: f32) -> f32 {
    // ⛔ A band whose centre is past Nyquist cannot be measured, and a filter
    // asked for one rings rather than refusing. At 44.1 kHz nothing here is, but
    // a host running at 22.05 kHz would put the top three over.
    if hz >= rate * 0.49 {
        return SPECTRUM_FLOOR_DB;
    }
    let mut filter = synth::resonator::Biquad::default();
    filter.bandpass(hz, 4.3, rate);
    let energy: f32 = window
        .iter()
        .map(|&sample| {
            let out = filter.process(sample);
            out * out
        })
        .sum();
    let rms = (energy / window.len() as f32).sqrt();
    if rms <= 0.0 {
        return SPECTRUM_FLOOR_DB;
    }
    (20.0 * rms.log10()).max(SPECTRUM_FLOOR_DB)
}

/// Put a [`PartSound`]'s knobs onto a patch.
///
/// ⛔⛔ **ONE FUNCTION, BECAUSE THERE ARE TWO RENDERERS AND THEY HAD DIFFERENT
/// FEATURES.** This lived inline in `Shared::reload_part_patch`, which is the
/// **live** road — the audio callback's voices. The **offline** road,
/// `plugin/src/audio/render.rs`, never had it at all: an exported or dragged
/// melodic stem came out of the sampler with no reverb, no delay, no drive and
/// no pitch mod, on a kit pad rather than the instrument the producer chose
/// (TASK-203). Writing a second copy for the offline path is how that
/// divergence would come straight back, so there is one copy and both call it.
///
/// ⚠ **Absolute assignments for the three sends**, so turning a knob twice does
/// not compound whether this ran over a fresh patch or a live one.
///
/// ⛔ **Pitch Mod is an absolute assignment now, like the sends.** It used to
/// ramp each engine's own vibrato; it is a stage after the voices
/// (`synth::pitch_fx`) that reaches every engine the same way, so there is no
/// authored baseline to re-resolve and nothing to compound.
///
/// ⚠ **Only over a factory instrument**: a producer's own sample goes through
/// the sampler, which has no effects chain at all.
pub fn apply_sound(patch: &mut synth::patch::Patch, sound: &PartSound, adsr: &Adsr) {
    patch.fx.reverb.mix = sound.reverb;
    patch.fx.reverb.enabled = sound.reverb > 0.0;
    patch.fx.delay.mix = sound.delay;
    patch.fx.delay.enabled = sound.delay > 0.0;
    patch.fx.drive = sound.drive;
    // ⛔ **The tone control, and this line is what makes TASK-202 reach a FILE.**
    // `apply_sound` is the one function both renderers call, so the EQ lands in
    // the exported and dragged audio by the same road the reverb does — which is
    // the whole point of TASK-203 having gone first.
    patch.fx.eq = sound.eq.clamped();
    // ⛔ Pitch Mod — Lift, Grain and Air — by the same road, so it reaches the
    // exported and dragged file as well as what is heard.
    patch.fx.pitch_fx = sound.pitch_fx;

    // ⚠ The lane's envelope, over whatever is there, stage by stage — a zero
    // stage means "leave it". See [`shape_envelope`].
    shape_envelope(adsr, &mut patch.amp_env);
    // ⛔ And how much of a modelled instrument it is heard on (Mike,
    // 2026-11-15, his pick): as far as the producer shaped it, and an untouched
    // one not at all, so every factory sound stays. Absolute, like the sends.
    patch.model_envelope = model_envelope(adsr);
}

/// How much of a modelled instrument the lane's envelope shapes: none while it
/// is untouched; the held note once its attack, decay or sustain is set; the
/// whole note once its release is. See `synth::patch::ModelEnvelope`.
pub fn model_envelope(adsr: &Adsr) -> synth::patch::ModelEnvelope {
    use synth::patch::ModelEnvelope;
    if adsr.release_ms > 0.0 {
        ModelEnvelope::Whole
    } else if adsr.attack_ms > 0.0 || adsr.decay_ms > 0.0 || adsr.sustain_db < 0.0 {
        ModelEnvelope::Held
    } else {
        ModelEnvelope::Gate
    }
}

#[cfg(test)]
mod pitch_fx_tests {
    use super::*;

    #[test]
    fn the_knob_reaches_the_patch_by_the_road_every_renderer_takes() {
        // ⛔ `apply_sound` is the one function the live road and the offline
        // one both call — so this line is what puts Pitch Mod in the file.
        let mut patch = synth::patch::Patch::init_sound();
        let sound = PartSound {
            pitch_fx: 0.7,
            ..PartSound::default()
        };
        apply_sound(&mut patch, &sound, &Adsr::default());
        assert_eq!(patch.fx.pitch_fx, 0.7);
    }

    #[test]
    fn an_older_project_opens_with_the_knob_at_zero() {
        // ⛔⛔ Every instrument assignment wrote the old vibrato's centre, 0.5,
        // under `pitchMod`. Read as the new knob that would be half effect on
        // every project ever saved; it must be the instrument untouched.
        let old = r#"{"preset":"7.3.2.0.1","reverb":0.2,"delay":0.0,"drive":0.0,"pitchMod":0.5}"#;
        let sound: PartSound = serde_json::from_str(old).expect("an old project still loads");
        assert_eq!(sound.pitch_fx, 0.0);
        assert_eq!(sound.reverb, 0.2);
    }

    #[test]
    fn the_page_and_the_file_carry_the_same_number() {
        let controls = PartControls {
            pitch_mod: 0.35,
            ..PartControls::default()
        };
        let (sound, tweaks) = controls.split();
        assert_eq!(sound.pitch_fx, 0.35);
        assert_eq!(PartControls::join(sound, &tweaks).pitch_mod, 0.35);
    }

    #[test]
    fn a_turned_knob_is_something_a_project_must_store() {
        let sound = PartSound {
            pitch_fx: 0.1,
            ..PartSound::default()
        };
        assert!(!sound.is_identity());
        assert!(PartSound::default().is_identity());
    }

    #[test]
    fn a_nan_from_the_page_is_the_instrument_untouched() {
        let mut controls = PartControls {
            pitch_mod: f32::NAN,
            ..PartControls::default()
        };
        controls.clamp();
        assert_eq!(controls.pitch_mod, 0.0);
    }
}

#[cfg(test)]
mod spectrum_tests {
    use super::*;

    const RATE: f32 = 44_100.0;

    /// A pure tone at `hz`, one scope window long.
    fn tone(hz: f32) -> Vec<f32> {
        (0..4_096)
            .map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / RATE).sin())
            .collect()
    }

    /// Which band came out loudest.
    fn peak_band(levels: &[f32]) -> usize {
        levels
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(at, _)| at)
            .unwrap_or(0)
    }

    /// ⛔⛔ **THE ANALYSER MEASURES, RATHER THAN DRAWING SOMETHING PLAUSIBLE.**
    /// A spectrum that always answers a nice-looking curve is the
    /// measurement-that-cannot-fail this project has a rule about — so this
    /// feeds it a tone and demands the tone's own band wins.
    #[test]
    fn a_tone_lights_its_own_band() {
        for (hz, expected) in [(100.0, 100.0), (1_000.0, 1_000.0), (4_000.0, 4_000.0)] {
            let levels = spectrum_of(&tone(hz), RATE);
            let at = peak_band(&levels);
            assert_eq!(
                SPECTRUM_BANDS[at], expected,
                "a {hz} Hz tone peaked at {} Hz",
                SPECTRUM_BANDS[at]
            );
        }
    }

    /// ⚠ **A louder tone reads louder**, or the display is a shape rather than a
    /// level and "duck the highs" has nothing to aim at.
    #[test]
    fn a_quieter_tone_reads_quieter() {
        let loud = spectrum_of(&tone(1_000.0), RATE);
        let quiet: Vec<f32> = tone(1_000.0).iter().map(|s| s * 0.1).collect();
        let quiet = spectrum_of(&quiet, RATE);
        let at = peak_band(&loud);
        // -20 dB of signal is -20 dB of reading, within the filter's own slop.
        assert!(
            (loud[at] - quiet[at] - 20.0).abs() < 1.0,
            "0.1x should read 20 dB down: {} against {}",
            loud[at],
            quiet[at]
        );
    }

    /// ⚠ **Silence reads as the floor**, not as `-inf` or a `NaN` — both of which
    /// reach a canvas and draw nothing at all.
    #[test]
    fn silence_is_the_floor_rather_than_infinity() {
        for level in spectrum_of(&[0.0f32; 4_096], RATE) {
            assert_eq!(level, SPECTRUM_FLOOR_DB);
        }
    }

    /// ⛔ **A band past Nyquist is refused rather than rung.** At 44.1 kHz none
    /// of these are, but a host at 22.05 kHz puts the top three over — and a
    /// band-pass asked for a centre above Nyquist does not fail, it resonates.
    #[test]
    fn a_band_past_nyquist_reads_as_the_floor() {
        let levels = spectrum_of(&tone(1_000.0), 22_050.0);
        for (at, &hz) in SPECTRUM_BANDS.iter().enumerate() {
            if hz >= 22_050.0 * 0.49 {
                assert_eq!(levels[at], SPECTRUM_FLOOR_DB, "{hz} Hz was measured anyway");
            }
        }
    }
}
