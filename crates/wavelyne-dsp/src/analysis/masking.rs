//! ⛔⛔ **THE MASKING RADAR — which two tracks are fighting, and in which band.**
//!
//! FR-037, § F-16. iZotope charges for this and leans on machine learning.
//! ⛔ **Ours is arithmetic**, it ships in the box, and the tooltip says exactly
//! what it is: an overlap calculation between two tracks' band energies.
//!
//! # ⛔ The formula, written out, because a score nobody can explain is a model
//!
//! For each pair of tracks and each of the 31 third-octave bands:
//!
//! 1. Each track's band energy is the sum of its spectrum's power across the
//!    bins whose centre frequency falls in that band.
//! 2. **Agreement** — how alike the two energies are — is
//!    `2·√(pa·pb) / (pa + pb)`. That is 1 when they are equal and falls towards
//!    0 as one dominates. ⚠ It is the ratio of the geometric to the arithmetic
//!    mean, and it is the "weighted by their relative level" half of § F-16:
//!    a kick 30 dB above a pad is not being masked by it.
//! 3. **Presence** ramps 0 → 1 as the *quieter* of the two rises from
//!    [`FLOOR_DB`] to [`REFERENCE_DB`]. ⛔ Without it two silent tracks agree
//!    perfectly and the whole matrix lights up.
//! 4. The score is `agreement × presence`, then smoothed towards its new value
//!    with a one-pole whose time constant is [`SMOOTHING_SECONDS`].
//!
//! A **collision** is a pair-band whose smoothed score has been over
//! [`COLLISION_SCORE`] for longer than [`HOLD_SECONDS`].
//!
//! # ⛔ What this module does NOT do
//!
//! - It never touches the audio thread. It is handed windows that a
//!   [`crate::ring::SampleRing`] captured and is stepped from a worker.
//! - It never allocates while running. Every buffer is sized in [`Radar::new`].
//! - It never changes a parameter. § F-16: *Suggest* proposes and the producer
//!   accepts, and that acceptance lives far above this file.
//! - ⛔ It never reports "no collision" for a track it has not heard. A track
//!   nothing has written for is [`Presence::Unknown`], and the matrix must draw
//!   that differently from a clean pair — see [[lesson-a-correction-only-subtracts]],
//!   where a panel said "Shared" over a stream it had never asked about.

use super::{band_of, BANDS};

/// ⛔ **Below this, a band is silence and cannot collide with anything.**
///
/// ⚠ −80 dBFS is far under anything audible in a mix and well above the noise a
/// 4096-point transform produces on digital silence, so a muted track scores
/// zero rather than agreeing perfectly with every other muted track.
pub const FLOOR_DB: f64 = -80.0;

/// ⚠ Where presence reaches 1. −20 dBFS in a third-octave band is a part that is
/// properly in the mix rather than incidental.
pub const REFERENCE_DB: f64 = -20.0;

/// ⚠ § F-16: *"smoothed over ~1 s"*. The radar answers what is happening in the
/// arrangement, not in one 4096-sample window.
pub const SMOOTHING_SECONDS: f64 = 1.0;

/// ⚠ How long a score must hold before it is called a collision. A cymbal and a
/// hi-hat agreeing for one frame is not two parts fighting.
pub const HOLD_SECONDS: f64 = 1.5;

/// ⚠ The score a pair-band must beat to be a collision. Reached when two parts
/// are within a few dB of each other and both properly present.
pub const COLLISION_SCORE: f64 = 0.6;

/// ⛔ **Whether a track's answer means anything yet.**
///
/// ⚠ **`Unknown` is not `Clean`, and conflating them is the recorded failure
/// this enum exists to prevent.** A track that is muted, not yet rendered, or
/// past the end of the tap bank has produced no audio for the radar to read —
/// and drawing that as "these two do not clash" is a claim nobody measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// Nothing has ever been written for this track. Draw it as unknown.
    Unknown,
    /// Audio arrived and was analysed.
    Heard,
}

/// One track's energy per band, in dBFS.
#[derive(Clone, Debug)]
pub struct BandEnergies {
    /// dBFS per band. [`FLOOR_DB`] where there is nothing.
    pub db: [f64; BANDS],
    /// Whether this track has been heard at all.
    pub presence: Presence,
}

impl Default for BandEnergies {
    fn default() -> Self {
        Self {
            db: [FLOOR_DB; BANDS],
            presence: Presence::Unknown,
        }
    }
}

