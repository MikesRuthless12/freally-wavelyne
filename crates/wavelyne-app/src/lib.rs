//! # `wavelyne-app`
//!
//! The application layer behind the Tauri seam — what the commands *answer*,
//! separated from the macro plumbing that exposes them.
//!
//! The front end never talks to `wavelyne-audio` or `wavelyne-project` directly.
//! Every call crosses this seam, which is what makes the command surface
//! something a ts-rs drift gate can check.
//!
//! ⚠ **Where the `#[tauri::command]` wrappers live, and why it is not here.**
//! `tauri::generate_context!` reads `tauri.conf.json` and the permission
//! manifest that `tauri_build::build()` produced, and it resolves both relative
//! to *the crate being compiled*. Only `src-tauri` runs that build script, so
//! only `src-tauri` can host the wrappers. Keeping the answers here rather than
//! there is the useful half of the split anyway: this crate has no `tauri`
//! dependency, so it compiles and tests in a fraction of the time and without a
//! window.
//!
//! ⚠ A meter never comes back through this seam. Build Philosophy §5: a readout
//! that can lie will, and a meter through a JSON IPC channel lies under load —
//! meters read a shared-memory ring instead, from Phase 2.

pub mod arrangement;
/// ⛔⛔ The arrangement picker's edits: several arrangements, and merging them — TASK-437S.
pub mod arrangements;
pub mod audio;
/// ⛔ Which audition owns the preview voice — TASK-382, R4-3.
pub mod auditions;
pub mod bounce;
/// ⛔ The civil calendar from a day count — one copy for every date the app writes.
pub(crate) mod calendar;
/// ⛔ The factory chains — a whole rack, ready, on the browser's shelf — TASK-374A.
pub mod chains;
/// ⛔ Wavelyne Chord Trigger's library and pads, and Wavelyne Glide's lane — TASK-448, TASK-449.
pub mod chordglide;
/// ⛔ One clip heard alone through the preview voice — TASK-437S (FL's playback tool).
pub mod clipaudition;
/// ⛔ Turning a clip into the other kind, on real samples — TASK-099A.
pub mod clipconvert;
/// ⛔ Where a clip's window over its source begins — one answer, two readers.
pub mod clipwindow;
/// ⛔ The companion export — stems and MIDI any DAW can open, TASK-125.
pub mod companion;
pub mod crash;
/// ⛔ The command door into a hosted Freally plugin — the phone's *Generate*, TASK-617.
pub mod door;
/// ⛔ What a track, several or the whole arrangement carry when they are
/// dragged out of the window, as MIDI or as audio — TASK-367.
pub mod dragout;
/// ⛔ What a file dragged onto the arrangement becomes — TASK-049.
pub mod drop;
/// ⛔ The drum grid's step sequencer: swing, the machine's pads, its choke —
/// TASK-380A.
pub mod drumgrid;
/// ⛔ The Drum Map, as the app plays and edits it — TASK-380B.
pub mod drummap;
/// ⛔ The drum machine's pads, as its face sees and edits them — TASK-380.
pub mod drumpads;
/// ⛔ Wavelyne Echo Reverb's face: its network's wiring, and a control held by a hand —
/// played, never recorded (TASK-654).
pub mod echoreverbview;
pub mod editor;
pub mod exporting;
pub mod external;
/// ⛔ A shown device's own readings, for its face — TASK-635 (Phase M12's faces).
pub mod facereadings;
/// ⛔ The factory libraries, as a face lists them and puts one onto its device — TASK-612.
pub mod factory;
/// ⛔⛔ The Final check window's backend — Phase M6, TASK-417–419: a master for
/// each destination, the Loudness Staircase and the Spec Gate.
pub mod finalcheck;
/// ⛔ TASK-635: the flagship faces' live views and gestures — Wavelyne EQ, Resonance,
/// Compressor, Bus Compressor and Limiter.
pub mod flagview;
/// ⛔ Wavelyne Grain Layers' files: its budget, its presets, a moved file found again and a
/// layer embedded in the project's chunks (TASK-466).
pub mod grain_layers;
/// ⛔ Wavelyne Groove's library of feels and its print to a MIDI clip (TASK-447).
pub mod groove;
/// ⛔ Headphone correction (TASK-868): the curve that is played, read from a published text or
/// a list of the producer's own, and whether one may be fetched. Pure: no socket, no file.
pub mod headphones;
pub mod held;
/// ⛔ Freally Handscore's intake: an audio or MIDI file's melody, chords and
/// bass, brought in as MIDI tracks — TASK-362.
pub mod intake;
/// ⛔ Kick and Bass Match, the explorer's panel — a kick against a folder of basses, read on a
/// pool and ranked (TASK-444).
pub mod kickbass;
/// ⛔⛔ The clip launcher: clips launched on the beat, scenes in rows — TASK-437S.
pub mod launch;
/// ⛔ TASK-679C: the look samples' pictures — a time device's own answer to a hit.
pub mod lookview;
/// ⛔ Honest master metering and the platform table — TASK-124.
pub mod loudness;
/// ⛔ The Lyric Lane's view and edit pair — TASK-118, FR-025.
pub mod lyrics;
/// ⛔ The faces of Wavelyne Reverb, Plate, Room and Voice Changer: their curves, the scale, the
/// impulse-file match (TASK-654).
pub mod m13bview;
/// ⛔ Wavelyne Stutter's bank and the editor's moves, for its face — TASK-654 (Phase M13's
/// faces: Pitch Delay, Lo-Fi and Stutter).
pub mod m13cview;
/// ⛔ The masking radar’s analysis side — TASK-123.
pub mod masking;
/// ⛔ A hardware MIDI keyboard, played and recorded — TASK-034.
pub mod midiin;
pub mod mixer;
/// ⛔ Wavelyne Phaser's and Wavelyne Filter's modulation block (pattern, steps, drawn cycle), as
/// their faces edit it — TASK-654.
pub mod motionstate;
pub mod notecapture;
pub mod noteview;
/// ⛔ A worker that sleeps until a command gives it work — TASK-679D.
pub mod pacing;
/// ⛔ PACK — up to 25 one-shots from any of the 1,648 instruments, auditioned,
/// swapped and exported — TASK-382, FR-102A.
pub mod pack;
/// ⛔ The low-end pair: Wavelyne Sub and Wavelyne Width linked by one crossover (TASK-610).
pub mod pair;
/// ⛔ The arrangement's picker and its paint — TASK-437O.
pub mod palette;
pub mod panel;
/// ⛔ Pattern mode — the open pattern looped without placing it, FL Studio's
/// PAT/SONG switch — TASK-387C.
pub mod patternplay;
pub mod patternrack;
/// ⛔ The titlebar's performance meter: the audio thread, Wavelyne's CPU and
/// memory against the machine's, and the heaviest tracks — TASK-638.
pub mod perf;
/// ⛔ MixSir's application half — the pairing URL, the QR and the sidecar's
/// framing — TASK-437, FR-131.
pub mod phone;
pub mod phraseview;
pub mod playback;
/// ⛔ FL Studio's playlist operations the arrangement lacked — merge, stretch, clone — TASK-437S.
pub mod playlist;
pub mod plugins;
pub mod prefs;
pub mod preview;
pub mod qos;
pub mod recipe;
/// ⛔ The keyed refusal the page says in the producer's language.
pub mod refusal;
pub mod relink;
/// ⛔ A moved or stretched clip's rendition, made off the audio thread and kept
/// on disk — TASK-412, TASK-413.
pub mod rendition;
/// ⛔ Wavelyne Retro Record's worker, settings and saves — TASK-481–483.
pub mod retro;
/// ⛔ The samplers' files: put on a slot, decoded once, handed to the device —
/// TASK-380D.
pub mod samples;
/// ⛔ A MIDI note or controller heard as a switch for Chord Trigger's scan — TASK-448.
pub mod scanswitch;
/// ⛔ Freally Handscore's bridge, behind one Tauri command — TASK-351.
pub mod score;
pub mod session;
/// ⛔ The Discord session card — TASK-121.
pub mod sessioncard;
/// ⛔⛔ Wavelyne Shaper's face: its block, its curves traced and edited — TASK-654.
pub mod shaperview;
pub mod shapeview;
/// ⛔ The sheets' PDF, saved where the producer chooses and nowhere else — TASK-396.
pub mod sheetpdf;
/// ⛔ Wavelyne Siren's block and presets, and Wavelyne Dispersion Delay's curve — TASK-461–463.
pub mod siren;
/// ⛔ A whole song dropped onto the arrangement, and each part's sound — TASK-361C/D.
pub mod smf_import;
/// ⛔ The producer's stars and saved sounds, for the instrument browser — TASK-382.
pub mod soundbook;
/// ⛔ Time opened and closed across the whole song, and the track size
/// presets — TASK-437Q.
pub mod spans;
/// ⛔ A render kept on disk, not in memory, for an export that must see the whole
/// song first — TASK-422.
pub mod spool;
pub mod store;
/// ⛔⛔ Wavelyne Storm's map, presets and three layers as its face edits and renders them —
/// TASK-467–469.
pub mod storm;
/// ⛔ Wavelyne Sub's face, live: its readings and the low-end analyser (TASK-607, TASK-611).
pub mod subview;
/// ⛔⛔ A suggestion on every card, and *Mix it for me* — TASK-420 (FR-128): by rule and
/// measurement, no model; each applied as one `Operation`.
pub mod suggest;
pub mod tags;
pub mod takewire;
/// ⛔⛔ The Session Timelapse — TASK-120, FR-060. **Derived from the operation
/// log at export time; there is no capture loop, and adding one is a regression.**
pub mod timelapse;
pub mod timing;
/// ⛔ TASK-1340.8: Wavelyne Tune's face, live.
pub mod tuneview;
/// ⛔ The interface sounds' bank — the playbook's WAVs, embedded, decoded and
/// resampled to the device's rate for `wavelyne_audio::uisfx` — and the
/// preference that switches them.
pub mod uisfx;
/// ⛔ The updater's policy — TASK-128, § F-32. The one outbound connection the
/// application shell makes, and everything that decides whether it may happen.
pub mod update;
pub mod vocal_chains;
pub mod wavetable;
/// ⛔⛔ An old project's lanes on a widened stock control, read across at every door a project
/// comes in by — the owner's answer of 2026-11-14.
pub mod widened;
pub mod window;

