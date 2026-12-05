//! ⛔⛔ **`Wavelyne Width` — wider than the speakers, and nothing a mono speaker can hear**
//! (TASK-608, TASK-609, TASK-610; PRD FR-196, FR-197; `build-prompts-guide.md` § F-41).
//!
//! A thin host over the studio's mono-safe widener (`wavelyne_studio::widen`, where `Wavelyne
//! Utility` can take it too: TASK-600 (c)). Three bands on Linkwitz–Riley crossovers, a width
//! each from 0 to 200 %, Strength, a solo per band, Stereo / Side / Mid monitoring, level match,
//! an output and Power. ⛔ **The mono sum is the input's own at every width, Strength and
//! crossover**: a decorrelated copy of each band's mid is added to one side and taken from the
//! other, never the original side scaled (`the_mono_sum_is_the_inputs_own_through_the_device`).
//!
//! ## ⛔ The link — the pair (TASK-610)
//!
//! With **Link** on, *Crossover 1* is the crossover `Wavelyne Sub` shares with it, and Width
//! widens nothing under it: the low band's width is held at nothing and the copy is high-passed
//! there. The project keeps the two devices' crossovers equal (one `Operation` moves both); this
//! device only reads its own two controls, so a recipe line or a pair preset carries the link.
//!
//! ## What it measured (TASK-608's Verify, written down)
//!
//! On a mono noise, every band at one width: **0 % → correlation 1.000, 100 % → 0.645,
//! 200 % → 0.073** since 2026-12-05 (0.629 and 0.047 with the old 400 Hz low crossover; it is
//! held under 150 Hz now, no live patent) (`wavelyne_studio::widen`'s
//! `the_correlation_at_each_width_is_written_down`)
//! — at its widest, two channels that share nothing, never one upside down.
//!
//! ## Its face
//!
//! The goniometer and the correlation meter (`Visual::StereoField`, the correlation this device
//! reports) and the bands with the pair's shaded band (the app's `width_view`).
//!
//! ⚠ **Latency: none.** The decorrelators delay only the copy; the dry path is not delayed.

use wavelyne_studio::widen::{Monitor, WidenSettings, Widener};

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::Params;

/// `Wavelyne Width`'s control indices.
pub(crate) mod controls {
    /// The low band's width, %.
    pub(crate) const LOW_WIDTH: usize = 0;
    /// The mid band's width, %.
    pub(crate) const MID_WIDTH: usize = 1;
    /// The high band's width, %.
    pub(crate) const HIGH_WIDTH: usize = 2;
    /// How far in time the decorrelation reaches.
    pub(crate) const STRENGTH: usize = 3;
    /// The low crossover, Hz — the shared one when linked.
    pub(crate) const CROSSOVER_1: usize = 4;
    /// The high crossover, Hz.
    pub(crate) const CROSSOVER_2: usize = 5;
    /// Solo the low band.
    pub(crate) const SOLO_LOW: usize = 6;
    /// Solo the mid band.
    pub(crate) const SOLO_MID: usize = 7;
    /// Solo the high band.
    pub(crate) const SOLO_HIGH: usize = 8;
    /// Stereo, Side or Mid.
    pub(crate) const MONITOR: usize = 9;
    /// The output's power held to the input's.
    pub(crate) const LEVEL_MATCH: usize = 10;
    /// The last gain, dB.
    pub(crate) const OUTPUT: usize = 11;
    /// Off is the input, untouched.
    pub(crate) const POWER: usize = 12;
    /// Linked to `Wavelyne Sub`: nothing widened under Crossover 1.
    pub(crate) const LINK: usize = 13;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = LINK + 1;
}

/// Power crossfades over this, seconds — a switch, never a click.
const POWER_FADE_S: f64 = 0.01;
/// The scratch a crossfading block is widened into, frames.
const SCRATCH: usize = 1_024;

/// `Wavelyne Width`.
pub(crate) struct Width {
    /// Its controls.
    params: Params,
    /// ⛔ The widener.
    widener: Widener,
    /// Power's crossfade, 0 (off) … 1 (on), and its step per sample.
    power: f64,
    power_step: f64,
    /// Where a crossfading block is widened before it is mixed with the input.
    scratch: [Vec<f64>; CHANNELS],
}

