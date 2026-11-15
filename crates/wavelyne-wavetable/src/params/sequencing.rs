//! ⛔ **The arpeggiator's, the clip sequencer's and the effects rack's controls** —
//! [`super::BlockId::Sequencing`] (TASK-670) and [`super::BlockId::Effects`] (TASK-671's
//! builder).
//!
//! ▶ What a producer turns and automates is here; the patterns and the clips themselves are data,
//! in the state blob's `ARPS` and `CLIP` sections ([`crate::state::Arpeggios`],
//! [`crate::state::Clips`]). The note stage that plays them is [`crate::note_stage::NoteSequencer`].
//!
//! ⚠ Every control here is read once a block by the note stage, which is not a voice: the
//! matrix cannot reach them, so none is a modulation destination (automation and the face move
//! them). ⚠ A hosted device's own controls are that device's (its `DeviceSpec`), carried in the
//! rack's section — never copied into [`EFFECTS_PARAMS`].

use super::{BlockId, ParamDef, Taper, Unit};

/// ⛔ **The arpeggiator's orders.** Our own plain names. ⚠ Order is
/// [`crate::note_stage::arp::Mode`]'s.
pub const ARP_MODES: &[&str] = &[
    "Up",
    "Down",
    "Up and Down",
    "Down and Up",
    "Up and Down, Ends Twice",
    "Down and Up, Ends Twice",
    "As Played",
    "Reverse Played",
    "Random",
    "Random Walk",
    "Chord",
    "Converge",
    "Diverge",
    "Pedal Low",
    "Pedal High",
    "Steps",
];

/// ⛔ **The note divisions a step lasts** — straight, dotted and triplet. ⚠ Each one's length in
/// beats is [`DIVISION_BEATS`], at the same index.
pub const DIVISIONS: &[&str] = &[
    "1/1",
    "1/2",
    "1/2 Dotted",
    "1/2 Triplet",
    "1/4",
    "1/4 Dotted",
    "1/4 Triplet",
    "1/8",
    "1/8 Dotted",
    "1/8 Triplet",
    "1/16",
    "1/16 Dotted",
    "1/16 Triplet",
    "1/32",
    "1/32 Dotted",
    "1/32 Triplet",
    "1/64",
];

/// Each [`DIVISIONS`] entry's length, in beats (a quarter note is one).
pub const DIVISION_BEATS: [f64; 17] = [
    4.0,
    2.0,
    3.0,
    4.0 / 3.0,
    1.0,
    1.5,
    2.0 / 3.0,
    0.5,
    0.75,
    1.0 / 3.0,
    0.25,
    0.375,
    1.0 / 6.0,
    0.125,
    0.1875,
    1.0 / 12.0,
    0.0625,
];

/// The order the octave passes go in. ⚠ Order is [`crate::note_stage::arp::OctaveOrder`]'s.
pub const OCTAVE_ORDERS: &[&str] = &["Up", "Down", "Up and Down", "Down and Up"];

/// Where a step's velocity comes from. ⚠ Order is [`crate::note_stage::arp::VelocityMode`]'s.
pub const VELOCITY_MODES: &[&str] = &[
    "As Played",
    "Fixed",
    "Steps",
    "Played and Steps",
    "Toward Target",
];

/// When the pattern starts again from its first step.
pub const RESTARTS: &[&str] = &["Never", "New Chord", "Every Key", "Every Bar"];

/// How fast a clip plays against the song. ⚠ Each one's factor is [`CLIP_RATE_FACTORS`].
pub const CLIP_RATES: &[&str] = &["1/4x", "1/2x", "2/3x", "1x", "3/2x", "2x", "4x"];

/// Each [`CLIP_RATES`] entry's speed.
pub const CLIP_RATE_FACTORS: [f64; 7] = [0.25, 0.5, 2.0 / 3.0, 1.0, 1.5, 2.0, 4.0];

/// One clip playing at a time, or one per held key.
pub const CLIP_POLYPHONIES: &[&str] = &["Mono", "Poly"];

/// How a clip is read. ⚠ Order is [`crate::note_stage::clips::Playback`]'s.
pub const CLIP_PLAYBACKS: &[&str] = &["As Written", "Random Slice", "Random End"];

