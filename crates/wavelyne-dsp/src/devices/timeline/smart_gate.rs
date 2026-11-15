// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Smart Gate
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **The gate that knows when a sound should exist — on the one gate engine** (TASK-627).
//
// ▶ What makes it itself stays: it opens for a note the arrangement says is coming, before the
// note arrives, at zero latency. What it shares with `Wavelyne Gate` is the engine
// (`dynamics::GateLane`): the detector, the two thresholds, the hold and the gain law — so the
// two never disagree about what a setting means. Its own default style is *Smooth*, which IS
// this device's old law, to the bit (`legacy_settings_render_bit_for_bit…`).
//
// ⚠ **Never two of the same**: the audio look-ahead and the oversampling stay `Wavelyne Gate`'s
// alone (both cost latency, and this device's whole advantage is that reading ahead costs
// nothing); so do the stereo link and mid/side, the wet and dry levels, another track's notes,
// and the *Lift* and *Duck* styles. It takes the engine's downward styles, the ratio and the knee,
// an external key, the steeper sidechain slopes, and a dry/wet mix.

use super::{beats_away, smart_gate, BEATS_PER_BAR};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::dynamics::gate_reading as reading;
use crate::devices::dynamics::{key_sample, GateLane, GateLaw, GateSettings, GateStyle, KeyFilter};
use crate::devices::{Params, Smoothed};
use crate::level;

// `Wavelyne Smart Gate`'s control indices, in panel order.
/// Where it opens on level alone.
pub(super) const THRESHOLD: usize = 0;
/// How far before a note it opens anyway.
pub(super) const GRID_BIAS: usize = 1;
/// How long it stays open after.
pub(super) const HOLD: usize = 2;
/// How fast it opens.
pub(super) const ATTACK: usize = 3;
/// How fast it closes.
pub(super) const RELEASE: usize = 4;
/// How far ahead it reads.
pub(super) const LOOK_AHEAD: usize = 5;
/// How far down closed is.
pub(super) const FLOOR: usize = 6;
/// Where it listens.
pub(super) const RANGE_LOW: usize = 7;
/// And to.
pub(super) const RANGE_HIGH: usize = 8;
/// How far it has to fall to close again.
pub(super) const HYSTERESIS: usize = 9;
// ⛔⛔ TASK-627 from here, APPENDED: the ten above keep their places, ids and ranges.
/// Which of the engine's downward styles ([`STYLES`]).
pub(super) const STYLE: usize = 10;
/// The downward ratio, for the styles that expand.
pub(super) const RATIO: usize = 11;
/// The knee.
pub(super) const KNEE: usize = 12;
/// What it hears: its input, or the key routed to it.
pub(super) const TRIGGER: usize = 13;
/// The sidechain band's slope.
pub(super) const SIDECHAIN_SLOPE: usize = 14;
/// Dry/wet.
pub(super) const MIX: usize = 15;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ Its styles, in panel order — the engine's first four, in the engine's order.
pub(super) const STYLES: [&str; 4] = ["Gate", "Smooth", "Voice", "Expander"];

