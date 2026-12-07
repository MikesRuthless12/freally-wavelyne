//! ⛔⛔ **THE NOTE DEVICES, HELD TO WHAT A NOTE STREAM PROMISES.**
//!
//! ▶ **Every On gets its Off, at the pitch that was actually emitted, after the
//! On, and only when nothing else still holds that pitch.** A note device that
//! breaks any one of those leaves a stuck note or cuts one the player is still
//! holding — the two failures a producer cannot work around from the panel.
//!
//! ⚠ **Rendered the way the host renders.** Every test here walks a timeline
//! through the device in blocks, with the playhead advancing as the engine
//! advances it — 480 frames at 48 kHz, 441 at 44.1, one frame, 512 — because
//! the defects this file was written for lived exactly in the seams between
//! blocks: a generator reseeded per block, a note moved past an Off that
//! arrived in the same block, a step clock that started wherever the device
//! happened to be built.
//!
//! ⚠ **Only the public surface.** Controls are found by id through the spec,
//! so a device that renumbers its panel is still held to the same behaviour.

// ⚠ The crate's own dependencies are not this test binary's. Same stanza as
// `the_gate_suite.rs`.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

use wavelyne_dsp::device::{
    Context, Domain, Lookahead, NoteMessage, NoteStream, PitchSet, Status, StockDevice, TimedNote,
    MAX_BLOCK_NOTES,
};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing::{GATE_RATE, HOST_BLOCKS};

/// Frames in a beat at 120 BPM and the gate rate.
const PER_BEAT: u64 = 24_000;

/// Frames in a tick at 120 BPM, 960 PPQ and the gate rate.
const PER_TICK: u64 = 25;

/// One absolute event on a timeline.
type Event = (u64, NoteMessage);

/// A device at the gate rate.
fn build(type_id: &str) -> Box<dyn StockDevice> {
    registry::build(type_id, GATE_RATE, 512).unwrap_or_else(|| panic!("{type_id} did not build"))
}

/// ⛔ **Set a control by its id**, so the test reads what the panel says.
fn set(device: &mut dyn StockDevice, id: &str, value: f64) {
    let index = device
        .spec()
        .index_of(id)
        .unwrap_or_else(|| panic!("{} has no control {id}", device.spec().type_id));
    device.set_param(index, value);
}

/// The host's context at a playhead, rolling at 120 BPM.
fn at(playhead_ticks: u64) -> Context<'static> {
    Context {
        sample_rate: GATE_RATE,
        tempo_bpm: 120.0,
        rolling: true,
        playhead_ticks,
        ..Context::default()
    }
}

/// A note-on.
const fn on(frame: u64, note: u8, velocity: f32) -> Event {
    (frame, NoteMessage::on(note, velocity))
}

/// A note-off.
const fn off(frame: u64, note: u8) -> Event {
    (frame, NoteMessage::off(note))
}

/// ⛔⛔ **Walk a timeline through a device in blocks of `block`**, the way the
/// engine does: each block is handed the events that fall inside it, at their
/// offset, and a context whose playhead is where that block starts.
fn render_with<'a>(
    device: &mut dyn StockDevice,
    events: &[Event],
    total: u64,
    block: usize,
    context: impl Fn(u64) -> Context<'a>,
) -> Vec<Event> {
    let mut sorted = events.to_vec();
    sorted.sort_by_key(|(frame, _)| *frame);
    let mut out = Vec::new();
    let mut output = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        MAX_BLOCK_NOTES
    ];
    let mut start = 0_u64;
    while start < total {
        let frames = (block as u64).min(total - start);
        let end = start + frames;
        let input: Vec<TimedNote> = sorted
            .iter()
            .filter(|(frame, _)| *frame >= start && *frame < end)
            .map(|(frame, message)| TimedNote {
                #[allow(clippy::cast_possible_truncation)]
                frame: (frame - start) as u32,
                message: *message,
            })
            .collect();
        #[allow(clippy::cast_possible_truncation)]
        let mut stream = NoteStream::new(&input, &mut output, frames as usize, context(start));
        device.process_notes(&mut stream);
        out.extend(
            stream
                .written()
                .iter()
                .map(|note| (start + u64::from(note.frame), note.message)),
        );
        start = end;
    }
    out
}

/// [`render_with`] with the playhead advancing at 120 BPM from zero.
fn render(device: &mut dyn StockDevice, events: &[Event], total: u64, block: usize) -> Vec<Event> {
    render_with(device, events, total, block, |start| at(start / PER_TICK))
}

/// ⛔ **What an instrument would still be sounding** after hearing `out`.
///
/// ⚠ An Off releases every voice at its pitch — that is what every instrument
/// in this crate does — so a pitch is sounding or it is not; counting would
/// hide an Off that went out before its own On.
fn left_sounding(out: &[Event]) -> Vec<u8> {
    let mut sounding = [false; 128];
    for (_, message) in out {
        match *message {
            NoteMessage::On { note, .. } => sounding[usize::from(note)] = true,
            NoteMessage::Off { note, .. } => sounding[usize::from(note)] = false,
            NoteMessage::AllOff => sounding = [false; 128],
            // ⚠ A pedal change lets no key up.
            NoteMessage::ChangePedal => {}
            NoteMessage::Pressure { .. }
            | NoteMessage::Timbre { .. }
            | NoteMessage::Bend { .. }
            | NoteMessage::Channel(_) => {}
        }
    }
    (0..128_u8)
        .filter(|note| sounding[usize::from(*note)])
        .collect()
}