/// Where a clip's start waits for. ⚠ Each one's grid in beats is [`CLIP_LAUNCH_BEATS`] (zero:
/// at once).
pub const CLIP_LAUNCHES: &[&str] = &["Off", "1/16", "1/8", "1/4", "1/2", "1 Bar"];

/// Each [`CLIP_LAUNCHES`] entry's grid, in beats.
pub const CLIP_LAUNCH_BEATS: [f64; 6] = [0.0, 0.25, 0.5, 1.0, 2.0, 4.0];

/// ⛔ **Which octave's twelve keys pick the pattern and the clip** (C4 is note 60, so C-1 is
/// note 0). "Off" plays every key.
pub const KEY_SWITCH_OCTAVES: &[&str] = &[
    "Off", "C-1", "C0", "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9",
];

/// How many arpeggio patterns and clips a bank holds.
pub const BANK: usize = 12;

/// The arpeggiator on.
pub const ARP: usize = 0;
/// Which of the bank's twelve patterns.
pub const ARP_PATTERN: usize = 1;
/// The order the held notes are played in.
pub const ARP_MODE: usize = 2;
/// How long a step is.
pub const ARP_RATE: usize = 3;
/// How many passes the pattern climbs through.
pub const ARP_OCTAVES: usize = 4;
/// The order of those passes.
pub const ARP_OCTAVE_ORDER: usize = 5;
/// How far each pass moves, in semitones (an octave by default).
pub const ARP_INTERVAL: usize = 6;
/// How much of a step a note sounds, in percent.
pub const ARP_GATE: usize = 7;
/// Where a step's velocity comes from.
pub const ARP_VELOCITY_MODE: usize = 8;
/// The fixed velocity, or the target the velocity moves toward, in percent.
pub const ARP_VELOCITY: usize = 9;
/// How much of the way to the target each step moves, in percent.
pub const ARP_VELOCITY_GLIDE: usize = 10;
/// How likely a step is to sound, in percent.
pub const ARP_CHANCE: usize = 11;
/// How many times each note sounds before the next.
pub const ARP_REPEATS: usize = 12;
/// How many notes into its order the pattern starts.
pub const ARP_OFFSET: usize = 13;
/// Every arpeggiated note moved, in semitones.
pub const ARP_TRANSPOSE: usize = 14;
/// When the pattern starts again.
pub const ARP_RESTART: usize = 15;
/// Whether the notes keep playing after the keys are let go.
pub const ARP_LATCH: usize = 16;
/// The lowest key the arpeggiator takes; the keys outside play as they are.
pub const ARP_KEY_LOW: usize = 17;
/// The highest key it takes.
pub const ARP_KEY_HIGH: usize = 18;
/// The softest key it takes (MIDI velocity).
pub const ARP_VELOCITY_LOW: usize = 19;
/// The hardest key it takes.
pub const ARP_VELOCITY_HIGH: usize = 20;
/// The clip sequencer on.
pub const CLIPS: usize = 21;
/// Which of the bank's twelve clips.
pub const CLIP_SLOT: usize = 22;
/// The key that plays a clip as written; every other key moves it by the distance.
pub const CLIP_ROOT: usize = 23;
/// The lowest key that starts the clip; the keys outside play as they are.
pub const CLIP_KEY_LOW: usize = 24;
/// The highest key that starts it.
pub const CLIP_KEY_HIGH: usize = 25;
/// Every clip note moved, in semitones.
pub const CLIP_TRANSPOSE: usize = 26;
/// How fast a clip plays.
pub const CLIP_RATE: usize = 27;
/// One clip at a time, or one per key.
pub const CLIP_POLYPHONY: usize = 28;
/// How a clip is read.
pub const CLIP_PLAYBACK: usize = 29;
/// Where a clip's start waits for.
pub const CLIP_LAUNCH: usize = 30;
/// Whether a new key starts the clip again from its start.
pub const CLIP_RETRIGGER: usize = 31;
/// How far the played velocity scales the clip's own, in percent.
pub const CLIP_VELOCITY: usize = 32;
/// Whether letting the key go stops the clip.
pub const CLIP_STOPS: usize = 33;
/// Where in the clip it starts, in percent of its length.
pub const CLIP_START: usize = 34;
/// Whether the clip loops.
pub const CLIP_LOOP: usize = 35;
/// Which octave's keys pick the pattern and the clip.
pub const KEY_SWITCH: usize = 36;
/// How many.
pub const FIELDS: usize = KEY_SWITCH + 1;

