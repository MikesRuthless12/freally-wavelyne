//! Each family's fixtures, rendered from its recipe with their truth.
//!
//! Every fixture starts with at least half a second of its noise floor alone
//! (the detectors measure the floor there), is levelled so its loudest
//! sample is the recipe's `level`, and then has its noise floor (and, for the
//! piano's microphone, mains hum) added under it.
//!
//! **Chance** comes from generators seeded with the fixture's name, the
//! recipe's `seed` and what they are for: the *plan* (a strum's spread, a
//! syllable's offset and consonant, a stroke's timing) is drawn on the
//! 48 kHz grid, the same at every rate, so the truth scales exactly; each
//! note's, phrase's or syllable's sound has a generator of its own, so a
//! longer render at a higher rate never shifts what the next one draws.

use std::sync::OnceLock;

use core::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::dsp::{
    floor, gain, hum, midi_hz, normalize, peak, resample, rise, room, tap, Biquad, Clock, Phasor,
    BASE,
};
use crate::piano::{self, Key};
use crate::pluck::{pluck, Pluck};
use crate::recipe::{
    fretted, name_chord, parse_chord, BassFile, GuitarFile, KitFile, LoopbackFile, LoopbackTake,
    Mic, PianoFile, Problems, SungFile, SungTake, SweepFile, SyllablesFile, SyllablesTake,
};
use crate::rng::{seed, Rng};
use crate::voice::{self, breathe, speak, Consonant, Spoken, Sung};
use crate::{Fixture, Truth, TruthChord, TruthNote, TruthStroke, TruthSweep};

/// The recipes, in order, compiled in.
const FILES: [(&str, &str); 8] = [
    ("sine-sweep", include_str!("../recipes/sine-sweep.toml")),
    ("sung-scale", include_str!("../recipes/sung-scale.toml")),
    ("bass-line", include_str!("../recipes/bass-line.toml")),
    ("piano-melody", include_str!("../recipes/piano-melody.toml")),
    (
        "guitar-chords",
        include_str!("../recipes/guitar-chords.toml"),
    ),
    ("kit-strokes", include_str!("../recipes/kit-strokes.toml")),
    ("syllables", include_str!("../recipes/syllables.toml")),
    (
        "loopback-click",
        include_str!("../recipes/loopback-click.toml"),
    ),
];

/// Every recipe, read.
pub(crate) struct Library {
    pub(crate) sweep: SweepFile,
    pub(crate) sung: SungFile,
    pub(crate) bass: BassFile,
    pub(crate) piano: PianoFile,
    pub(crate) guitar: GuitarFile,
    pub(crate) kit: KitFile,
    pub(crate) syllables: SyllablesFile,
    pub(crate) loopback: LoopbackFile,
}

fn parse<T: serde::de::DeserializeOwned>(family: &str) -> T {
    let text = FILES
        .iter()
        .find(|(f, _)| *f == family)
        .map(|(_, t)| *t)
        .expect("a compiled-in recipe");
    toml::from_str(text)
        .unwrap_or_else(|e| panic!("tools/listensynth/recipes/{family}.toml does not parse: {e}"))
}

/// The recipes, read once.
///
/// ⛔ A recipe that does not parse or breaks a rule (`recipe::Problems`)
/// panics here, naming the file and every problem — it is compiled in, so the
/// crate's own tests catch it long before a detector test could.
pub(crate) fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let lib = Library {
            sweep: parse("sine-sweep"),
            sung: parse("sung-scale"),
            bass: parse("bass-line"),
            piano: parse("piano-melody"),
            guitar: parse("guitar-chords"),
            kit: parse("kit-strokes"),
            syllables: parse("syllables"),
            loopback: parse("loopback-click"),
        };
        let mut p = Problems::new();
        p.sweep(&lib.sweep);
        for take in &lib.sung.takes {
            p.sung(take);
        }
        p.bass(&lib.bass);
        p.piano(&lib.piano);
        p.guitar(&lib.guitar);
        p.kit(&lib.kit);
        p.syllables(&lib.syllables);
        p.loopback(&lib.loopback);
        let names: Vec<String> = takes(&lib);
        if names.iter().map(String::as_str).ne(crate::NAMES) {
            p.0.push(format!(
                "the takes are {names:?}, not the crate's names {:?}",
                crate::NAMES
            ));
        }
        assert!(
            p.0.is_empty(),
            "tools/listensynth/recipes/*.toml:\n  {}",
            p.0.join("\n  ")
        );
        lib
    })
}

