// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Guitar Amp
// ─────────────────────────────────────────────────────────────────────────────

use super::guitar_amp as guitar;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::level;
use wavelyne_amp::{Amp, Voice};

// `Wavelyne Guitar Amp`'s control indices, in panel order.
/// Which of the amp's two voicings: Crunch or High Gain.
pub(super) const MODEL: usize = 0;
/// How hard the amp is hit.
pub(super) const INPUT: usize = 1;
/// Output trim.
pub(super) const OUTPUT: usize = 2;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = OUTPUT + 1;

/// ⛔ **How long a change of Model crossfades**, in seconds.
///
/// ▶ The two voicings are two amps, each with its own filters and its own
/// oversampler, so jumping from one to the other mid-note is a step in the
/// waveform. Ten milliseconds is long enough to be a blend rather than a click
/// and short enough that an automated switch on a downbeat lands on it.
const MODEL_FADE_S: f64 = 0.01;

/// `Wavelyne Guitar Amp` — Freally Handscore's amp, `wavelyne-amp`, on any track.
///
/// ⛔ **A thin host, never a second opinion.** Every sample of tone comes from
/// `wavelyne_amp::Amp`, the amp the Overdriven and Distortion guitars played
/// through in Handscore; this adds a trim either side and a way to change
/// voicing mid-song, and at 0 dB in and out it is that amp bit for bit
/// (`the_guitar_amp_is_handscores_amp_and_adds_nothing_at_unity`).
///
/// ⚠ **Mono, like the amp it is.** It sums the two sides and answers on both:
/// one speaker cabinet in one room. A wide guitar is two takes through two amps.
///
/// ## ⛔ Beside `Wavelyne Amp Head` and `Wavelyne Cabinet`, not instead of them — measured
///
/// ▶ The owner's rule for Phase M3's overlaps (TASK-370, 2026-10-30): *measure,
/// keep the better, he listens* — both kept where they serve different jobs,
/// the reason written down. `tests/the_amps_measured.rs` measured the pair on
/// 2026-10-30 at **matched drive** (the Wavelyne Amp Head's Gain set so head → cabinet
/// distorts a held note as much as each voicing: 36 dB for Crunch, 47 for High
/// Gain), and asserts every difference named here:
///
/// - **A finished guitar rig, where they are a kit.** Three controls, two
///   voicings, amp and 4×12 in one, voiced for the rock guitars. `Wavelyne Amp Head` and
///   `Wavelyne Cabinet` are twenty-three controls in two devices that come apart — a
///   cabinet after anything, a head into another cabinet — in stereo, for any
///   source.
/// - **Far cleaner.** It puts 15–66 dB less energy off the harmonics of a
///   3.1 kHz tone: −100 to −127 dB against the Wavelyne Amp Head's −60 to −85. ⚠ It
///   was 35–60 dB until TASK-379A averaged the Wavelyne Amp Head's crossover, which
///   took the head's floor at the Crunch match from −65 to −85 at −12 dBFS.
/// - **A different distortion.** Its stages are biased, so its second harmonic
///   sits 11–24 dB above the Wavelyne Amp Head's at the same drive; and Crunch stays
///   touch-sensitive (+5.3 dB out for 12 dB more in, and it cleans up as a chord
///   dies) where the Wavelyne Amp Head at that drive gives +1.2 dB.
/// - **A different cabinet.** A closed-back 4×12 that takes the top away
///   (−14.5 dB at 8 kHz) and the lows under 80 Hz; `Wavelyne Cabinet` at its defaults is
///   full-range (−1.9 dB at 8 kHz), and is a microphone and a room as well.
/// - **A tenth of the cost.** 59–70 µs a 128-frame block against 620–770 µs
///   for head → cabinet: one mono amp at 8× on square roots, against a stereo
///   head at 8× on `tanh` and a cabinet with a room. ⚠ Measured before
///   TASK-379A, which took a fifth off the head: about seven Guitar Amps for
///   the head alone now, timed side by side.
///
/// ⚠ So: a rock guitar, this; anything else — or a guitar that wants another
/// cabinet, a microphone or a room — `Wavelyne Amp Head` into `Wavelyne Cabinet`. ⚠ What the
/// measurement found against `Wavelyne Amp Head` went to TASK-379A: its crossover is
/// averaged now, its declared latency holds at every Gain, and it costs a
/// fifth less; driven hard it still sits at −60 dB off the harmonics (the
/// limit the module header names), and its Gain still needs 47 of its 48 dB
/// to reach High Gain.
pub(crate) struct GuitarAmp {
    /// Its controls.
    params: Params,
    /// ⛔ **Both voicings, `[Crunch, High Gain]`, built in `prepare`.**
    /// `Amp::new` allocates, so a Model change on the audio thread picks one
    /// rather than building one.
    amps: Vec<Amp>,
    /// The voicing heard: an index into [`Self::amps`].
    current: usize,
    /// The voicing fading out after a Model change, while one is.
    leaving: Option<usize>,
    /// Samples of that fade still to go — the leaving voicing's share is this
    /// over [`Self::fade_len`].
    fade_left: usize,
    /// A whole fade, in samples at the prepared rate.
    fade_len: usize,
    /// The leaving voicing's piece of the block, both sides — sized in
    /// `prepare`.
    scratch: [Vec<f64>; CHANNELS],
    /// Input trim, smoothed.
    input: Smoothed,
    /// Output trim, smoothed.
    output: Smoothed,
    /// The rate it was prepared at — what its card's curve is read at.
    sample_rate: f64,
}

