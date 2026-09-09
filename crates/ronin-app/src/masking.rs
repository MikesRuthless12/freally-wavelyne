//! ⛔⛔ **THE ANALYSIS SIDE OF THE MASKING RADAR** — TASK-123, § F-16.
//!
//! ▶ The audio thread drops blocks into [`ronin_audio::taps::Taps`] and forgets
//! about them. This is what picks them up: one transform per watched track, a
//! third-octave reduction, and [`Radar::advance`]. It runs on its own thread and
//! **never** on the audio thread.
//!
//! # ⛔ Everything is allocated once
//!
//! [`ronin_dsp::fft::Analyser::new`] allocates five vectors. One per watched
//! track, built when the radar is switched on and kept for the life of the
//! worker — a `new` per tick would allocate ~thirty-two analysers a second on a
//! thread that is meant to be cheap enough to leave running.
//!
//! # ⛔ A track nobody has heard is UNKNOWN, not clean
//!
//! [`ronin_dsp::ring::ReadResult::filled`] is **always** the length of the
//! buffer handed in — zeros included — so it cannot tell a ring that has never
//! been written from one full of silence. `cursor == 0` is the honest signal, and
//! a slot at zero is left [`Presence::Unknown`] so the matrix draws it as unknown
//! rather than reporting that it does not clash with anything.

use ronin_audio::taps::Taps;
use ronin_dsp::analysis::masking::{BandEnergies, Presence, Radar};
use ronin_dsp::fft::Analyser;

/// ⚠ The transform size. 4,096 at 48 kHz is ~11.7 Hz per bin, which resolves the
/// third-octave bands from about 100 Hz up; below that the bands are narrower
/// than a bin and several share one, which the reduction handles by summing
/// whatever falls in each.
pub const WINDOW: usize = 4_096;

/// ⛔ **One cell of the matrix** — a pair of meter slots and their worst band.
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MaskingCell {
    /// The lower meter slot of the pair.
    pub a: u32,
    /// The higher meter slot.
    pub b: u32,
    /// The worst band's index, or `null` when no band is implicated.
    pub band: Option<u32>,
    /// That band's centre frequency, for the label.
    pub centre_hz: f64,
    /// The smoothed score, 0 to 1.
    pub score: f64,
    /// ⛔ **False when either side has not been heard.** The matrix must draw
    /// this differently from a clean pair — "we have not listened" and "these do
    /// not clash" are different claims and only one of them is measured.
    pub known: bool,
    /// Whether the pair has been over the threshold long enough to name.
    pub colliding: bool,
}

/// ⛔ **What the Radar panel draws.**
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MaskingView {
    /// Whether the radar is running at all. § F-16: off by default.
    pub on: bool,
    /// ⚠ How many slots fell behind their ring on the last tick — the numbers
    /// are stale when this is not zero, and the panel says so.
    pub behind: u32,
    /// ⛔ How many blocks the audio thread could not tap because the session has
    /// more tracks than the bank watches. The panel says so rather than drawing
    /// those tracks as clean.
    pub dropped: u32,
    /// How many meter slots the bank covers.
    pub slots: u32,
    /// Every pair with something to say, worst first.
    pub cells: Vec<MaskingCell>,
}

/// ⛔ **One transform per watched track, plus the buffers they need.**
pub struct MaskingWorker {
    analysers: Vec<Analyser>,
    energies: Vec<BandEnergies>,
    window: Vec<f32>,
    cursors: Vec<u64>,
    /// ⛔ Slots whose ring reported samples it had already overwritten.
    behind: usize,
}

impl MaskingWorker {
    /// Builds the worker. ⛔ **Allocates — call once, off the audio thread.**
    #[must_use]
    pub fn new(slots: usize, sample_rate: f64) -> Self {
        let mut analysers = Vec::with_capacity(slots);
        for _ in 0..slots {
            analysers.push(Analyser::new(WINDOW, sample_rate));
        }
        Self {
            analysers,
            energies: vec![BandEnergies::default(); slots],
            window: vec![0.0; WINDOW],
            cursors: vec![0; slots],
            behind: 0,
        }
    }

    /// ⛔ **How many slots fell behind their ring on the last step.** Non-zero
    /// means the worker is not keeping up and the numbers are stale — the panel
    /// is entitled to say so rather than draw a confident matrix.
    #[must_use]
    pub const fn behind(&self) -> usize {
        self.behind
    }