use serde::Serialize;
use ts_rs::TS;

/// What the front end is told about the build it is running inside.
///
/// ⛔ Every field here is a fact about *this build*. Nothing about the machine,
/// the user or the session belongs in it — charter rule 3, and the legal and
/// privacy matrix packet-captures a whole session to check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct BuildInfo {
    /// The version, read from `Cargo.toml` at compile time so it cannot drift
    /// from the tag the way a hand-maintained constant does.
    pub version: &'static str,
    /// The target triple this binary was compiled for.
    pub target: &'static str,
}

impl BuildInfo {
    /// The build's own facts.
    #[must_use]
    pub fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            target: current_target(),
        }
    }
}

/// The target triple, resolved at compile time.
///
/// `std` has no stable way to ask, and a build script that writes one is a
/// build script to keep working; the five triples Wavelyne ships to are named here
/// and anything else is honest about not knowing.
const fn current_target() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "aarch64-pc-windows-msvc"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "x86_64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "x86_64-unknown-linux-gnu"
    } else {
        "unknown"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ⚠ Dev-dependencies of `tests/a_midi_master_song_drag_sounds_the_same_here.rs`
    // (TASK-400B), and the lib's own test binary links them too — so
    // `unused_crate_dependencies` fires here. Named, not `#[allow]`-ed, as
    // `wavelyne-project` names `syn`.
    use engine as _;
    use freally_library as _;
    use synth as _;

    #[test]
    fn build_info_reports_the_crate_version() {
        // ⛔ Not a tautology: `wavelyne-app` and `freally-wavelyne` both inherit
        // `version.workspace`, so this fails the moment one of them stops doing
        // that — which is how a bundle ends up carrying the previous version
        // number, the classic release bug and step 2 of the release build.
        assert_eq!(BuildInfo::current().version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn build_info_carries_nothing_about_the_machine() {
        // Charter rule 3. If a field is ever added that names the user, the
        // host or a path, this test is where it should become a conversation.
        let json = serde_json::to_string(&BuildInfo::current()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let object = value.as_object().unwrap();
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["target", "version"]);
    }

    #[test]
    fn the_target_triple_is_one_wavelyne_ships_to() {
        assert_ne!(
            current_target(),
            "unknown",
            "this build is for a target the packaging matrix does not cover"
        );
    }
}

/// What the audio engine is actually doing.
///
/// ⛔ **Every field is what happened, not what was asked for.** Build Philosophy
/// §5, and it is why `wavelyne_audio::engine::Controls` publishes rather than
/// echoes: a UI drawing the position it requested would be a playhead that
/// predicts, which § 5 forbids by name.
///
/// ⚠ `running: false` with a `failure` is a real, renderable state — a laptop
/// mid-driver-update, a container with no ALSA, a Mac that has not been given
/// permission. None of them is a reason for the application not to start.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct AudioStatus {
    /// Is a device open and rendering?
    pub running: bool,
    /// Why not, if not. ⚠ Text, because there is nothing actionable to match on.
    pub failure: Option<String>,
    /// What the output device is called.
    ///
    /// ⛔ **The banner names it.** TASK-035: "the audio device stopped" tells a
    /// producer with three interfaces nothing at all.
    pub device: Option<String>,
    /// The rate it opened at. ⚠ `0` when nothing is open.
    pub sample_rate: u32,
    /// The playhead, in subticks, as the audio thread last published it.
    #[ts(type = "number")]
    pub position: u64,
    /// ⛔ Device gaps. Never smoothed, never reset except by the user.
    pub xruns: u32,
    /// Has the stream stopped on its own? ⚠ An interface unplugged mid-session.
    pub stopped: bool,
    /// How many inputs the open device has. ⚠ `0` when nothing is open.
    ///
    /// ⛔ **What the input picker offers**, so it cannot offer a channel the
    /// hardware does not have.
    pub input_channels: u16,
    /// `stopped`, `playing`, `recording` or `countingIn`.
    ///
    /// ⛔ **What the transport IS, not what was asked for.** A count-in is its
    /// own state rather than a flag on recording, because during it the
    /// metronome clicks and the recorder does not — and the button has to say
    /// so.
    pub transport: String,
    /// ⛔⛔ **How long the audio thread takes a block, against the block** —
    /// G-1, for TASK-384's Verify: the last second of blocks, measured by the
    /// callback itself (`wavelyne_audio::engine::BlockLoad`). ⚠ Absent while
    /// no device is rendering, and until the first second has been — never a
    /// zero that reads as an idle thread.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<AudioLoad>,
}

/// ⛔ **One window of the audio thread's time per block** — G-1, see
/// [`AudioStatus::load`]. Every figure in microseconds.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS,
)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct AudioLoad {
    /// The mean time a block took.
    pub mean_us: u32,
    /// The longest a block took.
    pub peak_us: u32,
    /// ⛔ What a block may take — its own length in time. `meanUs / budgetUs`
    /// is the audio thread's load.
    pub budget_us: u32,
    /// How many blocks the window holds.
    pub blocks: u32,
    /// How many took longer than their own length — each a block the device
    /// was handed late.
    pub late: u32,
    /// ⛔ TASK-638: **the buffer, as it really arrives** — the window's mean
    /// block, in frames. The performance meter's *48 kHz · 256*.
    pub frames: u32,
}

