//! The listening tests' audio (PRD FR-166; roadmap TASK-368; owner
//! instruction 117): every sound the detectors of `core::listen` are held
//! to, **synthesized from its written recipe, never recorded**, the same
//! bytes on every run and every machine — each with its truth, to the
//! sample: the notes, chords, strokes, syllables or clicks it holds.
//!
//! **The fixtures** ([`names`]; recipes in `recipes/<family>.toml`,
//! compiled in), each mono, starting with at least half a second of its
//! noise floor alone:
//!
//! - `sine-sweep` — an exponential sweep from 40 Hz to 2 kHz, then eight
//!   steady sines, each a known number of cents off its note
//!   ([`Truth::sweep`], [`Truth::notes`]).
//! - `sung-scale-female`, `sung-scale-male` — a major scale up and down
//!   (A3–A4, A2–A3), sung on "ah" by a formant voice: a glottal pulse through
//!   five formants, vibrato, jitter and shimmer, portamento between legato
//!   notes, breath ([`Truth::notes`]: each from where its pitch is reached).
//! - `bass-line` — a plucked bass line from E1 to G2: slightly inharmonic
//!   partials, a fast attack, each partial dying on its own, the pluck's
//!   noise.
//! - `piano-melody` — single notes, then two- and three-note chords, on an
//!   additive piano (stretched partials, detuned unisons, the hammer's knock,
//!   a two-stage decay) heard through a microphone in a room: an 80 Hz
//!   high-pass, a presence peak, a seeded room (RT60 0.4 s), pink noise at
//!   −45 dBFS and 60 Hz hum ([`Truth::notes`], [`Truth::chords`] for those
//!   that name a chord).
//! - `guitar-chords` — six plucked strings in standard tuning: major, minor,
//!   7, maj7, m7, dim, aug, sus4 and power chords strummed down and up, 8 to
//!   15 ms from one string to the next, through a body's resonances in a
//!   room ([`Truth::chords`] per strum, [`Truth::notes`] per string).
//! - `kit-strokes` — grooves on the Studio kit (`wavelyne-drumsynth`), its
//!   Overheads and Room mixed as a microphone in front of the kit hears
//!   them: kicks, snares, ghost snares, closed and open hats, kick and hat
//!   together, one tom stroke ([`Truth::strokes`]).
//! - `syllables-70`, `syllables-90`, `syllables-110` — a formant voice
//!   rapping syllables (a consonant, then a vowel) on sixteenths at 70, 90
//!   and 110 BPM, each a known number of milliseconds early or late (up to
//!   30), and two breaths that are not syllables ([`Truth::syllables`], their
//!   sixteenths in [`Truth::slots`]).
//! - `loopback-click-3ms`, `-12ms`, `-37.5ms`, `-120ms`, `-300ms` — eight
//!   clicks come back through a loop of that latency, through a speaker's
//!   and a microphone's band (200 Hz to 8 kHz), a small room and noise
//!   ([`Truth::clicks_sent`], [`Truth::latency_samples`]).
//!
//! **At any rate.** [`fixture`] renders at whatever whole-hertz rate a test
//! asks (44.1, 48 and 96 kHz among them). Every recipe time is first put on
//! the 48 kHz grid — rounded to a whole sample there — then scaled to the
//! rate and rounded again, so each truth position at 44.1 kHz is exactly the
//! 48 kHz one × 44 100 / 48 000, rounded, and the sound is placed on that
//! same sample. (The Studio kit's strokes are 48 kHz sounds; at another rate
//! the kit is resampled.)
//!
//! **Building blocks** for tests with note lists of their own: [`piano`]
//! (dry, or through `piano-melody`'s microphone and room) and [`voice`]
//! (`sung-scale`'s singers).
//!
//! **The manifest.** `listensynth manifest` renders every fixture at
//! [`RATE`], encodes it as a 24-bit WAV ([`wav`]) and prints each one's
//! SHA-256, size, length and peak; `recipes/manifest.json` holds them, and
//! `tests/listensynth.rs` renders every fixture again and fails on a byte's
//! difference.
//!
//! ⛔ **Determinism.** As in `wavelyne-drumsynth`: `libm` for every
//! transcendental function in the render path (std's call the platform's
//! maths library, which differs between Windows and Linux), a seeded
//! generator for all chance (seeded from the fixture's name and its recipe's
//! `seed`, never from time or an address), nothing whose order can change.
//!
//! ⛔ No recording, no sample, nothing downloaded and no AI model:
//! oscillators, noise, resonators, filters and delay lines — and the Studio
//! kit's strokes, themselves synthesized.
//!
//! ▶ **Imported from Freally Handscore** `v0.15.0` (`7949472`) in Phase M1
//! (TASK-318), where it was `handscore-listensynth`. `core::listen` is
//! `wavelyne_score::listen` here; the PRD numbers and owner instructions
//! cited in this crate are Handscore's. Its `listen:check` script gate did not
//! come with it, so the manifest's promise is a test here.