    /// ⛔ **One tick: read every tap, transform it, advance the radar by `dt`.**
    ///
    /// ⚠ `dt` is wall-clock seconds since the last step, not a frame count, so
    /// the smoothing means the same thing when the machine is busy — which is
    /// exactly when a producer looks at this.
    pub fn step(&mut self, taps: &Taps, radar: &mut Radar, dt: f64) {
        self.behind = 0;
        for slot in 0..self.analysers.len() {
            let Some(read) = taps.read(slot, &mut self.window, self.cursors[slot]) else {
                continue;
            };
            // ⛔ Nothing has ever been written here. Leave it Unknown — see the
            // module header for why `filled` cannot answer this.
            if read.cursor == 0 {
                self.energies[slot] = BandEnergies::default();
                continue;
            }
            if read.skipped > 0 {
                self.behind += 1;
            }
            // ⚠ Nothing new since the last look: keep the previous reduction
            // rather than re-transforming the same samples, which would only cost
            // CPU to produce the same answer.
            if read.cursor == self.cursors[slot] {
                continue;
            }
            self.cursors[slot] = read.cursor;
            let analyser = &mut self.analysers[slot];
            analyser.push_window(&self.window);
            let calibration = analyser.calibration();
            self.energies[slot].fill(analyser.bins_power(), calibration, |index| {
                analyser.bin_frequency(index)
            });
        }
        radar.advance(&self.energies, dt);
    }

    /// Whether a slot has been heard at all — what the matrix draws UNKNOWN from.
    #[must_use]
    pub fn presence_of(&self, slot: usize) -> Presence {
        self.energies
            .get(slot)
            .map_or(Presence::Unknown, |e| e.presence)
    }

