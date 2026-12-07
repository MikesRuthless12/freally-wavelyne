//! ⛔⛔ **THE ANALYSIS SIDE OF THE MASKING RADAR** — TASK-123, § F-16.
//!
//! ▶ The audio thread drops blocks into [`wavelyne_audio::taps::Taps`] and forgets
//! about them. This is what picks them up: one transform per watched track, a
//! third-octave reduction, and [`Radar::advance`]. It runs on its own thread and
//! **never** on the audio thread.
//!
//! # ⛔ Everything is allocated once
//!
//! [`wavelyne_dsp::fft::Analyser::new`] allocates five vectors. One per watched
//! track, built when the radar is switched on and kept for the life of the
//! worker — a `new` per tick would allocate ~thirty-two analysers a second on a
//! thread that is meant to be cheap enough to leave running.
//!
//! # ⛔ A track nobody has heard is UNKNOWN, not clean
//!
//! [`wavelyne_dsp::ring::ReadResult::filled`] is **always** the length of the
//! buffer handed in — zeros included — so it cannot tell a ring that has never
//! been written from one full of silence. `cursor == 0` is the honest signal, and
//! a slot at zero is left [`Presence::Unknown`] so the matrix draws it as unknown
//! rather than reporting that it does not clash with anything.

use wavelyne_audio::taps::Taps;
use wavelyne_dsp::analysis::masking::{BandEnergies, Presence, Radar};
use wavelyne_dsp::fft::Analyser;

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
    /// ⛔ **That band's centre frequency, for the label.** `0` when no band is
    /// implicated, which only happens on a cell that is `known: false` — the
    /// panel draws those as unheard and never reads this.
    ///
    /// ⚠ **The band INDEX used to travel beside this and nothing read it.** The
    /// panel labels a cell in hertz; an ISO band number is an implementation
    /// detail of the reduction. It is still computed — it is how `colliding` is
    /// matched — it just does not cross the wire.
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

impl MaskingView {
    /// ⛔ **The radar switched off.**
    ///
    /// ⚠ **One place, because it was written out by hand in three.** A literal
    /// per call site is a field that gets added to the struct and forgotten in
    /// two of them — and the field most likely to be forgotten is the one that
    /// says a number is not to be trusted.
    #[must_use]
    pub fn off() -> Self {
        Self {
            on: false,
            behind: 0,
            dropped: 0,
            slots: 0,
            cells: Vec::new(),
        }
    }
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