/// The note-ons in `out`, as `(frame, pitch, velocity)`.
fn ons(out: &[Event]) -> Vec<(u64, u8, f32)> {
    out.iter()
        .filter_map(|(frame, message)| match *message {
            NoteMessage::On { note, velocity, .. } => Some((*frame, note, velocity)),
            _ => None,
        })
        .collect()
}

/// The frames of every Off of `pitch` in `out`.
fn offs_of(out: &[Event], pitch: u8) -> Vec<u64> {
    out.iter()
        .filter_map(|(frame, message)| match *message {
            NoteMessage::Off { note, .. } if note == pitch => Some(*frame),
            _ => None,
        })
        .collect()
}

/// Sixteen short notes, each on for `length` frames, 1 500 frames apart.
fn short_notes(length: u64) -> Vec<Event> {
    let mut events = Vec::new();
    for index in 0..16_u64 {
        let start = 700 + index * 1_500;
        #[allow(clippy::cast_possible_truncation)]
        let pitch = 60 + (index % 7) as u8;
        events.push(on(start, pitch, 0.8));
        events.push(off(start + length, pitch));
    }
    events
}

// ─────────────────────────────────────────────────────────────────────────────
// CRD4 — an Off goes out at the pitch its On went out at
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn randomizer_lets_up_the_pitch_it_moved_a_note_to() {
    // ⛔ CRD4. Wavelyne Randomizer moved the On and passed the Off through at the pitch
    // that was PLAYED — so the moved note never stopped.
    let mut scatter = build("randomizer");
    set(scatter.as_mut(), "pitch", 12.0);
    set(scatter.as_mut(), "timing", 0.0);
    let out = render_with(scatter.as_mut(), &short_notes(400), 48_000, 480, |start| {
        Context {
            seed: 7,
            ..at(start / PER_TICK)
        }
    });
    assert!(
        ons(&out).len() > 8,
        "scatter played almost nothing: {out:?}"
    );
    assert_eq!(
        left_sounding(&out),
        Vec::<u8>::new(),
        "scatter left notes sounding"
    );
}

#[test]
fn phrase_mutate_lets_up_the_pitch_it_inverted_a_note_to() {
    // ⛔ CRD4. Invert reflected the On about the phrase's lowest note and
    // carried the Off untouched.
    let mut turn = build("phrase_mutate");
    set(turn.as_mut(), "invert", 1.0);
    set(turn.as_mut(), "strength", 100.0);
    set(turn.as_mut(), "swap", 0.0);
    set(turn.as_mut(), "displace", 0.0);
    set(turn.as_mut(), "thin", 0.0);
    let events = [
        on(0, 60, 0.8),
        on(100, 67, 0.8),
        off(3_000, 60),
        off(3_100, 67),
    ];
    let out = render(turn.as_mut(), &events, 9_600, 480);
    assert!(
        ons(&out).iter().any(|(_, note, _)| *note == 53),
        "67 was not inverted about 60: {out:?}"
    );
    assert_eq!(
        left_sounding(&out),
        Vec::<u8>::new(),
        "turn left notes sounding"
    );
}

#[test]
fn phrase_mutate_inverts_at_every_fold_count() {
    // ⛔ An inversion applied once per fold undid itself at every even count:
    // `Invert` did nothing at two, four or six folds.
    for folds in 0..6_u8 {
        let mut turn = build("phrase_mutate");
        set(turn.as_mut(), "folds", f64::from(folds));
        set(turn.as_mut(), "invert", 1.0);
        set(turn.as_mut(), "strength", 100.0);
        set(turn.as_mut(), "swap", 0.0);
        set(turn.as_mut(), "displace", 0.0);
        set(turn.as_mut(), "thin", 0.0);
        let out = render(turn.as_mut(), &[on(0, 60, 0.8), on(10, 67, 0.8)], 480, 480);
        let pitches: Vec<u8> = ons(&out).iter().map(|(_, note, _)| *note).collect();
        assert!(
            pitches.contains(&53) && !pitches.contains(&67),
            "{} folds left the phrase uninverted: {pitches:?}",
            u32::from(folds) + 1
        );
    }
}

#[test]
fn phrase_mutate_never_swaps_an_off_ahead_of_its_on() {
    // ⛔ Swap exchanged the frames of ANY two neighbours, Offs included — so a
    // note's Off could take the frame before its own On.
    let mut turn = build("phrase_mutate");
    set(turn.as_mut(), "swap", 100.0);
    set(turn.as_mut(), "strength", 100.0);
    set(turn.as_mut(), "displace", 0.0);
    set(turn.as_mut(), "thin", 0.0);
    let events = [
        on(0, 60, 0.8),
        off(100, 60),
        on(200, 62, 0.8),
        off(300, 62),
        on(400, 64, 0.8),
        off(470, 64),
    ];
    let out = render(turn.as_mut(), &events, 960, 480);
    assert_eq!(
        left_sounding(&out),
        Vec::<u8>::new(),
        "swap stranded a note: {out:?}"
    );
}