/// Every fixture the recipes make, in order: a family's name, or
/// `<family>-<take>` for each take of a family with takes.
fn takes(lib: &Library) -> Vec<String> {
    let mut names = vec!["sine-sweep".to_string()];
    names.extend(
        lib.sung
            .takes
            .iter()
            .map(|t| format!("sung-scale-{}", t.id)),
    );
    names.extend(["bass-line", "piano-melody", "guitar-chords", "kit-strokes"].map(String::from));
    names.extend(
        lib.syllables
            .takes
            .iter()
            .map(|t| format!("syllables-{}", t.id)),
    );
    names.extend(
        lib.loopback
            .takes
            .iter()
            .map(|t| format!("loopback-click-{}", t.id)),
    );
    names
}

/// The fixture `name` at `rate`, or `None` for no such fixture.
pub(crate) fn render(name: &str, rate: f64) -> Option<Fixture> {
    let lib = library();
    let clock = Clock::new(rate);
    let take = |family: &str| name.strip_prefix(family)?.strip_prefix('-');
    let (samples, truth) = match name {
        "sine-sweep" => sweep(&lib.sweep, clock),
        "bass-line" => bass(&lib.bass, clock),
        "piano-melody" => piano_melody(&lib.piano, clock),
        "guitar-chords" => guitar(&lib.guitar, clock),
        "kit-strokes" => kit(&lib.kit, clock),
        _ if take("sung-scale").is_some() => {
            let id = take("sung-scale")?;
            let t = lib.sung.takes.iter().find(|t| t.id == id)?;
            sung(t, lib.sung.seed, name, clock)
        }
        _ if take("syllables").is_some() => {
            let id = take("syllables")?;
            let t = lib.syllables.takes.iter().find(|t| t.id == id)?;
            syllables(&lib.syllables, t, name, clock)
        }
        _ => {
            let id = take("loopback-click")?;
            let t = lib.loopback.takes.iter().find(|t| t.id == id)?;
            loopback(&lib.loopback, t, name, clock)
        }
    };
    Some(Fixture {
        name: name.to_string(),
        rate: rate as f32,
        samples: samples.into_iter().map(|s| s as f32).collect(),
        truth,
    })
}

/// Level `x` to `level` dBFS, then lay a noise floor `noise` dBFS (RMS)
/// under it, seeded from `name`.
fn finish(
    mut x: Vec<f64>,
    level: f64,
    noise: f64,
    pink: bool,
    name: &str,
    s: u64,
    rate: f64,
) -> Vec<f64> {
    normalize(&mut x, level);
    floor(
        &mut x,
        noise,
        pink,
        rate,
        &mut Rng::of(&[name, "floor"], &[s]),
    );
    x
}

/// A truth note from grid seconds.
fn note(clock: Clock, at: f64, until: f64, midi: u8, cents: f64) -> TruthNote {
    TruthNote {
        start: clock.at(at),
        end: clock.at(until),
        midi,
        cents: cents as f32,
    }
}

/// `sine-sweep`: the sweep, then each steady tone, every sine at one level.
fn sweep(r: &SweepFile, clock: Clock) -> (Vec<f64>, Truth) {
    let rate = clock.rate;
    let mut x = vec![0.0; clock.idx(r.length)];
    let fade = clock.span(r.fade).max(1);
    let shape = |i: usize, n: usize| {
        rise((i + 1) as f64 / fade as f64) * rise((n - i) as f64 / fade as f64)
    };
    let (s0, s1) = (clock.idx(r.sweep.at), clock.idx(r.sweep.until));
    let n = s1 - s0;
    let span = n as f64 / rate;
    let k = libm::log(r.sweep.to / r.sweep.from);
    for (i, y) in x[s0..s1].iter_mut().enumerate() {
        // The phase whose derivative is `from · e^(k·t / span)`: exactly the
        // truth's frequency at every sample.
        let t = i as f64 / rate;
        let phase = TAU * r.sweep.from * span / k * (libm::exp(k * t / span) - 1.0);
        *y = libm::sin(phase) * shape(i, n);
    }
    let mut truth = Truth {
        sweep: Some(TruthSweep {
            start: s0 as u64,
            end: s1 as u64,
            from_hz: r.sweep.from,
            to_hz: r.sweep.to,
        }),
        ..Truth::default()
    };
    for tone in &r.tones {
        let t = note(clock, tone.at, tone.at + tone.len, tone.midi, tone.cents);
        let (a, b) = (t.start as usize, t.end as usize);
        let mut osc = Phasor::new(
            midi_hz(f64::from(tone.midi) + tone.cents / 100.0),
            0.0,
            rate,
        );
        for (i, y) in x[a..b].iter_mut().enumerate() {
            *y += osc.tick() * shape(i, b - a);
        }
        truth.notes.push(t);
    }
    (
        finish(x, r.level, r.noise, false, "sine-sweep", r.seed, rate),
        truth,
    )
}