    /// ⛔ **One tick: read every tap, transform it, advance the radar by `dt`.**
    ///
    /// ⚠ `dt` is wall-clock seconds since the last step, not a frame count, so
    /// the smoothing means the same thing when the machine is busy — which is
    /// exactly when a producer looks at this.
    pub fn step(&mut self, taps: &Taps, radar: &mut Radar, dt: f64) {
        self.behind = 0;
        for slot in 0..self.analysers.len() {
            // ⛔ **Ask before copying.** One atomic load says whether this slot
            // has anything new; the read below copies 4,096 samples. Doing it
            // the other way round memcpy'd the whole bank every tick and then
            // threw most of it away — at thirty-two slots and ten ticks a second
            // that is ~5 MB/s moved to answer a question a `u64` answers.
            let Some(written) = taps.written(slot) else {
                continue;
            };
            // ⛔ Nothing has ever been written here. Leave it Unknown — see the
            // module header for why `filled` cannot answer this.
            if written == 0 {
                self.energies[slot] = BandEnergies::default();
                continue;
            }
            // ⚠ Nothing new since the last look: keep the previous reduction
            // rather than re-transforming the same samples, which would only cost
            // CPU to produce the same answer.
            if written == self.cursors[slot] {
                continue;
            }
            let Some(read) = taps.read(slot, &mut self.window, self.cursors[slot]) else {
                continue;
            };
            if read.skipped > 0 {
                self.behind += 1;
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
        // ⛔⛔ **ONLY SLOTS THE SESSION ACTUALLY USES.**
        //
        // ▶ `slots` is the BANK size — `MAX_RADAR_CHANNELS`, always 32, whatever
        // the session holds. A four-track session leaves twenty-eight rings
        // untouched, and a pair of untouched slots is `known: false` with no
        // band. ⛔ So the fix for the inverted skip below, on its own, emitted
        // **490 phantom cells** — `Slot 12 · Slot 19 — not heard yet` — five
        // times a second, and buried the six real pairs under them.
        //
        // ⚠ `written > 0` is the honest signal that a slot exists: the audio
        // thread pushes every rendered channel, silent or not, so a track that
        // is present has a written ring and a slot past the session never does.
        // It is the same signal `step` uses to leave a slot Unknown.
        let live: Vec<usize> = (0..slots)
            .filter(|slot| taps.written(*slot).is_some_and(|written| written > 0))
            .collect();
        for (index, &a) in live.iter().enumerate() {
            for &b in &live[index + 1..] {
                let known = self.presence_of(a) == Presence::Heard
                    && self.presence_of(b) == Presence::Heard;
                let worst = radar.worst_band(a, b);
                // ⛔⛔ **THIS TEST WAS THE WRONG WAY ROUND AND IT COST BOTH
                // HALVES OF THE FEATURE.**
                //
                // ▶ It read `!known && worst.is_none()`, so:
                //   1. every **clean, heard** pair was emitted as a zero — all
                //      496 of them for a 32-track session, ten times a second,
                //      against a header that promises exactly the opposite; and
                //   2. every **unheard** pair was DROPPED, because nothing has
                //      been heard means no band scores above zero. Those are
                //      precisely the cells [[lesson-a-correction-only-subtracts]]
                //      exists for: a pair nobody has listened to must read as
                //      unknown, and instead it did not appear at all — which the
                //      panel draws as clean.
                //
                // ⚠ A cell earns its place by having something to SAY: a band is
                // implicated, or a side has not been heard.
                if known && worst.is_none() {
                    continue;
                }
                let (band, score) = worst.map_or((None, 0.0), |(band, score)| (Some(band), score));
                let centre_hz = band.map_or(0.0, |index| {
                    wavelyne_dsp::analysis::BAND_CENTRES_HZ
                        .get(index)
                        .copied()
                        .unwrap_or(0.0)
                });
                #[allow(clippy::cast_possible_truncation)]
                cells.push(MaskingCell {
                    a: a as u32,
                    b: b as u32,
                    centre_hz,
                    score,
                    known,
                    colliding: colliding
                        .iter()
                        .any(|c| c.a == a && c.b == b && Some(c.band) == band),
                });
            }
        }
        drop(live);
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
    use wavelyne_dsp::analysis::band_of;
    use wavelyne_dsp::analysis::masking::COLLISION_SCORE;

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
        // ⛔ **BOTH slots are rendered — one carries music, the other silence.**
        //
        // ⚠ This used to push slot 0 only, so slot 1 was not a track at all and
        // `view` (rightly) had no pair to report. The real half-known case is a
        // track that EXISTS and has not been heard: a muted part, or one that
        // has not come in yet. That is what a producer sees, and it must read
        // "not heard yet" rather than "does not clash with anything".
        let silence = vec![0.0_f32; WINDOW];
        for _ in 0..10 {
            taps.push(0, &block);
            taps.push(1, &silence);
            worker.step(&taps, &mut radar, 0.1);
        }
        assert_eq!(worker.presence_of(0), Presence::Heard);
        assert_eq!(
            worker.presence_of(1),
            Presence::Unknown,
            "a silent track was reported as heard"
        );
        let view = worker.view(&taps, &radar);
        assert!(view.on);
        // ⛔⛔ **THIS ASSERTION WAS VACUOUS AND THE BUG IT MISSED WAS THE ONE IT
        // WAS WRITTEN FOR.** `view` dropped every unheard pair, so `cells` was
        // EMPTY and the loop below asserted nothing at all — a green over a
        // panel that drew an unlistened pair as clean. ⚠ The count comes first
        // now, so an empty matrix can never pass again.
        assert_eq!(
            view.cells.len(),
            1,
            "the one pair in a two-slot session did not reach the panel"
        );
        for cell in &view.cells {
            assert!(
                !cell.known,
                "a pair with an unheard side was reported as known: {cell:?}"
            );
        }
    }

    #[test]
    fn a_clean_heard_pair_is_left_out_rather_than_sent_as_a_zero() {
        // ⛔ The other half of the same condition, and the reason the header
        // promises a sparse matrix. Two tracks seven octaves apart have nothing
        // to say to each other; a 32-track session emitting all 496 of those ten
        // times a second is ~200 KB/s of IPC to draw nothing.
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
        // ⚠ Both sides ARE heard — this is not the unknown case.
        assert_eq!(worker.presence_of(0), Presence::Heard);
        assert_eq!(worker.presence_of(1), Presence::Heard);
        assert!(
            worker.view(&taps, &radar).cells.is_empty(),
            "a clean pair was sent as a zero: {:?}",
            worker.view(&taps, &radar).cells
        );
    }

    #[test]
    fn empty_slots_in_the_bank_never_become_cells() {
        // ⛔⛔ **THE BANK IS ALWAYS 32 SLOTS; A SESSION IS NOT.**
        //
        // ▶ `masking_enable` builds the worker with `taps.slots()` —
        // `MAX_RADAR_CHANNELS`, whatever the session holds. A four-track session
        // leaves twenty-eight rings untouched, and an untouched pair is
        // `known: false` with no band. ⛔ Reporting those would put **490
        // phantom rows** — `Slot 12 · Slot 19 — not heard yet` — in front of a
        // producer five times a second and bury the six real pairs under them.
        //
        // ⚠ This is a full-size bank with only two slots fed, which is the
        // shipped shape. The other tests in this file build two-slot workers and
        // cannot see it.
        let taps = Taps::new();
        taps.set_enabled(true);
        let slots = taps.slots();
        assert!(slots >= 8, "a bank of {slots} cannot exercise this");
        let mut worker = MaskingWorker::new(slots, 48_000.0);
        let mut radar = Radar::new(slots);

        let block = tone(1_000.0, 0.1, WINDOW, 48_000.0);
        for _ in 0..40 {
            taps.push(0, &block);
            taps.push(1, &block);
            worker.step(&taps, &mut radar, 0.1);
        }

        let view = worker.view(&taps, &radar);
        assert_eq!(
            view.cells.len(),
            1,
            "a {slots}-slot bank with two live tracks produced {} cells",
            view.cells.len()
        );
        let cell = &view.cells[0];
        assert_eq!((cell.a, cell.b), (0, 1));
        assert!(cell.known, "the one live pair was not reported as heard");
    }

    #[test]
    fn a_session_wider_than_the_bank_says_so() {
        // ⛔ More tracks than the radar watches must be reported, not drawn as
        // clean — the same rule one level up from `Taps::dropped`.
        let taps = Taps::new();
        taps.set_enabled(true);
        let mut worker = MaskingWorker::new(2, 48_000.0);
        let mut radar = Radar::new(2);
        taps.push(wavelyne_audio::taps::MAX_RADAR_CHANNELS + 1, &[0.1; 128]);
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