impl From<wavelyne_audio::engine::LoadReading> for AudioLoad {
    fn from(reading: wavelyne_audio::engine::LoadReading) -> Self {
        Self {
            mean_us: reading.mean_us,
            peak_us: reading.peak_us,
            budget_us: reading.budget_us,
            blocks: reading.blocks,
            late: reading.late,
            frames: reading.frames,
        }
    }
}

/// One mixer strip, as the UI draws it.
///
/// ⚠ **A projection of `wavelyne_audio::mixer::Channel`, not a second copy of
/// it.** The engine owns the mixer; this is what the seam hands across for
/// drawing, rebuilt from the engine on every read. There is no path that lets
/// the UI's copy drift, because the UI has no copy — it has this frame's answer.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ChannelStrip {
    /// Stable across graph rebuilds.
    pub id: u32,
    /// ⛔ **The project track this strip draws** — `None` for the master.
    ///
    /// ⚠ **This is the strip's real identity.** TASK-045B: a track is a project
    /// entity and the mixer is a projection of it, so every gesture the rack
    /// makes names a `TrackId` and becomes an `Operation`. The `id` above is the
    /// engine's channel, which is what decides the meter slot and nothing else.
    ///
    /// ⛔ `None` is also how the front end knows which strip cannot be deleted
    /// or dragged: the master has no `Track` behind it, everything sums into it,
    /// and a rack without one has nowhere to put the audio.
    pub track_id: Option<String>,
    /// The group this strip is folded into, if any. ⚠ TASK-050.
    pub parent_id: Option<String>,
    /// The track's name. ⛔ One name — a track *is* its mixer channel.
    pub name: String,
    /// `audio`, `midi`, `group` or `master`.
    ///
    /// ⚠ **Audio and MIDI are distinct here**, not both "track": the arrangement
    /// draws them in different colours and in different shapes (TASK-046), and a
    /// drop of the wrong kind onto one is refused (TASK-049). One name for both
    /// would put that distinction in a second place.
    pub kind: String,
    /// Fader position, in decibels.
    pub gain_db: f32,
    /// −1.0 hard left … 1.0 hard right.
    pub pan: f32,
    /// ⛔⛔ **THE STRIP'S OWN SEVEN KNOBS** — Freally Flipcopy's grid: `eqLowDb`,
    /// `eqMidDb` and `eqHighDb` (−18 to +18 dB, 0 flat), and `room`, `echo`,
    /// `heat` and `pitchMod` (0 to 1, 0 off). See
    /// `wavelyne_project::track::StripFx`; the page turns one through
    /// `mixer_set_fx`.
    ///
    /// ⚠ **Present on every strip** — groups included — even when every knob
    /// is at zero. ⛔ On the master since TASK-423, for its one knob: Granular,
    /// kept on the project (`Project::master_granular`); the rest of the
    /// master's are their resting defaults and the page draws only Granular.
    /// ⛔ Granular and the strip compressor (`granular`, `compressorOn`,
    /// `compressorThresholdDb`, `compressorRatio`, `compressorAttackMs`,
    /// `compressorReleaseMs`, `compressorMakeupDb`) since TASK-423.
    /// ⚠ Where the PRODUCER left each knob; an automation lane moves what the
    /// engine plays and not this, as the fader's lane does not move `gainDb`.
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx: Option<wavelyne_project::track::StripFx>,
    /// Silenced by its own button.
    pub mute: bool,
    /// Lit by its own button.
    pub solo: bool,
    /// ⛔ Whether it can actually be **heard**, which is not the same as
    /// `!mute`: solo, a muted group and a soloed descendant all change it. The
    /// engine works it out so the UI cannot get the rule wrong a second time.
    pub audible: bool,
    /// Which meter slot draws this strip, if any.
    pub meter: Option<u32>,
    /// ⛔ Which device input this strip captures, if any.
    ///
    /// ⚠ **Patched is not monitored.** A producer who has chosen input 3 and
    /// left monitoring off wants the take recorded and their room quiet — see
    /// `monitor`.
    pub input: Option<u16>,
    /// Is the input being passed through to the output?
    ///
    /// ⛔ **Defaults false and must stay that way.** A strip that monitored the
    /// moment an input was chosen puts a microphone into the monitors at
    /// whatever volume they happen to be on.
    pub monitor: bool,
    /// Is this the strip that records?
    ///
    /// ⚠ **One at a time in Phase 2.** `Arm` is a single tap in the engine;
    /// many armed tracks needs the taps carried in the render plan, which is
    /// TASK-059's territory. Arming a second strip disarms the first.
    pub armed: bool,
    /// ⛔⛔ **WHICH TRACK'S PLUGIN OUTPUT THIS ONE ALSO PLAYS** — TASK-088C,
    /// and what Live draws as **"MIDI From"**.
    ///
    /// ⚠ **A `TrackId` as a string**, like [`Self::parent_id`], because the
    /// front end names tracks that way everywhere. `None` is the ordinary case:
    /// the track plays its own clips and nobody else's.
    pub notes_from: Option<String>,
}

