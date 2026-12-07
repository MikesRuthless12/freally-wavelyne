//! The recipes: what each `recipes/<family>.toml` may say, and the rules
//! it is held to when it is read. Every time is in seconds, every level in
//! dBFS (a `level` is the fixture's loudest sample before its noise floor,
//! a `noise` the floor's RMS), every pitch a MIDI note (A4 = 440 Hz).
//!
//! A family with several fixtures lists them as `[[take]]`s, each named
//! `<family>-<id>`.

use serde::Deserialize;

use crate::pluck::StringModel;
use crate::voice::{Consonant, Singer};

/// `sine-sweep.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SweepFile {
    pub(crate) seed: u64,
    pub(crate) length: f64,
    pub(crate) level: f64,
    pub(crate) noise: f64,
    /// Every sine's fade in and out.
    pub(crate) fade: f64,
    pub(crate) sweep: SweepPart,
    #[serde(rename = "tone")]
    pub(crate) tones: Vec<Tone>,
}

/// The exponential sweep: `from` Hz at `at` to `to` Hz at `until`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SweepPart {
    pub(crate) from: f64,
    pub(crate) to: f64,
    pub(crate) at: f64,
    pub(crate) until: f64,
}

/// A steady sine: `midi` + `cents`, from `at` for `len`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tone {
    pub(crate) at: f64,
    pub(crate) len: f64,
    pub(crate) midi: u8,
    pub(crate) cents: f64,
}

/// A note with no velocity: the sung scales.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Note {
    pub(crate) at: f64,
    pub(crate) len: f64,
    pub(crate) midi: u8,
}

/// A note with a velocity (1 to 127): the bass line.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Played {
    pub(crate) at: f64,
    pub(crate) len: f64,
    pub(crate) midi: u8,
    pub(crate) vel: u8,
}

/// `sung-scale.toml`: one take per singer.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SungFile {
    pub(crate) seed: u64,
    #[serde(rename = "take")]
    pub(crate) takes: Vec<SungTake>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SungTake {
    pub(crate) id: String,
    pub(crate) length: f64,
    pub(crate) level: f64,
    pub(crate) noise: f64,
    pub(crate) notes: Vec<Note>,
    pub(crate) voice: Singer,
}

/// `bass-line.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BassFile {
    pub(crate) seed: u64,
    pub(crate) length: f64,
    pub(crate) level: f64,
    pub(crate) noise: f64,
    pub(crate) notes: Vec<Played>,
    pub(crate) string: StringModel,
}

/// `piano-melody.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PianoFile {
    pub(crate) seed: u64,
    pub(crate) length: f64,
    pub(crate) level: f64,
    pub(crate) notes: Vec<Struck>,
    pub(crate) mic: Mic,
}

/// Keys struck together: one (a melody note) or several (a chord).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Struck {
    pub(crate) at: f64,
    pub(crate) len: f64,
    pub(crate) midi: Vec<u8>,
    pub(crate) vel: u8,
}

/// The microphone a piano is heard through, in its room.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mic {
    /// Its high-pass, Hz.
    pub(crate) highpass: f64,
    /// Its presence peak: `[hz, dB, q]`.
    pub(crate) presence: [f64; 3],
    /// The room's reverberation time and its level against the direct
    /// sound's energy (dB).
    pub(crate) rt60: f64,
    pub(crate) wet: f64,
    /// Pink noise, dBFS RMS.
    pub(crate) noise: f64,
    /// Mains hum: `[hz, dBFS]`.
    pub(crate) hum: [f64; 2],
}

/// `guitar-chords.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GuitarFile {
    pub(crate) seed: u64,
    pub(crate) length: f64,
    pub(crate) level: f64,
    pub(crate) noise: f64,
    pub(crate) tempo: f64,
    pub(crate) start: f64,
    /// Seconds between one string and the next in a strum: `[least, most]`.
    pub(crate) spread: [f64; 2],
    /// The open strings, low to high.
    pub(crate) tuning: [u8; 6],
    /// The body's resonances: `[hz, q, gain]`.
    pub(crate) body: Vec<[f64; 3]>,
    pub(crate) rt60: f64,
    pub(crate) wet: f64,
    /// When the last chord is damped.
    pub(crate) end: f64,
    pub(crate) string: StringModel,
    #[serde(rename = "chord")]
    pub(crate) chords: Vec<GuitarChord>,
}