/// `sung-scale-<take>`: the take's notes sung, each note's truth from where
/// its pitch is reached to where it starts gliding on (or ends).
fn sung(take: &SungTake, s: u64, name: &str, clock: Clock) -> (Vec<f64>, Truth) {
    let notes: Vec<Sung> = take
        .notes
        .iter()
        .map(|n| Sung {
            start: clock.idx(n.at),
            end: clock.idx(n.at + n.len),
            midi: n.midi,
        })
        .collect();
    let mut x = vec![0.0; clock.idx(take.length)];
    voice::sing(&mut x, &notes, &take.voice, clock.rate, seed(&[name], &[s]));
    let ends = voice::steady_ends(&notes, voice::glide_samples(&take.voice, clock));
    let truth = Truth {
        notes: notes
            .iter()
            .zip(ends)
            .map(|(n, end)| TruthNote {
                start: n.start as u64,
                end: end as u64,
                midi: n.midi,
                cents: 0.0,
            })
            .collect(),
        ..Truth::default()
    };
    (
        finish(x, take.level, take.noise, true, name, s, clock.rate),
        truth,
    )
}

/// `bass-line`: each note plucked, damped at its end.
fn bass(r: &BassFile, clock: Clock) -> (Vec<f64>, Truth) {
    let mut x = vec![0.0; clock.idx(r.length)];
    let mut truth = Truth::default();
    for (i, n) in r.notes.iter().enumerate() {
        let t = note(clock, n.at, n.at + n.len, n.midi, 0.0);
        let p = Pluck {
            start: t.start as usize,
            end: t.end as usize,
            midi: n.midi,
            vel: f64::from(n.vel) / 127.0,
        };
        let mut rng = Rng::of(&["bass-line", "note"], &[r.seed, i as u64]);
        pluck(&mut x, p, &r.string, clock.rate, &mut rng);
        truth.notes.push(t);
    }
    (
        finish(x, r.level, r.noise, true, "bass-line", r.seed, clock.rate),
        truth,
    )
}

/// Piano keys rendered and, with `mic`, heard through the microphone in its
/// room — levelled to `level`, its noise and hum under it. What
/// `piano-melody` and [`crate::piano`] both play.
pub(crate) fn piano_keys(
    keys: &[Key],
    len: usize,
    rate: f64,
    mic: Option<&Mic>,
    level: f64,
    s: u64,
) -> Vec<f64> {
    let mut x = vec![0.0; len];
    for (i, k) in keys.iter().enumerate() {
        piano::play(
            &mut x,
            *k,
            rate,
            &mut Rng::of(&["piano", "key"], &[s, i as u64]),
        );
    }
    let Some(mic) = mic else {
        normalize(&mut x, level);
        return x;
    };
    let mut rng = Rng::of(&["piano", "mic"], &[s]);
    let mut x = room(&x, rate, mic.rt60, mic.wet, &mut rng);
    Biquad::high(mic.highpass, FRAC_1_SQRT_2, rate).run(&mut x);
    let [hz, db, q] = mic.presence;
    Biquad::peak(hz, q, db, rate).run(&mut x);
    normalize(&mut x, level);
    floor(&mut x, mic.noise, true, rate, &mut rng);
    hum(&mut x, mic.hum[0], mic.hum[1], rate);
    x
}