/// ⛔⛔ **WHAT SETTINGS ▸ AUDIO DRAWS** — TASK-097B.
///
/// ⚠ **The devices AND what the ladder would do with them.** A picker that
/// listed hardware without saying which rung it would get has told the producer
/// half of what they need: the trade between latency and sharing the device is
/// theirs to make.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct AudioDevices {
    /// Every output this machine has.
    pub outputs: Vec<wavelyne_audio::device::DeviceInfo>,
    /// Every input.
    pub inputs: Vec<wavelyne_audio::device::DeviceInfo>,
    /// ⛔ **Every host that refused to answer.** ⚠ An empty device list with a
    /// non-empty this is a broken machine; both empty is a machine with no sound
    /// card, which is a normal CI runner. Showing the two the same way would
    /// tell a producer with a driver problem that they have no hardware.
    pub failures: Vec<wavelyne_audio::device::HostFailure>,
    /// ⛔ **The one that is actually open**, which is not always the one asked
    /// for — a device that was unplugged falls back to the default.
    pub running: Option<String>,
    /// What the producer chose.
    pub settings: crate::audio::AudioSettings,
    /// ⛔ **Which rung the ladder would grant, and WHY.** `None` when there is
    /// no device to ask. ⚠ **For a device that is OPEN this is what the engine
    /// took**, not what the ladder predicted — the two can differ in both
    /// directions, so a running device is asked rather than guessed about.
    pub granted: Option<wavelyne_audio::device::Granted>,
    /// ⛔⛔ **THE PERIOD THE OPEN STREAM IS ACTUALLY RUNNING AT**, in frames —
    /// `None` unless a low-latency stream is playing.
    ///
    /// ⚠ **A measurement, and the panel prefers it.** `DeviceInfo::min_period_frames`
    /// is what the driver *advertises*; this is what
    /// `InitializeSharedAudioStream` granted. ▶ Showing the advertised figure
    /// beside a running stream is the project's own *“a declared number is not a
    /// measurement”* rule, on the one screen this task exists to make honest.
    pub granted_period_frames: Option<u32>,
    /// ⛔ **The rate `granted` was decided against**, so the panel's millisecond
    /// figure is about the same stream. ⚠ The panel used to divide by the
    /// device's first *advertised* rate, which put 2.9 ms beside a decision made
    /// at 48 kHz — two numbers about one device that could not both be right.
    pub sample_rate: u32,
}