    /// ⛔ **The matrix, as the panel draws it.**
    ///
    /// ⚠ Only pairs worth drawing: one side unheard makes the cell `known:
    /// false`, and a pair with nothing in common is left out entirely rather
    /// than sent as a zero — a matrix of zeroes is a lot of bytes a second to
    /// say nothing.
    #[must_use]
    pub fn view(&self, taps: &Taps, radar: &Radar) -> MaskingView {
        let colliding = radar.collisions();
        let mut cells = Vec::new();
        let slots = self.analysers.len();
        for a in 0..slots {
            for b in (a + 1)..slots {
                let known = self.presence_of(a) == Presence::Heard
                    && self.presence_of(b) == Presence::Heard;
                let worst = radar.worst_band(a, b);
                // ⚠ Nothing heard and nothing found: not worth a cell.
                if !known && worst.is_none() {
                    continue;
                }
                let (band, score) = worst.map_or((None, 0.0), |(band, score)| {
                    #[allow(clippy::cast_possible_truncation)]
                    (Some(band as u32), score)
                });
                let centre_hz = band.map_or(0.0, |index| {
                    ronin_dsp::analysis::BAND_CENTRES_HZ
                        .get(index as usize)
                        .copied()
                        .unwrap_or(0.0)
                });
                #[allow(clippy::cast_possible_truncation)]
                cells.push(MaskingCell {
                    a: a as u32,
                    b: b as u32,
                    band,
                    centre_hz,
                    score,
                    known,
                    colliding: colliding
                        .iter()
                        .any(|c| c.a == a && c.b == b && Some(c.band as u32) == band),
                });
            }
        }
        cells.sort_by(|x, y| {
            y.score
                .partial_cmp(&x.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        #[allow(clippy::cast_possible_truncation)]
        MaskingView {
            on: taps.enabled(),
            behind: self.behind as u32,
            dropped: taps.dropped() as u32,
            slots: slots as u32,
            cells,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ronin_dsp::analysis::band_of;
    use ronin_dsp::analysis::masking::COLLISION_SCORE;

    fn tone(hz: f64, amplitude: f32, frames: usize, rate: f64) -> Vec<f32> {
        (0..frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = std::f64::consts::TAU * hz * n as f64 / rate;
                #[allow(clippy::cast_possible_truncation)]
                let sample = (f64::from(amplitude) * phase.sin()) as f32;
                sample
            })
            .collect()
    }

    #[test]
    fn a_slot_nothing_was_written_to_stays_unknown() {
        // ⛔⛔ The honest-signal gate, at the layer that decides what is drawn.
        let taps = Taps::new();
        taps.set_enabled(true);
        let mut worker = MaskingWorker::new(4, 48_000.0);
        let mut radar = Radar::new(4);
        worker.step(&taps, &mut radar, 0.1);
        for slot in 0..4 {
            assert_eq!(worker.presence_of(slot), Presence::Unknown, "slot {slot}");
        }
    }

    #[test]
    fn two_taps_carrying_the_same_tone_become_a_collision() {
        // ⛔ THE WHOLE CHAIN, driven end to end: real ring, real transform, real
        // radar. This is the gate that would go red if the audio thread stopped
        // pushing, if the worker stopped reading, or if the arithmetic broke.
        let taps = Taps::new();
        taps.set_enabled(true);
        let mut worker = MaskingWorker::new(2, 48_000.0);
        let mut radar = Radar::new(2);

        let block = tone(1_000.0, 0.1, WINDOW, 48_000.0);
        for _ in 0..40 {
            taps.push(0, &block);
            taps.push(1, &block);
            worker.step(&taps, &mut radar, 0.1);
        }

        assert_eq!(worker.presence_of(0), Presence::Heard);
        let (band, score) = radar
            .worst_band(0, 1)
            .expect("two live taps implicate a band");
        assert_eq!(
            Some(band),
            band_of(1_000.0),
            "the collision was put in band {band}"
        );
        assert!(score > COLLISION_SCORE, "the pair only reached {score}");
        assert!(
            radar.collisions().iter().any(|c| c.a == 0 && c.b == 1),
            "the pair never became a collision"
        );
    }

    #[test]
    fn taps_in_different_bands_do_not_collide() {
        let taps = Taps::new();
        taps.set_enabled(true);
        let mut worker = MaskingWorker::new(2, 48_000.0);
        let mut radar = Radar::new(2);

        let low = tone(80.0, 0.1, WINDOW, 48_000.0);
        let high = tone(8_000.0, 0.1, WINDOW, 48_000.0);
        for _ in 0..40 {
            taps.push(0, &low);
            taps.push(1, &high);
            worker.step(&taps, &mut radar, 0.1);
        }
        assert!(
            radar.collisions().is_empty(),
            "parts seven octaves apart collided: {:?}",
            radar.collisions()
        );
    }

    #[test]
    fn an_unheard_pair_is_never_reported_as_clean() {
        // ⛔⛔ THE RECORDED FAILURE, AT THE LAYER THE PANEL READS. A correction
        // only ever subtracts: a cell for two tracks nobody has listened to must
        // say `known: false`, never a confident zero. Slot 0 is fed and slot 1 is
        // not, so the pair is exactly the half-known case.
        let taps = Taps::new();
        taps.set_enabled(true);
        let mut worker = MaskingWorker::new(2, 48_000.0);
        let mut radar = Radar::new(2);
        let block = tone(1_000.0, 0.1, WINDOW, 48_000.0);
        for _ in 0..10 {
            taps.push(0, &block);
            worker.step(&taps, &mut radar, 0.1);
        }
        let view = worker.view(&taps, &radar);
        assert!(view.on);
        for cell in &view.cells {
            assert!(
                !cell.known,
                "a pair with an unheard side was reported as known: {cell:?}"
            );
        }
    }

    #[test]
    fn a_session_wider_than_the_bank_says_so() {
        // ⛔ More tracks than the radar watches must be reported, not drawn as
        // clean — the same rule one level up from `Taps::dropped`.
        let taps = Taps::new();
        taps.set_enabled(true);
        let mut worker = MaskingWorker::new(2, 48_000.0);
        let mut radar = Radar::new(2);
        taps.push(ronin_audio::taps::MAX_RADAR_CHANNELS + 1, &[0.1; 128]);
        worker.step(&taps, &mut radar, 0.1);
        assert_eq!(worker.view(&taps, &radar).dropped, 1);
    }

    #[test]
    fn nothing_is_heard_while_the_radar_is_off() {
        // ⛔ § F-16: off by default because it costs CPU. If the switch did not
        // reach the audio thread, this would read Heard.
        let taps = Taps::new();
        let mut worker = MaskingWorker::new(1, 48_000.0);
        let mut radar = Radar::new(1);
        let block = tone(1_000.0, 0.1, WINDOW, 48_000.0);
        for _ in 0..10 {
            taps.push(0, &block);
            worker.step(&taps, &mut radar, 0.1);
        }
        assert_eq!(worker.presence_of(0), Presence::Unknown);
    }
}
