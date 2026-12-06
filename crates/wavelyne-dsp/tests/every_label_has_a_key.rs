//! ⛔⛔ **The control labels' locale keys** — the half of the localisation that
//! lives in Rust, and the half that has to be right before a single string is
//! translated.
//!
//! ▶ **Every panel in every language showed English control names**, and the
//! reason was structural rather than lazy: nothing gave a label a key, so there
//! was nothing for a catalog to answer. `ParamSpec::label_key` is that key, and
//! these are the properties a translator is entitled to rely on.

use std::collections::BTreeMap;

use wavelyne_dsp::device::{key_for, Status};
use wavelyne_dsp::registry;

// ⚠ Named rather than the lint weakened — a gate binary has no use for these.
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
use wavelyne_wavetable as _;
use wavelyne_tune as _;

/// Every control label in the roster, with the key it resolves to.
fn labels() -> BTreeMap<String, Vec<&'static str>> {
    let mut found: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
    for spec in registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built)
    {
        for param in spec.params {
            found.entry(param.label_key()).or_default().push(param.name);
        }
    }
    // ⛔ Wavelyne Wavetable's effects racks' own units (TASK-671): their controls are drawn by
    // the same knob and translated by the same keys as any device's.
    for (_, _, params) in wavelyne_dsp::devices::wavetable::rack::units::UNITS {
        for param in *params {
            found.entry(param.label_key()).or_default().push(param.name);
        }
    }
    found
}

#[test]
fn no_two_different_labels_share_a_key() {
    // ⛔⛔ **THE ONE THAT WOULD RUIN A TRANSLATION SILENTLY.** Two labels
    // collapsing to one key means one of them gets the other's translation on
    // every panel, in every language — and English still reads correctly, so
    // nothing else in this tree would ever notice.
    for (key, names) in labels() {
        let mut distinct: Vec<&str> = names.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(
            distinct.len(),
            1,
            "{key} is the key for {distinct:?} — two labels, one translation"
        );
    }
}

#[test]
fn every_label_produces_a_usable_key() {
    // ⚠ An empty key would resolve to `controls.` and render as that string in
    // the middle of a panel. A key with a dot in it would split the catalog's
    // namespace and land somewhere nobody put a string.
    for (key, names) in labels() {
        assert!(!key.is_empty(), "{names:?} has no key");
        assert!(
            key.chars().all(|c| c.is_ascii_alphanumeric()),
            "{key} (from {names:?}) is not a plain key"
        );
    }
}

