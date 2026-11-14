//! ⛔⛔ **`Wavelyne Tape Echo`'s styles** (TASK-642): its own machine, then thirty-one tone
//! models of kinds of echo device — the primary reference's count — then thirteen voicings the
//! other references' delay modes add (a quiet, a drifting and a squeezed tape; a bright and a
//! middle bucket brigade; a bright and a limited digital; a phaser on the echoes; a frequency
//! shifter in the loop; pitched, reversed, rich and ducked repeats), every name ours
//! (`registry::TAPE_ECHO_STYLES`, the same order).
//!
//! ▶ **A style is a whole tone model, not a filter preset**: the medium the repeats are
//! recorded on (the ONE tape engine, a bucket brigade, or a memory), the band it passes, a
//! colour, how it saturates and how hard, how it moves, whether it smears, and what a level
//! does to it. The style editor's controls then move each of these from where the style put
//! it. ⚠ Described by behaviour only — the kinds of device are named generically
//! (`builderNotes.echoBoyStyles` in the register).

use crate::devices::echo_kit::{SatKind, WobbleShape};

/// ⛔ **What the repeats are recorded on.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Medium {
    /// The Machine style: the Medium selector decides (tape or a bucket brigade).
    Machine,
    /// The ONE tape engine (`devices::amp::tape_machine`), set as this reel says.
    Tape(Reel),
    /// A bucket brigade of this many stages.
    Bucket(usize),
    /// A memory: nothing between the input and the line.
    Digital,
}

/// ⛔ **A reel on the tape engine**, in the engine's own terms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Reel {
    /// Inches per second.
    pub(super) speed_ips: f64,
    /// Which of the engine's oxides.
    pub(super) formulation: usize,
    /// Where the top starts coming off, in hertz.
    pub(super) hf_loss_hz: f64,
    /// How worn the head is, `0 ..= 1`.
    pub(super) wear: f64,
    /// The treble saturation, `0 ..= 1`.
    pub(super) saturation: f64,
    /// The circuits' headroom, in decibels — low is the valve electronics' grit.
    pub(super) headroom_db: f64,
    /// The pre-emphasis kept, `0 ..= 1` (a bright, hissy consumer tape).
    pub(super) pre_emphasis: f64,
}

/// ⛔ **One style's tone model.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Style {
    /// What the repeats are recorded on.
    pub(super) medium: Medium,
    /// The band the loop passes: a high-pass and a low-pass corner, in hertz (zero is out).
    pub(super) band: [f64; 2],
    /// A colour in the loop: a bell's hertz, Q and decibels (zero decibels is out).
    pub(super) colour: [f64; 3],
    /// How it saturates.
    pub(super) sat: SatKind,
    /// How much harder than the Saturation control, in decibels.
    pub(super) drive_db: f64,
    /// How much harder than the Output Saturation control, in decibels.
    pub(super) out_drive_db: f64,
    /// Its own output level, in decibels: how its level behaves.
    pub(super) level_db: f64,
    /// Its own movement: depth in milliseconds, rate in hertz, shape.
    pub(super) movement: (f64, f64, WobbleShape),
    /// How many voices read the line (two or three is a chorus or an ensemble).
    pub(super) voices: usize,
    /// Its own smear: amount (`0 ..= 1`), size (a scale on the lengths), inside the loop.
    pub(super) diffusion: (f64, f64, bool),
    /// A memory of its time: samples held (one is out) and bits (zero is out).
    pub(super) crush: (usize, f64),
    /// Dropouts a second, seeded (zero is out).
    pub(super) chop_hz: f64,
    /// A three-band compressor in the loop.
    pub(super) split: bool,
    /// Its noise against the Noise control, in decibels (minus infinity is none).
    pub(super) noise_db: f64,
    /// ⛔ A frequency shift in the loop, hertz (zero is out): every repeat moves again, through
    /// the ONE frequency shifter (`crate::freqshift`).
    pub(super) shift_hz: f64,
    /// ⛔ A pitch shift in the loop, cents (zero is out), through the ONE pitch shifter
    /// (`crate::shift`).
    pub(super) pitch_cents: f64,
    /// Reversed grains in the loop instead.
    pub(super) reverse: bool,
    /// How much of the shifted repeat against the plain one (one is all of it).
    pub(super) pitch_mix: f64,
    /// A phaser of this many all-pass stages on the way out (zero is out).
    pub(super) phaser: usize,
    /// Its own ducking, decibels, on top of the Duck control.
    pub(super) duck_db: f64,
    /// The band and the colour on the way out rather than in the loop: repeats never darken.
    pub(super) outside: bool,
}