#![forbid(unsafe_code)]
// ⚠ **`expect` is allowed in this crate, and only this one of the two tools.**
// It is a test-fixture synthesizer — a dev-dependency, never linked into the
// shipped app — and every `expect` in it is on a compiled-in recipe that
// `fixtures::tests` checks clean: a broken recipe is meant to be a red test,
// which a panic is.
#![allow(clippy::expect_used)]

// ⚠ The `listensynth` binary's (the manifest's SHA-256), not the library's:
// cargo has no binary-only dependency, and the workspace denies
// `unused_crate_dependencies`.
use sha2 as _;

mod dsp;
mod fixtures;
mod piano;
mod pluck;
mod recipe;
mod voice;

// The seeded generator is the drum synthesizer's own.
use wavelyne_drumsynth::rng;

/// The rate of the manifest's renders and of the WAVs `listensynth render`
/// writes, Hz.
pub const RATE: u32 = 48_000;

/// A fixture's loudest sample (with its noise floor): −12 to −0.5 dBFS.
pub const PEAK_DB: (f64, f64) = (-12.0, -0.5);
/// The largest mean a fixture may have.
pub const DC_MAX: f64 = 0.001;
/// A fixture's first half second is its noise floor alone (the detectors
/// measure the floor there): its peak at least this far under the fixture's
/// (dB).
pub const LEAD_IN_UNDER_DB: f64 = 20.0;

/// Every fixture, in the recipes' order.
const NAMES: [&str; 15] = [
    "sine-sweep",
    "sung-scale-female",
    "sung-scale-male",
    "bass-line",
    "piano-melody",
    "guitar-chords",
    "kit-strokes",
    "syllables-70",
    "syllables-90",
    "syllables-110",
    "loopback-click-3ms",
    "loopback-click-12ms",
    "loopback-click-37.5ms",
    "loopback-click-120ms",
    "loopback-click-300ms",
];

/// One rendered fixture: mono, `rate` samples a second, from −1 to 1, and
/// what it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    /// One of [`names`].
    pub name: String,
    /// Its rate, Hz.
    pub rate: f32,
    /// Its samples, mono, from −1 to 1.
    pub samples: Vec<f32>,
    /// What it holds.
    pub truth: Truth,
}

impl Fixture {
    /// Its loudest sample, dBFS.
    pub fn peak_dbfs(&self) -> f64 {
        let p = self
            .samples
            .iter()
            .fold(0.0f64, |m, s| m.max(f64::from(s.abs())));
        dsp::db(p)
    }
}

/// What a fixture holds, every position a sample index at the fixture's rate.
/// A fixture fills the fields its family has and leaves the rest empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Truth {
    /// Its notes, by start: the sweep's tones, the sung and bass notes, the
    /// piano's keys, each guitar string as it is plucked.
    pub notes: Vec<TruthNote>,
    /// Its chords: each guitar strum, and each piano chord that names one of
    /// the qualities (a two-note third does not).
    pub chords: Vec<TruthChord>,
    /// Its kit strokes.
    pub strokes: Vec<TruthStroke>,
    /// Each rapped syllable's onset, in order: where its vowel's attack is
    /// halfway up and its first glottal pulse closes (its voicing began 5 ms
    /// before; its consonant comes before that).
    pub syllables: Vec<u64>,
    /// Each syllable's sixteenth — where it would land dead on time — index
    /// for index with `syllables` (the offset is `syllables[i] − slots[i]`).
    pub slots: Vec<u64>,
    /// Each click as it was sent into the loop (its first sample).
    pub clicks_sent: Vec<u64>,
    /// The loop's latency: a click sent on sample `n` starts coming back on
    /// `n + latency_samples`.
    pub latency_samples: Option<u64>,
    /// `sine-sweep`'s sweep.
    pub sweep: Option<TruthSweep>,
}