/// ⛔ **Everything a single edit can change, in one answer.**
///
/// ⚠ **One round trip, and that is a feel decision rather than an optimisation.**
/// Owner's requirement, 2026-08-26: pressing a button has to feel instantaneous.
/// Every gesture in the arrangement or the mixer can change three separate
/// things — the project's dirty state and undo label, the rack (a solo press
/// changes `audible` on every strip), and the arrangement itself — and asking
/// for them one at a time meant three sequential IPC hops before anything
/// visibly moved.
///
/// ⛔ **It is still what happened, not what was asked for.** Every field here is
/// read back out of the model *after* the operation applied, so a refused edit
/// answers with the state that actually stands. Build Philosophy § 5.
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SeamState {
    /// ⛔ **Which answer this is** — TASK-063A, FR-008.
    ///
    /// ⛔ **Because there are now two ways this state reaches a window**: the
    /// reply to the gesture that caused it, and the broadcast every OTHER
    /// window hears. Those travel on different paths and there is no ordering
    /// guarantee between them, so a window that absorbed both blindly could
    /// take a stale one last and draw a fader back where it used to be.
    ///
    /// ⛔⛔ **It counts CHANGES, not answers** — IT1, RC review of 2026-09-24.
    /// It is [`session::Session::serial`], read under the same lock as the
    /// state it names, and it moves with every change a window draws: an edit,
    /// an undo or redo, an open, a save, a recovery, a peer's operation, an
    /// adopted project, a take landing. ⚠ A plain read does NOT move it — this
    /// comment used to say it did, and the counter it described moved only in
    /// `commit`, so the answer to an undo carried the serial the window already
    /// held and `absorb`, which drops anything not newer than the newest it has
    /// seen, threw it away.
    #[ts(type = "number")]
    pub serial: u64,
    /// What the File menu and the title draw from.
    pub summary: session::ProjectSummary,
    /// What the arrangement's ruler and track headers draw from.
    pub arrangement: arrangement::ArrangementView,
    /// The rack.
    pub mixer: MixerState,
}