#[test]
fn the_roster_carries_the_number_of_labels_the_catalogs_are_written_for() {
    // ⛔ **The count the 18 catalogs were authored against.** A device added
    // with a new label makes this fail rather than shipping one panel control
    // in English on seventeen translated panels — which is exactly the drift
    // the catalogs' own parity gate cannot see, because it only compares the
    // catalogs to each other.
    //
    // ⚠ Raise it deliberately, and translate the new label in the same commit.
    //
    // ⛔ **This one stays HARD-CODED on purpose, and its sibling does not.**
    // `the_catalogs_name_every_control`'s count was derived, because there the
    // number only ever said "eighteen files were read". Here the number IS the
    // tripwire: its whole job is to stop a session adding a control and shipping
    // it in English on seventeen translated panels. A derived count would pass
    // silently and the drift would reach a producer.
    //
    // ▶ 319 → 381 on 2026-08-29: `Wavelyne Voice Leading`, `Wavelyne Groove Extract`, `Wavelyne Auto Comp`, `Wavelyne Sampler`, `Wavelyne Drum Sampler`
    // and `Wavelyne Drum Machine`, whose sixteen pads carry two controls each. All 62 were
    // translated into all 17 catalogs in the same commit.
    //
    // ▶ 383 → 387 on 2026-08-29: `Wavelyne Granular Player`, whose twelve controls needed four
    // labels the roster did not already have — `Position`, `Pitch Spray`,
    // `Pan Spray` and `Window Shape`. Translated in the same commit.
    //
    // ▶ 387 → 397 on 2026-08-29: `Wavelyne Multisampler`, whose nineteen controls needed ten
    // — the zone map, its two ranges, the round robin, the crossfade, the two
    // sample-start controls and the filter envelope. Translated in the same
    // commit.
    //
    // ▶ 397 → 402 on 2026-08-29: `Wavelyne Noise Reduction`, whose ten controls needed five —
    // `Learn`, `Reduction`, `Oversubtract`, `Spectral Floor` and `Smoothing`.
    // Translated in the same commit.
    //
    // ▶ 402 → 417 on 2026-08-29: `Wavelyne Range Avoid`, whose seventeen controls needed
    // fifteen — its eight watch slots and the seven that shape what it does
    // with what they say. Translated in the same commit.
    //
    // ▶ 417 → 434 on 2026-08-29: `Wavelyne MPE Shaper`, whose twenty controls needed
    // seventeen — three four-point curves and the five that shape how they are
    // sent. Translated in the same commit.
    //
    // ▶ 434 → 439 on 2026-08-29: `Wavelyne Harmony`, whose ten controls needed five — its
    // `Lookahead` is `Wavelyne Range Avoid`'s, spelled the same way on purpose.
    //
    // ▶ 439 → 444 on 2026-08-29: `Wavelyne MIDI Modulator`, whose ten controls needed five.
    //
    // ▶ 444 → 449 on 2026-08-30: `Wavelyne Section Player`, whose eleven controls needed five —
    // its `Engine` is `Wavelyne Modelled Synth`'s and its `Timing Spread` was already there.
    //
    // ▶ 449 → 482 on 2026-08-30: `Wavelyne Instrument Rack`, whose thirty-five controls needed
    // thirty-three — eight chains of four, and the zone fade.
    // Translated in the same commit.
    assert_eq!(
        labels().len(),
        // ⚠ 482 → 522 with TASK-378: `Wavelyne Modelled Synth`'s forty envelope controls.
        // (The Wavelyne Granular Wash's one, `Amount`, was already a label.)
        // ⚠ 522 → 574 with device wave 1 (TASK-442–449): fifty-two new labels —
        // Kick Carve's four, Bass Unison's four, Groove's twenty-eight (its
        // twelve lanes' offsets and depths among them), Chord Trigger's six and
        // Glide's ten. Translated into all 17 catalogues in the same change.
        // ⚠ +17 with Wavelyne Storm (TASK-467–469): Rain, Storm, Storm Curve, Drop
        // Size, Bubbles, Key Snap, Wind, Gust, Whistle, Flash Rate, Distance, Rumble,
        // Return Strokes, Terrain Echo, Temperature, Humidity and Quality (its Root,
        // Scale, Direction, Crackle, Split, Output, Release, Width, Seed and Level were
        // already labels). Translated into all 17 catalogues in the same change.
        // ⚠ +8 with Wavelyne Siren and Wavelyne Dispersion Delay (TASK-461, TASK-462): Siren
        // Type, Rotor, Spin-Down, Glide Mode, Mod Seq Rate, Pattern Rate, Echo Feedback and Echo
        // Mix (their LFO 2 and 3 and Envelope 2 controls share Wavelyne Grain Layers' labels, and
        // the rest were already labels). Translated into all 17 catalogues in the same change.
        // ⚠ +191 with Wavelyne Grain Layers (TASK-464–466): twenty-seven of its own for the
        // column, its geology, grains, playing and expression (its Quality is Storm's, counted
        // above; Voices, Attack, Decay, Sustain, Release, Seed and Level were already labels),
        // twelve a layer × 8, three an LFO × 4, four an envelope × 2 and three a matrix slot × 16.
        // Translated into all 17 catalogues in the same change.
        // ⚠ +31 with the low-end pair (TASK-605–611): Wavelyne Sub's Sub 1 and Sub 2, their On,
        // Mode, Freq, Solo and Width, Steady, Align, Low Mute, Readout, Smooth, Shift, Polarity,
        // Stereo, Low Pass, Resolution and Bypass; Wavelyne Width's three widths, three solos,
        // Monitor, Level Match, Active and Link (Tone, Blend, Output, Attack, Decay, Quality,
        // Character, Oversample, High Pass, Crossover, Input, Strength and the two crossovers were
        // already labels). Translated into all 17 catalogues in the same change.
        // ⚠ +166 with Wavelyne Wavetable's core (TASK-661, TASK-662, TASK-667): each of its three
        // oscillators' thirty-three (Osc 1 to Osc 3 …), the sub's ten, the noise's twelve, the two
        // filter units' and the mixer's twenty-eight, Voice Mode, the three glide switches and curve,
        // Envelope 1 Hold, LFO 1's Mode, Phase, Rise and Delay, and Macro 1 to Macro 8 (Voices,
        // Glide, Oversampling, Velocity, Level and Envelope 1's and LFO 1's others were already
        // labels). Translated in the fragment `m14-wavetable-core.json`, merged by the coordinator.
        // ⚠ +14 with Wavelyne Resonance (TASK-631, TASK-632): Precision, Prominence, Unmask,
        // Subdue, Focus, Precision Tilt, Attack Tilt, Release Tilt, Spectral Lean, Listening
        // Level, Lift Share, Stereo Link, Stereo Lean and Sidechain (its Mode, Amount, Mix,
        // Makeup, Attack, Release, Range, Character, Low and High Frequency, Processing, Listen,
        // Quality, Update Rate, Delta Listen, Input, Output and Bypass were already labels).
        // Translated in the fragment `m12-resonance.json`, merged with the others.
        // ⚠ +51 with Wavelyne Compressor and Wavelyne Bus Compressor (TASK-622, TASK-623):
        // Style, Voicing, Limit, the three autos, Makeup Balance, Dry Level, Character Position,
        // Circuit Noise,
        // Trigger, the pulse's three, Sidechain Gain, Audition, Channels, Link
        // Filter, Lookahead Max, Expander Threshold, Upward Expansion, Exaggerate; the side-chain
        // EQ's six Placements and Band 5 and 6's Shape, Frequency, Gain and Q; Fade, Fade Time,
        // Analogue, Mastering Ratio, Peak Offset, Peak Release, RMS Release, Depth Timing, Ratio
        // Shape, Ratio Shape Amount, Sidechain HPF Slope, Stereo Sensitivity, Target and the Low
        // and High Colours (Range, Hold, Input, Output, Character, Drive, Oversampling, Clip
        // Guard, Topology, Mode, Delta Listen and Band 1–4's were already labels; Stereo Link is
        // Wavelyne Resonance's, counted above). Translated in the fragment `b2-compressors.json`.
        // ⚠ +9 with Wavelyne Wavetable's effects racks (TASK-671): Crossover Mode, Band 1 to 3
        // Level, Impulse, Stretch, Minimum Phase, Frequency Shift and Retrigger (the splitter's,
        // convolver's, shifter's and synth filter's others were already labels). Translated in the
        // fragment `m14-fx.json` (with the four Impulse File slots), merged by the coordinator.
        // ⚠ +10 with Wavelyne Wavetable's filters (TASK-668): each unit's Shape, Stereo, Clean
        // Drive, Morph Type and Morph (Filter 1 … and Filter 2 …; its 111 types are choices,
        // clean-room checked rather than translated). Translated in the fragment
        // `m14-filters.json`, merged by the coordinator.
        // ⚠ +59 with Wavelyne Wavetable's note stage, tuning and layers (TASK-670, TASK-672): the
        // arpeggiator's twenty-one (Arp, Arp Pattern … Arp Velocity High), the clip sequencer's
        // fifteen and Key Switch Octave, Scale Snap, Swing Grid, Concert Pitch, Tuning, Bend
        // Smoothing, Layer Mode, Split Key, each layer's key and velocity ranges and transpose, and
        // the five sources' layers (Transpose, Root, Scale, Swing and Layer 1 and 2 Level were
        // already labels). Translated in the fragment `m14-sequencing-tuning.json`.
        // ⚠ +461 with Wavelyne EQ's 24 bands (TASK-621): bands 5–24's Shape, Frequency, Gain
        // and Q (80); every band's On, Slope, Brickwall, Placement, Dynamics, Threshold, Range,
        // Ratio, Attack, Release, Auto Threshold, Trigger, Key, Detector, Key Low and Key High
        // (384); and Phase Mode, Gain Scale, Bell Q, Spectral Density, Detector Tilt, Auto
        // Release, Solo Band, Solo Source, Output Pan, Pan Mode, Delta and Input Format (12; its
        // Resolution, Character, Mix and Polarity were already labels) — 476, less the fifteen the
        // compressors counted above (bands 5 and 6's Shape, Frequency, Gain and Q, bands 1–6's
        // Placement, Auto Release). Translated in the fragment `m12-eq.json`.
        // ⚠ +123 with Wavelyne Wavetable's Sample, Multisample and Granular modes (TASK-664,
        // TASK-665): each oscillator's eighteen sample controls (Osc 1 Sample Start … Osc 1 Round
        // Robin) and twenty-three granular ones (Osc 1 Grain Size … Osc 1 Warm Start), three
        // oscillators of each. Translated in the fragment `m14-sample-granular.json`.
        // ⚠ +217 with Wavelyne Wavetable's modulation (TASK-669): envelopes 1–4's delay, three
        // curves, mode, retrigger, tempo and velocity, envelopes 2–4's missing stages (Envelope 2
        // Hold, Envelope 3 and 4's five), LFOs 1–10's smooth, direction, voices, swing and loop
        // start, LFOs 2–10's mode, phase, rise and delay and LFOs 5–10's shape, rate and sync, the
        // four multi-segment envelopes', random sources', math units' and trackers' controls, the
        // six global scales and variations, and Shape Bus 1–4. Translated in the fragment
        // `m14-modulation.json`.
        // ⚠ +19 with Wavelyne Limiter's flagship controls (TASK-624): Transient Link, Release
        // Link, Unity Gain, Noise Shaping, Loudness Target, Loudness Scale, Loudness View, Meter,
        // Auto Reset, Multiband, Crossover 4, Band 1–5 Priority, Separation, Band Solo and
        // Priority Link (its Attack, DC Filter, Bit Depth, Dither, Crossover 1–3 and Band 1–4 Gain
        // were already labels; Band 5 Gain is the compressors', counted above). Translated in the
        // fragment `m12-limiter.json`.
        // ⚠ +48 with Wavelyne Wavetable's spectral mode (TASK-666): each oscillator's sixteen
        // (Osc 1 Spectral Source to Osc 3 Spectral Warp 2 Amount). Translated in the fragment
        // `m14-spectral.json`, merged by the coordinator.
        // ⚠ +34 with Wavelyne Tape's and Wavelyne Clipper's raise (TASK-641): the Clipper's Knee
        // Width, Internal Headroom, Bands, Squash, Grit and Channel Link; the Tape's Calibration,
        // Headroom, Path, Record EQ, Playback EQ, Pre-Emphasis, Modulation Noise, Auto Mute, Wow
        // Rate, Flutter Rate, Crosstalk, Gap Width, Left and Right Azimuth, Stereo Tracks,
        // Varispeed, Soft Clip, Encoder, Decoder, Compander Mix, Echo, Echo Time, Echo Low Cut,
        // Echo High Cut, Echo Routing, Echo Offset, Transport and Stop Time (Mode, Curve, Release,
        // High Cut, Auto Gain, Saturation, Sync, Echo Mix and Echo Feedback were already labels).
        // Translated in the fragment `m13-tape-clipper.json`, merged by the coordinator.
        // ⚠ +95 with Wavelyne Multiband and Wavelyne De-Esser (TASK-625, TASK-626): the
        // multiband's Bands, Crossover 4 and 5, Crossover Phase, Upward, Downward, Threshold Offset,
        // Range Offset and Release Mode, bands 5 and 6's seven, and each band's appended block
        // (Band N Knee … Band N Mid/Side; bands 1–4's Frequency and Q were the EQ's); the
        // de-esser's Detection, Stereo Link, Channels, Trigger, Detect Shape, Full Band, Split
        // Phase and Voice Sense — 125, less the 29 already counted above (Bands, Crossover 4,
        // Stereo Link, Channels, Trigger, bands 5 and 6's Threshold, Attack, Release, Gain,
        // Frequency and Q, and bands 1–6's Range and Trigger, the compressors', the EQ's, the
        // Limiter's and the Clipper's), and less Shape Sense, which Voice Sense replaced.
        // Translated in the fragment `m12-multiband-deesser.json`.
        // ⚠ +23 with Wavelyne Gate, Wavelyne Smart Gate and Wavelyne Transient Shaper (TASK-627,
        // TASK-630): Style, Trigger, Stereo Link, Channels, Sidechain Slope, Wet Level, Dry Level,
        // Note Trigger; Attack Shape, Attack Time, Sustain Shape, Sustain Time, Attack and Sustain
        // Sensitivity, Guard Mode, Auto Pad, Bands, Band 1–4 Attack, Sensitivity and Active,
        // Precision, Recovery Tilt, Window Size, Detect Low Cut, Detect High Cut, Detector Tilt,
        // Stereo Lean and Delta (Knee, Ratio, Mix, Mode, Oversampling, Update Rate and Crossover 1–3
        // were already labels) — 37, less the fourteen counted above with the same meaning: Style,
        // Trigger, Stereo Link, Channels, Dry Level, Precision, Stereo Lean, Detector Tilt, Delta,
        // Bands and Band 1–4 Attack. Translated in the fragment `m12-gates-transients.json`.
        // ⚠ +78 with the modulation effects and Wavelyne Filter (TASK-644, TASK-645): the
        // Chorus's doubler and ensemble (Doubler Style, Drift, Low Keep, the two voices' Delay and
        // Sync, Voice Balance, Ensemble 1 to 4), the Phaser's style editor, drive and the shared
        // modulation (Style, Peaks, Resonance Offset, Notch Colour, Intensity, the two polarities,
        // Input and Output Drive, Mod Source, Mod Depth, Bars, Sensitivity, Trigger Source, MIDI
        // Source, CC Number, Response Curve, Step Glide, Follower Mode, Resonance Mod, Offset Mod,
        // Frequency Offset, Mod Phase, LFO Range), and the Filter's four filters (Filter Count,
        // Routing, Channel Split, Mod Amount, Level Mod, Key Source, filter 1's seven new parts and
        // filters 2 to 4's: 8 + 12 + 12) — 81, less Style (the compressors') and Filter 1 and 2
        // Shape (the wavetable filters'). Translated in the fragment `m13-modfx-filter.json`.
        // ⚠ +2 with Wavelyne Voice Changer (TASK-650): Formant Link and Low Latency (Mode, Pitch,
        // Formant, Root, Scale, Drive, Mix and Output were already labels, each meaning here what
        // it means there). Translated in the fragment `m13-voice-changer.json`.
        // ⚠ +94 with the flagship reverbs (TASK-643) — the 117 below, less the twenty-three counted
        // above (the post EQ's twenty, the EQ's and the compressors', and Echo, Echo Time and
        // Echo Offset, the Tape's): Wavelyne Reverb's eighty-four (its Era,
        // Decay Mode and Scale, the early field's seven, the late field's two, the dynamics', the
        // echoes', the sweep's, the six decay-rate EQ bands' four each, and its post EQ's Band 1–4
        // Slope and Placement and Band 5–6's six — twenty labels Wavelyne EQ's fragment adds too,
        // the same words), Wavelyne Plate's fourteen and Wavelyne Room's sixteen (Mode, Rate,
        // Attack, Distance, Character, Duck, Drive, Input, Output, Pan, Balance, Bypass, Threshold,
        // Treble, Noise, Mic Type, Sync, Echo Feedback, Pitch Mod, Low and High Cut, Bit Depth,
        // Resonance, Auto Gain and Band 1–4's Shape, Frequency, Gain and Q were already labels).
        // Translated in the fragment `m13-reverbs.json`, merged by the coordinator.
        // ⚠ +3 more there: Wavelyne Reverb's Sweep Sync and Wavelyne Plate's Chorus and Chorus
        // Position (the plate's third band reuses Band 3's Frequency, Gain and Q).
        // ⚠ +13 with Wavelyne Echo Reverb (TASK-651) — 15, less Mod Depth (the modulation
        // effects') and Pre-Delay Sync (the reverbs'): Warp, Dotted, Colour, Mod Rate, Mod Depth,
        // Shimmer Mode, Shimmer, Shimmer Pitch, Input Mute, Swell, Pre-Delay Sync, Pre-Delay
        // Feedback, Echo Path, Space Level and Mono Input (its Mode, Mix, Delay, Feedback, Density,
        // Sync, Width, Low Cut, High Cut, Resonance, Freeze and Pre-Delay were already labels).
        // Translated in the fragment `m13-echo-reverb.json`, merged by the coordinator.
        // ⚠ +301 with Wavelyne Shaper (TASK-649): its eleven shapers' blocks (Volume Sync, Filter
        // Band Slope, Time Follow Release …, twenty-two each less the ten already labels — the
        // Volume, Pan, Filter and Pitch Trigger and Depth, Noise On and Noise Mix), the kinds' own
        // fifty-six less Filter Type and Noise Type, the device's fourteen (Master Mix, Pulse
        // Width, the detector's seven, Curve Bank …; Output, Swing and Seed were already labels)
        // and Curve Bank Slot. Translated in the fragment `m13-shaper.json`, merged by the
        // coordinator.
        // ⚠ +17 more with Wavelyne Shaper's register rows (TASK-649): Trigger Divide and Steps,
        // the six Follow controls (Threshold, Response, Offset, Range, Rate, Hold), Volume
        // Attack, Release and Tension, Half Time Fade, Reverb Dry, Noise Mid and High Type, Curve
        // Bank Restart and Comb Spread (its Accent and Listen were already labels). Same fragment.
        // ⚠ +163 with Phase M13's C6 (TASK-646, 647, 652) — its 179, less the sixteen counted above
        // (Stretch, Retrigger, Noise Follow, Drift, Grit, Era, Soft Clip, Varispeed, Echo Time, Mix
        // Law, Stop Time, Crush Bits, Mod Rate, Mod Depth, Reverb Size and Reverb Decay): Wavelyne
        // Pitch Delay's splice, offsets,
        // routing, gate/duck, grains, stretch, morph, shapes, slots, compressor, Octave, the
        // density and size sprays, Size Lock, Grain Mix and Offset Lock (26);
        // Wavelyne Lo-Fi's six modules, finishing section and echo (73); Wavelyne Stutter's
        // sequencer, nineteen lanes and Scratch Position (80). Translated in the fragment
        // `m13-pitchdelay-lofi-stutter.json`, merged by the coordinator. (Stretch, Retrigger,
        // Compressor, Hum, Drift, Grit, Era, Soft Clip, Varispeed, Echo Time, Mix Law, Stop Time and
        // Mod Depth are also in other builders' fragments: thirteen shared keys.)
        // ⚠ +105 with M12's Wavelyne Program EQ, Wavelyne Channel Strip and Wavelyne Utility —
        // its 109, less Hum, Filter Resonance, Compressor and Crosstalk, counted above
        // (TASK-628, TASK-629, TASK-633): the Program EQ's twenty-seven (its mid program
        // section, tone section, stage, filters and variation), the Channel Strip's seventy-six
        // (its families, ten graphic bands, filters, order, compressor, gate, keys, two dynamic
        // bands, saturation and console) and the Utility's six (Air, Tilt, High Pass, Low Pass,
        // Auto Gain, Seed, Spread, Drive, Hysteresis, Polarity and Monitor were already labels).
        // Translated in the fragment `m12-programeq-strip-utility.json`, merged by the coordinator.
        // ⚠ +299 with Wavelyne Saturator, Wavelyne Drive and Wavelyne Tube Saturator (TASK-641) —
        // its 330, less the thirty-one counted above; Boost and Limiter, the amp suite's words,
        // come in here with their strings from `m13-amp-suite.json`:
        // the Saturator's six bands' twenty-four each (Band 1 to 6 Style … Tilt Frequency, 141),
        // thirty of its four LFOs' forty, eleven of its two envelopes' twenty, its two followers'
        // ten and two MIDI sources' six, Macro 1 to 6 Polarity, Mod 17 to 50's three (102), and
        // Bands, Crossover 4 and 5, Endless Feedback, Limiter, Order, Convolution and its Mix, X,
        // Y and Width, Filter On, Cutoff, Resonance and Drive, Air Body, Top and Link; the Drive's
        // Circuit, Boost, Low Bump and Steep; the Tube Saturator's Second Stage and Input Type
        // (Band 1 to 3 Level, Drive, Mix, Input, Output, Pan, Slope, Oversampling, Crossover Mode,
        // Channels, Auto Gain, Air, Crossover 1 to 3, LFO 1 to 4 Rate and Sync, LFO 1 Phase and Mode,
        // Envelope 1 and 2's ADSR and 1's Hold, Mod 1 to 16, Macro 1 to 6, High Cut, Low Cut, Stages,
        // Bass, Treble and Circuit Noise were already labels). Translated in the fragment
        // `m13-saturators.json` (the 297 keys no catalogue or other fragment already has).
        // ⚠ +80 with Wavelyne Tape Echo's and Wavelyne Delay's raise (TASK-642): eighty new
        // words (Line 2 Time, Groove, Feel, the rhythm's, the style editor's, Wobble's six,
        // Multiplier, Adjust, Time Change, Sync and Time Offset, the filters' Gain and Q and
        // Filter 3–6, Lo-Fi, Taps, Taper, Chop's four, Smear…) translated in the fragment
        // `m13-echoes.json`; its other 175 are words merged before it with the same meaning
        // (the shared modulation matrix's LFO, Envelope, Follower, MIDI, Macro and Mod labels as
        // `m13-saturators.json` and `m14-modulation.json` spell them; Filter N Style, Slope and
        // Stereo; Style, Channels, Echo Offset).
        // ⚠ +164 with the amp line and Wavelyne Doubler's Voices mode (TASK-648) — the 179 below, less
        // fifteen counted above (Mains, Mic Position, Gate Threshold, Tuning, Compressor,
        // Compression, Octave, Boost, Drive Tone, Delay Time and Feedback, Reverb Decay and Mix,
        // Sidechain, Limiter). The amp line raised to the amp-suite class: Wavelyne Amp Head's
        // expert panel (Voltage, Rectifier, Supply Response, Mains, Ripple, Tremolo Depth and
        // Rate); Wavelyne Cabinet's Cabinet, Room and the first microphone's Position, Level,
        // Pan, Polarity and Solo, and Mic 2 to Mic 8 with nine each; Wavelyne Guitar Amp's input,
        // tuner, pedalboard (compressor, wah, octave, boost, drive, fuzz, seven EQ bands), hosted
        // chorus, doubler, delay and reverb, Sidechain and Limiter (Model, Gain, Bass, Mid, Treble,
        // Presence, Master, Bright, Sag, Bias, Drive, Mic Type, Mic Distance, Room Blend and Mix
        // were already labels). Translated in the fragment `m13-amp-suite.json`.
        // ⚠ +51 with Wavelyne Doubler's Voices mode (TASK-648, the amp suite's doubler):
        // Stereo Mode, Latency, Align Direct, Direct and its Gain and Pan, the Low and High
        // Shelf's Frequency and Gain, Mod Reset, and Voice 1 to Voice 4 with ten each (Mode and
        // Output were already labels). Translated in the same fragment.
        // ⚠ +1 with the effects racks' Synth Filter taking every field the voice filters gained
        // (the integration follow-ups): Clean Drive (its Shape and Stereo were already labels).
        // Translated in the fragment `rack-filter-clean-drive.json`.
        // ▶ 3 467 → 3 470: Wavelyne Tune's Key, Retune Speed and Flex, translated with it.
        3_470,
        "the roster's control labels changed — translate the new ones and move this number"
    );
}