/// A note: from `start` — the sample its attack begins on (for a sung note
/// after another, where the glide reaches its pitch; for one after a rest,
/// where its vowel begins) — to `end`, where it is released, damped or
/// starts gliding to the next note. `midi` and `cents` (off equal
/// temperament, A4 = 440 Hz) are its pitch: the sweep's tones are off by
/// their recipe's cents; every other note is in tune (`0.0`), a sung one
/// with its vibrato around it.
#[derive(Clone, Debug, PartialEq)]
pub struct TruthNote {
    /// The sample it begins on.
    pub start: u64,
    /// The sample it is released, damped or starts gliding on.
    pub end: u64,
    /// Its MIDI note.
    pub midi: u8,
    /// How far off equal temperament (A4 = 440 Hz) it sounds, cents.
    pub cents: f32,
}

/// A chord: struck (or its strum's first string plucked) on `at`; its root's
/// pitch class (0 = C); its quality — `"maj"`, `"min"`, `"7"`, `"maj7"`,
/// `"m7"`, `"dim"`, `"aug"`, `"sus2"`, `"sus4"` or `"5"`; and the MIDI notes
/// sounding, low to high.
#[derive(Clone, Debug, PartialEq)]
pub struct TruthChord {
    /// The sample it is struck on.
    pub at: u64,
    /// Its root's pitch class, 0 = C.
    pub root: u8,
    /// `"maj"`, `"min"`, `"7"`, `"maj7"`, `"m7"`, `"dim"`, `"aug"`, `"sus2"`, `"sus4"` or `"5"`.
    pub quality: String,
    /// The MIDI notes sounding, low to high.
    pub pitches: Vec<u8>,
}

/// A kit stroke: `at` is the sample its first sound reaches the microphones
/// (within 60 dB of the hit's peak), and what was struck — `other` is the
/// tom.
#[derive(Clone, Debug, PartialEq)]
pub struct TruthStroke {
    /// The sample its first sound reaches the microphones on.
    pub at: u64,
    /// The kick was struck.
    pub kick: bool,
    /// The snare was struck (a ghost note too).
    pub snare: bool,
    /// A hat was struck, closed or open.
    pub hat: bool,
    /// The tom was struck.
    pub other: bool,
}

/// A sine's exponential sweep: `from_hz` on sample `start` to `to_hz` on
/// `end`, the frequency on sample `n` between them exactly
/// [`TruthSweep::hz_at`].
#[derive(Clone, Debug, PartialEq)]
pub struct TruthSweep {
    /// The sample the sweep starts on, at `from_hz`.
    pub start: u64,
    /// The sample the sweep ends on, at `to_hz`.
    pub end: u64,
    /// Its first frequency, Hz.
    pub from_hz: f64,
    /// Its last frequency, Hz.
    pub to_hz: f64,
}

impl TruthSweep {
    /// The sweep's frequency on sample `at` (between `start` and `end`):
    /// `from_hz · (to_hz / from_hz)^((at − start) / (end − start))`.
    pub fn hz_at(&self, at: u64) -> f64 {
        let u =
            (at.clamp(self.start, self.end) - self.start) as f64 / (self.end - self.start) as f64;
        self.from_hz * libm::pow(self.to_hz / self.from_hz, u)
    }
}

/// Every fixture's name, in order.
pub fn names() -> &'static [&'static str] {
    &NAMES
}

/// A rate a fixture renders at: whole hertz, 22 050 to 192 000.
fn supported(rate: f32) -> bool {
    (22_050.0..=192_000.0).contains(&rate) && rate == libm::roundf(rate)
}

/// The fixture `name` rendered at `rate` (whole hertz, 22 050 to 192 000;
/// 44 100, 48 000 and 96 000 are the ones the tests use). `None` for an
/// unknown name or an unsupported rate.
///
/// Every fixture at 48 kHz renders in about a third of a second on four
/// threads (optimised); `kit-strokes` renders its Studio hits once per
/// process and resamples them for each rate.
pub fn fixture(name: &str, rate: f32) -> Option<Fixture> {
    if !supported(rate) {
        return None;
    }
    fixtures::render(name, f64::from(rate))
}