/// ⛔⛔ **WHAT ONE KNOB MOVEMENT ANSWERS** — the seam and the panel, together.
///
/// ▶ Owner report, 2026-09-06: *"playing with the knobs for an instrument did
/// nothing and it froze my app."* The page used to call `device_set_param` and
/// then `device_panel` — **two commands per pointermove**, the second of which
/// rebuilds every control of the panel from the model.
///
/// ⚠ **The panel is still RUST's answer, not the page's guess.** That is the
/// property the second call existed for: a value is clamped by `ParamSpec` and
/// its readout formatted by it, so a page that patched its own state locally
/// would be the second answer Build Philosophy § 5 rules against. Answering
/// both from one command keeps one authority and halves the traffic.
///
/// ⚠ **A struct rather than a field on [`SeamState`].** The open panel belongs
/// to one screen; every other committing command would have had to carry it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ParamChanged {
    /// The whole seam, as every other committing command answers.
    pub seam: SeamState,
    /// ⚠ `None` for a hosted plugin, which draws its own window.
    pub panel: Option<crate::panel::DevicePanelView>,
}

/// The whole rack.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MixerState {
    /// Every strip, master last.
    pub strips: Vec<ChannelStrip>,
}

/// ⛔ **The transport and the recorder, in one answer.**
///
/// ⚠ Owner's requirement, 2026-08-26: Play, Stop and Record have to feel
/// instantaneous. Every transport command answers with this, so a press is one
/// round trip rather than a command followed by two separate reads — and,
/// failing those, by the next one-second poll.
///
/// ⛔ **Still what the engine PUBLISHED**, never what was asked for. The button
/// acknowledges the press itself; what it draws is the engine's answer, which
/// arrives one audio block later. Build Philosophy § 5.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TransportState {
    /// What the engine is doing.
    pub audio: AudioStatus,
    /// What the recorder is doing.
    pub record: RecordStatus,
}

/// The folder takes are written into.
///
/// ⚠ **Beside the application's data, not inside a project** — there is no
/// project model until Phase 3. TASK-041A moves them into the `.wavelyne` container
/// when there is one to move them into; until then a take is a file a producer
/// can find, which is better than a take that only exists in memory.
#[must_use]
pub fn takes_dir() -> Option<std::path::PathBuf> {
    store::sub_dir("Takes")
}

/// ⛔⛔ **THE FOLDER A DROPPED FILE IS TAKEN INTO WHEN IT CANNOT BE LEFT WHERE
/// IT IS.**
///
/// ▶ Owner report, 2026-09-05: a stem dragged in from `Freally MIDI Master`
/// landed as a clip and played nothing, because the file it named lived in
/// `%TEMP%` and `%TEMP%` is emptied. See [`drop::must_be_copied_in`] for the
/// whole reasoning and for why the rule is narrow.
///
/// ⚠ **Beside the takes and the renders**, for their reason: nothing a Tauri
/// command writes to may be a folder the webview chose, and a producer has to be
/// able to find these — a project now depends on them.
#[must_use]
pub fn imports_dir() -> Option<std::path::PathBuf> {
    store::sub_dir("Imports")
}

/// ⛔ **The folder rendered clips are written into** — TASK-099A.
///
/// ⚠ **Beside the takes rather than in a folder the page named**, and for the
/// same reason: nothing a Tauri command writes to may be chosen by the webview.
/// ▶ A producer can find these, which matters — a render is a file their
/// project now depends on.
#[must_use]
pub fn renders_dir() -> Option<std::path::PathBuf> {
    store::sub_dir("Renders")
}