impl Width {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            widener: Widener::new(48_000.0),
            power: 1.0,
            power_step: 0.0,
            scratch: [Vec::new(), Vec::new()],
        };
        device.prepare(48_000.0, 512);
        device
    }

    /// ⛔ The controls as the widener's settings.
    fn settings(&self) -> WidenSettings {
        let p = &self.params;
        let linked = p.on(controls::LINK);
        WidenSettings {
            widths: [
                p.get(controls::LOW_WIDTH) / 100.0,
                p.get(controls::MID_WIDTH) / 100.0,
                p.get(controls::HIGH_WIDTH) / 100.0,
            ],
            strength: p.get(controls::STRENGTH),
            low_cross: p.get(controls::CROSSOVER_1),
            high_cross: p.get(controls::CROSSOVER_2),
            solo: [
                p.on(controls::SOLO_LOW),
                p.on(controls::SOLO_MID),
                p.on(controls::SOLO_HIGH),
            ],
            monitor: match p.index_at(controls::MONITOR) {
                1 => Monitor::Side,
                2 => Monitor::Mid,
                _ => Monitor::Stereo,
            },
            level_match: p.on(controls::LEVEL_MATCH),
            output_db: p.get(controls::OUTPUT),
            floor_hz: linked.then(|| p.get(controls::CROSSOVER_1)),
        }
    }

    /// Where Power's crossfade goes: 1 on, 0 off.
    fn power_target(&self) -> f64 {
        if self.params.on(controls::POWER) {
            1.0
        } else {
            0.0
        }
    }
}