/// `Wavelyne Smart Gate` — the gate that knows when a sound should exist.
pub(crate) struct SmartGate {
    /// Its controls.
    params: Params,
    /// ⛔ The sidechain's band — each channel filtered, THEN rectified, and only then linked
    /// (CRD9).
    key: KeyFilter,
    /// ⛔ The one detector and gain, linked across the pair like every gate's.
    lane: GateLane,
    /// Dry/wet, smoothed. ⚠ At rest at 100 % the old path runs, untouched.
    mix: Smoothed,
    /// What it last took off.
    last_reduction_db: f64,
    /// ⛔ The last block's readings, for its face — `Wavelyne Gate`'s slots ([`reading`]), so
    /// the one face part reads both (#51, the gap faces/m12-b left).
    shown: [f32; READINGS],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl SmartGate {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            key: KeyFilter::default(),
            lane: GateLane::new(48_000.0),
            mix: Smoothed::glide(1.0),
            last_reduction_db: 0.0,
            shown: [0.0; READINGS],
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ The engine's settings, from the controls.
    fn settings(&self) -> GateSettings {
        GateSettings {
            style: GateStyle::from_index(
                self.params
                    .index_at(smart_gate::STYLE)
                    .min(STYLES.len() - 1),
            ),
            threshold_db: self.params.get(smart_gate::THRESHOLD),
            hysteresis_db: self.params.get(smart_gate::HYSTERESIS),
            ratio: self.params.get(smart_gate::RATIO),
            ratio_up: 1.0,
            knee_db: self.params.get(smart_gate::KNEE),
            floor_db: self.params.get(smart_gate::FLOOR),
            attack_ms: self.params.get(smart_gate::ATTACK),
            hold_ms: self.params.get(smart_gate::HOLD),
            release_ms: self.params.get(smart_gate::RELEASE),
        }
    }

    /// ⛔⛔ **One block, heard through `key` when there is one and the trigger asks for it.**
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let law = GateLaw::new(self.settings(), self.sample_rate);
        self.lane.hear_through(&law);
        let bias_ms = self.params.get(smart_gate::GRID_BIAS);
        let window_beats = self.params.get(smart_gate::LOOK_AHEAD) * BEATS_PER_BAR;
        self.key.set(
            self.params.get(smart_gate::RANGE_LOW),
            self.params.get(smart_gate::RANGE_HIGH),
            self.params.index_at(smart_gate::SIDECHAIN_SLOPE),
            self.sample_rate,
        );
        self.mix.set(self.params.get(smart_gate::MIX) / 100.0);
        let keyed = key.filter(|_| self.params.index_at(smart_gate::TRIGGER) == 1);

        // ⛔⛔ **THE ADVANTAGE, IN ONE BOOLEAN.** A note is coming within the
        // window, so the gate opens for it — before it arrives, on the grid,
        // rather than after it has already leaked through. A threshold cannot
        // do this: by the time the level is there, the transient is past.
        let note_ticks = block.context.lookahead.next_note_ticks;
        let clip_ticks = block.context.lookahead.next_clip_ticks;
        let context = block.context;
        // ⚠ The bias is in milliseconds and the look-ahead is in bars, because
        // that is what a producer sets each of them in.
        let bias_beats = bias_ms / 1_000.0 * block.context.tempo_bpm.max(1.0) / 60.0;
        // ⛔⛔ **CRD7 — IT WAS `window.min(bias.max(window))`, WHICH IS ALWAYS
        // THE WINDOW.** Grid Bias did nothing: any note anywhere inside the
        // look-ahead — a bar away, four bars away — held the gate open, so on a
        // busy part `Wavelyne Smart Gate` never closed. The bias is how far before a note it
        // opens, and the look-ahead caps how far it can see.
        let reach = bias_beats.min(window_beats);
        // ⛔ **Per SAMPLE, not per block** — see [`beats_away`]. Deciding once
        // a block opened the gate up to a block early: a different moment at
        // every host period, against a reach set in milliseconds.

        let resting = self.mix.rests_at(1.0);
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        // ⚠ The trace reads the LAST gain of the block, so it is converted to
        // decibels once, after the loop, rather than a `log10` every sample
        // for values nobody reads.
        let mut last_applied = None;
        let (mut in_peak, mut out_peak) = (0.0_f64, 0.0_f64);
        for index in 0..frames {
            // ⚠ Still AHEAD, or arriving now. One that has passed inside the
            // block is sounding, and the level and the hold keep the gate for
            // it; what comes after it the next block's context will say.
            let expected = [note_ticks, clip_ticks].into_iter().any(|ticks| {
                beats_away(ticks, index, &context, self.sample_rate)
                    .is_some_and(|away| (0.0..=reach).contains(&away))
            });
            // ⛔ Each channel through the band, THEN rectified, then the
            // louder — CRD9. It used to rectify first, and a high-pass on a
            // rectified tone takes away the DC that is most of its level: a
            // tone two decibels over the threshold read four under it.
            let heard = match keyed {
                Some([key_left, key_right]) => {
                    [key_sample(key_left, index), key_sample(key_right, index)]
                }
                None => [left[index], right[index]],
            };
            let sensed = self.key.sense(heard);
            let applied = self.lane.tick(sensed, expected, &law);
            last_applied = Some(applied);
            in_peak = in_peak.max(left[index].abs()).max(right[index].abs());
            if resting {
                left[index] *= applied;
                right[index] *= applied;
            } else {
                let mix = self.mix.advance();
                for lane in [&mut *left, &mut *right] {
                    let dry = lane[index];
                    lane[index] = mix.mul_add(dry * applied - dry, dry);
                }
            }
            out_peak = out_peak.max(left[index].abs()).max(right[index].abs());
        }
        if let Some(applied) = last_applied {
            self.last_reduction_db = level::to_db(applied.max(1e-9));
            self.read_out(in_peak, out_peak);
        }
    }