/// One bar of one chord.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GuitarChord {
    /// Its name: a root (`C`, `F#`, `Bb` …) and a quality suffix (none for
    /// major, `m`, `7`, `maj7`, `m7`, `dim`, `aug`, `sus2`, `sus4`, `5`).
    pub(crate) name: String,
    /// Its shape, low string to high: a fret number, or `x` unplayed.
    pub(crate) shape: String,
    /// The bar's eight eighths: `D` a down strum, `U` an up strum, `.` none.
    pub(crate) strums: String,
}

/// `kit-strokes.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KitFile {
    pub(crate) seed: u64,
    pub(crate) length: f64,
    pub(crate) level: f64,
    pub(crate) noise: f64,
    pub(crate) tempo: f64,
    pub(crate) start: f64,
    /// The Room pair's level against the Overheads'.
    pub(crate) room: f64,
    /// Each sixteenth's stroke lands up to this early or late (seconds).
    pub(crate) humanize: f64,
    #[serde(rename = "bar")]
    pub(crate) bars: Vec<KitBar>,
}

/// One bar: per piece, its sixteen sixteenths.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KitBar {
    pub(crate) kick: String,
    pub(crate) snare: String,
    pub(crate) hat: String,
    #[serde(default)]
    pub(crate) tom: Option<String>,
}

/// `syllables.toml`: one take per tempo.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyllablesFile {
    pub(crate) seed: u64,
    pub(crate) level: f64,
    pub(crate) noise: f64,
    /// The speaking voice's pitch, Hz; each syllable up to `range` semitones
    /// off it, falling `fall` semitones across its vowel.
    pub(crate) pitch: f64,
    pub(crate) range: f64,
    pub(crate) fall: f64,
    pub(crate) jitter: f64,
    /// The most a syllable lands early or late, seconds.
    pub(crate) offset: f64,
    pub(crate) start: f64,
    /// A vowel's length, a fraction of a sixteenth.
    pub(crate) vowel_len: f64,
    /// A breath's peak against the loudest syllable, dB.
    pub(crate) breath: f64,
    /// The consonants a syllable may begin with, and the short ones a
    /// syllable crowded by the one before takes instead.
    pub(crate) consonants: Vec<String>,
    pub(crate) short: Vec<String>,
    #[serde(rename = "vowel")]
    pub(crate) vowels: Vec<Vowel>,
    #[serde(rename = "take")]
    pub(crate) takes: Vec<SyllablesTake>,
}

/// A vowel's formants, `[hz, bandwidth]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vowel {
    pub(crate) id: String,
    pub(crate) formants: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SyllablesTake {
    pub(crate) id: String,
    pub(crate) tempo: f64,
    pub(crate) length: f64,
    /// Each bar's sixteen sixteenths: `x` a syllable, `b` a breath, `.` rest.
    pub(crate) bars: Vec<String>,
}

/// `loopback-click.toml`: one take per loop.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopbackFile {
    pub(crate) seed: u64,
    pub(crate) length: f64,
    pub(crate) level: f64,
    pub(crate) noise: f64,
    /// When each click is sent.
    pub(crate) clicks: Vec<f64>,
    /// The speaker's and the microphone's band: `[low, high]` Hz.
    pub(crate) band: [f64; 2],
    pub(crate) rt60: f64,
    pub(crate) wet: f64,
    #[serde(rename = "take")]
    pub(crate) takes: Vec<LoopbackTake>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopbackTake {
    pub(crate) id: String,
    /// The loop's delay, seconds.
    pub(crate) latency: f64,
}