/// `piano-melody`: single notes and chords through the microphone; a chord
/// of two or three keys that names one of the qualities is in the truth's
/// chords too.
fn piano_melody(r: &PianoFile, clock: Clock) -> (Vec<f64>, Truth) {
    let mut truth = Truth::default();
    let mut keys = Vec::new();
    for e in &r.notes {
        for &midi in &e.midi {
            let t = note(clock, e.at, e.at + e.len, midi, 0.0);
            keys.push(Key {
                start: t.start as usize,
                end: t.end as usize,
                midi,
                vel: e.vel,
            });
            truth.notes.push(t);
        }
        if e.midi.len() > 1 {
            if let Some((root, quality)) = name_chord(&e.midi) {
                let mut pitches = e.midi.clone();
                pitches.sort_unstable();
                truth.chords.push(TruthChord {
                    at: clock.at(e.at),
                    root,
                    quality: quality.to_string(),
                    pitches,
                });
            }
        }
    }
    let x = piano_keys(
        &keys,
        clock.idx(r.length),
        clock.rate,
        Some(&r.mic),
        r.level,
        r.seed,
    );
    (x, truth)
}

/// One string plucked in a strum: when (grid seconds), which string, its note
/// and how hard.
struct Strung {
    at: f64,
    string: usize,
    midi: u8,
    vel: f64,
}

/// `guitar-chords`: each chord's bar strummed down and up, string after
/// string; a string rings until it is plucked again, or is damped when the
/// next strum leaves it out (the fretting hand lifting), or at the recipe's
/// `end`.
fn guitar(r: &GuitarFile, clock: Clock) -> (Vec<f64>, Truth) {
    let mut plan = Rng::of(&["guitar-chords", "plan"], &[r.seed]);
    let eighth = 60.0 / r.tempo / 2.0;
    let mut truth = Truth::default();
    let mut strums: Vec<Vec<Strung>> = Vec::new();
    for (bar, chord) in r.chords.iter().enumerate() {
        let (root, quality) = parse_chord(&chord.name).expect("checked");
        let shape = fretted(&chord.shape, &r.tuning).expect("checked");
        let played: Vec<(usize, u8)> = (0..6).filter_map(|s| Some((s, shape[s]?))).collect();
        for (slot, c) in chord.strums.chars().enumerate() {
            let down = match c {
                'D' => true,
                'U' => false,
                _ => continue,
            };
            let start = r.start + (bar * 8 + slot) as f64 * eighth;
            let order: Vec<(usize, u8)> = if down {
                played.clone()
            } else {
                played.iter().rev().copied().collect()
            };
            let base = if down { 0.85 } else { 0.65 } + plan.range(-0.05, 0.05);
            let mut at = start;
            let mut strum = Vec::new();
            for (k, &(string, midi)) in order.iter().enumerate() {
                if k > 0 {
                    at += plan.range(r.spread[0], r.spread[1]);
                }
                let vel = (base + plan.range(-0.04, 0.04)).clamp(0.1, 1.0);
                strum.push(Strung {
                    at,
                    string,
                    midi,
                    vel,
                });
            }
            let mut pitches: Vec<u8> = played.iter().map(|&(_, m)| m).collect();
            pitches.sort_unstable();
            truth.chords.push(TruthChord {
                at: clock.at(start),
                root,
                quality: quality.to_string(),
                pitches,
            });
            strums.push(strum);
        }
    }
    let mut x = vec![0.0; clock.idx(r.length)];
    let mut index = 0u64;
    for (k, strum) in strums.iter().enumerate() {
        for p in strum {
            let until = match strums.get(k + 1) {
                Some(next) => next
                    .iter()
                    .find(|q| q.string == p.string)
                    .map_or(next[0].at, |q| q.at),
                None => r.end,
            };
            let t = note(clock, p.at, until, p.midi, 0.0);
            let one = Pluck {
                start: t.start as usize,
                end: t.end as usize,
                midi: p.midi,
                vel: p.vel,
            };
            let mut rng = Rng::of(&["guitar-chords", "pluck"], &[r.seed, index]);
            pluck(&mut x, one, &r.string, clock.rate, &mut rng);
            truth.notes.push(t);
            index += 1;
        }
    }
    truth.notes.sort_by_key(|n| (n.start, n.midi));
    // The body's resonances, then the room.
    let mut bands: Vec<(Biquad, f64)> = r
        .body
        .iter()
        .map(|&[hz, q, g]| (Biquad::band(hz, q, clock.rate), g))
        .collect();
    for s in x.iter_mut() {
        let dry = *s;
        *s += bands.iter_mut().map(|(f, g)| *g * f.tick(dry)).sum::<f64>();
    }
    let mut rng = Rng::of(&["guitar-chords", "room"], &[r.seed]);
    let x = room(&x, clock.rate, r.rt60, r.wet, &mut rng);
    (
        finish(
            x,
            r.level,
            r.noise,
            true,
            "guitar-chords",
            r.seed,
            clock.rate,
        ),
        truth,
    )
}