    /// The block's readings, for the face — as `Wavelyne Gate` reads its own out.
    #[allow(clippy::cast_possible_truncation)]
    fn read_out(&mut self, in_peak: f64, out_peak: f64) {
        self.shown[reading::GAIN_DB] = level::to_db(self.lane.applied().max(1e-9)) as f32;
        self.shown[reading::LEVEL_DB] = self.lane.level_db() as f32;
        self.shown[reading::OPEN] = if self.lane.is_open() { 1.0 } else { 0.0 };
        self.shown[reading::IN_PEAK_DB] = level::to_db(in_peak) as f32;
        self.shown[reading::OUT_PEAK_DB] = level::to_db(out_peak) as f32;
    }
}

impl StockDevice for SmartGate {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.lane = GateLane::new(sample_rate);
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(smart_gate::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.key.reset();
        self.lane.reset();
        self.last_reduction_db = 0.0;
        self.shown = [0.0; READINGS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.shown;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, Lookahead};
    use crate::devices::timeline::test_util::{device, render_with};
    use crate::envelope::{Detection, Follower};
    use crate::registry;
    use crate::testing::{magnitude_at, sine, GATE_RATE};

    #[test]
    fn a_gate_opens_for_a_note_that_has_not_arrived_yet() {
        // ⛔⛔ **A threshold cannot do this.** By the time the level is there,
        // the transient is past. Reading the note grid ahead is what lets the
        // gate be open when the hit lands.
        let quiet = sine(400.0, 0.002, 8_000, GATE_RATE);

        let mut shut = device("smart_gate");
        shut.set_param(smart_gate::THRESHOLD, -20.0);
        shut.set_param(smart_gate::FLOOR, -60.0);
        let closed = render_with(shut.as_mut(), &quiet, Lookahead::default());

        let mut ready = device("smart_gate");
        ready.set_param(smart_gate::THRESHOLD, -20.0);
        ready.set_param(smart_gate::FLOOR, -60.0);
        // ⚠ **Inside the Grid Bias**: a fortieth of a beat is 12.5 ms at
        // 120 bpm, against the 20 ms default. This used to put the note a
        // quarter of a beat — 125 ms — away, and passed only because of
        // CRD7: any note inside the look-ahead held the gate open. See
        // `a_note_further_away_than_the_grid_bias_does_not_hold_the_gate_open`.
        let opened = render_with(
            ready.as_mut(),
            &quiet,
            Lookahead {
                next_note_ticks: Some(u64::from(Context::default().ppq) / 40),
                ..Lookahead::default()
            },
        );

        let peak = |out: &[f64]| out[4_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()));
        assert!(
            peak(&opened) > peak(&closed) * 10.0,
            "the gate passed {:.6} with a note coming and {:.6} without",
            peak(&opened),
            peak(&closed)
        );
    }

