//! Clip fades, and the rule that the two paths may never cross (TASK-194).
//!
//! Mike, 2026-09-16: *"are there bell curves and stuff for my 'Song Arrangement'
//! view where i can change the sample/audio/midi for fading in and out just like
//! Ableton's"*, and the shape: *"ensure that … it has the middle dot/square to
//! shape the curve as well inward and outward, along with the ability to not
//! have the fade in/out paths cross each other for the top of the clip's
//! dot/square"*.

use engine::pattern::Fade;

/// Four beats, the length of an ordinary bar.
const BAR: f32 = 4.0;

#[test]
fn no_fade_is_full_gain_all_the_way_through() {
    let none = Fade::default();
    assert!(none.is_none());
    for beat in [0.0, 1.0, 2.0, 3.9] {
        assert_eq!(none.gain_at(beat, BAR), 1.0);
    }
}

#[test]
fn a_fade_in_starts_at_silence_and_reaches_full() {
    let fade = Fade {
        in_beats: 2.0,
        ..Fade::default()
    };
    assert_eq!(fade.gain_at(0.0, BAR), 0.0);
    assert!(
        (fade.gain_at(1.0, BAR) - 0.5).abs() < 1e-5,
        "half way is half"
    );
    assert_eq!(fade.gain_at(2.0, BAR), 1.0);
    // And it stays there.
    assert_eq!(fade.gain_at(3.0, BAR), 1.0);
}

#[test]
fn a_fade_out_reaches_silence_at_the_clip_end() {
    let fade = Fade {
        out_beats: 2.0,
        ..Fade::default()
    };
    assert_eq!(fade.gain_at(0.0, BAR), 1.0);
    assert_eq!(fade.gain_at(2.0, BAR), 1.0);
    assert!((fade.gain_at(3.0, BAR) - 0.5).abs() < 1e-5);
    assert_eq!(fade.gain_at(BAR, BAR), 0.0);
}

/// ⛔ **The middle handle is the CURVATURE, not a second length.** Mike asked for
/// it in as many words; an end handle alone gives a straight line, and a straight
/// line is not what was asked for.
#[test]
fn the_curve_bows_the_path_without_moving_its_ends() {
    let straight = Fade {
        in_beats: 2.0,
        ..Fade::default()
    };
    let bowed_in = Fade {
        in_curve: -1.0,
        ..straight
    };
    let bowed_out = Fade {
        in_curve: 1.0,
        ..straight
    };

    // The ends are fixed whatever the curve does.
    for fade in [straight, bowed_in, bowed_out] {
        assert_eq!(fade.gain_at(0.0, BAR), 0.0);
        assert_eq!(fade.gain_at(2.0, BAR), 1.0);
    }
    // And the middle moves in both directions.
    assert!(bowed_in.gain_at(1.0, BAR) < straight.gain_at(1.0, BAR));
    assert!(bowed_out.gain_at(1.0, BAR) > straight.gain_at(1.0, BAR));
}

/// ⛔⛔ **THE TWO PATHS MAY NEVER CROSS**, which is the rule Mike asked for. A
/// crossed pair describes **no envelope at all**, so there would be no correct
/// audio to render from it.
#[test]
fn the_two_fades_can_never_overlap() {
    for (want_in, want_out) in [(3.0, 3.0), (4.0, 4.0), (10.0, 1.0), (1.0, 10.0)] {
        let fade = Fade {
            in_beats: want_in,
            out_beats: want_out,
            ..Fade::default()
        }
        .clamped(BAR);
        assert!(
            fade.in_beats + fade.out_beats <= BAR + 1e-4,
            "{want_in} + {want_out} clamped to {} + {}, which is past the clip",
            fade.in_beats,
            fade.out_beats
        );
    }
}

/// ⚠ **Scaled in proportion**, so dragging one long fade does not silently
/// delete the other.
#[test]
fn an_overlap_shrinks_both_rather_than_eating_one() {
    let fade = Fade {
        in_beats: 3.0,
        out_beats: 1.0,
        ..Fade::default()
    }
    .clamped(2.0);
    assert!(fade.in_beats > 0.0 && fade.out_beats > 0.0, "one was eaten");
    // The 3:1 ratio survives the shrink.
    assert!((fade.in_beats / fade.out_beats - 3.0).abs() < 1e-4);
}