/// The kit's pieces as the recipe's lines name them, and the Studio sound
/// each plays.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Piece {
    Kick,
    Snare,
    Hat,
    Tom,
}

/// One stroke on the 48 kHz grid: when the sticks land, and each hit then —
/// the piece, the Studio sound, its velocity layer and round robin.
struct Stroke {
    at: u64,
    hits: Vec<(Piece, &'static str, usize, usize)>,
}

/// A Studio hit `(sound, layer, robin)` as [`studio_hit`] hears it: the
/// mono sound and where it arrives.
type Heard = ((&'static str, usize, usize), Vec<f64>, u64);

/// The kit fixture at 48 kHz, made once: the mix (Overheads and Room, mono)
/// and each stroke's truth on the grid — where its first sound reaches the
/// microphones, and what was struck.
struct Kit48 {
    mix: Vec<f64>,
    strokes: Vec<(u64, TruthStroke)>,
}

/// A hit from the Studio kit at 48 kHz, as a microphone in front of the kit
/// hears it — the Overheads' pair and `room` × the Room's pair, summed to
/// mono — and where its sound first arrives: the first sample within 60 dB
/// of its peak.
fn studio_hit(sound: &str, layer: usize, robin: usize, room_gain: f64) -> (Vec<f64>, u64) {
    use wavelyne_drumsynth::Perspective;
    let heard = wavelyne_drumsynth::render_hit("studio", sound, layer, robin)
        .unwrap_or_else(|| panic!("the Studio kit has no {sound} (layer {layer}, robin {robin})"));
    let mut mono: Vec<f64> = Vec::new();
    for (p, render) in &heard {
        let g = match p {
            Perspective::Overheads => 0.5,
            Perspective::Room => 0.5 * room_gain,
            Perspective::Close => continue,
        };
        for ch in &render.channels {
            if mono.len() < ch.len() {
                mono.resize(ch.len(), 0.0);
            }
            for (y, s) in mono.iter_mut().zip(ch) {
                *y += g * f64::from(*s);
            }
        }
    }
    let threshold = 1e-3 * peak(&mono);
    let lead = mono.iter().position(|s| s.abs() >= threshold).unwrap_or(0);
    (mono, lead as u64)
}

fn kit48(r: &KitFile) -> &'static Kit48 {
    static KIT: OnceLock<Kit48> = OnceLock::new();
    KIT.get_or_init(|| {
        let mut plan = Rng::of(&["kit-strokes", "plan"], &[r.seed]);
        let sixteenth = 60.0 / r.tempo / 4.0;
        let mut robins = [0usize; 4];
        let mut strokes: Vec<Stroke> = Vec::new();
        for (b, bar) in r.bars.iter().enumerate() {
            let lines = [
                (Piece::Kick, bar.kick.as_str()),
                (Piece::Snare, bar.snare.as_str()),
                (Piece::Hat, bar.hat.as_str()),
                (Piece::Tom, bar.tom.as_deref().unwrap_or("")),
            ];
            for slot in 0..16 {
                let mut hits = Vec::new();
                for (k, (piece, line)) in lines.iter().enumerate() {
                    let c = line.as_bytes().get(slot).copied().unwrap_or(b'.');
                    let sound = match piece {
                        Piece::Kick => "kick",
                        Piece::Snare => "snare",
                        Piece::Hat if matches!(c, b'o' | b'O') => "hat_open",
                        Piece::Hat => "hat_closed",
                        Piece::Tom => "tom3",
                    };
                    let layer = match c {
                        b'g' => 0,
                        b'x' | b'o' => 1,
                        b'X' | b'O' => 2,
                        _ => continue,
                    };
                    hits.push((*piece, sound, layer, robins[k] % 2));
                    robins[k] += 1;
                }
                if hits.is_empty() {
                    continue;
                }
                let t = r.start + (b * 16 + slot) as f64 * sixteenth;
                let at = Clock::grid(t + plan.range(-r.humanize, r.humanize));
                strokes.push(Stroke { at, hits });
            }
        }
        let mut cache: Vec<Heard> = Vec::new();
        let mut mix = vec![0.0; Clock::grid(r.length) as usize];
        let choke_len = (0.02 * BASE) as usize;
        let mut truth = Vec::new();
        for (k, stroke) in strokes.iter().enumerate() {
            let mut lead = u64::MAX;
            let mut t = TruthStroke {
                at: 0,
                kick: false,
                snare: false,
                hat: false,
                other: false,
            };
            for &(piece, sound, layer, robin) in &stroke.hits {
                let key = (sound, layer, robin);
                if !cache.iter().any(|(k, _, _)| *k == key) {
                    let (audio, lead) = studio_hit(sound, layer, robin, r.room);
                    cache.push((key, audio, lead));
                }
                let (_, audio, l) = cache.iter().find(|(k, _, _)| *k == key).expect("cached");
                lead = lead.min(*l);
                // A hat chokes the hat before it, as the pedal does: 20 ms
                // fading from the next hat stroke on.
                let choke = (piece == Piece::Hat)
                    .then(|| {
                        strokes[k + 1..]
                            .iter()
                            .find(|s| s.hits.iter().any(|h| h.0 == Piece::Hat))
                            .map(|s| (s.at - stroke.at) as usize)
                    })
                    .flatten();
                let at = stroke.at as usize;
                for (i, s) in audio.iter().enumerate() {
                    let g = match choke {
                        Some(c) if i >= c + choke_len => break,
                        Some(c) if i >= c => 1.0 - rise((i - c) as f64 / choke_len as f64),
                        _ => 1.0,
                    };
                    if let Some(y) = mix.get_mut(at + i) {
                        *y += g * s;
                    }
                }
                match piece {
                    Piece::Kick => t.kick = true,
                    Piece::Snare => t.snare = true,
                    Piece::Hat => t.hat = true,
                    Piece::Tom => t.other = true,
                }
            }
            truth.push((stroke.at + lead, t));
        }
        Kit48 {
            mix,
            strokes: truth,
        }
    })
}

/// `kit-strokes`: the grooves on the Studio kit, rendered at 48 kHz (its
/// sounds' own rate) and resampled to the fixture's.
fn kit(r: &KitFile, clock: Clock) -> (Vec<f64>, Truth) {
    let k = kit48(r);
    let mut x = resample(&k.mix, BASE as u32, clock.rate as u32);
    x.resize(clock.scale(k.mix.len() as u64) as usize, 0.0);
    let truth = Truth {
        strokes: k
            .strokes
            .iter()
            .map(|(at, t)| TruthStroke {
                at: clock.scale(*at),
                ..t.clone()
            })
            .collect(),
        ..Truth::default()
    };
    (
        finish(x, r.level, r.noise, true, "kit-strokes", r.seed, clock.rate),
        truth,
    )
}

/// [`crate::studio_hit`]: one Studio hit as `kit-strokes`' microphone hears
/// it, levelled by the groove's own gain (a ghost as soft as in the groove):
/// half a second of the room's floor, then the hit, at `rate`; and where it
/// arrives. `None` for a sound the Studio kit lacks, or a layer or robin out
/// of range.
pub(crate) fn kit_hit(
    sound: &str,
    layer: usize,
    robin: usize,
    rate: f64,
) -> Option<(Vec<f64>, u64)> {
    let known = wavelyne_drumsynth::kit("studio")?.sound(sound).is_some();
    if !known || layer >= wavelyne_drumsynth::LAYERS || robin >= wavelyne_drumsynth::ROBINS {
        return None;
    }
    let r = &library().kit;
    let level = gain(r.level) / peak(&kit48(r).mix);
    let (hit, lead) = studio_hit(sound, layer, robin, r.room);
    let pad = Clock::grid(0.5);
    let mut x48 = vec![0.0; pad as usize + hit.len()];
    tap(&mut x48, &hit, pad as usize, level);
    let clock = Clock::new(rate);
    let mut x = resample(&x48, BASE as u32, rate as u32);
    x.resize(clock.scale(x48.len() as u64) as usize, 0.0);
    let mut rng = Rng::of(&["kit-hit", sound], &[r.seed, layer as u64, robin as u64]);
    floor(&mut x, r.noise, true, rate, &mut rng);
    Some((x, clock.scale(pad + lead)))
}

/// A syllable planned in grid seconds: its sixteenth, its vowel's onset (the
/// sixteenth plus its offset), its consonant, its vowel and its pitch.
struct Planned {
    slot: f64,
    vowel_at: f64,
    consonant: Consonant,
    vowel: usize,
    semitones: f64,
}

/// `syllables-<take>`: the take's bars rapped on sixteenths, each syllable a
/// whole number of milliseconds early or late; a syllable crowded by the one
/// before it takes a short consonant. Each vowel lasts the recipe's share of
/// a sixteenth, never into what follows. The breaths are not in the truth.
fn syllables(
    r: &SyllablesFile,
    take: &SyllablesTake,
    name: &str,
    clock: Clock,
) -> (Vec<f64>, Truth) {
    let rate = clock.rate;
    let sixteenth = 60.0 / take.tempo / 4.0;
    let mut plan = Rng::of(&[name, "plan"], &[r.seed]);
    let all = consonants(&r.consonants);
    let short = consonants(&r.short);
    let mut planned: Vec<Planned> = Vec::new();
    let mut breaths: Vec<f64> = Vec::new();
    for (b, bar) in take.bars.iter().enumerate() {
        for (s, c) in bar.chars().enumerate() {
            let slot = r.start + (b * 16 + s) as f64 * sixteenth;
            match c {
                'x' => {
                    let ms = libm::round(plan.range(-1.0, 1.0) * r.offset * 1_000.0);
                    planned.push(Planned {
                        slot,
                        vowel_at: slot + ms / 1_000.0,
                        consonant: all[plan.pick(all.len())],
                        vowel: plan.pick(r.vowels.len()),
                        semitones: plan.range(-r.range, r.range),
                    });
                }
                'b' => breaths.push(slot),
                _ => {}
            }
        }
    }
    for i in 1..planned.len() {
        let gap = planned[i].vowel_at - planned[i - 1].vowel_at;
        if gap < planned[i].consonant.lead() + 0.045 {
            planned[i].consonant = short[plan.pick(short.len())];
        }
    }
    // What follows each moment: the next syllable's consonant or breath.
    let starts: Vec<f64> = {
        let mut v: Vec<f64> = planned
            .iter()
            .map(|p| p.vowel_at - p.consonant.lead())
            .chain(breaths.iter().copied())
            .collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let next_after = |t: f64| starts.iter().copied().find(|&s| s > t + 1e-9);
    let mut x = vec![0.0; clock.idx(take.length)];
    let mut truth = Truth::default();
    for (i, p) in planned.iter().enumerate() {
        let room = next_after(p.vowel_at).map_or(f64::MAX, |n| n - p.vowel_at - 0.010);
        let len = (r.vowel_len * sixteenth).min(room).max(0.04);
        let spoken = Spoken {
            vowel_at: clock.idx(p.vowel_at),
            vowel_len: clock.span(len),
            consonant: p.consonant,
            formants: &r.vowels[p.vowel].formants,
            pitch: r.pitch * libm::exp2(p.semitones / 12.0),
            fall: r.fall,
            jitter: r.jitter,
        };
        speak(
            &mut x,
            &spoken,
            rate,
            &mut Rng::of(&[name, "syllable"], &[r.seed, i as u64]),
        );
        truth.syllables.push(clock.at(p.vowel_at));
        truth.slots.push(clock.at(p.slot));
    }
    let level = libm::pow(10.0, r.breath / 20.0) * peak(&x);
    for (i, &at) in breaths.iter().enumerate() {
        let until = next_after(at).map_or(at + 0.35, |n| (n - 0.06).min(at + 0.35));
        let mut rng = Rng::of(&[name, "breath"], &[r.seed, i as u64]);
        breathe(
            &mut x,
            clock.idx(at),
            clock.span(until - at),
            level,
            rate,
            &mut rng,
        );
    }
    (finish(x, r.level, r.noise, true, name, r.seed, rate), truth)
}

/// The recipe's consonants, looked up (the recipe's check has named any
/// unknown one).
fn consonants(names: &[String]) -> Vec<Consonant> {
    names.iter().filter_map(|c| Consonant::named(c)).collect()
}

/// The calibration click the plugin sends — the metronome's downbeat, as
/// `core::listen::latency::click` makes it (this crate never depends on
/// core, so the same formula is written again here): a 1.6 kHz sine from
/// phase 0 under a squared fade over 30 ms, at full scale, sample by sample
/// in the same precision (the sine in double, `libm`'s; the fade in single).
/// What a loop sends is exactly what the detector's matched filter expects.
pub(crate) fn calibration_click(rate: f64) -> Vec<f64> {
    const CLICK_HZ: f64 = 1_600.0;
    const CLICK_MS: f32 = 30.0;
    let len = ((CLICK_MS / 1_000.0) * rate as f32).max(1.0) as usize;
    (0..len)
        .map(|n| {
            let carrier = TAU * CLICK_HZ * n as f64 / rate;
            let f = (len - n) as f32 / len as f32;
            f64::from(libm::sin(carrier) as f32 * (f * f))
        })
        .collect()
}

/// `loopback-click-<take>`: the clicks as they come back through the loop —
/// `latency` late, through a speaker's and a microphone's band, in a small
/// room, over a noise floor. Each click is [`calibration_click`], its first
/// sample (zero, the sine's phase 0) on the truth's position.
fn loopback(r: &LoopbackFile, take: &LoopbackTake, name: &str, clock: Clock) -> (Vec<f64>, Truth) {
    let rate = clock.rate;
    let latency = clock.at(take.latency);
    let sent: Vec<u64> = r.clicks.iter().map(|&t| clock.at(t)).collect();
    let click = calibration_click(rate);
    let mut x = vec![0.0; clock.idx(r.length)];
    for &s in &sent {
        tap(&mut x, &click, (s + latency) as usize, 1.0);
    }
    for _ in 0..2 {
        Biquad::high(r.band[0], FRAC_1_SQRT_2, rate).run(&mut x);
        Biquad::low(r.band[1], FRAC_1_SQRT_2, rate).run(&mut x);
    }
    let mut rng = Rng::of(&[name, "room"], &[r.seed]);
    let x = room(&x, rate, r.rt60, r.wet, &mut rng);
    let truth = Truth {
        clicks_sent: sent,
        latency_samples: Some(latency),
        ..Truth::default()
    };
    (finish(x, r.level, r.noise, true, name, r.seed, rate), truth)
}

/// [`crate::voice`]: the singer whose take covers the notes' middle pitch —
/// the higher voice from A3 up — sings them, levelled and over its floor.
pub(crate) fn sing_notes(notes: &[(u64, u64, u8)], rate: f64, s: u64) -> Vec<f64> {
    let lib = library();
    let mut pitches: Vec<u8> = notes.iter().map(|n| n.2).collect();
    pitches.sort_unstable();
    let middle = pitches.get(pitches.len() / 2).copied().unwrap_or(57);
    let id = if middle >= 57 { "female" } else { "male" };
    let take = lib
        .sung
        .takes
        .iter()
        .find(|t| t.id == id)
        .expect("both singers' takes (the recipe's check)");
    let clock = Clock::new(rate);
    let sung: Vec<Sung> = notes
        .iter()
        .map(|&(start, len, midi)| Sung {
            start: start as usize,
            end: (start + len) as usize,
            midi,
        })
        .collect();
    let end = sung.iter().map(|n| n.end).max().unwrap_or(0);
    let mut x = vec![0.0; end + clock.span(take.voice.release + 0.3)];
    voice::sing(&mut x, &sung, &take.voice, rate, seed(&["voice"], &[s]));
    finish(x, take.level, take.noise, true, "voice", s, rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loop's click is the metronome's downbeat, as `core::listen::latency::click` makes
    /// it: 1.6 kHz from phase 0 under a squared fade over 30 ms, at full scale.
    #[test]
    fn the_calibration_click_is_the_metronomes_downbeat() {
        for (rate, len) in [(48_000.0, 1_440), (44_100.0, 1_323), (96_000.0, 2_880)] {
            let c = calibration_click(rate);
            assert_eq!(c.len(), len);
            assert_eq!(c[0], 0.0);
            for n in [1, 7, 100, len / 2, len - 1] {
                let f = (len - n) as f64 / len as f64;
                let want = libm::sin(TAU * 1_600.0 * n as f64 / rate) * f * f;
                assert!((c[n] - want).abs() < 1e-6, "{rate} {n}: {} {want}", c[n]);
            }
            let peak = c.iter().fold(0.0f64, |m, s| m.max(s.abs()));
            assert!(peak > 0.9 && peak <= 1.0, "{peak}");
        }
    }
}