impl BandEnergies {
    /// ⛔ **Reduces a spectrum to band energies, summing RAW POWER.**
    ///
    /// ⚠ **Decibels do not add**, so this sums power and converts once at the
    /// end. Two bins at −40 dB carry twice the power of one, which is −37 dB and
    /// not −80.
    ///
    /// ⛔⛔ **It must be [`crate::fft::Analyser::bins_power`] and NOT
    /// `bins_db`.** Each entry of `bins_db` is the power of the whole main lobe
    /// around that bin, so neighbouring entries share the same power and adding a
    /// range counts it many times over — and because the over-count scales with
    /// how many bins a band holds, WIDER BANDS READ LOUDER FOR NOTHING. A 125 Hz
    /// tone reduced through `bins_db` reports loudest in the 160 Hz band. That
    /// was a real defect in the first version of this function and
    /// `a_tone_lands_in_the_band_it_belongs_to` is the gate that caught it.
    ///
    /// `calibration` is the analyser's, and `bin_hz(i)` gives each bin's centre
    /// frequency.
    pub fn fill(&mut self, bins_power: &[f64], calibration: f64, bin_hz: impl Fn(usize) -> f64) {
        let mut power = [0.0_f64; BANDS];
        for (index, &p) in bins_power.iter().enumerate() {
            if !p.is_finite() || p <= 0.0 {
                continue;
            }
            let Some(band) = band_of(bin_hz(index)) else {
                continue;
            };
            power[band] += p;
        }
        for (slot, &p) in self.db.iter_mut().zip(power.iter()) {
            // ⚠ `power_to_db` rather than `10·log10` written out again: it is the
            // one place in the crate that decides what "too quiet to have a
            // decibel value" means, and a second answer here would put the
            // radar's floor somewhere the meters' floor is not.
            *slot = crate::level::power_to_db(p * calibration).max(FLOOR_DB);
        }
        // ⛔⛔ **HEARD MEANS THERE WAS SOMETHING TO HEAR.**
        //
        // ⚠ This set `Heard` unconditionally, so a **silent** track — muted, or
        // simply not playing yet — read as heard the instant its channel was
        // rendered, and the matrix reported it as having nothing in common with
        // anything. ⛔ That is the *"a correction only ever subtracts"* defect
        // this whole presence flag exists to prevent: "we listened and there is
        // no clash" and "there was nothing to listen to" are different claims,
        // and only one of them is a measurement.
        //
        // ▶ A window whose every band sits on the floor carries no audio. The
        // slot stays `Unknown` and the panel draws it as not heard yet.
        if self.db.iter().any(|db| *db > FLOOR_DB) {
            self.presence = Presence::Heard;
        }
    }
}

/// ⛔ **How alike two band energies are, 0 to 1.**
///
/// `2·√(pa·pb) / (pa + pb)` — the geometric mean over the arithmetic mean. 1
/// when equal, falling as one dominates. ⚠ Scale-free by construction, which is
/// what makes it a statement about the RELATIONSHIP rather than about level.
#[must_use]
pub fn agreement(a_db: f64, b_db: f64) -> f64 {
    let pa = 10.0_f64.powf(a_db / 10.0);
    let pb = 10.0_f64.powf(b_db / 10.0);
    let sum = pa + pb;
    if sum <= 0.0 {
        return 0.0;
    }
    (2.0 * (pa * pb).sqrt() / sum).clamp(0.0, 1.0)
}

/// ⛔ **How much the QUIETER of the two is actually in the mix, 0 to 1.**
///
/// ⚠ The quieter one, deliberately: masking is about the part that is being
/// buried, and a loud kick against a silent pad is not a collision however well
/// the two "agree".
#[must_use]
pub fn presence_weight(a_db: f64, b_db: f64) -> f64 {
    let quieter = a_db.min(b_db);
    ((quieter - FLOOR_DB) / (REFERENCE_DB - FLOOR_DB)).clamp(0.0, 1.0)
}

/// The instantaneous, unsmoothed score for one pair in one band.
#[must_use]
pub fn score(a_db: f64, b_db: f64) -> f64 {
    agreement(a_db, b_db) * presence_weight(a_db, b_db)
}

/// ⛔ **A pair-band that has been over the threshold long enough to name.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collision {
    /// The lower track index of the pair.
    pub a: usize,
    /// The higher track index of the pair.
    pub b: usize,
    /// Which band they are fighting in.
    pub band: usize,
    /// The smoothed score, 0 to 1.
    pub score: f64,
}

/// ⛔ **The radar's running state — one smoothed score per pair per band.**
///
/// ⚠ Allocated once, in [`Radar::new`], and never again. § F-16 puts this on an
/// analysis thread rather than the audio thread, but a per-frame allocation on
/// any thread in this product is a defect: `Analyser::new` allocates five
/// vectors and it is the caller's job to build them once and keep them.
pub struct Radar {
    tracks: usize,
    /// Smoothed score per (pair, band), indexed by [`Self::at`].
    smoothed: Vec<f64>,
    /// Seconds each pair-band has been over [`COLLISION_SCORE`].
    held: Vec<f64>,
}