/// Piano keys `(start, len, midi, vel)` — start and length in samples at
/// `rate`, velocity 1 to 127 — played on `piano-melody`'s piano, dry or,
/// with `mic`, through its microphone and room (with its noise and hum),
/// levelled to `piano-melody`'s level. Each key's attack begins on its
/// `start` sample. A second of tail follows the last release. `seed` makes
/// its chance (the strings' phases, the noise).
///
/// # Panics
///
/// On a rate [`fixture`] does not render at.
pub fn piano(notes: &[(u64, u64, u8, u8)], rate: f32, mic: bool, seed: u64) -> Vec<f32> {
    assert!(
        supported(rate),
        "listensynth renders at whole hertz from 22 050 to 192 000, not {rate}"
    );
    let keys: Vec<piano::Key> = notes
        .iter()
        .map(|&(start, len, midi, vel)| piano::Key {
            start: start as usize,
            end: (start + len) as usize,
            midi,
            vel,
        })
        .collect();
    let rate = f64::from(rate);
    let end = keys.iter().map(|k| k.end).max().unwrap_or(0);
    let lib = fixtures::library();
    let mic = mic.then_some(&lib.piano.mic);
    let len = end + dsp::Clock::new(rate).span(1.0);
    fixtures::piano_keys(&keys, len, rate, mic, lib.piano.level, seed)
        .into_iter()
        .map(|s| s as f32)
        .collect()
}

/// Sung notes `(start, len, midi)` — start and length in samples at `rate`,
/// each note's pitch reached on its `start` (a note starting where the one
/// before ends is sung legato, gliding into it) — by `sung-scale`'s singer
/// for their middle pitch (the higher voice from A3 up), levelled to its take
/// and over its noise floor. `seed` makes its chance.
///
/// # Panics
///
/// On a rate [`fixture`] does not render at.
pub fn voice(notes: &[(u64, u64, u8)], rate: f32, seed: u64) -> Vec<f32> {
    assert!(
        supported(rate),
        "listensynth renders at whole hertz from 22 050 to 192 000, not {rate}"
    );
    fixtures::sing_notes(notes, f64::from(rate), seed)
        .into_iter()
        .map(|s| s as f32)
        .collect()
}

/// The Studio kit's sounds by id (`kick`, `snare`, `hat_closed`, `tom3`, `ride`,
/// …), in its recipe's order — each with [`STUDIO_LAYERS`] velocity layers
/// and [`STUDIO_ROBINS`] round robins.
pub fn studio_sounds() -> Vec<&'static str> {
    wavelyne_drumsynth::kit("studio")
        .map(|k| k.sounds.iter().map(|s| s.id.as_str()).collect())
        .unwrap_or_default()
}

/// The Studio kit's velocity layers (0 soft … 2 hard).
pub const STUDIO_LAYERS: usize = wavelyne_drumsynth::LAYERS;
/// The Studio kit's round robins.
pub const STUDIO_ROBINS: usize = wavelyne_drumsynth::ROBINS;

/// One Studio kit hit — `sound` ([`studio_sounds`]), velocity `layer`, round
/// robin `robin` — as `kit-strokes`' microphone hears it (the Overheads and
/// the Room, mixed to mono), levelled by that groove's own gain: half a
/// second of its noise floor, then the hit, at `rate`; and the sample its
/// first sound arrives on (within 60 dB of its peak). `None` for an unknown
/// sound, layer or robin.
///
/// # Panics
///
/// On a rate [`fixture`] does not render at.
pub fn studio_hit(sound: &str, layer: usize, robin: usize, rate: f32) -> Option<(Vec<f32>, u64)> {
    assert!(
        supported(rate),
        "listensynth renders at whole hertz from 22 050 to 192 000, not {rate}"
    );
    let (x, at) = fixtures::kit_hit(sound, layer, robin, f64::from(rate))?;
    Some((x.into_iter().map(|s| s as f32).collect(), at))
}