#[test]
fn a_corrector_lets_up_what_it_sounded_after_its_controls_move() {
    // ⛔ CRD4. Wavelyne Scale recomputed the Off from the controls as they are NOW; a
    // control moved while the note was down sent the Off somewhere else.
    let mut scale = build("scale");
    set(scale.as_mut(), "tie_break", 0.0);
    let first = render(scale.as_mut(), &[on(10, 61, 0.8)], 480, 480);
    set(scale.as_mut(), "tie_break", 1.0);
    let second = render(scale.as_mut(), &[off(10, 61)], 480, 480);
    let out: Vec<Event> = first.into_iter().chain(second).collect();
    assert_eq!(left_sounding(&out), Vec::<u8>::new(), "hone left {out:?}");
}

#[test]
fn a_chord_builder_lets_up_what_it_sounded_after_its_controls_move() {
    // ⛔ CRD4, Wavelyne Chord Builder's half: a C major triad, then the scale is changed to
    // minor while the key is down — the Off went out for C E♭ G.
    let mut stack = build("chord_builder");
    set(stack.as_mut(), "scale", 0.0);
    set(stack.as_mut(), "degrees", 2.0);
    let first = render(stack.as_mut(), &[on(10, 60, 0.8)], 480, 480);
    set(stack.as_mut(), "scale", 1.0);
    let second = render(stack.as_mut(), &[off(10, 60)], 480, 480);
    let out: Vec<Event> = first.into_iter().chain(second).collect();
    assert_eq!(left_sounding(&out), Vec::<u8>::new(), "stack left {out:?}");
}

#[test]
fn range_avoid_lets_up_an_exempt_note_at_its_own_pitch() {
    // ⛔ CRD17's stale `decided`. A note Wavelyne Range Avoid moved once kept that decision
    // in its table; the same pitch played later as an EXEMPT note went out
    // unmoved, and its Off looked the old decision up and went out an octave
    // away.
    let crowded = [PitchSet::new(), {
        let mut set = PitchSet::new();
        set.insert(60);
        set
    }];
    let mut device = build("range_avoid");
    set(device.as_mut(), "watch1", 1.0);
    set(device.as_mut(), "margin", 1.0);
    set(device.as_mut(), "action", 0.0);
    set(device.as_mut(), "protected", 0.0);
    let context = |start: u64| Context {
        sounding: &crowded,
        ..at(start / PER_TICK)
    };
    let alone = render_with(
        device.as_mut(),
        &[on(0, 60, 0.8), off(100, 60)],
        480,
        480,
        context,
    );
    assert!(
        ons(&alone).iter().any(|(_, note, _)| *note == 72),
        "the crowded 60 was not moved at all, so there is nothing to test: {alone:?}"
    );
    let chord = [on(0, 55, 0.8), on(0, 60, 0.8), off(100, 55), off(100, 60)];
    let under = render_with(device.as_mut(), &chord, 480, 480, context);
    let out: Vec<Event> = alone.into_iter().chain(under).collect();
    assert_eq!(left_sounding(&out), Vec::<u8>::new(), "yield left {out:?}");
}