impl StockDevice for Width {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        let rate = crate::devices::usable_rate(sample_rate);
        self.widener = Widener::new(rate);
        self.power_step = 1.0 / (POWER_FADE_S * rate);
        self.scratch = [vec![0.0; SCRATCH], vec![0.0; SCRATCH]];
        self.settle();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        let settings = self.settings();
        self.widener.set(&settings);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn settle(&mut self) {
        self.widener.set(&self.settings());
        self.widener.settle();
        self.power = self.power_target();
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.widener.correlation())
    }

    fn reset(&mut self) {
        self.widener.reset();
        self.power = self.power_target();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let target = self.power_target();
        let [left, right] = &mut block.lanes;
        let frames = left.len().min(right.len());
        // ⛔ Off and settled: the input, untouched to the last bit.
        if self.power == 0.0 && target == 0.0 {
            return;
        }
        // ⛔ On again from fully off: the widener starts from silence. ▶ Off, it is not ticked, so
        // its decorrelators' lines kept the last of what it widened, and the fade in played it
        // under what was playing now (`power_on_never_replays_what_was_playing_when_it_went_off`,
        // red first).
        if self.power == 0.0 {
            self.widener.reset();
        }
        // On and settled: widened in place.
        if self.power == 1.0 && target == 1.0 {
            self.widener
                .process(&mut left[..frames], &mut right[..frames]);
            return;
        }
        // ⚠ Power moving: widen a copy, crossfade it with the input, in scratch-sized pieces.
        let mut at = 0;
        while at < frames {
            let n = (frames - at).min(SCRATCH);
            let [wide_l, wide_r] = &mut self.scratch;
            wide_l[..n].copy_from_slice(&left[at..at + n]);
            wide_r[..n].copy_from_slice(&right[at..at + n]);
            self.widener.process(&mut wide_l[..n], &mut wide_r[..n]);
            for i in 0..n {
                self.power = if self.power < target {
                    (self.power + self.power_step).min(target)
                } else {
                    (self.power - self.power_step).max(target)
                };
                let p = self.power;
                left[at + i] += p * (wide_l[i] - left[at + i]);
                right[at + i] += p * (wide_r[i] - right[at + i]);
            }
            at += n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing;

    const RATE: f64 = 48_000.0;

    fn width(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("width").expect("Wavelyne Width is on the roster");
        let values: Vec<(usize, f64)> = controls
            .iter()
            .map(|(id, v)| (spec.index_of(id).expect("a control it has"), *v))
            .collect();
        registry::build_with("width", &values, RATE, 512).expect("it builds")
    }

    /// Deterministic noise, −0.5 … 0.5: the studio's xorshift, read to 53 bits.
    fn noise(seed: u64, n: usize) -> Vec<f64> {
        let mut rng = wavelyne_studio::util::Rng::new(seed | 1);
        (0..n)
            .map(|_| {
                #[allow(clippy::cast_precision_loss)]
                let unit = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                unit - 0.5
            })
            .collect()
    }

    #[test]
    fn the_control_indices_name_the_registrys_controls() {
        let spec = registry::find("width").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        for (index, id) in [
            (controls::LOW_WIDTH, "low_width"),
            (controls::MID_WIDTH, "mid_width"),
            (controls::HIGH_WIDTH, "high_width"),
            (controls::STRENGTH, "strength"),
            (controls::CROSSOVER_1, "crossover1"),
            (controls::CROSSOVER_2, "crossover2"),
            (controls::SOLO_LOW, "solo_low"),
            (controls::SOLO_MID, "solo_mid"),
            (controls::SOLO_HIGH, "solo_high"),
            (controls::MONITOR, "monitor"),
            (controls::LEVEL_MATCH, "level_match"),
            (controls::OUTPUT, "output"),
            (controls::POWER, "power"),
            (controls::LINK, "link"),
        ] {
            assert_eq!(spec.params[index].id, id, "control {index}");
        }
    }

    /// ⛔⛔ **TASK-608's Verify, through the one door**: `(L+R)` out is `(L+R)` in within −120 dB
    /// at the device's widest, longest and linked.
    #[test]
    fn the_mono_sum_is_the_inputs_own_through_the_device() {
        let (l_in, r_in) = (noise(1, 24_000), noise(2, 24_000));
        for link in [0.0, 1.0] {
            let mut device = width(&[
                ("low_width", 200.0),
                ("mid_width", 200.0),
                ("high_width", 200.0),
                ("strength", 10.0),
                ("crossover1", 150.0),
                ("link", link),
            ]);
            let (l, r) = testing::render_stereo(device.as_mut(), &l_in, &r_in, 300);
            let worst = l
                .iter()
                .zip(&r)
                .zip(l_in.iter().zip(&r_in))
                .map(|((a, b), (c, d))| ((a + b) - (c + d)).abs())
                .fold(0.0f64, f64::max);
            assert!(
                20.0 * worst.max(1e-300).log10() < -120.0,
                "link {link}: the mono sum moved by {worst:e}"
            );
        }
    }

    #[test]
    fn power_off_is_the_input_to_the_last_bit_and_the_switch_crossfades() {
        let (l_in, r_in) = (noise(3, 9_600), noise(4, 9_600));
        let mut off = width(&[("power", 0.0), ("high_width", 200.0)]);
        let (l, r) = testing::render_stereo(off.as_mut(), &l_in, &r_in, 512);
        assert_eq!((l, r), (l_in.clone(), r_in.clone()));

        // Switched on mid-play: no step bigger than the material's own.
        let mut device = width(&[("power", 0.0), ("high_width", 200.0), ("mid_width", 200.0)]);
        let half = 4_800;
        let (mut a, _) = testing::render_stereo(device.as_mut(), &l_in[..half], &r_in[..half], 512);
        device.set_param(controls::POWER, 1.0);
        let (b, _) = testing::render_stereo(device.as_mut(), &l_in[half..], &r_in[half..], 512);
        a.extend(b);
        let biggest_input_step = l_in
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f64, f64::max);
        let biggest_output_step = a
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f64, f64::max);
        assert!(
            biggest_output_step < 2.5 * biggest_input_step,
            "{biggest_output_step} against {biggest_input_step}"
        );
    }

    /// ⛔ **Power back on widens what is playing now, never what was playing when it went off.**
    /// ▶ Off, the widener was no longer ticked, so its decorrelators' lines kept the last of what
    /// it widened, and turning Power on faded that in under the new material. A 150 Hz tone
    /// (the low band, its pre-delay longest at Strength 10), Power off, a 1 kHz tone for half a
    /// second, Power on: over the fade and the lines' reach after it, no more 150 Hz than a device
    /// that was off all along.
    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn power_on_never_replays_what_was_playing_when_it_went_off() {
        let tone = |hz: f64, n: usize| -> Vec<f64> {
            (0..n)
                .map(|i| 0.5 * (core::f64::consts::TAU * hz * i as f64 / RATE).sin())
                .collect()
        };
        // ⚠ The 150 Hz plays on past Power's fade out, so the lines are left holding it.
        let (off_at, b_at, on_at) = (24_000, 28_800, 48_000);
        let mut signal = tone(150.0, b_at);
        signal.extend(tone(1_000.0, 60_000 - b_at));
        let power = controls::POWER;
        let render = |played_a: bool| {
            let mut device = width(&[
                ("low_width", 200.0),
                ("strength", 10.0),
                ("power", if played_a { 1.0 } else { 0.0 }),
            ]);
            let mut out = Vec::new();
            for (piece, after) in [
                (0..off_at, Some(0.0)),
                (off_at..on_at, Some(1.0)),
                (on_at..signal.len(), None),
            ] {
                let s = &signal[piece];
                out.extend(testing::render_stereo(device.as_mut(), s, s, 512).0);
                if let Some(value) = after {
                    device.set_param(power, value);
                }
            }
            testing::magnitude_at(&out[on_at..on_at + 2_400], 150.0, RATE)
        };
        let (stale, clean) = (render(true), render(false));
        assert!(
            stale <= clean + 1e-9,
            "Power back on: {stale:.4} of the old 150 Hz over the fade, where a device that was \
             off all along has {clean:.4}"
        );
    }

    #[test]
    fn it_reports_no_latency_and_the_correlation_it_plays() {
        let mono = noise(5, 48_000);
        let mut device = width(&[
            ("low_width", 200.0),
            ("mid_width", 200.0),
            ("high_width", 200.0),
        ]);
        assert_eq!(device.latency_samples(), 0);
        let _ = testing::render_stereo(device.as_mut(), &mono, &mono, 512);
        let c = device.correlation().expect("it reports one");
        assert!(c < 0.2, "a mono noise at 200 % reads {c}");
        assert_eq!(testing::measure_latency(device.as_mut(), 4_096), Some(0));
    }
}