/// The zero every style starts from: a clean memory.
const BASE: Style = Style {
    medium: Medium::Digital,
    band: [0.0, 0.0],
    colour: [1_000.0, 0.7, 0.0],
    sat: SatKind::Clean,
    drive_db: 0.0,
    out_drive_db: 0.0,
    level_db: 0.0,
    movement: (0.0, 0.5, WobbleShape::Sine),
    voices: 1,
    diffusion: (0.0, 1.0, false),
    crush: (1, 0.0),
    chop_hz: 0.0,
    split: false,
    noise_db: f64::NEG_INFINITY,
    shift_hz: 0.0,
    pitch_cents: 0.0,
    reverse: false,
    pitch_mix: 0.0,
    phaser: 0,
    duck_db: 0.0,
    outside: false,
};

/// A reel's starting point.
const REEL: Reel = Reel {
    speed_ips: 15.0,
    formulation: 0,
    hf_loss_hz: 16_000.0,
    wear: 0.2,
    saturation: 0.0,
    headroom_db: 24.0,
    pre_emphasis: 0.0,
};

/// ⛔ **The styles, in the Style selector's order.**
pub(super) const STYLES: [Style; 45] = [
    // 0. Machine: the device's own, its Medium and Stages controls in charge.
    Style {
        medium: Medium::Machine,
        sat: SatKind::Classic,
        noise_db: 0.0,
        ..BASE
    },
    // 1. Top-grade studio tape at its faster speed: soft compression, hi-fi but smooth.
    Style {
        medium: Medium::Tape(Reel {
            speed_ips: 30.0,
            formulation: 1,
            hf_loss_hz: 19_000.0,
            wear: 0.05,
            saturation: 0.1,
            headroom_db: 18.0,
            ..REEL
        }),
        band: [20.0, 0.0],
        sat: SatKind::Tape,
        drive_db: -2.0,
        noise_db: -6.0,
        ..BASE
    },
    // 2. The same tape slower: light distortion, the highs compressed.
    Style {
        medium: Medium::Tape(Reel {
            saturation: 0.45,
            hf_loss_hz: 15_000.0,
            wear: 0.1,
            ..REEL
        }),
        band: [25.0, 0.0],
        sat: SatKind::Tape,
        ..BASE
    },
    // 3. A solid-state tape-loop box: forward mids, a little wow.
    Style {
        medium: Medium::Tape(Reel {
            speed_ips: 7.5,
            formulation: 2,
            hf_loss_hz: 8_000.0,
            wear: 0.4,
            saturation: 0.3,
            ..REEL
        }),
        band: [80.0, 0.0],
        colour: [1_200.0, 0.7, 3.0],
        sat: SatKind::Tape,
        movement: (0.35, 0.9, WobbleShape::Sine),
        noise_db: 6.0,
        ..BASE
    },
    // 4. A multi-head tape echo: warm and gritty, self-oscillates when pushed.
    Style {
        medium: Medium::Tape(Reel {
            speed_ips: 7.5,
            formulation: 3,
            hf_loss_hz: 6_000.0,
            wear: 0.5,
            saturation: 0.5,
            ..REEL
        }),
        band: [60.0, 0.0],
        colour: [700.0, 0.8, 2.0],
        sat: SatKind::Warm,
        drive_db: 3.0,
        movement: (0.3, 0.6, WobbleShape::SmoothRandom),
        noise_db: 8.0,
        ..BASE
    },
    // 5. A modern valve tape echo: upper mids forward, the electronics distorting.
    Style {
        medium: Medium::Tape(Reel {
            hf_loss_hz: 10_000.0,
            headroom_db: 6.0,
            ..REEL
        }),
        colour: [2_500.0, 1.0, 4.0],
        sat: SatKind::Warm,
        drive_db: 4.0,
        noise_db: 3.0,
        ..BASE
    },
    // 6. Cheap consumer tape: bright and very compressed.
    Style {
        medium: Medium::Tape(Reel {
            speed_ips: 1.875,
            formulation: 2,
            hf_loss_hz: 9_000.0,
            wear: 0.3,
            saturation: 0.7,
            pre_emphasis: 0.5,
            ..REEL
        }),
        band: [50.0, 0.0],
        colour: [6_000.0, 0.6, 3.0],
        sat: SatKind::Pumping,
        drive_db: 3.0,
        movement: (0.25, 1.3, WobbleShape::SmoothRandom),
        noise_db: 10.0,
        ..BASE
    },
    // 7. A bucket-brigade pedal with chorus: warm, low bandwidth, modulated.
    Style {
        medium: Medium::Bucket(4_096),
        band: [60.0, 0.0],
        sat: SatKind::Classic,
        movement: (1.2, 0.7, WobbleShape::Triangle),
        noise_db: 0.0,
        ..BASE
    },
    // 8. A compact bucket-brigade pedal: warm, resonant, punchy but clean.
    Style {
        medium: Medium::Bucket(2_048),
        colour: [900.0, 1.2, 3.0],
        sat: SatKind::Classic,
        drive_db: 2.0,
        noise_db: -3.0,
        ..BASE
    },
    // 9. An electrostatic can: dark, warbling, wavering.
    Style {
        band: [100.0, 2_800.0],
        sat: SatKind::Warm,
        movement: (0.6, 4.5, WobbleShape::SmoothRandom),
        diffusion: (0.3, 0.2, true),
        ..BASE
    },
    // 10. A magnetic drum: warbling, compressed, many heads' worth of smear.
    Style {
        band: [120.0, 5_000.0],
        colour: [1_500.0, 0.7, 2.0],
        sat: SatKind::Pumping,
        drive_db: 2.0,
        movement: (0.45, 2.2, WobbleShape::SmoothRandom),
        diffusion: (0.2, 0.15, false),
        ..BASE
    },
    // 11. A narrow telephone band.
    Style {
        band: [350.0, 3_400.0],
        colour: [1_800.0, 1.5, 4.0],
        sat: SatKind::Dirty,
        drive_db: 6.0,
        ..BASE
    },
    // 12. Medium-wave broadcast: compressed, medium bandwidth.
    Style {
        band: [150.0, 4_500.0],
        sat: SatKind::Pumping,
        drive_db: 6.0,
        ..BASE
    },
    // 13. FM broadcast: squashed very hard, and loud.
    Style {
        band: [40.0, 15_000.0],
        sat: SatKind::HardLimit,
        drive_db: 10.0,
        level_db: 3.0,
        ..BASE
    },
    // 14. Long-distance shortwave: very narrow, exaggerated, choppy.
    Style {
        band: [600.0, 2_400.0],
        sat: SatKind::Dirty,
        drive_db: 4.0,
        movement: (0.2, 7.0, WobbleShape::SteppedRandom),
        chop_hz: 6.0,
        ..BASE
    },
    // 15. A handheld transmitter: heavily distorted, resonant in the mids.
    Style {
        band: [400.0, 3_000.0],
        colour: [1_400.0, 3.0, 9.0],
        sat: SatKind::Dirty,
        drive_db: 14.0,
        ..BASE
    },
    // 16. A clean, accurate digital delay.
    BASE,
    // 17. A rack analog delay of the late seventies: warm, lightly distorted.
    Style {
        medium: Medium::Bucket(1_024),
        band: [40.0, 9_000.0],
        sat: SatKind::Warm,
        drive_db: 2.0,
        noise_db: -6.0,
        ..BASE
    },
    // 18. An early digital chorus-echo: clear, a little compromised by its memory.
    Style {
        band: [30.0, 11_000.0],
        crush: (3, 12.0),
        movement: (0.4, 0.5, WobbleShape::Triangle),
        ..BASE
    },
    // 19. A warm analog chorus: two voices.
    Style {
        medium: Medium::Bucket(2_048),
        sat: SatKind::Classic,
        movement: (1.8, 0.45, WobbleShape::Sine),
        voices: 2,
        noise_db: -6.0,
        ..BASE
    },
    // 20. A seventies ensemble pedal: three voices, lush and warm.
    Style {
        medium: Medium::Bucket(1_024),
        sat: SatKind::Classic,
        movement: (2.2, 0.6, WobbleShape::Sine),
        voices: 3,
        noise_db: -6.0,
        ..BASE
    },
    // 21. True pitch vibrato.
    Style {
        movement: (3.0, 5.5, WobbleShape::Sine),
        ..BASE
    },
    // 22. Exaggerated tape distortion.
    Style {
        medium: Medium::Tape(Reel {
            speed_ips: 7.5,
            formulation: 3,
            hf_loss_hz: 9_000.0,
            saturation: 1.0,
            headroom_db: 3.0,
            ..REEL
        }),
        sat: SatKind::Tape,
        drive_db: 10.0,
        noise_db: 4.0,
        ..BASE
    },
    // 23. Super-warm, thick distorted echoes: a bed around the source.
    Style {
        medium: Medium::Bucket(4_096),
        band: [50.0, 6_000.0],
        sat: SatKind::Warm,
        drive_db: 8.0,
        diffusion: (0.35, 0.3, false),
        noise_db: -6.0,
        ..BASE
    },
    // 24. Very compressed and distorted.
    Style {
        band: [60.0, 0.0],
        sat: SatKind::Pumping,
        drive_db: 12.0,
        out_drive_db: 6.0,
        ..BASE
    },
    // 25. A limiter in the loop, the Saturation control its threshold: pumps when pushed.
    Style {
        sat: SatKind::SoftLimit,
        drive_db: 6.0,
        ..BASE
    },
    // 26. All-out distortion.
    Style {
        band: [80.0, 7_000.0],
        sat: SatKind::Dirty,
        drive_db: 24.0,
        out_drive_db: 6.0,
        ..BASE
    },
    // 27. A multiband-compressed echo, heavily worked.
    Style {
        split: true,
        drive_db: 6.0,
        ..BASE
    },
    // 28. Distortion and diffusion together, for long feedback tails.
    Style {
        sat: SatKind::Warm,
        drive_db: 10.0,
        diffusion: (0.6, 0.5, true),
        ..BASE
    },
    // 29. Diffused: a smeared, reverb-like echo.
    Style {
        diffusion: (0.75, 0.6, true),
        ..BASE
    },
    // 30. A very reflective, splashy echo.
    Style {
        colour: [5_000.0, 0.7, 4.0],
        diffusion: (0.6, 1.0, false),
        ..BASE
    },
    // 31. An echo followed by a cheap reverb, answering feedback and saturation strongly.
    Style {
        band: [100.0, 8_000.0],
        sat: SatKind::Warm,
        drive_db: 3.0,
        diffusion: (0.8, 1.6, false),
        ..BASE
    },
    // ── The other references' voicings ──
    // 32. A tape echo with its noise taken down and no splice: the multi-head machine, quiet.
    Style {
        medium: Medium::Tape(Reel {
            formulation: 1,
            hf_loss_hz: 12_000.0,
            wear: 0.15,
            saturation: 0.25,
            ..REEL
        }),
        band: [40.0, 0.0],
        sat: SatKind::Tape,
        noise_db: -24.0,
        ..BASE
    },
    // 33. A worn tape driven harder, a slow drift under a chaotic high flutter: warm, noisy.
    Style {
        medium: Medium::Tape(Reel {
            speed_ips: 3.75,
            formulation: 3,
            hf_loss_hz: 6_500.0,
            wear: 0.7,
            saturation: 0.7,
            headroom_db: 9.0,
            ..REEL
        }),
        band: [70.0, 0.0],
        sat: SatKind::Warm,
        drive_db: 6.0,
        movement: (0.9, 0.35, WobbleShape::SmoothRandom),
        noise_db: 8.0,
        ..BASE
    },
    // 34. A tape behind a compander: quiet, squeezed, and ducking under the input.
    Style {
        medium: Medium::Tape(REEL),
        band: [30.0, 0.0],
        sat: SatKind::Pumping,
        drive_db: 2.0,
        noise_db: -12.0,
        duck_db: 6.0,
        ..BASE
    },
    // 35. A short bucket brigade whose brightness follows the time, ducking.
    Style {
        medium: Medium::Bucket(512),
        sat: SatKind::Classic,
        noise_db: -9.0,
        duck_db: 6.0,
        ..BASE
    },
    // 36. Between a bucket brigade and a digital line: more bandwidth, less noise.
    Style {
        medium: Medium::Bucket(256),
        band: [30.0, 12_000.0],
        sat: SatKind::Warm,
        drive_db: 1.0,
        noise_db: -15.0,
        ..BASE
    },
    // 37. An early digital line kept bright: its band outside the loop, so repeats never darken.
    Style {
        band: [0.0, 9_000.0],
        crush: (2, 12.0),
        outside: true,
        ..BASE
    },
    // 38. A clean digital line with a limiter that listens to the program, ducking.
    Style {
        sat: SatKind::SoftLimit,
        drive_db: 3.0,
        duck_db: 6.0,
        ..BASE
    },
    // 39. A digital echo through a six-stage phaser.
    Style {
        phaser: 6,
        ..BASE
    },
    // 40. A bucket echo with a frequency shifter and a smear in the loop: each repeat climbs.
    Style {
        medium: Medium::Bucket(1_024),
        band: [60.0, 0.0],
        sat: SatKind::Classic,
        diffusion: (0.35, 0.7, true),
        shift_hz: 7.0,
        noise_db: -9.0,
        ..BASE
    },
    // 41. Pitched repeats: an octave up, every pass another.
    Style {
        pitch_cents: 1_200.0,
        pitch_mix: 1.0,
        band: [80.0, 0.0],
        ..BASE
    },
    // 42. Reversed grains.
    Style {
        reverse: true,
        pitch_mix: 1.0,
        ..BASE
    },
    // 43. A pitched repeat blended with a detuned, moving one.
    Style {
        pitch_cents: 1_200.0,
        pitch_mix: 0.5,
        movement: (1.5, 0.3, WobbleShape::Sine),
        ..BASE
    },
    // 44. Pitched repeats a fifth up, ducking under the input.
    Style {
        pitch_cents: 700.0,
        pitch_mix: 1.0,
        duck_db: 9.0,
        ..BASE
    },
];

/// ⛔ **The style at a Style choice** — the Machine for a choice out of range.
pub(super) fn style(choice: usize) -> Style {
    STYLES.get(choice).copied().unwrap_or(STYLES[0])
}