impl GuitarAmp {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            amps: Vec::new(),
            current: 0,
            leaving: None,
            fade_left: 0,
            fade_len: 1,
            scratch: [Vec::new(), Vec::new()],
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The voicing the Model control asks for.
    fn wanted(&self) -> usize {
        self.params.index_at(guitar::MODEL).min(1)
    }

    /// ⚠ **Straight onto the voicing asked for, no fade** — a recall: nothing
    /// was heard before it to fade from.
    fn land(&mut self) {
        self.current = self.wanted();
        self.leaving = None;
        self.fade_left = 0;
    }

    /// ⛔ **Follow the Model control**, at the top of a block: a change starts
    /// a crossfade from the voicing that was heard. The one coming in starts
    /// from rest — it was last heard somewhere else in the song.
    ///
    /// ⚠ **A change back while a fade is running turns that fade round**
    /// rather than resetting anything: the voicing on its way out is still
    /// warm, and starting it from silence would be the click the fade is for.
    fn follow_model(&mut self) {
        let wanted = self.wanted();
        if wanted == self.current {
            return;
        }
        if self.leaving == Some(wanted) {
            self.fade_left = self.fade_len - self.fade_left;
        } else {
            self.fade_left = self.fade_len;
            if let Some(amp) = self.amps.get_mut(wanted) {
                amp.reset();
            }
        }
        self.leaving = Some(self.current);
        self.current = wanted;
    }
}