/// A MIDI note or velocity number, `min ..= max`.
const fn midi(id: &'static str, name: &'static str, min: f64, default: f64) -> ParamDef {
    ParamDef::new(id, name, Unit::None, min, 127.0, default, Taper::Stepped, 0)
}

/// A whole number of semitones, `-24 ..= 24`.
const fn semitones(id: &'static str, name: &'static str) -> ParamDef {
    ParamDef::new(
        id,
        name,
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Stepped,
        0,
    )
}

/// ⛔ The arpeggiator's and the clip sequencer's controls (TASK-670), in panel order.
pub const PARAMS: &[ParamDef] = &[
    ParamDef::switch("arp", "Arp", false),
    ParamDef::new(
        "arp_pattern",
        "Arp Pattern",
        Unit::Count,
        1.0,
        BANK as f64,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamDef::choice("arp_mode", "Arp Mode", ARP_MODES, 0.0),
    ParamDef::choice("arp_rate", "Arp Rate", DIVISIONS, 10.0),
    ParamDef::new(
        "arp_octaves",
        "Arp Octaves",
        Unit::Count,
        1.0,
        4.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamDef::choice("arp_octave_order", "Arp Octave Order", OCTAVE_ORDERS, 0.0),
    ParamDef::new(
        "arp_interval",
        "Arp Interval",
        Unit::Semitones,
        1.0,
        24.0,
        12.0,
        Taper::Stepped,
        0,
    ),
    ParamDef::percent("arp_gate", "Arp Gate", 1.0, 200.0, 50.0).fixed(),
    ParamDef::choice(
        "arp_velocity_mode",
        "Arp Velocity Mode",
        VELOCITY_MODES,
        0.0,
    ),
    ParamDef::percent("arp_velocity", "Arp Velocity", 0.0, 100.0, 100.0).fixed(),
    ParamDef::percent("arp_velocity_glide", "Arp Velocity Glide", 0.0, 100.0, 25.0).fixed(),
    ParamDef::percent("arp_chance", "Arp Chance", 0.0, 100.0, 100.0).fixed(),
    ParamDef::new(
        "arp_repeats",
        "Arp Repeats",
        Unit::Count,
        1.0,
        8.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamDef::new(
        "arp_offset",
        "Arp Offset",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    semitones("arp_transpose", "Arp Transpose"),
    ParamDef::choice("arp_restart", "Arp Restart", RESTARTS, 1.0),
    ParamDef::switch("arp_latch", "Arp Latch", false),
    midi("arp_key_low", "Arp Key Low", 0.0, 0.0),
    midi("arp_key_high", "Arp Key High", 0.0, 127.0),
    midi("arp_velocity_low", "Arp Velocity Low", 0.0, 0.0),
    midi("arp_velocity_high", "Arp Velocity High", 0.0, 127.0),
    ParamDef::switch("clips", "Clip Sequencer", false),
    ParamDef::new(
        "clip_slot",
        "Clip Slot",
        Unit::Count,
        1.0,
        BANK as f64,
        1.0,
        Taper::Stepped,
        0,
    ),
    midi("clip_root", "Clip Root", 0.0, 60.0),
    midi("clip_key_low", "Clip Key Low", 0.0, 0.0),
    midi("clip_key_high", "Clip Key High", 0.0, 127.0),
    semitones("clip_transpose", "Clip Transpose"),
    ParamDef::choice("clip_rate", "Clip Rate", CLIP_RATES, 3.0),
    ParamDef::choice("clip_polyphony", "Clip Polyphony", CLIP_POLYPHONIES, 0.0),
    ParamDef::choice("clip_playback", "Clip Playback", CLIP_PLAYBACKS, 0.0),
    ParamDef::choice("clip_launch", "Clip Launch", CLIP_LAUNCHES, 0.0),
    ParamDef::switch("clip_retrigger", "Clip Retrigger", true),
    ParamDef::percent("clip_velocity", "Clip Velocity Scaling", 0.0, 100.0, 0.0).fixed(),
    ParamDef::switch("clip_stops", "Clip Stops On Release", true),
    ParamDef::percent("clip_start", "Clip Start", 0.0, 100.0, 0.0).fixed(),
    ParamDef::switch("clip_loop", "Clip Loop", true),
    ParamDef::choice("key_switch", "Key Switch Octave", KEY_SWITCH_OCTAVES, 0.0),
];

/// ⛔ **Field `field`'s index in the whole table.**
#[must_use]
pub const fn index(field: usize) -> usize {
    super::base(BlockId::Sequencing) + field
}

/// The effects rack's own controls (TASK-671).
pub const EFFECTS_PARAMS: &[ParamDef] = &[];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let at = |field: usize| PARAMS[field].id;
        for (field, id) in [
            (ARP, "arp"),
            (ARP_PATTERN, "arp_pattern"),
            (ARP_MODE, "arp_mode"),
            (ARP_RATE, "arp_rate"),
            (ARP_OCTAVES, "arp_octaves"),
            (ARP_OCTAVE_ORDER, "arp_octave_order"),
            (ARP_INTERVAL, "arp_interval"),
            (ARP_GATE, "arp_gate"),
            (ARP_VELOCITY_MODE, "arp_velocity_mode"),
            (ARP_VELOCITY, "arp_velocity"),
            (ARP_VELOCITY_GLIDE, "arp_velocity_glide"),
            (ARP_CHANCE, "arp_chance"),
            (ARP_REPEATS, "arp_repeats"),
            (ARP_OFFSET, "arp_offset"),
            (ARP_TRANSPOSE, "arp_transpose"),
            (ARP_RESTART, "arp_restart"),
            (ARP_LATCH, "arp_latch"),
            (ARP_KEY_LOW, "arp_key_low"),
            (ARP_KEY_HIGH, "arp_key_high"),
            (ARP_VELOCITY_LOW, "arp_velocity_low"),
            (ARP_VELOCITY_HIGH, "arp_velocity_high"),
            (CLIPS, "clips"),
            (CLIP_SLOT, "clip_slot"),
            (CLIP_ROOT, "clip_root"),
            (CLIP_KEY_LOW, "clip_key_low"),
            (CLIP_KEY_HIGH, "clip_key_high"),
            (CLIP_TRANSPOSE, "clip_transpose"),
            (CLIP_RATE, "clip_rate"),
            (CLIP_POLYPHONY, "clip_polyphony"),
            (CLIP_PLAYBACK, "clip_playback"),
            (CLIP_LAUNCH, "clip_launch"),
            (CLIP_RETRIGGER, "clip_retrigger"),
            (CLIP_VELOCITY, "clip_velocity"),
            (CLIP_STOPS, "clip_stops"),
            (CLIP_START, "clip_start"),
            (CLIP_LOOP, "clip_loop"),
            (KEY_SWITCH, "key_switch"),
        ] {
            assert_eq!(at(field), id);
            assert_eq!(super::super::PARAMS[index(field)].id, id);
        }
        assert_eq!(PARAMS.len(), FIELDS);
        assert_eq!(DIVISIONS.len(), DIVISION_BEATS.len());
        assert_eq!(CLIP_RATES.len(), CLIP_RATE_FACTORS.len());
        assert_eq!(CLIP_LAUNCHES.len(), CLIP_LAUNCH_BEATS.len());
        // ⛔ The note stage is not a voice: nothing here is a matrix destination.
        assert!(PARAMS.iter().all(|param| !param.modulatable));
    }

    #[test]
    fn each_division_lasts_what_its_name_says() {
        for (name, beats) in DIVISIONS.iter().zip(DIVISION_BEATS) {
            let mut parts = name.split(' ');
            let fraction = parts.next().expect("a fraction");
            let (top, bottom) = fraction.split_once('/').expect("n/d");
            let straight = 4.0 * top.parse::<f64>().expect("n") / bottom.parse::<f64>().expect("d");
            let expected = match parts.next() {
                Some("Dotted") => straight * 1.5,
                Some("Triplet") => straight * 2.0 / 3.0,
                _ => straight,
            };
            assert!((beats - expected).abs() < 1e-12, "{name}");
        }
    }
}