/// ⛔ **A `NaN` here would reach the render as a gain and put `NaN` into the
/// host's output bus** — the failure `pad_tweaks.rs` records for a non-finite
/// trim, and it poisons every downstream plugin's reverb tail.
#[test]
fn a_non_finite_fade_falls_back_to_no_fade() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let fade = Fade {
            in_beats: bad,
            out_beats: bad,
            in_curve: bad,
            out_curve: bad,
        }
        .clamped(BAR);
        assert!(fade.in_beats.is_finite() && fade.out_beats.is_finite());
        assert!(fade.in_curve.is_finite() && fade.out_curve.is_finite());
        for beat in [0.0, 1.0, 2.0, 3.0, BAR] {
            assert!(fade.gain_at(beat, BAR).is_finite(), "gain went non-finite");
        }
    }
}

/// ⚠ **A clip too short for its fades is the degenerate case**, and the entry
/// says to decide it rather than discover it. It must not divide by zero.
#[test]
fn a_zero_length_clip_still_answers_a_finite_gain() {
    let fade = Fade {
        in_beats: 1.0,
        out_beats: 1.0,
        ..Fade::default()
    };
    for beat in [0.0, 1.0] {
        assert!(fade.gain_at(beat, 0.0).is_finite());
    }
}

/// ⚠ **The gain never leaves 0..=1**, whatever the curve — a fade that boosted
/// would be a fade that clips.
#[test]
fn the_gain_stays_inside_unity() {
    for curve in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        let fade = Fade {
            in_beats: 2.0,
            out_beats: 2.0,
            in_curve: curve,
            out_curve: curve,
        };
        for step in 0..=40 {
            let beat = step as f32 * BAR / 40.0;
            let gain = fade.gain_at(beat, BAR);
            assert!((0.0..=1.0).contains(&gain), "{gain} at beat {beat}");
        }
    }
}

// ── The fade reaches every output, not only the audio stems (TASK-217) ──────
//
// ⛔⛔ **`apply_fades` IN `plugin/src/export.rs` HAD EXACTLY ONE CALLER.** The
// song `.mid` had no fade, the MIDI stems had none, neither half of the drag-out
// had one and live playback had none — while the wedge was on screen the whole
// time and `decay`, the transition sitting beside it on the very same `Section`,
// reached all of them. Mike asked for *"the sample/audio/**midi**"*.
//
// The fix is depth rather than four more call sites: the fade is carried inside
// `SectionTiling`, which is the one piece of tiling arithmetic every renderer
// already goes through. So these two assertions cover all five outputs —
// `Song::flatten_parts` is live playback, the audio stems and both halves of the
// drag, and `song_to_smf` is the song file.
//
// ⚠ **The mixdown is NOT one of them**, and an earlier draft of this header
// said it was. `export::mixdown` is fed the take's per-part *loop* patterns
// rather than `flatten_parts` output, and a loop has no sections to carry a
// fade — so it had none before this change and has none after.

use engine::midi::song_to_smf;
use engine::pattern::{Part, Pattern, Song};
use midly::{MidiMessage, Smf, TrackEventKind};

/// A one-section song whose melody strikes one note on every quarter.
///
/// ⚠ **Built from JSON rather than a struct literal**, so this fixture does not
/// have to be edited every time a field is added to `Pattern` — and so the
/// velocities it states are visible in one place.
fn faded_song(fade: Option<serde_json::Value>) -> Song {
    let mut reference = serde_json::json!({ "patternId": "p", "bars": null });
    if let Some(fade) = fade {
        reference["fade"] = fade;
    }
    // ⚠ **Every note at the same velocity**, so any difference in the output is
    // the envelope and cannot be the notes.
    let notes: Vec<serde_json::Value> = (0..8)
        .map(|i| {
            serde_json::json!({
                "startTick": i * 960,
                "lenTicks": 240,
                "pitch": 60,
                "vel": 100
            })
        })
        .collect();
    serde_json::from_value(serde_json::json!({
        "id": "s",
        "artistId": "trap",
        "seed": 1,
        "bpm": 140.0,
        "keyRoot": 0,
        "scale": "natural_minor",
        "timeSigNum": 4,
        "timeSigDen": 4,
        "ppq": 960,
        "patterns": {
            "p": {
                "id": "p",
                "part": "melody",
                "artistId": "trap",
                "seed": 1,
                "songSeed": 1,
                "bars": 2,
                "bpm": 140.0,
                "timeSigNum": 4,
                "timeSigDen": 4,
                "keyRoot": 0,
                "scale": "natural_minor",
                "ppq": 960,
                "lanes": [{ "lane": "melody", "notes": notes }]
            }
        },
        "sections": [{
            "type": "verse",
            "startBar": 0,
            "bars": 2,
            "patterns": { "melody": reference },
            "dropOutBeats": 0,
            "decay": false
        }]
    }))
    .expect("the fixture must parse")
}