/// What the UI is told about recording.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct RecordStatus {
    /// Is a channel armed?
    pub armed: bool,
    /// Is a take being written right now?
    pub writing: bool,
    /// Where the last take went, if there was one.
    pub last_take: Option<String>,
    /// How many frames it holds.
    #[ts(type = "number")]
    pub last_frames: u64,
    /// ⛔ Why the last take is shorter than the performance was, if it is.
    ///
    /// ⚠ A disk that filled. The take is still valid and still playable — this
    /// is what the UI says *about* it, never a reason to hide it.
    pub truncated_by: Option<String>,
    /// ⛔ Samples the audio thread had nowhere to put — a gap in the take.
    ///
    /// Never smoothed and never hidden at zero: a producer needs to know this is
    /// zero as much as they need to know it is four hundred.
    #[ts(type = "number")]
    pub dropped: u64,
    /// ⛔ **Where the take being written begins, in ticks.**
    ///
    /// ⛔ **So the arrangement can draw the take while it is being recorded** —
    /// owner's requirement, 2026-08-26: *"I want it to draw an empty clip when
    /// recording even if nobody is saying anything."* A producer watching a take
    /// go by needs to see it going by, and a clip that only appears when Stop is
    /// pressed is the difference between watching a take and waiting for one.
    ///
    /// ⚠ It does not change for the life of a take, so the once-a-second poll
    /// that carries it is plenty — this is not a frame-rate value. The *end* of
    /// the drawn clip is the playhead, which already arrives at frame rate in
    /// the meter snapshot.
    #[ts(type = "number")]
    pub record_from_tick: u64,
    /// ⛔ **The file is closed and the clip is being placed.**
    ///
    /// ⚠ `writing` goes false the instant Stop is pressed, because the take is
    /// handed to a worker thread; the clip does not exist until that worker has
    /// finished. A front end that refreshed on `writing` alone would ask for the
    /// arrangement before the clip was in it and draw a track with nothing on it.
    pub finishing: bool,
    /// ⛔ **Which track the last take landed on**, by name.
    ///
    /// ⛔ **This is the seam that did nothing.** The recorder wrote a `.wav`,
    /// the status named the file, and **nothing put it on a track** — a producer
    /// recorded a take and the arrangement stayed empty. Every piece worked and
    /// the seam between them was missing, which is the same shape as the
    /// recording tap that was never passed and the meter slot only the master
    /// ever got.
    pub placed_on: Option<String>,
    /// ⛔ Why the last take did **not** become a clip, if it did not.
    ///
    /// ⚠ Never silent. A take that reached the disk and not the arrangement is
    /// the exact failure this field exists to make impossible to ship again.
    pub placement_problem: Option<String>,
}

/// ⛔⛔ **THE SHAPE OF THE TAKE BEING WRITTEN** — TASK-900 (the owner,
/// 2026-11-16: *"ensure that when you record a vocal take, that it shows the
/// waveform as it is recording it, not waiting until after the vocal take is
/// done recording"*).
///
/// ▶ The peaks of what has been recorded so far, folded from the take's own
/// samples by the rule a finished file is scanned by
/// (`wavelyne_explorer::peaks::Fold`), and where they stand on the timeline by
/// the sum a finished take's clip is placed by
/// (`wavelyne_project::Project::ticks_covered`) — so the clip that lands at
/// Stop is the picture that was already there.
///
/// ⚠ **Asked for in pieces.** The page keeps the pairs it has and asks from
/// [`Self::closed`]; only what is new crosses the seam, a few bytes a read.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct TakeShape {
    /// How many frames each pair covers.
    pub frames_per_peak: u32,
    /// The rate the take is written at.
    pub sample_rate: u32,
    /// How many frames of the take the shape covers so far.
    #[ts(type = "number")]
    pub frames: u64,
    /// Where the take begins, in ticks.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How many ticks [`Self::frames`] cover from there — where the last pair
    /// ends on the timeline.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// ⛔ How many pairs are finished and will not change: the next read asks
    /// from here.
    pub closed: u32,
    /// Which pair `low[0]` and `high[0]` are.
    pub from: u32,
    /// The quietest sample in each bucket from `from` on, as 0…255 over
    /// −1.0…1.0. ⚠ The last is the bucket still filling whenever it holds a
    /// frame: provisional, and sent again by the next read.
    #[ts(type = "number[]")]
    pub low: Vec<u8>,
    /// The loudest sample in each bucket.
    #[ts(type = "number[]")]
    pub high: Vec<u8>,
    /// ⛔ Each bucket's loudness (its RMS), as 0…255 over 0.0…1.0 — TASK-679I:
    /// what the clip's waveform in depth lights inside its band, the same as the
    /// finished clip's ([`wavelyne_explorer::peaks::Peaks::rms`]).
    #[ts(type = "number[]")]
    pub rms: Vec<u8>,
}

/// ⛔⛔ **ONE OF THIS MACHINE'S SAMPLE PACKS, AND WHETHER THE ROOM ALSO HAS IT**
/// — TASK-106C.
///
/// ▶ **Owner, 2026-09-07:** *"put a symbol next to the sample packs that both of
/// them own that are the same"*. This is that symbol's row.
///
/// ⛔ **It marks and never moves.** A match is not a licence to transfer — see
/// `wavelyne_explorer::pack` for the three reasons, which the owner accepted the
/// same day.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PackBadge {
    /// The pack folder, as this machine knows it.
    ///
    /// ⚠ **Local, and never sent to a peer** — it is what the browser matches a
    /// row against, and it is a full path.
    pub root: String,
    /// What the room's digests said about it.
    ///
    /// ⚠ **The enum, not a string.** `ts-rs` already exports it as a union, so the
    /// page gets `"same" | "probably" | "differs" | "alone"` instead of `string`
    /// — which matters because `Browser` builds a locale key out of it, and a
    /// wrong value renders as a raw key with no type error to catch it.
    pub verdict: wavelyne_explorer::pack::Verdict,
}