/// Every problem with a fixture (empty when it passes): it is not silent and
/// every sample is finite; its peak is within [`PEAK_DB`]; its mean is under
/// [`DC_MAX`]; its first half second is its noise floor alone
/// ([`LEAD_IN_UNDER_DB`]); and its truth is inside it — every position before
/// its end, every note ending after it starts, every chord of a known
/// quality.
pub fn checks(f: &Fixture) -> Vec<String> {
    let mut out = Vec::new();
    let name = &f.name;
    let len = f.samples.len() as u64;
    if len == 0 {
        return vec![format!("{name}: silent and empty")];
    }
    if let Some(i) = f.samples.iter().position(|s| !s.is_finite()) {
        out.push(format!("{name}: sample {i} is not finite"));
    }
    let peak = f.peak_dbfs();
    if !(PEAK_DB.0..=PEAK_DB.1).contains(&peak) {
        out.push(format!(
            "{name}: peak {peak:.2} dBFS is outside {PEAK_DB:?}"
        ));
    }
    let mean = f.samples.iter().map(|s| f64::from(*s)).sum::<f64>() / len as f64;
    if mean.abs() >= DC_MAX {
        out.push(format!("{name}: mean {mean:.5} (DC)"));
    }
    let lead_in = &f.samples[..((f.rate / 2.0) as usize).min(f.samples.len())];
    let lead_in_peak = lead_in
        .iter()
        .fold(0.0f64, |m, s| m.max(f64::from(s.abs())));
    if dsp::db(lead_in_peak) > peak - LEAD_IN_UNDER_DB {
        out.push(format!(
            "{name}: its first half second peaks at {:.1} dBFS, not its noise floor alone",
            dsp::db(lead_in_peak)
        ));
    }
    let t = &f.truth;
    let mut holds = |ok: bool, what: String| {
        if !ok {
            out.push(format!("{name}: {what} is not inside its {len} samples"));
        }
    };
    for n in &t.notes {
        holds(
            n.start < n.end && n.end <= len,
            format!("note {} ({}..{})", n.midi, n.start, n.end),
        );
    }
    for c in &t.chords {
        let known = c.root < 12
            && !c.pitches.is_empty()
            && recipe::TEMPLATES.iter().any(|(q, _)| *q == c.quality);
        holds(
            known && c.at < len,
            format!("chord {} {} at {}", c.root, c.quality, c.at),
        );
    }
    for s in &t.strokes {
        holds(s.at < len, format!("the stroke at {}", s.at));
    }
    for &s in t.syllables.iter().chain(&t.slots) {
        holds(s < len, format!("the syllable at {s}"));
    }
    for &c in &t.clicks_sent {
        let back = c + t.latency_samples.unwrap_or(0);
        holds(
            back < len,
            format!("the click sent at {c} and back at {back}"),
        );
    }
    if let Some(s) = &t.sweep {
        holds(
            s.start < s.end && s.end <= len,
            format!("the sweep ({}..{})", s.start, s.end),
        );
    }
    out
}

/// A fixture rendered at [`RATE`] as a 24-bit PCM WAV file's bytes
/// (`wavelyne-drumsynth`'s encoder: mono, the canonical 44-byte header,
/// each sample rounded plainly and clamped).
///
/// # Panics
///
/// On a fixture at another rate.
pub fn wav(f: &Fixture) -> Vec<u8> {
    assert_eq!(
        f.rate, RATE as f32,
        "{}: WAVs are written at {RATE} Hz",
        f.name
    );
    wavelyne_drumsynth::wav::encode_24(&wavelyne_drumsynth::Render {
        channels: vec![f.samples.clone()],
    })
}

/// A fixture's truth as JSON (what `listensynth render` writes beside each
/// WAV, to read while listening).
pub fn truth_json(f: &Fixture) -> String {
    fn list<T>(items: &[T], each: impl Fn(&T) -> String) -> String {
        if items.is_empty() {
            return "[]".to_string();
        }
        let lines: Vec<String> = items.iter().map(|i| format!("    {}", each(i))).collect();
        format!("[\n{}\n  ]", lines.join(",\n"))
    }
    let t = &f.truth;
    let fields = [
        format!("\"name\": \"{}\"", f.name),
        format!("\"rate\": {}", f.rate),
        format!("\"samples\": {}", f.samples.len()),
        format!(
            "\"notes\": {}",
            list(&t.notes, |n| format!(
                "{{ \"start\": {}, \"end\": {}, \"midi\": {}, \"cents\": {} }}",
                n.start, n.end, n.midi, n.cents
            ))
        ),
        format!(
            "\"chords\": {}",
            list(&t.chords, |c| format!(
                "{{ \"at\": {}, \"root\": {}, \"quality\": \"{}\", \"pitches\": {:?} }}",
                c.at, c.root, c.quality, c.pitches
            ))
        ),
        format!(
            "\"strokes\": {}",
            list(&t.strokes, |s| format!(
                "{{ \"at\": {}, \"kick\": {}, \"snare\": {}, \"hat\": {}, \"other\": {} }}",
                s.at, s.kick, s.snare, s.hat, s.other
            ))
        ),
        format!("\"syllables\": {:?}", t.syllables),
        format!("\"slots\": {:?}", t.slots),
        format!("\"clicks_sent\": {:?}", t.clicks_sent),
        format!(
            "\"latency_samples\": {}",
            t.latency_samples
                .map_or("null".to_string(), |l| l.to_string())
        ),
        format!(
            "\"sweep\": {}",
            t.sweep.as_ref().map_or("null".to_string(), |s| format!(
                "{{ \"start\": {}, \"end\": {}, \"from_hz\": {}, \"to_hz\": {} }}",
                s.start, s.end, s.from_hz, s.to_hz
            ))
        ),
    ];
    format!("{{\n  {}\n}}\n", fields.join(",\n  "))
}