/// Every melody velocity in a flattened song, in time order.
fn flattened_velocities(song: &Song) -> Vec<u8> {
    let flat: Pattern = song.flatten_parts(Some(&[Part::Melody]));
    flat.lanes
        .iter()
        .flat_map(|track| track.notes.iter().map(|note| note.vel))
        .collect()
}

/// Every note-on velocity in an exported song, in track and time order.
fn exported_velocities(song: &Song) -> Vec<u8> {
    let bytes = song_to_smf(song);
    let smf = Smf::parse(&bytes).expect("the export must parse");
    smf.tracks
        .iter()
        .flat_map(|track| track.iter())
        .filter_map(|event| match event.kind {
            TrackEventKind::Midi {
                message: MidiMessage::NoteOn { vel, .. },
                ..
            } if vel.as_int() > 0 => Some(vel.as_int()),
            _ => None,
        })
        .collect()
}

/// An eight-beat fade in over an eight-beat section, so the ramp is the whole
/// clip and every strike is at a different point on it.
fn fade_in() -> serde_json::Value {
    serde_json::json!({ "inBeats": 8.0, "outBeats": 0.0, "inCurve": 0.0, "outCurve": 0.0 })
}

#[test]
fn a_fade_reaches_the_flattened_song_that_plays_and_bounces() {
    let plain = flattened_velocities(&faded_song(None));
    let faded = flattened_velocities(&faded_song(Some(fade_in())));

    assert_eq!(
        plain,
        vec![100u8; 8],
        "an unfaded section must not be touched"
    );
    assert_eq!(faded.len(), plain.len(), "a fade must not drop a note");

    // ⛔ **Rising, and starting near silence.** A fade that only moved the first
    // note would pass a "something changed" assertion and be no fade at all.
    assert!(
        faded[0] < 5,
        "the first strike was not near silence: {faded:?}"
    );
    assert!(
        faded.windows(2).all(|pair| pair[0] < pair[1]),
        "the ramp was not monotonic: {faded:?}"
    );
    assert!(
        *faded.last().expect("eight notes") > 80,
        "the last strike did not reach full: {faded:?}"
    );
}

#[test]
fn a_fade_reaches_the_exported_song_file() {
    // ⛔⛔ **The half that was missing entirely.** A `.mid` has no gain to apply,
    // so a fade in a MIDI file *is* a velocity ramp — and the exporter wrote the
    // clip's own velocities straight through while the timeline drew a wedge
    // over them. `decay`, one field over on the same `Section`, had always been
    // written out.
    let plain = exported_velocities(&faded_song(None));
    let faded = exported_velocities(&faded_song(Some(fade_in())));

    assert_eq!(plain, vec![100u8; 8]);
    assert_ne!(plain, faded, "the exported file carried no fade");
    assert!(
        faded.windows(2).all(|pair| pair[0] < pair[1]),
        "the exported ramp was not monotonic: {faded:?}"
    );
}

#[test]
fn the_two_roads_write_the_same_ramp() {
    // ⛔ **What a producer hears is what they export**, which is the property
    // `SectionTiling`'s own header exists for: the exporter and the transport
    // were two walks over one set of fields and disagreed twice. A fade carried
    // in the tiling cannot disagree, and this is what says so.
    let song = faded_song(Some(fade_in()));
    assert_eq!(flattened_velocities(&song), exported_velocities(&song));
}

/// ⛔⛔ **ONE TEMPO BOUND, BECAUSE A DRAG WRITES TWO FILES** (TASK-218).
///
/// `midi.rs` spelled this out twice and `plugin::audio::render::tempo` a third
/// time, and the third differed — `> 1.0` against `> 0.0`. A project at 0.5 BPM
/// therefore declared 0.5 in its `.mid` while the `.wav` beside it was rendered
/// at 120: the two halves of one drag describing different music.
///
/// ⚠ **The plugin's side is asserted in `plugin/`**, because it is the caller;
/// this holds the bound itself, which is the value both now read.
#[test]
fn a_tempo_below_one_beat_a_minute_is_corrupt_rather_than_slow() {
    use engine::midi::usable_tempo;

    // The corrupt ones, each of which used to reach the file as itself.
    for bad in [0.0, 0.5, 1.0, -140.0, f32::NAN, f32::INFINITY] {
        assert_eq!(usable_tempo(bad), 120.0, "{bad} should not reach a file");
    }
    // ⚠ And every tempo a producer can actually ask for is untouched — the
    // guard must not quietly replace a slow project's own number.
    for good in [20.0, 60.0, 140.0, 999.0] {
        assert_eq!(usable_tempo(good), good);
    }
}