#[test]
fn range_avoid_per_bar_reads_the_meter_it_is_in() {
    // ⛔ CRD17. `Per Bar` assumed four beats to the bar; in 3/4 bar one starts
    // at 2 880 ticks and the device thought it was still in bar zero.
    let crowded = [PitchSet::new(), {
        let mut set = PitchSet::new();
        set.insert(60);
        set
    }];
    let empty = [PitchSet::new(), PitchSet::new()];
    let mut device = build("range_avoid");
    set(device.as_mut(), "watch1", 1.0);
    set(device.as_mut(), "margin", 1.0);
    set(device.as_mut(), "update", 1.0);
    // ⚠ Hysteresis off, so the second block is decided by the bar and not by
    // a decision still being held from the first.
    set(device.as_mut(), "hysteresis", 0.0);
    let three = |ticks: u64, sounding: &'static [PitchSet]| Context {
        time_sig: (3, 4),
        sounding,
        ..at(ticks)
    };
    // ⚠ Leaked so the closure can hand out a `'static` borrow; a test binary.
    let crowded: &'static [PitchSet] = Box::leak(Box::new(crowded));
    let empty: &'static [PitchSet] = Box::leak(Box::new(empty));
    let moved = render_with(device.as_mut(), &[on(0, 60, 0.8)], 480, 480, |_| {
        three(0, crowded)
    });
    assert!(
        ons(&moved).iter().any(|(_, note, _)| *note != 60),
        "nothing was moved to begin with: {moved:?}"
    );
    let next_bar = render_with(device.as_mut(), &[on(0, 60, 0.8)], 480, 480, |_| {
        three(2_880, empty)
    });
    assert_eq!(
        ons(&next_bar)
            .iter()
            .map(|(_, note, _)| *note)
            .collect::<Vec<_>>(),
        vec![60],
        "bar one of a 3/4 song was read as bar zero"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// An On never lands after its own Off
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_moved_on_never_lands_after_its_own_off() {
    // ⛔ Wavelyne Randomizer, Wavelyne Humanizer, Wavelyne Phrase Mutate and Wavelyne Strummer move note-ons in time and passed the
    // Offs through where they were — so a short note moved late had its Off
    // BEFORE its On, and the instrument held it for ever.
    let cases: [(&str, &[(&str, f64)]); 4] = [
        (
            "randomizer",
            &[("timing", 20.0), ("pitch", 0.0), ("thin", 0.0)],
        ),
        (
            "humanizer",
            &[
                ("timing_mean", 20.0),
                ("timing_sigma", 0.0),
                ("skew", 0.0),
                ("amount", 100.0),
            ],
        ),
        (
            "phrase_mutate",
            &[
                ("displace", 20.0),
                ("swap", 0.0),
                ("thin", 0.0),
                ("strength", 100.0),
            ],
        ),
        ("strummer", &[("spread", 30.0), ("grace", 0.0)]),
    ];
    for (type_id, settings) in cases {
        let mut device = build(type_id);
        for (id, value) in settings {
            set(device.as_mut(), id, *value);
        }
        let mut events = short_notes(60);
        // ⚠ Wavelyne Strummer strums a chord, so it gets one: three notes on one frame,
        // each let up sixty frames later.
        events.extend([
            on(30_000, 48, 0.8),
            on(30_000, 52, 0.8),
            on(30_000, 55, 0.8),
        ]);
        events.extend([off(30_060, 48), off(30_060, 52), off(30_060, 55)]);
        let out = render_with(device.as_mut(), &events, 48_000, 4_096, |start| Context {
            seed: 3,
            ..at(start / PER_TICK)
        });
        assert!(!ons(&out).is_empty(), "{type_id} played nothing");
        assert_eq!(
            left_sounding(&out),
            Vec::<u8>::new(),
            "{type_id} moved a note-on past its own note-off"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// A generated Off never cuts what the player is holding
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn a_generated_off_never_cuts_a_note_the_player_holds() {
    // ⛔ CRD17. Wavelyne Note Echo's repeat at the played pitch, Wavelyne Arpeggiator's pattern under a
    // latched chord and Wavelyne Fill Builder's fill all sound pitches the player is
    // holding — and their own Offs released the player's note with them.
    let held = [on(0, 60, 0.8), off(40_000, 60)];

    let mut trail = build("note_echo");
    set(trail.as_mut(), "interval", 0.0);
    set(trail.as_mut(), "repeats", 1.0);
    set(trail.as_mut(), "time", 6.0);
    set(trail.as_mut(), "length", 100.0);
    set(trail.as_mut(), "feedback", 90.0);
    let out = render(trail.as_mut(), &held, 48_000, 480);
    assert!(ons(&out).len() > 1, "trail repeated nothing: {out:?}");
    assert_eq!(
        offs_of(&out, 60),
        vec![40_000],
        "Wavelyne Note Echo's repeat let the held 60 up early"
    );

    let mut runner = build("arpeggiator");
    set(runner.as_mut(), "latch", 1.0);
    set(runner.as_mut(), "rate", 6.0);
    set(runner.as_mut(), "gate", 50.0);
    let out = render(runner.as_mut(), &held, 48_000, 480);
    assert!(
        ons(&out).len() > 2,
        "the latched pattern played nothing: {out:?}"
    );
    assert_eq!(
        offs_of(&out, 60),
        vec![40_000],
        "Wavelyne Arpeggiator's pattern let the latched 60 up early"
    );
}

#[test]
fn fill_builder_never_cuts_what_is_held_and_never_strands_its_fill() {
    // ⛔ CRD4 and CRD17. The fill's countdown ran only while a section was in
    // range and a chord was held, so a fill note started just before either
    // stopped kept a stale countdown that fired later — into a note the
    // player had struck again.
    let mut approach = build("fill_builder");
    set(approach.as_mut(), "density_start", 100.0);
    set(approach.as_mut(), "density_end", 100.0);
    set(approach.as_mut(), "subdivision", 6.0);
    let events = [
        on(0, 60, 0.8),
        off(7_000, 60),
        on(12_000, 60, 0.8),
        off(60_000, 60),
    ];
    // ⚠ A section half a beat ahead for the first 6 100 frames, nothing in
    // range until frame 30 000, then another half a beat ahead again.
    let context = |start: u64| {
        let ticks = start / PER_TICK;
        let next = if start < 6_100 {
            Some(480_u64.saturating_sub(ticks).max(1))
        } else if (30_000..42_000).contains(&start) {
            Some(((42_000 / PER_TICK) - ticks).max(1))
        } else {
            None
        };
        Context {
            lookahead: Lookahead {
                next_section_ticks: next,
                ..Lookahead::default()
            },
            ..at(ticks)
        }
    };
    let out = render_with(approach.as_mut(), &events, 72_000, 480, context);
    assert!(ons(&out).len() > 2, "no fill was played: {out:?}");
    let cut: Vec<u64> = offs_of(&out, 60)
        .into_iter()
        .filter(|frame| (12_000..60_000).contains(frame))
        .collect();
    assert!(cut.is_empty(), "the fill let the held 60 up at {cut:?}");
    assert_eq!(
        left_sounding(&out),
        Vec::<u8>::new(),
        "approach left {out:?}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Note Length
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn hold_lets_up_a_seventeenth_note() {
    // ⛔ Wavelyne Note Length tracked sixteen notes; a seventeenth sounded, and its Off was
    // swallowed like every other — so it never stopped.
    let mut hold = build("note_length");
    set(hold.as_mut(), "mode", 0.0);
    set(hold.as_mut(), "length", 500.0);
    let mut events = Vec::new();
    for note in 40..57_u8 {
        events.push(on(0, note, 0.8));
        events.push(off(100, note));
    }
    let out = render(hold.as_mut(), &events, 48_000, 480);
    assert_eq!(ons(&out).len(), 17);
    assert_eq!(
        left_sounding(&out),
        Vec::<u8>::new(),
        "hold left notes sounding"
    );
}

#[test]
fn hold_scale_is_the_played_length_times_the_scale() {
    // ⛔ CRD17's Wavelyne Note Length Scale. The scaled length ran from the Off rather than
    // the On — so 100 % doubled every note — and a note longer than the
    // Beats length was cut at it whatever Scale said.
    for (played, scale, wanted) in [
        (2_000_u64, 100.0, 2_000_u64),
        (30_000, 100.0, 30_000),
        (4_000, 200.0, 8_000),
    ] {
        let mut hold = build("note_length");
        set(hold.as_mut(), "mode", 2.0);
        set(hold.as_mut(), "scale", scale);
        let out = render(
            hold.as_mut(),
            &[on(0, 60, 0.8), off(played, 60)],
            96_000,
            480,
        );
        let offs = offs_of(&out, 60);
        assert_eq!(offs.len(), 1, "{offs:?}");
        assert!(
            offs[0].abs_diff(wanted) <= 1,
            "a {played}-frame note at {scale} % came out {} frames long, not {wanted}",
            offs[0]
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Arpeggiator
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn runner_velocity_follows_the_held_note_in_every_octave() {
    // ⛔ The velocity was looked up by the LIFTED pitch, which is not held —
    // so every note above the first octave took the lowest note's velocity.
    let mut runner = build("arpeggiator");
    set(runner.as_mut(), "octaves", 1.0);
    set(runner.as_mut(), "rate", 6.0);
    set(runner.as_mut(), "gate", 50.0);
    let events = [on(0, 60, 0.25), on(0, 64, 0.75)];
    let out = render(runner.as_mut(), &events, 48_000, 480);
    let played = ons(&out);
    let of = |pitch: u8| {
        played
            .iter()
            .find(|(_, note, _)| *note == pitch)
            .map(|(_, _, velocity)| *velocity)
    };
    assert_eq!(
        of(72),
        Some(0.25),
        "the lifted 60 was struck at {:?}",
        of(72)
    );
    assert_eq!(
        of(76),
        Some(0.75),
        "the lifted 64 was struck at {:?}",
        of(76)
    );
}

#[test]
fn runner_swing_follows_the_grid_not_the_lane() {
    // ⛔ CRD17. Swing read the parity of the LANE's step, so with an odd step
    // count two long steps ran back to back and the swing slid off the beat.
    let mut runner = build("arpeggiator");
    set(runner.as_mut(), "rate", 6.0);
    set(runner.as_mut(), "steps", 2.0);
    set(runner.as_mut(), "swing", 50.0);
    set(runner.as_mut(), "gate", 10.0);
    let out = render(runner.as_mut(), &[on(0, 60, 0.8)], 48_000, 480);
    let starts: Vec<u64> = ons(&out).iter().map(|(frame, _, _)| *frame).collect();
    assert!(starts.len() >= 7, "{starts:?}");
    for (index, pair) in starts.windows(2).enumerate().take(6) {
        let wanted = if (starts[0] / 6_000 + index as u64).is_multiple_of(2) {
            9_000
        } else {
            3_000
        };
        assert_eq!(pair[1] - pair[0], wanted, "the swung steps went {starts:?}");
    }
}

#[test]
fn runner_gate_over_100_lets_notes_overlap() {
    // ⛔ CRD17. Every step let the previous note up, so a Gate past 100 % did
    // nothing at all.
    let mut runner = build("arpeggiator");
    set(runner.as_mut(), "rate", 6.0);
    set(runner.as_mut(), "gate", 200.0);
    let events = [on(0, 60, 0.8), on(0, 64, 0.8), on(0, 67, 0.8)];
    let out = render(runner.as_mut(), &events, 48_000, 480);
    let mut sounding = [false; 128];
    let mut most = 0;
    for (_, message) in &out {
        match *message {
            NoteMessage::On { note, .. } => sounding[usize::from(note)] = true,
            NoteMessage::Off { note, .. } => sounding[usize::from(note)] = false,
            _ => {}
        }
        most = most.max(sounding.iter().filter(|held| **held).count());
    }
    assert!(
        most >= 2,
        "a 200 % gate never overlapped two notes: {out:?}"
    );
}

#[test]
fn runner_steps_on_the_transports_grid() {
    // ⛔ CRD17: the step clock counted from wherever the device was built. A
    // quarter-note pattern started at beat 1.5 must strike at beat 2 — frame
    // 12 000 — not a whole step after the block began.
    let mut runner = build("arpeggiator");
    set(runner.as_mut(), "rate", 2.0);
    set(runner.as_mut(), "gate", 50.0);
    let out = render_with(runner.as_mut(), &[on(0, 60, 0.8)], 48_000, 480, |start| {
        at(1_440 + start / PER_TICK)
    });
    let first = ons(&out).first().map(|(frame, _, _)| *frame);
    assert_eq!(
        first,
        Some(12_000),
        "the first step struck at {first:?}: {out:?}"
    );
}

#[test]
fn an_all_off_is_passed_on_by_every_note_device() {
    // ⛔ CRD20. Wavelyne Arpeggiator (unlatched) and Wavelyne Auto Comp consumed the all-off, so a
    // device after them never heard that the transport had stopped.
    for spec in registry::ALL {
        if spec.status != Status::Built || spec.domain != Domain::Note {
            continue;
        }
        let mut device = build(spec.type_id);
        let events = [on(0, 60, 0.8), on(0, 64, 0.8), (1_000, NoteMessage::AllOff)];
        let out = render(device.as_mut(), &events, 4_800, 480);
        assert!(
            out.iter()
                .any(|(_, message)| matches!(message, NoteMessage::AllOff)),
            "{} swallowed the all-off: {out:?}",
            spec.type_id
        );
    }
}

#[test]
fn a_pedal_change_is_passed_on_by_every_note_device() {
    // ⛔ `NoteMessage::ChangePedal` (2026-10-25): a piano that rings a released
    // note out is damped by it, so a note device that swallowed it would leave
    // the piano after it ringing through a lifted pedal and past the end of a
    // render.
    for spec in registry::ALL {
        if spec.status != Status::Built || spec.domain != Domain::Note {
            continue;
        }
        let mut device = build(spec.type_id);
        let events = [
            on(0, 60, 0.8),
            (500, NoteMessage::off(60)),
            (1_000, NoteMessage::ChangePedal),
        ];
        let out = render(device.as_mut(), &events, 4_800, 480);
        assert!(
            out.iter()
                .any(|(_, message)| matches!(message, NoteMessage::ChangePedal)),
            "{} swallowed the pedal change: {out:?}",
            spec.type_id
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Humanizer, Wavelyne Chord Builder, Wavelyne Voice Leading, Wavelyne Auto Comp, Wavelyne MPE Shaper, Wavelyne Groove Extract
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn hands_downbeat_is_the_bars_and_not_the_blocks() {
    // ⛔ The downbeat was "frame zero of the block", which at a 480-frame
    // period is fifty notes a second that happen to open a block.
    let mut hand = build("humanizer");
    set(hand.as_mut(), "timing_mean", 0.0);
    set(hand.as_mut(), "timing_sigma", 0.0);
    set(hand.as_mut(), "skew", 0.0);
    set(hand.as_mut(), "velocity_sigma", 0.0);
    set(hand.as_mut(), "downbeat", 32.0);
    set(hand.as_mut(), "amount", 100.0);
    // ⚠ One block from beat 1.5: frame 0 is an off-beat, frame 60 000 is beat
    // 4.0 — the downbeat of bar two.
    let events = [on(0, 60, 0.5), on(60_000, 62, 0.5)];
    let out = render_with(hand.as_mut(), &events, 72_000, 72_000, |start| {
        at(1_440 + start / PER_TICK)
    });
    let played = ons(&out);
    assert_eq!(played.len(), 2);
    assert!(
        (played[0].2 - 0.5).abs() < 1e-6,
        "the off-beat that opened the block was accented to {}",
        played[0].2
    );
    assert!(
        played[1].2 > 0.7,
        "the downbeat of bar two was not accented: {}",
        played[1].2
    );
}

#[test]
fn stack_reaches_the_thirteenth_and_the_right_octave() {
    // ⛔ CRD20. Seven voices were asked for at "13th" and six were built; and
    // a note above the scale's last degree was stacked from the root an
    // octave BELOW it.
    let mut stack = build("chord_builder");
    set(stack.as_mut(), "degrees", 6.0);
    let out = render(stack.as_mut(), &[on(0, 60, 0.8)], 480, 480);
    assert_eq!(
        ons(&out).len(),
        7,
        "a 13th chord had {} voices",
        ons(&out).len()
    );

    let mut pentatonic = build("chord_builder");
    set(pentatonic.as_mut(), "scale", 5.0);
    set(pentatonic.as_mut(), "degrees", 0.0);
    let out = render(pentatonic.as_mut(), &[on(0, 71, 0.8)], 480, 480);
    let pitches: Vec<u8> = ons(&out).iter().map(|(_, note, _)| *note).collect();
    assert_eq!(
        pitches,
        vec![72],
        "B in C major pentatonic stacked from {pitches:?}"
    );
}

#[test]
fn weave_doubles_the_chord_tone_it_is_asked_to() {
    // ⛔ CRD20. Doubling indexed the chord's pitch classes sorted from C, so
    // "Root" on a G major chord doubled D — the fifth.
    //
    // ⚠ Free rules and no motion or common-tone weight, so the only cost left
    // in the search is the Doubling preference itself — the voicing is then
    // exactly what that control asks for and nothing else.
    for (doubling, name, wanted) in [(0.0, "root", 7_u8), (1.0, "third", 11)] {
        let mut weave = build("voice_leading");
        set(weave.as_mut(), "voices", 4.0);
        set(weave.as_mut(), "rules", 2.0);
        set(weave.as_mut(), "motion", 0.0);
        set(weave.as_mut(), "common_tone", 0.0);
        set(weave.as_mut(), "doubling", doubling);
        let chord = [on(0, 55, 0.8), on(0, 59, 0.8), on(0, 62, 0.8)];
        let out = render(weave.as_mut(), &chord, 480, 480);
        let classes: Vec<u8> = ons(&out).iter().map(|(_, note, _)| note % 12).collect();
        assert_eq!(classes.len(), 4, "{out:?}");
        let count = |class: u8| classes.iter().filter(|played| **played == class).count();
        let most = [2_u8, 7, 11]
            .into_iter()
            .max_by_key(|class| count(*class))
            .unwrap_or(0);
        assert_eq!(
            most, wanted,
            "doubling the {name} of G major repeated class {most}: {classes:?}"
        );
    }
}

#[test]
fn auto_comp_velocity_comes_from_the_note_it_voices() {
    // ⛔ The velocity was read by VOICE index from a table kept in PITCH
    // order; after Open re-sorted the voicing, G was struck at E's velocity.
    let mut auto_comp = build("auto_comp");
    set(auto_comp.as_mut(), "shape", 0.0);
    set(auto_comp.as_mut(), "voices", 3.0);
    set(auto_comp.as_mut(), "density", 100.0);
    set(auto_comp.as_mut(), "humanise", 0.0);
    set(auto_comp.as_mut(), "accent", 0.0);
    let chord = [on(0, 60, 0.55), on(0, 64, 0.95), on(0, 67, 0.7)];
    let out = render(auto_comp.as_mut(), &chord, 24_000, 480);
    let played = ons(&out);
    assert!(!played.is_empty(), "revoice played nothing");
    for (_, note, velocity) in played {
        let wanted = match note % 12 {
            0 => 0.55,
            4 => 0.95,
            7 => 0.7,
            other => panic!("{note} (class {other}) is not in the chord"),
        };
        assert!(
            (velocity - wanted).abs() < 1e-6,
            "{note} was struck at {velocity}, and its chord tone at {wanted}"
        );
    }
}

#[test]
fn press_speaks_in_order_and_never_before_a_note_starts() {
    // ⛔ Wavelyne MPE Shaper emitted its note events, THEN its expression — never sorted —
    // and claimed a new note's channel at the top of the block, so it bent a
    // note hundreds of frames before the note began.
    let mut press = build("mpe_shaper");
    let _ = render(press.as_mut(), &[on(0, 60, 0.8)], 480, 480);
    let out = render_with(press.as_mut(), &[on(300, 64, 0.8)], 480, 480, |_| at(0));
    assert!(
        out.windows(2).all(|pair| pair[0].0 <= pair[1].0),
        "press emitted out of order: {out:?}"
    );
    let early: Vec<&Event> = out
        .iter()
        .filter(|(frame, message)| {
            *frame < 300
                && matches!(
                    message,
                    NoteMessage::Pressure { note: 64, .. }
                        | NoteMessage::Timbre { note: 64, .. }
                        | NoteMessage::Bend { note: 64, .. }
                )
        })
        .collect();
    assert!(
        early.is_empty(),
        "64 was shaped before it started: {early:?}"
    );
}

#[test]
fn groove_extract_keeps_what_it_could_not_emit() {
    // ⛔ CRD20. A full output stream stopped the drain — and the queue was
    // then truncated to what had been kept so far, so every note after the
    // first refusal was lost.
    let mut groove_extract = build("groove_extract");
    set(groove_extract.as_mut(), "max_shift", 0.0);
    let input: Vec<TimedNote> = (0..8_u8)
        .map(|index| TimedNote {
            frame: u32::from(index) * 10,
            message: NoteMessage::on(60 + index, 0.8),
        })
        .collect();
    let mut cramped = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        4
    ];
    let mut stream = NoteStream::new(&input, &mut cramped, 480, at(0));
    groove_extract.process_notes(&mut stream);
    let first = stream.written().len();
    let rest = render_with(groove_extract.as_mut(), &[], 480, 480, |_| at(20));
    assert_eq!(
        first + ons(&rest).len(),
        8,
        "{first} came out and then {} — the rest were dropped",
        ons(&rest).len()
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// SD17 — nothing depends on how the host splits the stream
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **A phrase with something for every device to do**: a chord that spans
/// many blocks, single notes landing mid-block, and a release on a block
/// boundary at one size and not at another.
fn phrase() -> Vec<Event> {
    let mut events = vec![
        on(0, 60, 0.8),
        on(0, 64, 0.7),
        on(0, 67, 0.6),
        off(30_000, 60),
        off(30_000, 64),
        off(30_000, 67),
        on(31_000, 62, 0.9),
        on(31_000, 65, 0.5),
        on(31_000, 69, 0.7),
        off(70_000, 62),
        off(70_000, 65),
        off(70_000, 69),
    ];
    for index in 0..12_u64 {
        #[allow(clippy::cast_possible_truncation)]
        let pitch = 72 + (index % 5) as u8;
        events.push(on(2_000 + index * 5_000, pitch, 0.6));
        events.push(off(2_000 + index * 5_000 + 3_000, pitch));
    }
    // ⚠ **Pairs 300 frames apart**: one block at 441, 480 and 512 frames and
    // two at one frame. A device that restarts anything per block — a random
    // stream, a clock — draws differently for the second note of each pair
    // depending on the host, which is exactly what this is here to catch.
    for index in 0..8_u64 {
        let start = 72_500 + index * 2_000;
        #[allow(clippy::cast_possible_truncation)]
        let low = 48 + index as u8;
        events.push(on(start, low, 0.5));
        events.push(off(start + 200, low));
        events.push(on(start + 300, low + 2, 0.7));
        events.push(off(start + 450, low + 2));
    }
    events
}

#[test]
fn runners_random_order_is_random_at_the_host_period() {
    // ⛔ SD17. The stream was rebuilt at the top of every block, and a
    // sixteenth is longer than a 480-frame block — so every step drew the
    // FIRST number of the stream, and "Random" played one pitch for ever.
    let mut runner = build("arpeggiator");
    set(runner.as_mut(), "mode", 4.0);
    set(runner.as_mut(), "rate", 6.0);
    set(runner.as_mut(), "gate", 50.0);
    let chord = [
        on(0, 60, 0.8),
        on(0, 64, 0.8),
        on(0, 67, 0.8),
        on(0, 71, 0.8),
    ];
    let out = render_with(runner.as_mut(), &chord, 4 * PER_BEAT, 480, |start| {
        Context {
            seed: 11,
            ..at(start / PER_TICK)
        }
    });
    let mut pitches: Vec<u8> = ons(&out).iter().map(|(_, note, _)| *note).collect();
    assert!(pitches.len() >= 12, "{out:?}");
    pitches.sort_unstable();
    pitches.dedup();
    assert!(
        pitches.len() >= 3,
        "sixteen random steps over a four-note chord played only {pitches:?}"
    );
}

#[test]
fn no_note_device_depends_on_how_the_host_splits_the_stream() {
    // ⛔⛔ SD17. Seven note devices rebuilt their random stream at the top of
    // every block — so every block drew the SAME numbers, a 480-frame period
    // and a 512-frame one played different parts, and at one frame per block
    // every note drew the first number of the stream. The step devices counted
    // their own frames from wherever they were built.
    let settings: [(&str, &[(&str, f64)]); 16] = [
        ("velocity", &[("jitter", 30.0)]),
        (
            "randomizer",
            &[
                ("pitch", 7.0),
                ("velocity", 20.0),
                ("thin", 20.0),
                ("timing", 0.0),
            ],
        ),
        (
            "humanizer",
            &[
                ("timing_mean", 0.0),
                ("timing_sigma", 0.0),
                ("velocity_sigma", 10.0),
            ],
        ),
        (
            "phrase_mutate",
            &[
                ("thin", 30.0),
                ("invert", 1.0),
                ("displace", 0.0),
                ("swap", 0.0),
                ("strength", 100.0),
            ],
        ),
        (
            "arpeggiator",
            &[
                ("mode", 4.0),
                ("rate", 6.0),
                ("gate", 150.0),
                ("swing", 20.0),
                ("octaves", 1.0),
            ],
        ),
        (
            "auto_comp",
            &[("humanise", 30.0), ("density", 70.0), ("swing", 20.0)],
        ),
        ("note_echo", &[("repeats", 2.0), ("interval", 7.0)]),
        ("note_length", &[("mode", 0.0), ("length", 300.0)]),
        ("scale", &[]),
        ("chord_builder", &[("degrees", 3.0)]),
        ("voice_leading", &[]),
        ("groove_extract", &[("max_shift", 20.0)]),
        ("range_avoid", &[]),
        ("mpe_shaper", &[]),
        ("strummer", &[("spread", 0.0), ("grace", 0.0)]),
        (
            "fill_builder",
            &[("density_start", 50.0), ("density_end", 100.0)],
        ),
    ];
    let events = phrase();
    let total = 96_000;
    // ⚠ A section at beat three for Wavelyne Fill Builder, which reads nothing else.
    let context = |start: u64| {
        let ticks = start / PER_TICK;
        Context {
            seed: 0x5eed,
            lookahead: Lookahead {
                next_section_ticks: 2_880_u64.checked_sub(ticks).filter(|left| *left > 0),
                ..Lookahead::default()
            },
            ..at(ticks)
        }
    };
    let mut failures = Vec::new();
    for (type_id, controls) in settings {
        let fresh = || {
            let mut device = build(type_id);
            for (id, value) in controls {
                set(device.as_mut(), id, *value);
            }
            device
        };
        let reference = render_with(fresh().as_mut(), &events, total, 1, context);
        assert!(
            !ons(&reference).is_empty(),
            "{type_id} played nothing, so there is nothing to compare"
        );
        for block in HOST_BLOCKS {
            let out = render_with(fresh().as_mut(), &events, total, block, context);
            if out != reference {
                let first = out
                    .iter()
                    .zip(&reference)
                    .position(|(a, b)| a != b)
                    .unwrap_or(out.len().min(reference.len()));
                failures.push(format!(
                    "{type_id} at {block}-frame blocks: first difference at event {first}: {:?} against {:?}",
                    out.get(first),
                    reference.get(first)
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn every_note_device_lets_everything_up_at_every_block_size() {
    // ⛔ The long form of the gate suite's stuck-note gate: no all-off at the
    // end to hide behind, the phrase simply finishes and the device is given
    // time to let go.
    let events = phrase();
    for spec in registry::ALL {
        if spec.status != Status::Built || spec.domain != Domain::Note {
            continue;
        }
        for block in HOST_BLOCKS {
            let mut device = build(spec.type_id);
            let out = render(device.as_mut(), &events, 192_000, block);
            assert_eq!(
                left_sounding(&out),
                Vec::<u8>::new(),
                "{} at {block}-frame blocks left notes sounding",
                spec.type_id
            );
        }
    }
}