    #[test]
    fn a_note_further_away_than_the_grid_bias_does_not_hold_the_gate_open() {
        // ⛔⛔ **CRD7 — `window.min(bias.max(window))` IS ALWAYS `window`.**
        // ▶ Grid Bias did nothing: any note anywhere inside the look-ahead —
        // a bar away, four bars away — held the gate open, so on a busy part
        // `Wavelyne Smart Gate` never closed at all. The bias is how far before a note it
        // opens, capped by how far it can see.
        let quiet = sine(400.0, 0.002, 8_000, GATE_RATE);
        let run = |ticks: u64| -> f64 {
            let mut gate = device("smart_gate");
            gate.set_param(smart_gate::THRESHOLD, -20.0);
            gate.set_param(smart_gate::FLOOR, -60.0);
            gate.set_param(smart_gate::GRID_BIAS, 20.0);
            let out = render_with(
                gate.as_mut(),
                &quiet,
                Lookahead {
                    next_note_ticks: Some(ticks),
                    ..Lookahead::default()
                },
            );
            out[4_000..].iter().fold(0.0_f64, |w, s| w.max(s.abs()))
        };
        // ⚠ A beat away at 120 bpm is 500 ms — far outside a 20 ms bias.
        let far = run(u64::from(Context::default().ppq));
        // ⚠ A fortieth of a beat is 12.5 ms — inside it.
        let near = run(u64::from(Context::default().ppq) / 40);
        assert!(
            far < 0.002 * 0.01,
            "a note a beat away held the gate open: it passed {far:.6}"
        );
        assert!(
            near > 0.002 * 0.5,
            "a note inside the bias did not open the gate: {near:.6}"
        );
    }

    #[test]
    fn its_readings_say_open_or_closed_its_detector_its_gain_and_its_peaks() {
        // ⛔ #51 (the gap faces/m12-b left): its face draws what the engine measured — open or
        // closed, the detector against the threshold, the gain it applied and the peaks — in
        // `Wavelyne Gate`'s slots, so the one face part reads both.
        let read = |db: f64| {
            let mut gate = device("smart_gate");
            gate.set_param(smart_gate::THRESHOLD, -30.0);
            gate.set_param(smart_gate::FLOOR, -40.0);
            let tone = sine(1_000.0, level::from_db(db), 24_000, GATE_RATE);
            let _ = render_with(gate.as_mut(), &tone, Lookahead::default());
            let mut shown = [0.0_f32; READINGS];
            assert!(gate.readings(&mut shown), "it has no readings");
            shown.map(f64::from)
        };
        let closed = read(-50.0);
        assert_eq!(closed[reading::OPEN], 0.0, "{closed:?}");
        assert!((closed[reading::GAIN_DB] - -40.0).abs() < 0.5, "{closed:?}");
        assert!(closed[reading::LEVEL_DB] < -45.0, "{closed:?}");
        assert!(
            (closed[reading::IN_PEAK_DB] - -50.0).abs() < 0.2,
            "{closed:?}"
        );
        assert!(
            (closed[reading::OUT_PEAK_DB] - -90.0).abs() < 0.5,
            "{closed:?}"
        );
        let open = read(-10.0);
        assert_eq!(open[reading::OPEN], 1.0, "{open:?}");
        assert!(open[reading::GAIN_DB].abs() < 0.1, "{open:?}");
        assert!((open[reading::LEVEL_DB] - -10.0).abs() < 3.0, "{open:?}");
        assert!((open[reading::IN_PEAK_DB] - -10.0).abs() < 0.2, "{open:?}");
        assert!((open[reading::OUT_PEAK_DB] - -10.0).abs() < 0.2, "{open:?}");
    }