/// ⛔⛔ **THE ANSWER TO A PEER'S PACK DIGESTS** — TASK-106C.
///
/// ⛔⛔ **Two halves, and the second is what makes the badge work at all.**
/// ▶ Found by review: the first draft answered only with badges, and the prints
/// a peer sent were always cheap ones — so `Print::against` saw `(Some, None)`
/// every time and could only ever answer `Probably`. The byte-for-byte pass ran,
/// cost minutes, and its result was discarded.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PackAnswer {
    /// What to draw, one row per pack on this machine.
    pub badges: Vec<PackBadge>,
    /// ⛔ **This machine's deep digests, to send back**, for the packs the peer
    /// turned out to hold too. ⚠ Only these; a deep print for a pack nobody else
    /// has would be work done for nothing and a digest disclosed for nothing.
    pub mine: Vec<wavelyne_explorer::pack::Print>,
}

/// ⛔⛔ **ONE SAMPLE THE PROJECT ASKED FOR, AND WHAT THIS MACHINE HAS** —
/// TASK-106B.
///
/// ⚠ **This is the row a producer reads to know what to go and buy.** A room
/// sends the reference to a sound and never the sound, so a collaborator who
/// does not own the pack gets silent clips — and a silent clip with no
/// explanation is the only way the owner's rule can actually hurt somebody.
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Wanted {
    /// What the producer who used it called it.
    pub name: String,
    /// The pack it came out of, as the machine that had it filed it.
    pub pack: Option<String>,
    /// The file's own name — what to search a vendor's site for.
    pub file: String,
    /// ⛔ **Where a file of the right name sits whose audio is NOT the same.**
    ///
    /// ⚠ `None` means nothing of that name is anywhere in this library — the
    /// producer has to obtain the pack. `Some` means they have *something*
    /// called that and it is a different recording: a different release, or a
    /// different bit depth. ▶ Deliberately not substituted, because that would
    /// change the record without saying so; the path is here so they can look.
    ///
    /// ⚠ **There is no third state.** A sample that matched byte-for-byte has
    /// had its path set by `relink` and is no longer missing, so it never
    /// reaches this list — the first draft documented a `"same"` value that
    /// could not occur.
    pub nearby: Option<String>,
}

/// ⛔ **What became of a peer's operation** — TASK-106.
///
/// ⚠ **Three outcomes and not two, because the third is somebody else's fault
/// and the other two are not.** A page that could not tell them apart counted
/// this machine's own refusals against the peer that happened to be talking.
#[derive(Debug, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Admitted {
    /// The new state, when it was applied. `None` when it was superseded.
    pub state: Option<crate::SeamState>,
    /// ⛔ **A sentence, and the peer is to blame for it.** ⚠ This one is a strike.
    pub refused: Option<String>,
    /// ⚠ **A sentence, and the peer is NOT to blame.** Never a strike.
    pub failed: Option<String>,
}

impl Admitted {
    /// It applied.
    #[must_use]
    pub fn applied(state: crate::SeamState) -> Self {
        Self {
            state: Some(state),
            refused: None,
            failed: None,
        }
    }

    /// ⚠ Ordinary traffic: something newer had already written there.
    #[must_use]
    pub const fn superseded() -> Self {
        Self {
            state: None,
            refused: None,
            failed: None,
        }
    }

    /// ⛔ The peer sent something that is not an operation.
    #[must_use]
    pub const fn refused(why: String) -> Self {
        Self {
            state: None,
            refused: Some(why),
            failed: None,
        }
    }

    /// ⚠ This machine could not take it. Not the peer's doing.
    #[must_use]
    pub const fn failed(why: String) -> Self {
        Self {
            state: None,
            refused: None,
            failed: Some(why),
        }
    }
}

/// ⛔ **The project holds every stock device's own data** — the seam between
/// `wavelyne-project`'s edge bound and each device's reader (TASK-654's
/// follow-up, 2026-11-15: a busy Wavelyne Shaper drawing was refused at the
/// project's old 64 KiB while the device reads 512 KiB). The project's bound
/// must be at least every reader's limit, or a block a device would read is
/// refused before it gets there.
#[cfg(test)]
mod the_project_holds_every_stock_devices_data {
    #[test]
    fn the_projects_bound_covers_every_readers_limit() {
        let bound = wavelyne_project::chain::MAX_DEVICE_STATE;
        for (reader, limit) in [
            (
                "the envelopes (contour)",
                wavelyne_dsp::contour::MAX_STATE_BYTES,
            ),
            (
                "the drum machine",
                wavelyne_dsp::devices::drums::MAX_STATE_BYTES,
            ),
            (
                "Wavelyne Shaper",
                wavelyne_dsp::devices::shaper::state::MAX_STATE_BYTES,
            ),
            (
                "Wavelyne Wavetable",
                wavelyne_dsp::devices::wavetable::engine::state::MAX_BYTES,
            ),
        ] {
            assert!(
                bound >= limit,
                "{reader} reads {limit} bytes but the project keeps {bound}"
            );
        }
    }
}