impl StockDevice for GuitarAmp {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let block = max_block.max(1);
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation)]
        let rate = sample_rate as f32;
        self.amps = vec![
            Amp::new(Voice::Crunch, rate, block),
            Amp::new(Voice::HighGain, rate, block),
        ];
        self.scratch = [vec![0.0; block], vec![0.0; block]];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODEL_FADE_S * sample_rate).round().max(1.0) as usize;
        self.fade_len = fade;
        self.input.prepare(sample_rate);
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        // ⛔ CRD16: a recalled Model is where the amp starts, not a fade to it.
        self.land();
        self.input
            .jump(level::from_db(self.params.get(guitar::INPUT)));
        self.output
            .jump(level::from_db(self.params.get(guitar::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ The oversampler's round trip, the same for both voicings — so a
        // Model change never moves the track. The cabinet's filters after it
        // are phase, not latency, as `Wavelyne Amp Head`'s transformer is.
        wavelyne_amp::LATENCY
    }

    fn reset(&mut self) {
        for amp in &mut self.amps {
            amp.reset();
        }
        // ⚠ A reset is a recall, so no fade is owed to anybody. (The scratch
        // needs no emptying: a fade copies into it before reading it.)
        self.land();
    }

    /// ⛔⛔ **ITS CARD IS THE AMP'S TONE** — TASK-387 (its review's R2-4):
    /// `wavelyne_amp::response_db_at`, every filter the voicing the Model
    /// control asks for runs, at the prepared rate.
    ///
    /// ▶ It drew a transfer curve, measured with a 50 Hz sine under the amp's
    /// 90/150 Hz high-pass and its cabinet's 80 Hz one, and through filters
    /// whose phase made the "curve" a loop: a flat line a twentieth of the
    /// height of what went in. ⚠ The gain staging is not in the curve — see
    /// `wavelyne_amp::response_db_at` — and `every_curve_a_device_draws_is_
    /// the_curve_it_applies` holds the shape to the device heard.
    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        let voice = if self.wanted() == 0 {
            Voice::Crunch
        } else {
            Voice::HighGain
        };
        #[allow(clippy::cast_possible_truncation)]
        let rate = self.sample_rate as f32;
        Some(wavelyne_amp::response_db_at(voice, rate, freq_hz))
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.amps.len() < 2 {
            return;
        }
        self.follow_model();
        self.input
            .set(level::from_db(self.params.get(guitar::INPUT)));
        self.output
            .set(level::from_db(self.params.get(guitar::OUTPUT)));

        let frames = block.frames();
        let room = self.scratch[0].len().max(1);
        let [left, right] = &mut block.lanes;
        let mut start = 0;
        // ⚠ In pieces no longer than the scratch, so a fade survives a block
        // longer than the one prepared for. The amp is the same bits however it
        // is split, and every glide here moves per sample.
        while start < frames {
            let end = (start + room).min(frames);
            let n = end - start;
            let (l, r) = (&mut left[start..end], &mut right[start..end]);
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let trim = self.input.advance();
                *a *= trim;
                *b *= trim;
            }
            if let Some(leaving) = self.leaving {
                let [sl, sr] = &mut self.scratch;
                sl[..n].copy_from_slice(l);
                sr[..n].copy_from_slice(r);
                self.amps[leaving].process_f64(&mut sl[..n], &mut sr[..n]);
            }
            self.amps[self.current].process_f64(l, r);
            if self.leaving.is_some() {
                #[allow(clippy::cast_precision_loss)]
                let whole = self.fade_len as f64;
                let [sl, sr] = &self.scratch;
                for ((a, b), (from_l, from_r)) in l
                    .iter_mut()
                    .zip(r.iter_mut())
                    .zip(sl[..n].iter().zip(&sr[..n]))
                {
                    if self.fade_left == 0 {
                        break;
                    }
                    // ⛔ The leaving voicing's share, from all of it on the
                    // first sample after the change down to nothing.
                    #[allow(clippy::cast_precision_loss)]
                    let share = self.fade_left as f64 / whole;
                    *a = share.mul_add(from_l - *a, *a);
                    *b = share.mul_add(from_r - *b, *b);
                    self.fade_left -= 1;
                }
                if self.fade_left == 0 {
                    self.leaving = None;
                }
            }
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let trim = self.output.advance();
                *a *= trim;
                *b *= trim;
            }
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::amp::test_util::device;
    use crate::testing::GATE_RATE;

    // ── Wavelyne Guitar Amp — TASK-379 ───────────────────────────────────────────────

    /// The Wavelyne Guitar Amp in `model` (0 Crunch, 1 High Gain), settled there as a
    /// recalled project would be.
    fn guitar_amp(model: f64) -> Box<dyn StockDevice> {
        let mut amp = device("guitar_amp");
        amp.set_param(guitar::MODEL, model);
        amp.settle();
        amp
    }

    /// `input` through `wavelyne-amp`'s own `voice` in one go: the reference
    /// every Wavelyne Guitar Amp test is held to.
    fn handscores(voice: Voice, input: &[f64]) -> Vec<f64> {
        #[allow(clippy::cast_possible_truncation)]
        let mut amp = Amp::new(voice, GATE_RATE as f32, 512);
        let (mut left, mut right) = (input.to_vec(), input.to_vec());
        amp.process_f64(&mut left, &mut right);
        left
    }

    /// A held note with something on top: 110 Hz and its octave.
    fn note(frames: usize) -> Vec<f64> {
        let low = crate::testing::sine(110.0, 0.18, frames, GATE_RATE);
        let high = crate::testing::sine(220.0, 0.07, frames, GATE_RATE);
        low.iter().zip(&high).map(|(a, b)| a + b).collect()
    }

    /// Bit for bit the same.
    fn same_bits(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    #[test]
    fn the_guitar_amp_is_handscores_amp_and_adds_nothing_at_unity() {
        // ⛔⛔ **A thin host, never a second opinion.** At 0 dB in and out, what
        // comes out is `wavelyne-amp`'s own output bit for bit — the amp the
        // rock guitars played through in Freally Handscore — in 441-frame host
        // blocks against the reference's one long one.
        let input = note(24_000);
        for (model, voice) in [(0.0, Voice::Crunch), (1.0, Voice::HighGain)] {
            let heard = crate::testing::render(guitar_amp(model).as_mut(), &input, 441);
            assert!(
                same_bits(&heard, &handscores(voice, &input)),
                "{voice:?}: the device is not Handscore's amp"
            );
        }
    }

    #[test]
    fn a_model_change_crossfades_from_the_voicing_heard_to_the_one_asked_for() {
        // ⛔ **Two amps, so a hard switch is a step in the waveform.** The change
        // is a 10 ms blend: its first sample all the voicing that was heard, its
        // middle half of each, and after it the new voicing alone — started
        // from rest, exactly. See `MODEL_FADE_S`.
        let input = note(9_600);
        let switch = 4_800;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODEL_FADE_S * GATE_RATE).round() as usize;
        let mut amp = guitar_amp(0.0);
        let mut heard = crate::testing::render(amp.as_mut(), &input[..switch], 480);
        amp.set_param(guitar::MODEL, 1.0);
        heard.extend(crate::testing::render(amp.as_mut(), &input[switch..], 480));

        let crunch = handscores(Voice::Crunch, &input);
        let high = handscores(Voice::HighGain, &input[switch..]);
        assert!(
            same_bits(&heard[..switch], &crunch[..switch]),
            "before the change it was not the Crunch"
        );
        assert!(
            (heard[switch] - crunch[switch]).abs() < 1e-12,
            "the first sample after the change is not the voicing that was heard"
        );
        let mid = fade / 2;
        #[allow(clippy::cast_precision_loss)]
        let leaving = (fade - mid) as f64 / fade as f64;
        let blend = leaving.mul_add(crunch[switch + mid] - high[mid], high[mid]);
        assert!(
            (heard[switch + mid] - blend).abs() < 1e-12,
            "midway it was {} and the blend is {blend}",
            heard[switch + mid]
        );
        assert!(
            same_bits(&heard[switch + fade..], &high[fade..]),
            "after the fade it is not the High Gain, from rest"
        );
        // ⚠ The presence half: the two voicings really differ across the fade,
        // or every assertion above holds of a switch that changed nothing.
        let apart = (0..fade).fold(0.0_f64, |most, i| {
            most.max((crunch[switch + i] - high[i]).abs())
        });
        assert!(apart > 0.01, "the voicings differ by only {apart}");
    }

    #[test]
    fn a_change_back_mid_fade_turns_the_fade_round_rather_than_starting_over() {
        // ⚠ **The voicing on its way out is still warm**, and starting it again
        // from silence would be the click the fade exists to remove. Crunch, then
        // High Gain, then Crunch again 120 samples into the fade: the fade turns
        // round with 120 samples to go, and from there it is the Crunch that never
        // stopped, exactly.
        let input = note(9_600);
        let mut amp = guitar_amp(0.0);
        let mut heard = crate::testing::render(amp.as_mut(), &input[..4_800], 120);
        amp.set_param(guitar::MODEL, 1.0);
        heard.extend(crate::testing::render(
            amp.as_mut(),
            &input[4_800..4_920],
            120,
        ));
        amp.set_param(guitar::MODEL, 0.0);
        heard.extend(crate::testing::render(amp.as_mut(), &input[4_920..], 120));

        let crunch = handscores(Voice::Crunch, &input);
        assert!(
            same_bits(&heard[5_040..], &crunch[5_040..]),
            "after the fade turned round it is not the Crunch that never stopped"
        );
        assert!(
            heard[4_800..5_040]
                .iter()
                .zip(&crunch[4_800..5_040])
                .any(|(a, b)| (a - b).abs() > 1e-6),
            "the High Gain was never in the blend, so nothing turned round"
        );
    }

    #[test]
    fn output_trims_after_the_amp_and_input_drives_it_harder() {
        let input = note(24_000);
        let base = crate::testing::render(guitar_amp(0.0).as_mut(), &input, 480);

        // ⛔ **Output is a trim after the amp**: −6 dB is half the voltage, sample
        // for sample, and nothing else.
        let mut quieter = guitar_amp(0.0);
        quieter.set_param(guitar::OUTPUT, -6.0);
        quieter.settle();
        let quiet = crate::testing::render(quieter.as_mut(), &input, 480);
        let trim = level::from_db(-6.0);
        for (a, b) in quiet.iter().zip(&base) {
            assert!((a - b * trim).abs() < 1e-12, "{a} is not {b} at -6 dB");
        }

        // ⛔ **Input is how hard the amp is hit, not a volume knob**: the same
        // note 12 dB hotter comes out far less than 12 dB louder — measured, a
        // quarter of a decibel, because a held note at this level already has
        // the Crunch at its ceiling — and it comes out a different wave.
        let mut hotter = guitar_amp(0.0);
        hotter.set_param(guitar::INPUT, 12.0);
        hotter.settle();
        let hot = crate::testing::render(hotter.as_mut(), &input, 480);
        let rms = |x: &[f64]| {
            #[allow(clippy::cast_precision_loss)]
            let n = x.len() as f64;
            (x.iter().map(|v| v * v).sum::<f64>() / n).sqrt()
        };
        let rise = 20.0 * (rms(&hot) / rms(&base)).log10();
        assert!(
            rise.abs() < 6.0,
            "12 dB more in gave {rise:.2} dB more out, which is a volume knob"
        );
        // ⚠ The presence half: a trim that did nothing passes the line above.
        let changed = hot
            .iter()
            .zip(&base)
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        assert!(
            changed > 0.01,
            "12 dB more in changed the wave by {changed}"
        );
    }
}