    #[test]
    fn a_gate_threshold_means_the_level_of_the_signal() {
        // ⛔ **CRD9** for `Wavelyne Smart Gate`: the band filters ran on the RECTIFIED
        // signal, which strips its DC — and the DC is most of what a level
        // is. A peak detector on what is left reads a steady tone about four
        // decibels under its level, so a tone two decibels over the threshold
        // was gated.
        let tone = sine(1_000.0, level::from_db(-30.0), 24_000, GATE_RATE);
        let mut gate = device("smart_gate");
        gate.set_param(smart_gate::THRESHOLD, -32.0);
        gate.set_param(smart_gate::FLOOR, -60.0);
        let out = render_with(gate.as_mut(), &tone, Lookahead::default());
        let passed = crate::testing::magnitude_at(&out[12_000..], 1_000.0, GATE_RATE);
        let went_in = crate::testing::magnitude_at(&tone[12_000..], 1_000.0, GATE_RATE);
        assert!(
            (passed / went_in - 1.0).abs() < 0.05,
            "a tone above the threshold came through at {:.2} dB",
            level::to_db(passed / went_in)
        );
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("smart_gate").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (STYLE, "style"),
            (RATIO, "ratio"),
            (KNEE, "knee"),
            (TRIGGER, "trigger"),
            (SIDECHAIN_SLOPE, "sidechain_slope"),
            (MIX, "mix"),
        ] {
            assert_eq!(spec.params[index].id, id, "at {index}");
        }
        assert_eq!(spec.params[STYLE].choices, STYLES);
        // ⚠ The engine's own styles, in the engine's order.
        for (index, name) in STYLES.iter().enumerate() {
            assert_eq!(*name, crate::devices::dynamics::GATE_STYLE_NAMES[index]);
        }
        assert_eq!(
            spec.params[SIDECHAIN_SLOPE].choices,
            crate::devices::dynamics::GATE_SLOPE_NAMES
        );
    }

    // ── The old device, kept to the bit ─────────────────────────────────────

    /// ⛔ **The old `Wavelyne Smart Gate`, exactly as it was** (b52fb990), as the reference
    /// the new one at its old controls is held to.
    fn legacy(p: &[f64; 10], signal: &[f64], lookahead: Lookahead) -> Vec<f64> {
        use crate::devices::dynamics::Sidechain;
        let rate = GATE_RATE;
        let mut sidechain = Sidechain::default();
        let mut follower = Follower::new(Detection::Peak, 0.001, 0.05, rate);
        let (mut gain, mut holding) = (0.0_f64, 0.0_f64);
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            lookahead,
            ..Context::default()
        };
        let mut out = Vec::with_capacity(signal.len());
        for piece in signal.chunks(128) {
            let threshold = p[0];
            let hysteresis = p[9];
            let floor = level::from_db(p[6]);
            let attack = (p[3] / 1_000.0 * rate).max(1.0);
            let release = (p[4] / 1_000.0 * rate).max(1.0);
            let hold = p[2] / 1_000.0 * rate;
            let window_beats = p[5] * BEATS_PER_BAR;
            sidechain.set(p[7], Some(p[8]), rate);
            let bias_beats = p[1] / 1_000.0 * context.tempo_bpm.max(1.0) / 60.0;
            let reach = bias_beats.min(window_beats);
            for (index, sample) in piece.iter().enumerate() {
                let expected = [
                    context.lookahead.next_note_ticks,
                    context.lookahead.next_clip_ticks,
                ]
                .into_iter()
                .any(|ticks| {
                    beats_away(ticks, index, &context, rate)
                        .is_some_and(|away| (0.0..=reach).contains(&away))
                });
                let sensed = sidechain.sense([*sample, *sample]);
                let envelope = follower.process(sensed);
                let level_db = level::to_db(envelope);
                let open = if gain > 0.5 {
                    level_db > threshold - hysteresis
                } else {
                    level_db > threshold
                } || expected;
                if open {
                    holding = hold;
                    gain += (1.0 - gain) / attack;
                } else if holding > 0.0 {
                    holding -= 1.0;
                } else {
                    gain += (0.0 - gain) / release;
                }
                let applied = floor + (1.0 - floor) * gain.clamp(0.0, 1.0);
                out.push(sample * applied);
            }
        }
        out
    }

    #[test]
    fn legacy_settings_render_bit_for_bit_what_the_old_smart_gate_rendered() {
        // ⛔⛔ **An old project must not change sound on load**: the ten old controls moved, the
        // six new at their defaults, with a note coming and without — the old device's samples
        // to the bit.
        let spec = registry::find("smart_gate").expect("in the roster");
        let defaults: Vec<f64> = spec.params.iter().map(|p| p.default).collect();
        let (signal, _) = crate::testing::host_signal(24_000);
        let cases: [&[(usize, f64)]; 4] = [
            &[],
            &[(THRESHOLD, -30.0), (HYSTERESIS, 3.0), (HOLD, 0.0)],
            &[
                (ATTACK, 5.0),
                (RELEASE, 40.0),
                (FLOOR, -30.0),
                (GRID_BIAS, 60.0),
            ],
            &[(RANGE_LOW, 200.0), (RANGE_HIGH, 4_000.0), (LOOK_AHEAD, 2.0)],
        ];
        for case in cases {
            for lookahead in [
                Lookahead::default(),
                Lookahead {
                    next_note_ticks: Some(u64::from(Context::default().ppq) / 40),
                    ..Lookahead::default()
                },
            ] {
                let mut values = defaults.clone();
                for (index, value) in case {
                    values[*index] = *value;
                }
                let mut gate = device("smart_gate");
                for (index, value) in values.iter().enumerate() {
                    gate.set_param(index, *value);
                }
                gate.settle();
                let new = render_with(gate.as_mut(), &signal, lookahead);
                let old = legacy(&core::array::from_fn(|i| values[i]), &signal, lookahead);
                let bits = |s: &[f64]| s.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                assert_eq!(
                    bits(&new),
                    bits(&old),
                    "differs at {case:?} with {lookahead:?}"
                );
            }
        }
    }

    // ── What TASK-627 adds ──────────────────────────────────────────────────

    #[test]
    fn its_hold_and_hysteresis_keep_a_decaying_tone_from_chattering() {
        // ⛔ TASK-627's Verify, on this gate: a decaying tone wobbling across the threshold. With
        // no hysteresis and no hold the gain flutters on every wobble; at its defaults (6 dB,
        // 40 ms) it closes once. Counted on the gain crossing −6 dB, which is what is heard.
        let tone = crate::devices::dynamics::decaying_tone();
        let crossings = |settings: &[(usize, f64)]| {
            let mut gate = device("smart_gate");
            gate.set_param(smart_gate::THRESHOLD, -30.0);
            gate.set_param(smart_gate::FLOOR, -40.0);
            for (index, value) in settings {
                gate.set_param(*index, *value);
            }
            let out = render_with(gate.as_mut(), &tone, Lookahead::default());
            let mut count = 0;
            let mut was = None;
            // ⚠ From a quarter of a second in: a slow detector's first rise is not chatter.
            for (piece, went) in out.chunks(240).zip(tone.chunks(240)).skip(50) {
                let peak_out = piece.iter().fold(0.0_f64, |w, s| w.max(s.abs()));
                let peak_in = went.iter().fold(0.0_f64, |w, s| w.max(s.abs()));
                let open = peak_out > peak_in * 0.5;
                if was.is_some_and(|before| before != open) {
                    count += 1;
                }
                was = Some(open);
            }
            count
        };
        let fluttering = crossings(&[(HYSTERESIS, 0.0), (HOLD, 0.0), (RELEASE, 5.0)]);
        let steady = crossings(&[(RELEASE, 5.0)]);
        assert!(
            fluttering >= 4,
            "with neither it changed only {fluttering} times"
        );
        assert!(steady <= 1, "at its defaults it changed {steady} times");
        // ⚠ And the engine's latched two-threshold style holds it with no hold at all.
        let latched = crossings(&[
            (STYLE, 0.0),
            (RATIO, 50.0),
            (HOLD, 0.0),
            (RELEASE, 5.0),
            (ATTACK, 20.0),
        ]);
        assert!(latched <= 1, "the Gate style changed {latched} times");
    }

    fn keyed(gate: &mut dyn StockDevice, signal: &[f64], key: &[f64]) -> Vec<f64> {
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            ..Context::default()
        };
        let mut out = Vec::new();
        for (piece, key) in signal.chunks(480).zip(key.chunks(480)) {
            let (mut l, mut r) = (piece.to_vec(), piece.to_vec());
            gate.process_keyed(
                &mut Block {
                    lanes: [&mut l, &mut r],
                    notes: &[],
                    context,
                },
                [key, key],
            );
            out.extend_from_slice(&l);
        }
        out
    }

    #[test]
    fn an_external_key_opens_it_and_the_input_trigger_ignores_the_key() {
        let pad = sine(500.0, level::from_db(-50.0), 24_000, GATE_RATE);
        let key = sine(100.0, 0.5, 24_000, GATE_RATE);
        let run = |trigger: f64| {
            let mut gate = device("smart_gate");
            gate.set_param(smart_gate::THRESHOLD, -30.0);
            gate.set_param(smart_gate::FLOOR, -60.0);
            gate.set_param(smart_gate::TRIGGER, trigger);
            let out = keyed(gate.as_mut(), &pad, &key);
            magnitude_at(&out[12_000..], 500.0, GATE_RATE) / level::from_db(-50.0)
        };
        assert!(
            (run(1.0) - 1.0).abs() < 0.05,
            "keyed it passed {:.3}",
            run(1.0)
        );
        assert!(
            run(0.0) < 0.01,
            "on its own input it passed {:.3}",
            run(0.0)
        );
        assert!(device("smart_gate").takes_key());
        assert!(registry::takes_key("smart_gate"));
    }

    #[test]
    fn the_expander_style_follows_the_level_down_at_its_ratio() {
        // ⛔ 6 dB under the threshold at 2.5:1 is 9 dB down — heard by the engine's RMS detector,
        // a sine reading 3 dB under its peak.
        let tone = sine(1_000.0, level::from_db(-33.0), 48_000, GATE_RATE);
        let mut gate = device("smart_gate");
        gate.set_param(smart_gate::STYLE, 3.0);
        gate.set_param(smart_gate::THRESHOLD, -30.0);
        gate.set_param(smart_gate::RATIO, 2.5);
        gate.set_param(smart_gate::FLOOR, -60.0);
        let out = render_with(gate.as_mut(), &tone, Lookahead::default());
        let gain = level::to_db(
            magnitude_at(&out[24_000..], 1_000.0, GATE_RATE)
                / magnitude_at(&tone[24_000..], 1_000.0, GATE_RATE),
        );
        let expected = crate::devices::dynamics::expansion_db(-36.01, -30.0, 2.5, 0.0);
        assert!(
            (gain - expected).abs() < 0.5,
            "it took {gain:.2} dB, expected {expected:.2}"
        );
    }

    #[test]
    fn the_mix_brings_the_dry_back_beside_the_gated() {
        // Shut at −60 dB with half the mix dry: about −6 dB.
        let quiet = sine(1_000.0, level::from_db(-50.0), 24_000, GATE_RATE);
        let mut gate = device("smart_gate");
        gate.set_param(smart_gate::THRESHOLD, -30.0);
        gate.set_param(smart_gate::FLOOR, -60.0);
        gate.set_param(smart_gate::MIX, 50.0);
        gate.settle();
        let out = render_with(gate.as_mut(), &quiet, Lookahead::default());
        let gain = level::to_db(
            magnitude_at(&out[12_000..], 1_000.0, GATE_RATE)
                / magnitude_at(&quiet[12_000..], 1_000.0, GATE_RATE),
        );
        assert!(
            (gain - -6.0).abs() < 0.2,
            "half dry, it passed {gain:.2} dB"
        );
    }

    #[test]
    fn the_sidechain_slope_steepens_its_band() {
        // ⛔ A 280 Hz tone 10 dB over the threshold, under a 400 Hz low edge: at 12 dB/oct the
        // band takes 7 dB of it and the gate opens; at 48 dB/oct it takes 25 dB and the gate
        // stays shut.
        let tone = sine(280.0, level::from_db(-20.0), 24_000, GATE_RATE);
        let run = |slope: f64| {
            let mut gate = device("smart_gate");
            gate.set_param(smart_gate::THRESHOLD, -30.0);
            gate.set_param(smart_gate::FLOOR, -60.0);
            gate.set_param(smart_gate::RANGE_LOW, 400.0);
            gate.set_param(smart_gate::SIDECHAIN_SLOPE, slope);
            let out = render_with(gate.as_mut(), &tone, Lookahead::default());
            magnitude_at(&out[12_000..], 280.0, GATE_RATE) / level::from_db(-20.0)
        };
        assert!(run(0.0) > 0.9, "at 12 dB/oct it passed {:.3}", run(0.0));
        assert!(run(2.0) < 0.01, "at 48 dB/oct it passed {:.3}", run(2.0));
    }
}