impl Radar {
    /// Builds a radar for `tracks` tracks. Allocates; call once.
    #[must_use]
    pub fn new(tracks: usize) -> Self {
        let pairs = tracks * tracks;
        Self {
            tracks,
            smoothed: vec![0.0; pairs * BANDS],
            held: vec![0.0; pairs * BANDS],
        }
    }

    /// How many tracks this radar was built for.
    #[must_use]
    pub const fn tracks(&self) -> usize {
        self.tracks
    }

    const fn at(&self, a: usize, b: usize, band: usize) -> usize {
        (a * self.tracks + b) * BANDS + band
    }

    /// ⛔ **Advances every pair by `dt` seconds against fresh band energies.**
    ///
    /// ⚠ `energies` is indexed by track. A track whose [`BandEnergies::presence`]
    /// is [`Presence::Unknown`] is skipped entirely rather than treated as
    /// silence — see the note on [`Presence`].
    ///
    /// ⛔ **The upper triangle only.** A pair is unordered, and scoring both
    /// `(a, b)` and `(b, a)` would double the work and let the two disagree.
    pub fn advance(&mut self, energies: &[BandEnergies], dt: f64) {
        let n = self.tracks.min(energies.len());
        // ⚠ A one-pole towards the new value. `dt` comes from the worker, so a
        // slow tick smooths over the same WALL-CLOCK second rather than the same
        // number of frames — a smoother defined in frames would change meaning
        // when the machine got busy, which is exactly when a producer looks.
        let alpha = (dt / SMOOTHING_SECONDS).clamp(0.0, 1.0);
        for a in 0..n {
            if energies[a].presence == Presence::Unknown {
                continue;
            }
            for b in (a + 1)..n {
                if energies[b].presence == Presence::Unknown {
                    continue;
                }
                for band in 0..BANDS {
                    let fresh = score(energies[a].db[band], energies[b].db[band]);
                    let index = self.at(a, b, band);
                    let was = self.smoothed[index];
                    let now = was + (fresh - was) * alpha;
                    self.smoothed[index] = now;
                    self.held[index] = if now > COLLISION_SCORE {
                        self.held[index] + dt
                    } else {
                        0.0
                    };
                }
            }
        }
    }

    /// The smoothed score for one pair-band, 0 to 1.
    #[must_use]
    pub fn score_of(&self, a: usize, b: usize, band: usize) -> f64 {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        self.smoothed
            .get(self.at(a, b, band))
            .copied()
            .unwrap_or(0.0)
    }

    /// ⛔ **The worst band for a pair, and its score** — what a matrix cell draws.
    /// `None` when no band scores anything at all.
    ///
    /// ⚠ **`None` rather than `(0, 0.0)`, and that is the point.** A pair with
    /// nothing in common scores zero in every band, and the obvious version of
    /// this function returns band 0 by default — which a caller cannot tell apart
    /// from "the 20 Hz band is where these two fight, very slightly". ⛔ The
    /// matrix would then name a band for every clean pair in the session. Two
    /// adjacent third-octave tones is the case that found this: they genuinely do
    /// not overlap, so every band is zero, and the honest answer is *no band*.
    #[must_use]
    pub fn worst_band(&self, a: usize, b: usize) -> Option<(usize, f64)> {
        let mut worst: Option<(usize, f64)> = None;
        for band in 0..BANDS {
            let s = self.score_of(a, b, band);
            if s > 0.0 && worst.is_none_or(|(_, best)| s > best) {
                worst = Some((band, s));
            }
        }
        worst
    }

    /// ⛔ **Every pair-band held over the threshold for longer than
    /// [`HOLD_SECONDS`]**, worst first.
    ///
    /// ⚠ Allocates a result vector — this is called when a producer opens the
    /// panel, not on the analysis tick.
    #[must_use]
    pub fn collisions(&self) -> Vec<Collision> {
        let mut out = Vec::new();
        for a in 0..self.tracks {
            for b in (a + 1)..self.tracks {
                for band in 0..BANDS {
                    let index = self.at(a, b, band);
                    if self.held[index] >= HOLD_SECONDS {
                        out.push(Collision {
                            a,
                            b,
                            band,
                            score: self.smoothed[index],
                        });
                    }
                }
            }
        }
        out.sort_by(|x, y| {
            y.score
                .partial_cmp(&x.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        out
    }
}