#[test]
fn the_slug_handles_the_shapes_the_roster_actually_contains() {
    // ⚠ Every one of these is a real label or option from `registry.rs`, and
    // each is a different way the slug could have gone wrong.
    assert_eq!(key_for("Gain"), "gain");
    assert_eq!(key_for("Low Cut"), "lowCut");
    assert_eq!(key_for("Band 1 Frequency"), "band1Frequency");
    assert_eq!(key_for("Pre-Delay"), "preDelay");
    assert_eq!(key_for("Swap L/R"), "swapLR");
    assert_eq!(key_for("Odd / Even"), "oddEven");
    assert_eq!(key_for("Early / Late"), "earlyLate");
    assert_eq!(key_for("HF Loss"), "hFLoss");
    // ⚠ `dB` keeps its own capital: the `d` starts a word and the `B` was
    // already upper, so the key is `12DBOct`. Written out because the first
    // guess at this assertion was wrong and the slug was right.
    assert_eq!(key_for("12 dB/oct"), "12DBOct");
    assert_eq!(key_for("2nd"), "2nd");
    // ⛔ A leading separator must not capitalise the first letter, and a
    // trailing one must not leave a word boundary dangling.
    assert_eq!(key_for("/ mix /"), "mix");
    assert_eq!(key_for(""), "");
}

#[test]
fn two_labels_that_mean_the_same_thing_are_spelled_the_same() {
    // ⚠ **Not a translation problem — a product one, and it is worth seeing.**
    // A producer meeting `Look Ahead` on one device and `Lookahead` on the next
    // learns that Wavelyne is inconsistent, and each spelling costs a separate
    // translation in eighteen languages.
    //
    // ⛔ Recorded rather than enforced: renaming a control changes what a panel
    // says, which is a decision with a person behind it. These are the pairs as
    // they stand.
    let keys: Vec<String> = labels().into_keys().collect();
    let flattened: Vec<String> = keys.iter().map(|key| key.to_lowercase()).collect();
    let mut seen: BTreeMap<&String, usize> = BTreeMap::new();
    for key in &flattened {
        *seen.entry(key).or_insert(0) += 1;
    }
    let clashes: Vec<&&String> = seen
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(key, _)| key)
        .collect();
    assert!(
        clashes.is_empty(),
        "these differ only in spacing or case: {clashes:?}"
    );
}