/// The chord qualities a truth may name, each with its pitch classes above
/// the root. (`dim` and `aug` are triads; `5` is a power chord.)
pub(crate) const TEMPLATES: [(&str, &[u8]); 10] = [
    ("maj", &[0, 4, 7]),
    ("min", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("dim", &[0, 3, 6]),
    ("aug", &[0, 4, 8]),
    ("sus2", &[0, 2, 7]),
    ("sus4", &[0, 5, 7]),
    ("5", &[0, 7]),
];

/// A chord name (`C`, `F#m7`, `Bbmaj7` …) as its root's pitch class (0 = C)
/// and its quality ([`TEMPLATES`]).
pub(crate) fn parse_chord(name: &str) -> Option<(u8, &'static str)> {
    let mut chars = name.chars();
    let letter = chars.next()?;
    let mut root: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut rest = chars.as_str();
    if let Some(r) = rest.strip_prefix('#') {
        root += 1;
        rest = r;
    } else if let Some(r) = rest.strip_prefix('b') {
        root -= 1;
        rest = r;
    }
    let quality = match rest {
        "" => "maj",
        "m" => "min",
        "7" | "maj7" | "m7" | "dim" | "aug" | "sus2" | "sus4" | "5" => {
            TEMPLATES.iter().find(|(q, _)| *q == rest)?.0
        }
        _ => return None,
    };
    Some((root.rem_euclid(12) as u8, quality))
}

/// `pitches`' pitch classes, sorted and unique.
pub(crate) fn classes(pitches: &[u8]) -> Vec<u8> {
    let mut pcs: Vec<u8> = pitches.iter().map(|p| p % 12).collect();
    pcs.sort_unstable();
    pcs.dedup();
    pcs
}

/// The pitch classes of `root`'s chord of `quality`, sorted.
pub(crate) fn chord_classes(root: u8, quality: &str) -> Vec<u8> {
    let (_, steps) = TEMPLATES
        .iter()
        .find(|(q, _)| *q == quality)
        .expect("a known quality");
    let pitches: Vec<u8> = steps.iter().map(|s| root + s).collect();
    classes(&pitches)
}

/// The chord `pitches` make, if they make exactly one of [`TEMPLATES`]: its
/// root and quality. A root on the lowest note is tried first (so an
/// inverted triad is named for its root, and a sus chord — the same notes
/// as another sus chord — for its bass).
pub(crate) fn name_chord(pitches: &[u8]) -> Option<(u8, &'static str)> {
    let pcs = classes(pitches);
    let bass = pitches.iter().min()? % 12;
    let roots = std::iter::once(bass).chain(pcs.iter().copied().filter(|&p| p != bass));
    for root in roots {
        for (quality, _) in TEMPLATES {
            if chord_classes(root, quality) == pcs {
                return Some((root, quality));
            }
        }
    }
    None
}

/// A guitar shape (`x32010`) on `tuning`: each string's note, `None` when
/// unplayed. `None` for a shape that is not six frets or `x`s.
pub(crate) fn fretted(shape: &str, tuning: &[u8; 6]) -> Option<[Option<u8>; 6]> {
    let frets: Vec<char> = shape.chars().collect();
    if frets.len() != 6 {
        return None;
    }
    let mut out = [None; 6];
    for (i, c) in frets.iter().enumerate() {
        out[i] = match c {
            'x' => None,
            _ => Some(tuning[i] + c.to_digit(10)? as u8),
        };
    }
    Some(out)
}

/// Every rule a recipe breaks, for the panic that names them.
pub(crate) struct Problems(pub(crate) Vec<String>);

impl Problems {
    pub(crate) fn new() -> Self {
        Self(Vec::new())
    }

    fn check(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.0.push(what());
        }
    }

    /// `level` and `noise` in range: the level −12 to −1 dBFS, the noise
    /// floor at least 20 dB under it.
    pub(crate) fn levels(&mut self, what: &str, level: f64, noise: f64) {
        self.check((-12.0..=-1.0).contains(&level), || {
            format!("{what}: level {level} is not between -12 and -1 dBFS")
        });
        self.check(noise <= level - 20.0, || {
            format!("{what}: noise {noise} is not 20 dB under the level")
        });
    }

    /// An event from `at` for `len` (plus `tail`) inside `length`, after the
    /// first half second (the detectors' noise-floor window).
    pub(crate) fn inside(&mut self, what: &str, at: f64, len: f64, tail: f64, length: f64) {
        self.check(at >= 0.5 && len > 0.0 && at + len + tail <= length, || {
            format!("{what}: {at} + {len} (+ {tail} of tail) is not inside 0.5 .. {length} s")
        });
    }

    fn formants(&mut self, what: &str, formants: &[[f64; 2]]) {
        self.check(
            (4..=5).contains(&formants.len()) && formants.iter().all(|[f, b]| *f > 0.0 && *b > 0.0),
            || format!("{what}: not 4 or 5 formants of positive frequency and bandwidth"),
        );
    }

    pub(crate) fn sweep(&mut self, r: &SweepFile) {
        self.levels("sine-sweep", r.level, r.noise);
        let s = &r.sweep;
        self.check(s.from > 0.0 && s.to > s.from, || {
            "sine-sweep: the sweep does not rise".to_string()
        });
        self.inside("sine-sweep: the sweep", s.at, s.until - s.at, 0.0, r.length);
        for (i, t) in r.tones.iter().enumerate() {
            let what = format!("sine-sweep tone {i}");
            self.inside(&what, t.at, t.len, 0.0, r.length);
            self.check(t.cents.abs() <= 45.0, || {
                format!("{what}: over 45 cents off")
            });
        }
    }

    pub(crate) fn sung(&mut self, take: &SungTake) {
        let what = format!("sung-scale take {:?}", take.id);
        self.levels(&what, take.level, take.noise);
        let v = &take.voice;
        self.formants(&what, &v.formants);
        self.check(v.glide > 0.0, || {
            format!("{what}: the glide is not positive")
        });
        for (i, n) in take.notes.iter().enumerate() {
            let w = format!("{what} note {i}");
            self.inside(&w, n.at, n.len, v.release + 0.05, take.length);
            self.check(n.len >= v.glide + 0.1, || {
                format!("{w}: shorter than its glide and 0.1 s")
            });
            if let Some(prev) = i.checked_sub(1).map(|p| &take.notes[p]) {
                self.check(n.at >= prev.at + prev.len - 1e-9, || {
                    format!("{w}: starts before the note before it ends")
                });
            }
        }
    }

    pub(crate) fn bass(&mut self, r: &BassFile) {
        self.levels("bass-line", r.level, r.noise);
        for (i, n) in r.notes.iter().enumerate() {
            let what = format!("bass-line note {i}");
            self.inside(&what, n.at, n.len, 1.6 * r.string.damp, r.length);
            self.check(
                (28..=43).contains(&n.midi) && n.vel >= 1 && n.vel <= 127,
                || format!("{what}: not E1 to G2 at a velocity of 1 to 127"),
            );
        }
    }

    pub(crate) fn piano(&mut self, r: &PianoFile) {
        self.levels("piano-melody", r.level, r.mic.noise);
        for (i, e) in r.notes.iter().enumerate() {
            let what = format!("piano-melody note {i}");
            self.inside(&what, e.at, e.len, 0.45 + r.mic.rt60, r.length);
            self.check(
                (1..=3).contains(&e.midi.len())
                    && e.midi.iter().all(|m| (21..=108).contains(m))
                    && e.vel >= 1
                    && e.vel <= 127,
                || format!("{what}: not one to three keys A0 to C8 at a velocity of 1 to 127"),
            );
        }
    }

    pub(crate) fn guitar(&mut self, r: &GuitarFile) {
        self.levels("guitar-chords", r.level, r.noise);
        self.check(r.spread[0] > 0.0 && r.spread[0] <= r.spread[1], || {
            "guitar-chords: the spread is not [least, most]".to_string()
        });
        let bar = 4.0 * 60.0 / r.tempo;
        let last = r.start + r.chords.len() as f64 * bar;
        self.inside(
            "guitar-chords: the chords",
            r.start,
            last - r.start,
            0.0,
            r.end,
        );
        let tail = 1.6 * r.string.damp + r.rt60;
        self.check(r.end + tail <= r.length, || {
            format!(
                "guitar-chords: the end {} and its tail are not inside {}",
                r.end, r.length
            )
        });
        for c in &r.chords {
            let what = format!("guitar-chords chord {:?} {:?}", c.name, c.shape);
            let sounding = parse_chord(&c.name).zip(fretted(&c.shape, &r.tuning));
            self.check(
                sounding.is_some_and(|((root, quality), notes)| {
                    let pitches: Vec<u8> = notes.iter().flatten().copied().collect();
                    classes(&pitches) == chord_classes(root, quality)
                }),
                || format!("{what}: the shape's notes are not exactly the chord's"),
            );
            self.check(
                c.strums.len() == 8
                    && c.strums.starts_with('D')
                    && c.strums.chars().all(|s| matches!(s, 'D' | 'U' | '.')),
                || format!("{what}: the strums are not eight of D, U and ., from a D"),
            );
        }
    }

    pub(crate) fn kit(&mut self, r: &KitFile) {
        self.levels("kit-strokes", r.level, r.noise);
        let sixteenth = 60.0 / r.tempo / 4.0;
        self.check(r.humanize >= 0.0 && r.humanize < sixteenth / 4.0, || {
            "kit-strokes: the humanize is not under a quarter of a sixteenth".to_string()
        });
        let bars = r.bars.len() as f64 * 16.0 * sixteenth;
        self.inside(
            "kit-strokes: the bars",
            r.start - r.humanize,
            bars,
            1.5,
            r.length,
        );
        for (i, b) in r.bars.iter().enumerate() {
            let lines = [
                ("kick", Some(&b.kick), ".gxX"),
                ("snare", Some(&b.snare), ".gxX"),
                ("hat", Some(&b.hat), ".gxXoO"),
                ("tom", b.tom.as_ref(), ".gxX"),
            ];
            for (piece, line, allowed) in lines {
                let Some(line) = line else { continue };
                self.check(
                    line.len() == 16 && line.chars().all(|c| allowed.contains(c)),
                    || format!("kit-strokes bar {i} {piece}: not sixteen of {allowed:?}"),
                );
            }
        }
    }

    pub(crate) fn syllables(&mut self, r: &SyllablesFile) {
        self.levels("syllables", r.level, r.noise);
        for (what, list) in [("consonants", &r.consonants), ("short", &r.short)] {
            self.check(
                !list.is_empty() && list.iter().all(|c| Consonant::named(c).is_some()),
                || format!("syllables {what}: empty, or not all of t k p d s sh m"),
            );
        }
        self.check(!r.vowels.is_empty(), || "syllables: no vowels".to_string());
        for v in &r.vowels {
            self.formants(&format!("syllables vowel {:?}", v.id), &v.formants);
        }
        let short_lead = r
            .short
            .iter()
            .filter_map(|c| Consonant::named(c))
            .map(Consonant::lead)
            .fold(0.0, f64::max);
        for t in &r.takes {
            let what = format!("syllables take {:?}", t.id);
            let sixteenth = 60.0 / t.tempo / 4.0;
            // Two syllables a sixteenth apart, the first late and the second
            // early, still leave a short consonant and 45 ms between them.
            self.check(sixteenth - 2.0 * r.offset >= short_lead + 0.045, || {
                format!("{what}: a sixteenth is too short for the offsets")
            });
            // The first syllable may come early, its consonant before it.
            let lead = r.offset + 0.075;
            let bars = t.bars.len() as f64 * 16.0 * sixteenth;
            self.inside(&what, r.start - lead, bars + lead, 0.5, t.length);
            for (i, bar) in t.bars.iter().enumerate() {
                self.check(
                    bar.len() == 16 && bar.chars().all(|c| matches!(c, 'x' | 'b' | '.')),
                    || format!("{what} bar {i}: not sixteen of x, b and ."),
                );
            }
        }
    }

    pub(crate) fn loopback(&mut self, r: &LoopbackFile) {
        self.levels("loopback-click", r.level, r.noise);
        self.check(
            r.clicks.len() == 8 && r.clicks.windows(2).all(|w| w[1] > w[0]),
            || "loopback-click: not eight clicks, in order".to_string(),
        );
        let closest = r
            .clicks
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(f64::MAX, f64::min);
        let first = r.clicks.first().copied().unwrap_or(0.0);
        let last = r.clicks.last().copied().unwrap_or(0.0);
        for t in &r.takes {
            let what = format!("loopback-click take {:?}", t.id);
            self.check(t.latency > 0.0 && t.latency < closest, || {
                format!("{what}: the latency is not under the clicks' spacing")
            });
            self.inside(
                &what,
                first,
                last - first + t.latency,
                0.03 + r.rt60,
                r.length,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_names_parse_and_chords_are_named_from_their_bass() {
        assert_eq!(parse_chord("C"), Some((0, "maj")));
        assert_eq!(parse_chord("F#m7"), Some((6, "m7")));
        assert_eq!(parse_chord("Bbmaj7"), Some((10, "maj7")));
        assert_eq!(parse_chord("Dsus4"), Some((2, "sus4")));
        assert_eq!(parse_chord("H"), None);
        assert_eq!(parse_chord("Cmin9"), None);
        // G major in first inversion; a fifth; D sus4 (also G sus2) on D.
        assert_eq!(name_chord(&[59, 62, 67]), Some((7, "maj")));
        assert_eq!(name_chord(&[48, 55]), Some((0, "5")));
        assert_eq!(name_chord(&[50, 57, 62, 67]), Some((2, "sus4")));
        assert_eq!(name_chord(&[64, 67]), None, "a third names no chord");
        assert_eq!(
            fretted("x32010", &[40, 45, 50, 55, 59, 64]),
            Some([None, Some(48), Some(52), Some(55), Some(60), Some(64)])
        );
    }
}
