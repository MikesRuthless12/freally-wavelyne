//! A loop's own length, and the tempo that implies (TASK-058I).
//!
//! ⛔⛔ **The roadmap costed this as a standalone measurement and it is not one.**
//! Checked in the code on 2026-08-14: for MIDI there was nothing to remove —
//! `smf_read::assemble` already derives bars from the notes and
//! `smf_read::section_length` already *is* the autocorrelate-at-candidate-lags
//! measurement the entry asks for. For audio there was no drag-in path at all.
//! So this is the audio half, built with TASK-058F because it needs its onsets,
//! and it reuses `section_length`'s shape rather than being a second
//! period-finder.
//!
//! ## The one thing audio has that MIDI does not
//!
//! **A duration that is exactly a whole number of bars.** A sample-pack loop is
//! sold as "4 bars at 140" and the file is cut to it — `Stargazer.wav` is
//! 15.966 s and its own MIDI arranges to 8 bars at 120 BPM, which is 16.000 s.
//! That is 0.2%. So the bar count and the tempo are *one* unknown, not two:
//! pick the bar count and the tempo follows from the length.
//!
//! ⚠ **Which leaves the octave problem, and nothing in the audio can solve it.**
//! Eight bars at 140 and four bars at 70 describe the same file, and every hit in
//! it lands on the grid either way. The session's tempo is the tie-break, which
//! is the same answer TASK-058E gave for MIDI — *"imports adopt the session tempo
//! and never claim one they did not read"* — applied to the one part of the
//! reading that is genuinely undecidable.
//!
//! ⚠ **And the producer keeps the override.** The bars chip is still theirs: a
//! producer who wants four when this says eight must not have to fight it.

use engine::pattern::{ticks_per_bar_of, PPQ};

use engine::context::SwingGrid;
use engine::humanize::{SWING_RANGE, SWING_STRAIGHT};

use super::onsets::Onset;

/// The loop periods [`collapse`] will fold a reading down to.
///
/// ⚠ **Includes 3, 6, 12 and 24** — not because of 3/4, which the meter handles,
/// but because a producer's loop is not always a power of two. A 12-bar blues and
/// a 6-bar turnaround are both ordinary and both would otherwise be read as the
/// nearest power of two at a tempo 33% wrong.
const BAR_CHOICES: &[u16] = &[1, 2, 3, 4, 6, 8, 12, 16, 24, 32];

/// The longest reading [`fit`] will consider, in bars.
///
/// ⛔⛔ **The tempo search walks every whole number up to this, and the ten
/// hand-picked [`BAR_CHOICES`] used to do both jobs.** They are two different
/// questions: `collapse` asks *"what does this loop repeat on"*, where a period
/// the file is not a multiple of is meaningless, while `fit` asks *"how many
/// bars long is this file"*, where **any** whole number is a legitimate answer.
/// Sharing one list silently made the second question unanswerable for every
/// count outside the first's ten.
///
/// ▶ **Measured on `audioTest/`, which is what found it.**
/// `EmberTestDrumsOnly.wav` is **23 bars at 127 BPM** — its true reading scores
/// 0.104 against an [`ALIGNED_ENOUGH`] of 0.12, so it was always there to be
/// found, and 23 is simply not one of the ten. Walking 1..=64 instead reads it
/// at **126.99997 BPM**, and across the other eleven files in the corpus
/// **nothing else changes at all**: `Stargazer.wav` still reads 8 bars at
/// 120.257, `StargazerBassOnly.wav` still 4 bars at 120, and the sustained
/// stems still decline to claim a tempo.
///
/// ⚠ **Sixty-four rather than unbounded**, because [`MIN_BPM`]/[`MAX_BPM`]
/// already discard the implausible readings and a longer file simply has more
/// candidates that survive the range check — the cost is linear and the
/// alignment score, not the list, is what rejects a wrong one.
const MAX_BARS: u16 = 64;

/// The slowest and fastest a candidate may imply and still be considered.
///
/// ⚠ Wide on purpose. Half-time trap is written at 140 and felt at 70, and
/// drum'n'bass is 174 — a narrower window would refuse the file rather than
/// misread it, which is worse.
const MIN_BPM: f32 = 55.0;
const MAX_BPM: f32 = 210.0;

/// How finely a bar is divided when a hit is placed on it.
///
/// ⚠ **96, so both duplets and triplets exist.** 96 = 2⁵·3: a sixteenth is 6
/// divisions, a sixteenth triplet is 4, a thirty-second is 3. A power of two
/// alone would make Mike's *"triplets being heard for hihats"* unrepresentable,
/// and the hat-roll rule in [`super::drums`] is written around exactly that.
///
/// ⚠ **It is also the timing this can honestly claim.** At 140 BPM one division
/// is 18 ms, so a hit is placed within 9 ms of where it was played — which is
/// about the error the onset detector has anyway, and well inside the 20–60 ms a
/// swung sixteenth is displaced by. Quantising harder would flatten the groove;
/// not quantising at all would present the smoother's own few milliseconds of
/// delay as a performance.
pub const DIVISIONS_PER_BAR: u32 = 96;

/// The tempo, meter and length a file was read as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub bpm: f32,
    pub bars: u16,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    /// Where beat one actually is, in seconds from the top of the file.
    ///
    /// ⛔⛔ **Without this the grid is right and every note is wrong.** A loop is
    /// cut with a little air in front of it, and the envelope smoothing adds a
    /// few milliseconds more — measured at **21 ms** on `Stargazer.wav`, which is
    /// a fifth of a sixteenth at 120 BPM. Every hit in the file is displaced by
    /// that constant, so a grid fitted without solving for it scores the *correct*
    /// tempo at 0.21 (random is 0.25) and rejects it. Solving for the phase first
    /// takes the same file to 0.07.
    pub offset_seconds: f32,
    /// Whether the tempo came off the file or off the session.
    ///
    /// ⛔ **Reported, because a grid nobody measured is not evidence.** Onsets on
    /// a sustained pad are where the smoother happened to turn around, not where
    /// anything was struck — none of the candidate tempos beat random on any of
    /// the four Anthem stems. Falling back to the session's tempo is the honest
    /// answer there, and [`super::vocal`] has to know not to weigh "this line sits
    /// off the grid" when the grid was invented.
    pub measured: bool,
    /// Where the second half of each swung pair actually lands, `0.5` = straight.
    ///
    /// ⛔⛔ **NOTHING MEASURED THIS UNTIL 2026-09-21, AND EVERY SWUNG NOTE WAS
    /// QUANTISED TO THE WRONG SLOT.** `humanize::swing_tick` *applies* swing when
    /// generating — the whole timeline warped, the first half of each pair
    /// stretched and the second compressed — and no reader ran the map backwards.
    /// So an off-eighth played at 0.62 of its pair was rounded to the nearest
    /// straight division, which at a 96-division grid is a different slot from
    /// the one it was played in. Mike, 2026-09-21: *"i also need that reader for
    /// the swing built so that the bass and melody parts are exact."*
    ///
    /// ⚠ **The same number the generator takes**, so a loop extracted here and
    /// re-swung there round-trips. [`Grid::tick_of`] inverts exactly
    /// `swing_tick`'s piecewise map rather than approximating it.
    pub swing: f32,
    /// Which subdivision carries the swing — eighths or sixteenths.
    pub swing_grid: SwingGrid,
}

impl Grid {
    /// A grid at a tempo the caller already knows, with beat one at zero.
    ///
    /// ⚠ For the case where nothing has to be inferred — a producer who has
    /// overridden the reading, and the tests, which would otherwise each carry
    /// their own copy of "and the offset is nought and yes it was measured".
    pub const fn at(bpm: f32, bars: u16, time_sig_num: u8, time_sig_den: u8) -> Self {
        Self {
            bpm,
            bars,
            time_sig_num,
            time_sig_den,
            offset_seconds: 0.0,
            measured: true,
            // ⚠ Straight, so every caller that never measured swing gets the
            // behaviour it had: the map below is the identity at 0.5.
            swing: SWING_STRAIGHT,
            swing_grid: SwingGrid::Sixteenth,
        }
    }

    /// Run a position back through [`humanize::swing_tick`]'s map, so a note
    /// played on a swung grid quantises to the slot it was *written* on.
    ///
    /// ⛔ **The exact inverse, not a nudge.** The forward map stretches the
    /// first half of each pair to `amount` and compresses the second into what
    /// is left; undoing it is that pair of lines solved for the input. A
    /// tolerance-based "snap to the nearer of straight or swung" would move
    /// notes that sit legitimately between them — a 32nd inside a swung eighth
    /// is carried by the warp, and must be carried back by its inverse.
    fn unswung_quarters(&self, quarters: f64) -> f64 {
        // ⚠ **Asked through [`Self::swung`]**, which is the one place the
        // straight test lives — including the range guard that stops a
        // nonsensical stored value dividing by zero here.
        if !self.swung() {
            return quarters;
        }
        let amount = f64::from(self.swing);
        let pair = pair_quarters(self.swing_grid);
        let position = quarters / pair;
        let index = position.floor();
        let warped = position - index;
        let within = if warped < amount {
            warped * (0.5 / amount)
        } else {
            0.5 + (warped - amount) * (0.5 / (1.0 - amount))
        };
        (index + within) * pair
    }

    /// How many quarter notes are in one bar of this meter.
    fn quarters_per_bar(&self) -> f64 {
        f64::from(self.time_sig_num) * 4.0 / f64::from(self.time_sig_den.max(1))
    }

    /// How long one bar of this is.
    ///
    /// ⚠ Derived from [`Self::quarters_per_bar`] rather than spelling the meter
    /// conversion a second time five lines away.
    pub fn bar_seconds(&self) -> f32 {
        let beats = f32::from(self.time_sig_num) * 4.0 / f32::from(self.time_sig_den.max(1));
        beats * 60.0 / self.bpm.max(1.0)
    }

    /// How many sixteenths are in one bar of this meter.
    pub fn sixteenths_per_bar(&self) -> u32 {
        (u32::from(self.time_sig_num) * 16 / u32::from(self.time_sig_den.max(1))).max(1)
    }

    /// Where a moment sits in the loop, in bars from beat one.
    fn bars_at(&self, seconds: f32) -> f32 {
        ((seconds - self.offset_seconds) / self.bar_seconds()).max(0.0)
    }

    /// Whether a feel was measured at all.
    ///
    /// ⛔⛔ **ONE PREDICATE, BECAUSE THREE LAYERS HAD INVENTED THREE EPSILONS.**
    /// `unswung_quarters` tested `1e-6`, `humanize::swing_tick` tests `1e-6`,
    /// and the page tested `0.01` — so a genuinely measured `0.505` was drawn as
    /// "straight" by the readout while the notes had *already* been un-swung by
    /// it. A float a reader has to threshold is a fact three callers will
    /// disagree about; asking here is what stops the fourth one picking a fourth
    /// number.
    fn swung(&self) -> bool {
        (0.01..=0.99).contains(&self.swing) && (self.swing - SWING_STRAIGHT).abs() > 1e-6
    }

    /// Where a moment sits in the loop, in bars, **with the swing map undone**.
    ///
    /// ⛔⛔ **THE UN-SWINGING LIVES HERE AND NOT IN `tick_of`, BECAUSE THREE
    /// READERS ASK THIS QUESTION AND ONLY ONE OF THEM WAS FIXED.** The first cut
    /// inverted the map inside `tick_of` alone, which left
    /// [`Self::sixteenth_of`] and [`Self::off_grid`] reading the raw straight
    /// grid — and those are not idle callers:
    ///
    /// 1. `drums::classify` (retired 2026-12-05) decided a hit's **lane** from `sixteenth_of` while
    ///    writing its **position** from `tick_of`. On a swung file the two
    ///    disagreed about which sixteenth the hit was on, so a backbeat could be
    ///    classified as an "a" and then written on the "and" — the two halves of
    ///    one classification contradicting each other, which is worse than both
    ///    being wrong together.
    /// 2. `vocal::assess` scores `off_grid` against `LOOSE_SHARE`. A swung
    ///    melody reads as permanently loose, and a line judged sung is **dropped
    ///    entirely** — so the feature would have deleted the very parts it was
    ///    built to place correctly.
    ///
    /// ▶ **So the primitive inverts, and everything derived from it inherits.**
    /// ⚠ [`Self::bars_at`] stays raw on purpose: `read_swing` measures *against*
    /// the straight grid, and a reader that un-swung first would be measuring
    /// its own output.
    fn straight_bars_at(&self, seconds: f32) -> f64 {
        let bars = f64::from(self.bars_at(seconds));
        // ⚠ **The common case pays nothing.** Every `Grid::at` caller and every
        // file `read_swing` finds no feel on is straight, and the map is the
        // identity there — so this skips the whole f64 detour on a path taken
        // once per note.
        if !self.swung() {
            return bars;
        }
        let per_bar = self.quarters_per_bar();
        self.unswung_quarters(bars * per_bar) / per_bar
    }

    /// The engine tick a moment in seconds lands on, quantised to
    /// [`DIVISIONS_PER_BAR`].
    pub fn tick_of(&self, seconds: f32) -> u32 {
        let per_bar = ticks_per_bar_of(self.time_sig_num, self.time_sig_den);
        let division = per_bar / DIVISIONS_PER_BAR.max(1);
        let divisions = (self.straight_bars_at(seconds) * f64::from(DIVISIONS_PER_BAR))
            .round()
            .max(0.0) as u32;
        divisions.saturating_mul(division.max(1))
    }

    /// Which sixteenth of the bar a moment falls on, `0..16` in 4/4.
    ///
    /// ⚠ The classifier's unit rather than the note's: *"snares on the 4 beat"*
    /// and *"16th-grid high-band"* are both statements about this number.
    pub fn sixteenth_of(&self, seconds: f32) -> u32 {
        let per_bar = self.sixteenths_per_bar();
        let index = (self.straight_bars_at(seconds) * f64::from(per_bar))
            .round()
            .max(0.0) as u32;
        index % per_bar
    }

    /// How far a moment sits from the nearest sixteenth, `0..0.5` of one.
    ///
    /// ⚠ Shared with [`super::vocal`], which asks exactly this of a note's
    /// unquantised start — and reads it as *looseness*, which is why it has to
    /// be measured after the swing is undone rather than before.
    pub fn off_grid(&self, seconds: f32) -> f32 {
        let steps = self.straight_bars_at(seconds) * f64::from(self.sixteenths_per_bar());
        (steps - steps.round()).abs() as f32
    }

    /// The whole clip, in ticks.
    pub fn total_ticks(&self) -> u32 {
        ticks_per_bar_of(self.time_sig_num, self.time_sig_den).saturating_mul(u32::from(self.bars))
    }
}

/// How far off the sixteenth grid a candidate's hits may average and still be
/// considered a fit, as a share of a sixteenth.
///
/// ⛔⛔ **An absolute threshold, not "within some factor of the best", and the
/// difference is a bug this had.** A relative cutoff systematically prefers the
/// *slowest* candidate: half the tempo is twice the bar, so the same five
/// milliseconds of detection error is half as far off the grid — a two-bar loop
/// at 140 scored 0.17 while reading the same file as one bar at 70 scored 0.08,
/// and the correct answer was thrown out for being 1.5× worse than a reading with
/// a coarser ruler.
///
/// ⚠ **And measured against SIXTEENTHS rather than [`DIVISIONS_PER_BAR`].** Tempo
/// is decided by where the beats are. At 140 BPM a sixteenth is 107 ms, so the
/// detector's own ~5 ms error is 5% of one — against a ninety-sixth it would be
/// 28%, which is most of the way to the 25% that randomly-placed hits score.
///
/// ⚠ **0.12, measured on `Stargazer.wav`.** Its true reading — 8 bars at 120 —
/// scores **0.068** and the best wrong one scores **0.135**; the four Anthem
/// stems, which are sustained instruments with no readable pulse, score 0.22–0.25
/// at every candidate. This sits between the three groups.
const ALIGNED_ENOUGH: f32 = 0.12;

/// How much better, in beats, one family's loud hits must sit on its beats
/// before the session no longer chooses between them: below it the hits cannot
/// tell the families apart, and the session decides as it does for an octave.
const FAMILY_TIE: f32 = 0.05;

/// What share of the hits the tempo is fitted to, strongest first.
///
/// ⛔⛔ **Half, and it is the difference between reading the tempo and not.** A
/// real loop's onset list is not its score: hat tails, room and the shoulders of
/// loud transients all clear the detection threshold, and they land wherever they
/// land. On `Stargazer.wav` the correct tempo scores **0.161** over all 208 hits
/// and **0.068** over the loudest 104 — the difference between "rejected as
/// unaligned" and "the clear winner". The quiet half is not noise in the audio; it
/// is the part of the audio that is not the beat.
const FITTED_SHARE: f32 = 0.5;

/// What share of the hits [`fit_free`] reads the tempo from when nothing fits
/// on [`FITTED_SHARE`]: the loudest quarter. In a mix the loud half is not all
/// beat — an 808's slow attack, a melody's notes and a voice clear it too, and
/// land tens of milliseconds off the sixteenths. See [`fit_free`] for what it
/// measured.
const LOUDEST_SHARE: f32 = 0.25;

/// Read the tempo and length of a loop `seconds` long from where its hits are.
///
/// `session_bpm` breaks the octave tie and nothing else.
pub fn fit(onsets: &[Onset], seconds: f32, session_bpm: f32, num: u8, den: u8) -> Grid {
    // ⛔⛔ **The meter is narrowed here, because it arrives from two untrusted
    // places.** `explorer_audio_split` reads it off bridge JSON, and `pins`
    // carries it in a **shared project file** — so `255/1` is a value this
    // function really can be handed. See [`division_ticks`] for what it used to
    // cost; this closes the door on the way in as well as at the sill.
    // ⚠ 32 and a power-of-two denominator up to 32 covers every meter written
    // down; `.max(1)` alone was never a range check.
    let (num, den) = (
        num.clamp(1, 32),
        den.clamp(1, 32).next_power_of_two().min(32),
    );
    let beats_per_bar = f32::from(num) * 4.0 / f32::from(den);
    // ⛔ **The engine's bound, not a fourth copy of it** (TASK-218). This was
    // the same predicate and the same 120.0 fallback as `midi.rs` (twice) and
    // `audio::render::tempo`, with the loose `> 0.0` those two had — and this
    // one feeds `Grid::bpm`, so an extracted clip would carry a tempo the file
    // writer would refuse to declare.
    let session_bpm = engine::midi::usable_tempo(session_bpm);

    // ⚠ **A file with nothing readable in it still has to answer**, and the honest
    // answer is the session's own tempo with the length rounded to bars at it —
    // nothing was measured, so `measured` says so and nothing is claimed.
    let adopt_session = || {
        let bar_seconds = beats_per_bar * 60.0 / session_bpm;
        Grid {
            bpm: session_bpm,
            bars: (seconds / bar_seconds)
                .round()
                .clamp(1.0, f32::from(u16::MAX)) as u16,
            time_sig_num: num,
            time_sig_den: den,
            offset_seconds: 0.0,
            measured: false,
            // ⚠ A grid nobody measured cannot have measured a feel either.
            swing: SWING_STRAIGHT,
            swing_grid: SwingGrid::Sixteenth,
        }
    };
    // ⚠ Load-bearing: `strengths[…]` below indexes into what this guarantees is
    // not empty.
    if onsets.len() < 2 {
        return adopt_session();
    }

    // ⛔ Fitted to the loudest half — see [`FITTED_SHARE`].
    let mut strengths: Vec<f32> = onsets.iter().map(|onset| onset.strength).collect();
    strengths.sort_by(f32::total_cmp);
    let floor = strengths[((strengths.len() as f32) * (1.0 - FITTED_SHARE)) as usize];
    let strong: Vec<&Onset> = onsets
        .iter()
        .filter(|onset| onset.strength >= floor)
        .collect();

    let sixteenths_per_bar = u32::from(num) * 16 / u32::from(den);
    // Every reading the loud hits fit: (bars, bpm, offset).
    let fitting: Vec<(u16, f32, f32)> = (1..=MAX_BARS)
        .filter_map(|bars| {
            // The whole point: the length and the bar count give the tempo.
            let bpm = f32::from(bars) * beats_per_bar * 60.0 / seconds.max(1.0e-3);
            if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
                return None;
            }
            let (offset, score) =
                misalignment(&strong, seconds / f32::from(bars), sixteenths_per_bar);
            (score <= ALIGNED_ENOUGH).then_some((bars, bpm, offset))
        })
        .collect();
    if fitting.is_empty() {
        return adopt_session();
    }

    // ⛔⛔ **The session breaks the OCTAVE tie and nothing else** — so the
    // readings are first sorted into octave families (120, 60 and 240 are one;
    // 90 and 180 are another), and **the beat** decides which family the loop is
    // in: where its loud hits fall against the beats of each reading. Four bars
    // at 120 is also three bars at 90 (and six at 180), and every hit lands on a
    // sixteenth either way — but at 120 the loud hits are *on* the beats, at 90
    // only one in four is. Letting the session choose among *all* the readings
    // that fit read a 120 loop at 90 in a 90 BPM session — 1.33× off, three bars
    // instead of four (Flipcopy's corpus, 2026-10-01).
    // ⚠ A family is judged by its best member, because within one family the
    // slower octave puts half the loud hits between its beats *by construction*
    // (a beat at 120 is an eighth at 60), and half-time is the session's call.
    // ▶ **A family is exact, not a tolerance:** the tempo is the bar count
    // times one constant (the length and the meter), so two readings are an
    // octave apart exactly when their counts are — when they share the count's
    // odd part (4 and 8 bars are one family; 3 and 6 another).
    let family = |bars: u16| bars >> bars.trailing_zeros();
    let on_the_beat: Vec<f32> = fitting
        .iter()
        .map(|(bars, ..)| misalignment(&strong, seconds / f32::from(*bars), u32::from(num)).1)
        .collect();
    let family_score = |bars: u16| {
        fitting
            .iter()
            .zip(&on_the_beat)
            .filter(|((other, ..), _)| family(*other) == family(bars))
            .map(|(_, score)| *score)
            .fold(f32::INFINITY, f32::min)
    };
    let scores: Vec<f32> = fitting
        .iter()
        .map(|(bars, ..)| family_score(*bars))
        .collect();
    let best = scores.iter().copied().fold(f32::INFINITY, f32::min);

    // ⛔ Among the readings of the best family (or families the hits cannot
    // tell apart), the one nearest the session — in *ratio*, so 70 and 280 are
    // equally far from 140 and neither is favoured by being the smaller number.
    // ⚠ The counts are walked ascending and `min_by` keeps the first minimum, so
    // an exact tie goes to the shorter reading — which is the same answer the
    // collapse below would reach anyway.
    let Some(&(bars, bpm, offset)) = fitting
        .iter()
        .zip(&scores)
        .filter(|(_, score)| **score <= best + FAMILY_TIE)
        .map(|(reading, _)| reading)
        .min_by(|a, b| {
            let distance = |bpm: f32| (bpm / session_bpm).ln().abs();
            distance(a.1).total_cmp(&distance(b.1))
        })
    else {
        return adopt_session();
    };

    with_swing(
        onsets,
        Grid {
            bpm,
            bars: collapse(onsets, bars, seconds / f32::from(bars), offset),
            time_sig_num: num,
            time_sig_den: den,
            offset_seconds: offset,
            measured: true,
            swing: SWING_STRAIGHT,
            swing_grid: SwingGrid::Sixteenth,
        },
    )
}

/// A measured `straight` grid with the feel the hits were played with.
///
/// ⚠ **The straight grid first, because the reader measures AGAINST one.**
/// Asking where the off-beats sit needs somewhere to sit relative to. ⛔ One
/// door for every measured grid, [`fit`]'s and [`fit_free`]'s: the free reading
/// came in with `shared-v24` beside the swing reader and was left straight, so a
/// swung loop cut off its bar line lost its feel.
fn with_swing(onsets: &[Onset], straight: Grid) -> Grid {
    let (swing_grid, swing) = read_swing(onsets, &straight);
    Grid {
        swing,
        swing_grid,
        ..straight
    }
}

/// How many quarter notes one swung pair spans.
///
/// ⛔ **One table, because the map and its inverse must agree.** It was spelled
/// out in `unswung_quarters` and again in `read_swing`; a third `SwingGrid`
/// variant would have reached one of them and not the other, and a forward map
/// disagreeing with its inverse is the exact fault this whole feature exists to
/// repair.
fn pair_quarters(kind: SwingGrid) -> f64 {
    match kind {
        SwingGrid::Eighth => 1.0,
        SwingGrid::Sixteenth => 0.5,
    }
}

/// The window a swung off-beat can land in, as a share of its pair.
///
/// ⚠ **Straight is 0.5 and the window is deliberately lopsided.** Swing pushes
/// the second hit *late* and never early, so the room below straight is there to
/// measure a player who rushes rather than to find a feel.
const SWING_WINDOW: std::ops::RangeInclusive<f64> = 0.34..=0.86;

/// How many off-beats must agree before a reading is a feel rather than a wobble.
const SWING_SUPPORT: usize = 8;

/// How tightly they must agree, as a mean absolute deviation in pair-shares.
///
/// ⚠ **Measured against a straight grid, where the deviation is the player's
/// own timing.** A human on a straight grid scatters a few percent; a swung
/// player clusters just as tightly around a different number. Scatter wider
/// than this is not a feel, it is a part that was played loosely.
const SWING_SPREAD: f64 = 0.06;

/// Read the swing off the hits: where the second half of each pair actually sits.
///
/// ⛔⛔ **MEASURED, BECAUSE THE ALTERNATIVE IS QUANTISING A FEEL AWAY.**
/// `humanize::swing_tick` warps the whole timeline when generating and nothing
/// read it back, so every extracted part was rounded to a straight grid — an
/// off-eighth at 0.62 of its pair is nearer the *next* straight division than
/// its own, which is a note in the wrong slot rather than a note slightly early.
///
/// ▶ **Both subdivisions are tried and the tighter one wins.** Trap swings
/// sixteenths, jazz and boom bap swing eighths, and the same file read on the
/// wrong one scatters — so the spread of the off-beat cluster is what chooses.
/// A tie, or too few off-beats to be sure, answers straight: reporting a feel
/// nobody played is worse than reporting none.
pub fn read_swing(onsets: &[Onset], grid: &Grid) -> (SwingGrid, f32) {
    let straight = (SwingGrid::Sixteenth, SWING_STRAIGHT);
    let mut best: Option<(SwingGrid, f32, f64)> = None;

    // ⚠ **Position computed once per onset, not once per onset per
    // subdivision.** `bars_at` is a division and `quarters_per_bar` another;
    // both answers are identical for the two candidates below.
    let per_bar = grid.quarters_per_bar();
    let quarters: Vec<f64> = onsets
        .iter()
        .map(|onset| f64::from(grid.bars_at(onset.at)) * per_bar)
        .collect();

    for kind in [SwingGrid::Sixteenth, SwingGrid::Eighth] {
        let pair = pair_quarters(kind);
        // ⚠ `quarters` is the same for both subdivisions — only the divisor
        // differs — so it is computed once per onset above rather than twice.
        let mut offs: Vec<f64> = quarters
            .iter()
            .map(|turn| {
                let position = turn / pair;
                position - position.floor()
            })
            .filter(|within| SWING_WINDOW.contains(within))
            .collect();
        if offs.len() < SWING_SUPPORT {
            continue;
        }
        // ⚠ `select_nth_unstable` rather than a full sort: the median is the only
        // order statistic wanted, and this is O(n) with no scratch buffer.
        let middle = offs.len() / 2;
        let (_, median, _) = offs.select_nth_unstable_by(middle, f64::total_cmp);
        let median = *median;
        let spread = offs.iter().map(|off| (off - median).abs()).sum::<f64>() / offs.len() as f64;
        if spread > SWING_SPREAD {
            continue;
        }
        // ⛔⛔ **A FEEL THE GENERATOR CANNOT REPRODUCE IS NOT A FEEL.**
        // `humanize::swing_tick` silently clamps to [`SWING_RANGE`] (0.5..=0.75),
        // so a median outside it un-swings the notes by a map the generator can
        // never apply — and the promise that "a loop extracted here and re-swung
        // there round-trips" would be false for exactly those files. Answering
        // straight is the honest outcome: nothing reproducible was measured.
        //
        // ⚠ The window below 0.5 is still worth measuring — it is how a rushing
        // player is told apart from a swinging one — it just is not a swing.
        if !SWING_RANGE.contains(&(median as f32)) {
            continue;
        }
        // ⚠ Support breaks a tie on spread, not the other way round: a tight
        // cluster of nine is a feel, a tight cluster of two is a coincidence.
        let score = spread - (offs.len() as f64) * 1e-6;
        if best.is_none_or(|(_, _, held)| score < held) {
            best = Some((kind, median as f32, score));
        }
    }

    best.map_or(straight, |(kind, amount, _)| (kind, amount))
}

/// The fewest loud hits [`fit_free`] reads a tempo from.
///
/// ⚠ **With no length to lean on, a tempo can be found by chance.** Over a
/// fine walk of the whole tempo range, hits scattered at random score about
/// 0.25 with a spread of 0.14/√n, and the best of thousands of candidates sits
/// some four spreads below that: 0.19 for a hundred hits, but **0.07** for ten,
/// under [`ALIGNED_ENOUGH`]. Sixteen keeps the chance well above it.
const FREE_MIN_HITS: usize = 16;

/// The step of [`fit_free`]'s tempo walk, as a share of the tempo: 0.06 BPM at
/// 127. Each minimum it finds is then refined between its neighbours.
const FREE_STEP: f32 = 0.0005;

/// How much more of the loud hits' strength another sixteenth line must carry
/// than the solved one before [`fit_free`] moves beat one onto it.
const BEAT_RATIO: f32 = 1.5;

/// Two tempi an exact power of two apart (within this, in octaves) are one
/// family: [`fit`]'s bar counts, without a bar count to compare.
const FREE_FAMILY: f32 = 0.01;

/// [`fit`] — and, when `free` and nothing fits a whole number of bars, the
/// tempo read from the hits alone ([`fit_free`]).
///
/// ⚠ **Off, it is [`fit`] exactly.** A reading [`fit`] makes is never second-
/// guessed, so every file that read before reads the same; only a file that
/// read nothing can read something now.
pub fn fit_with(
    onsets: &[Onset],
    seconds: f32,
    session_bpm: f32,
    num: u8,
    den: u8,
    free: bool,
) -> Grid {
    let grid = fit(onsets, seconds, session_bpm, num, den);
    if grid.measured || !free {
        return grid;
    }
    fit_free(onsets, seconds, session_bpm, num, den).unwrap_or(grid)
}

/// The tempo and beat one read from where the loud hits are — **without taking
/// the file to be a whole number of bars**, which [`fit`] does.
///
/// ⛔⛔ **Why it exists** (Freally Flipcopy's corpus, 2026-10-25). [`fit`] tries
/// the tempi that put a whole number of bars in the file, so anything not cut on
/// a bar line reads nothing at all: a full mix with a tail, an MP3 (decoded late
/// and padded), a render out to its next bar line, an excerpt. A beat whose drums
/// alone read 127 exactly read as the session's 120 under its own arrangement —
/// and with no grid measured, `vocal::assess` cannot count a line's looseness,
/// so a tuned voice over it was never heard as one.
///
/// ▶ **The same measure as [`fit`], walked over tempo instead of bar counts**:
/// [`misalignment`] against sixteenths, the same [`ALIGNED_ENOUGH`], over the
/// loudest half and — when the half finds nothing — the loudest quarter. In a
/// mix the loud half is not all beat: an 808's slow attack, a melody's notes and
/// a voice clear it too. Measured (16 bars each), the true reading over the half
/// and over the quarter: a beat under drums, 808 and melody 0.160 and **0.092**;
/// the same beat with a vocal over it 0.165 and **0.094**.
///
/// ⚠ The family and the session decide among the readings exactly as in [`fit`]:
/// the beat picks the family, and the session the octave.
pub fn fit_free(
    onsets: &[Onset],
    seconds: f32,
    session_bpm: f32,
    num: u8,
    den: u8,
) -> Option<Grid> {
    let (num, den) = (
        num.clamp(1, 32),
        den.clamp(1, 32).next_power_of_two().min(32),
    );
    let beats_per_bar = f32::from(num) * 4.0 / f32::from(den);
    let session_bpm = engine::midi::usable_tempo(session_bpm);
    let sixteenths_per_bar = u32::from(num) * 16 / u32::from(den);
    let bar_of = |bpm: f32| beats_per_bar * 60.0 / bpm;
    if onsets.len() < FREE_MIN_HITS || seconds <= 0.0 {
        return None;
    }
    let mut strengths: Vec<f32> = onsets.iter().map(|onset| onset.strength).collect();
    strengths.sort_by(f32::total_cmp);

    for share in [FITTED_SHARE, LOUDEST_SHARE] {
        let floor = strengths[((strengths.len() as f32) * (1.0 - share)) as usize];
        let strong: Vec<&Onset> = onsets
            .iter()
            .filter(|onset| onset.strength >= floor)
            .collect();
        if strong.len() < FREE_MIN_HITS {
            continue;
        }
        // the walk: every tempo, a fine step apart
        let mut walk: Vec<(f32, f32)> = Vec::new();
        let mut bpm = MIN_BPM;
        while bpm <= MAX_BPM {
            walk.push((
                bpm,
                misalignment(&strong, bar_of(bpm), sixteenths_per_bar).1,
            ));
            bpm *= 1.0 + FREE_STEP;
        }
        // every minimum that fits, refined between its neighbours: (bpm, offset)
        let mut fitting: Vec<(f32, f32)> = Vec::new();
        for i in 1..walk.len().saturating_sub(1) {
            let (_, score) = walk[i];
            if score > ALIGNED_ENOUGH || score > walk[i - 1].1 || score > walk[i + 1].1 {
                continue;
            }
            let (low, high) = (walk[i - 1].0, walk[i + 1].0);
            let best = (0..=32)
                .map(|k| low + (high - low) * k as f32 / 32.0)
                .map(|bpm| (bpm, misalignment(&strong, bar_of(bpm), sixteenths_per_bar)))
                .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
            if let Some((bpm, (offset, _))) = best {
                fitting.push((bpm, offset));
            }
        }
        if fitting.is_empty() {
            continue;
        }
        // ⛔ **Every octave of a reading that fits is offered**, its phase solved
        // again on its own grid: the session's to choose, as `fit` offers every
        // bar count. A slower octave puts loose notes half as far off its
        // coarser sixteenths, so it can pass where the true one does not — a
        // beat at 127 under played notes read at 63.5 until this.
        let octaves: Vec<(f32, f32)> = fitting
            .iter()
            .flat_map(|&(bpm, _)| [0.25_f32, 0.5, 2.0, 4.0].map(|k| bpm * k))
            .filter(|bpm| (MIN_BPM..=MAX_BPM).contains(bpm))
            .map(|bpm| {
                (
                    bpm,
                    misalignment(&strong, bar_of(bpm), sixteenths_per_bar).0,
                )
            })
            .collect();
        fitting.extend(octaves);

        // ⛔ The beat picks the family, the session the octave — as in `fit`.
        let family = |a: f32, b: f32| {
            let octaves = (a / b).log2();
            (octaves - octaves.round()).abs() < FREE_FAMILY
        };
        let on_the_beat: Vec<f32> = fitting
            .iter()
            .map(|(bpm, _)| misalignment(&strong, bar_of(*bpm), u32::from(num)).1)
            .collect();
        let family_score = |bpm: f32| {
            fitting
                .iter()
                .zip(&on_the_beat)
                .filter(|((other, _), _)| family(*other, bpm))
                .map(|(_, score)| *score)
                .fold(f32::INFINITY, f32::min)
        };
        let scores: Vec<f32> = fitting.iter().map(|(bpm, _)| family_score(*bpm)).collect();
        let best = scores.iter().copied().fold(f32::INFINITY, f32::min);
        let (bpm, offset) = fitting
            .iter()
            .zip(&scores)
            .filter(|(_, score)| **score <= best + FAMILY_TIE)
            .map(|(reading, _)| *reading)
            .min_by(|a, b| {
                let distance = |bpm: f32| (bpm / session_bpm).ln().abs();
                distance(a.0).total_cmp(&distance(b.0))
            })?;
        let bar_seconds = bar_of(bpm);
        // ⛔⛔ **Beat one, not only the grid's lines.** The phase solved against
        // sixteenths says where the lines are, within half of one — not which of
        // them carries the beat. A loop cut on its bar line starts on beat one,
        // so `fit` never needs to ask; a file `fit_free` reads need not. An MP3
        // decoded 51 ms late over a beat already 54 ms in sat 0.88 of a
        // sixteenth late, wrapped to 0.12 early — a line before its WAV's —
        // and every note it read was a sixteenth off its twin's (0.369, from
        // 0.774). ▶ **The line the loud hits pile onto is the beat**: the kicks
        // and snares — measured, the beat line held 142 of the loud hits'
        // strength against 66 on the next (on the MP3, the line after its
        // wrapped phase: 140 against 65). ⚠ Only by a clear margin
        // ([`BEAT_RATIO`]): hits as strong off the beat as on it (every eighth
        // alike) say nothing about which line is the beat, and the phase solved
        // stays. Beat one is kept within half a beat of the top of the file.
        let sixteenth = bar_seconds / sixteenths_per_bar as f32;
        let beat = bar_seconds / f32::from(num);
        let lines = (sixteenths_per_bar / u32::from(num)).max(1) as usize;
        let mut mass = vec![0.0_f32; lines];
        for onset in &strong {
            let line = (((onset.at - offset) / sixteenth).round() as i64).rem_euclid(lines as i64);
            mass[line as usize] += onset.strength;
        }
        let (line, heaviest) =
            mass.iter()
                .copied()
                .enumerate()
                .fold(
                    (0, 0.0_f32),
                    |best, (line, m)| if m > best.1 { (line, m) } else { best },
                );
        let offset = if line != 0 && heaviest >= BEAT_RATIO * mass[0] {
            let mut moved = offset + line as f32 * sixteenth;
            while moved > beat / 2.0 {
                moved -= beat;
            }
            moved
        } else {
            offset
        };
        let bars = (seconds / bar_seconds)
            .round()
            .clamp(1.0, f32::from(u16::MAX)) as u16;
        return Some(with_swing(
            onsets,
            Grid {
                bpm,
                bars: collapse(onsets, bars, bar_seconds, offset),
                time_sig_num: num,
                time_sig_den: den,
                offset_seconds: offset,
                measured: true,
                swing: SWING_STRAIGHT,
                swing_grid: SwingGrid::Sixteenth,
            },
        ));
    }
    None
}

/// Where beat one is, and how far the hits sit from the grid once it is there.
///
/// ⛔⛔ **The phase is solved for, not assumed to be zero.** A loop has air in
/// front of it and the analysis adds a few milliseconds of its own, so every hit
/// in the file is displaced by one constant. Measuring against a grid nailed to
/// `t = 0` therefore scores the *correct* tempo as though the hits were random —
/// on `Stargazer.wav`, 0.212 against a random 0.25.
///
/// ▶ **Found the way any shared phase is found: as a circular mean.** Each hit's
/// position within its sixteenth is an angle; the mean *vector* of those angles
/// points at the offset they share, and averaging them as plain numbers would
/// answer 0.5 for a set clustered on both sides of zero.
///
/// ⚠ The returned distance is in sixteenths, so it means the same thing at every
/// tempo: 0 is dead on the grid and 0.5 is as far off as it is possible to be.
/// Hits scattered at random average 0.25, which is what makes
/// [`ALIGNED_ENOUGH`] a threshold rather than a tuning.
fn misalignment(onsets: &[&Onset], bar_seconds: f32, sixteenths_per_bar: u32) -> (f32, f32) {
    if bar_seconds <= 0.0 || sixteenths_per_bar == 0 || onsets.is_empty() {
        return (0.0, 0.5);
    }
    let sixteenth = bar_seconds / sixteenths_per_bar as f32;
    let steps_of = |onset: &Onset| onset.at / sixteenth;

    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    for onset in onsets {
        let angle = steps_of(onset).fract() * std::f32::consts::TAU;
        x += angle.cos();
        y += angle.sin();
    }
    // In sixteenths, wrapped to ±half of one: a hit 0.9 of a sixteenth late is a
    // hit 0.1 of one early, and the second reading is the one that is true.
    let phase = y.atan2(x) / std::f32::consts::TAU;

    let total: f32 = onsets
        .iter()
        .map(|onset| {
            let steps = steps_of(onset) - phase;
            (steps - steps.round()).abs()
        })
        .sum();
    (phase * sixteenth, total / onsets.len() as f32)
}

/// Shorten a loop that is literally the same few bars several times over.
///
/// ⛔⛔ **Only when collapsing loses NOTHING, and that is a deliberate departure
/// from `section_length`.** That function takes the longest period where *half*
/// the blocks repeat, because it is cutting a song into sections and a hook that
/// differs from the verse is still a section boundary. This is cutting a
/// **loop**, and Mike's own note on the MIDI side is the rule: *"some trap drums
/// vary every 4 bars for a verse"* — an A-A-A-B file collapsed to A on the
/// strength of three matches out of four silently deletes the fill. So every
/// block has to match, or the file keeps its own length.
///
/// ⛔⛔ **The blocks must be IDENTICAL, not merely alike, and 0.9 was not enough.**
/// This used to accept a nine-tenths match, borrowed from `SECTION_MATCH` — and
/// on a four-bar loop with ten hits a block plus one crash in bar four, ten
/// shared out of eleven is **0.909**, so it collapsed and `finish` then deleted
/// the crash. Which is the sentence above, with the numbers filled in.
/// ▶ A tolerance is right for *sections* of a song, where a hook that differs
/// from the verse is still a section. It is wrong for a loop, where the whole
/// question is whether anything would be lost.
///
/// ⛔⛔ **And the blocks are cut in OFFSET-RELATIVE DIVISIONS, not in raw
/// seconds.** Slicing on time from `offset` leaves the interval `[0, offset)` in
/// no block at all — so on any real file the first bar's downbeat, which sits a
/// few milliseconds *before* the measured phase, was dropped from the reference
/// while the same hit in every later bar landed at the far end of the previous
/// block as division 96 instead of 0. A four-bar loop of one repeated bar then
/// failed to collapse about half the time, depending on which way the first hit
/// jittered. ⚠ **No synthetic fixture could see it**: they are perfectly aligned,
/// so `offset` is zero and the hole has no width.
///
/// ⚠ Shortest-first, so eight bars of one repeated bar come back as one bar
/// rather than as two.
fn collapse(onsets: &[Onset], bars: u16, bar_seconds: f32, offset: f32) -> u16 {
    if bar_seconds <= 0.0 {
        return bars;
    }
    // Every hit as a division from beat one, wrapped into the loop. `rem_euclid`
    // rather than `%`, so a hit before the offset wraps to the end of the loop
    // instead of coming back negative.
    let whole = i64::from(bars) * i64::from(DIVISIONS_PER_BAR);
    let divisions: Vec<i64> = onsets
        .iter()
        .map(|onset| {
            (((onset.at - offset) / bar_seconds * DIVISIONS_PER_BAR as f32).round() as i64)
                .rem_euclid(whole.max(1))
        })
        .collect();

    for period in BAR_CHOICES.iter().copied() {
        if period >= bars || !bars.is_multiple_of(period) {
            continue;
        }
        let per_block = i64::from(period) * i64::from(DIVISIONS_PER_BAR);
        let signature = |block: i64| -> Vec<i64> {
            let mut out: Vec<i64> = divisions
                .iter()
                .filter(|at| **at / per_block == block)
                .map(|at| at % per_block)
                .collect();
            out.sort_unstable();
            out.dedup();
            out
        };

        let first = signature(0);
        if first.is_empty() {
            continue;
        }
        if (1..i64::from(bars / period)).all(|block| signature(block) == first) {
            return period;
        }
    }
    bars
}

/// One division of a bar, in engine ticks.
///
/// Exposed so a note's length can be expressed in the same unit its start is.
///
/// ⛔⛔ **Bounded ABOVE by a quarter note, and that bound is what stops a bridge
/// message aborting the DAW.** `drums::classify` (retired 2026-12-05) wrote
/// `len.clamp(division, QUARTER)`, and `Ord::clamp` **panics** when `min > max` —
/// so a meter big enough to make one ninety-sixth of a bar longer than a quarter
/// note panics the worker thread. `panic = "abort"` is release-only, so in the
/// shipped plugin that is not a dead worker: it is the **host process gone**,
/// with every unsaved project in it.
///
/// ▶ **And it is reachable twice over.** `explorer_audio_split` reads
/// `timeSigNum`/`timeSigDen` straight off bridge JSON, which this project's own
/// rule says is untrusted — and `pins.timeSigNum` rides in a **shared project
/// file**, so a producer opening somebody else's project could carry `25/1` with
/// no way to see it and abort their DAW on the first drum loop they read.
/// `fit` narrows the meter as well; this is the backstop, at the one function
/// every consumer of a division goes through.
///
/// ⚠ A division longer than a quarter is not a subdivision of anything, so
/// clamping loses nothing real.
pub fn division_ticks(num: u8, den: u8) -> u32 {
    (ticks_per_bar_of(num, den) / DIVISIONS_PER_BAR.max(1)).clamp(1, QUARTER)
}

/// A quarter note, which is what an unmeasurable length falls back to.
pub const QUARTER: u32 = PPQ;

#[cfg(test)]
mod tests {
    use super::*;

    /// Hits on a swung sixteenth grid: pairs at `0` and at `amount`.
    ///
    /// ⚠ **Built the way `humanize::swing_tick` warps**, so the test drives the
    /// reader with the exact thing the generator produces rather than with an
    /// idea of what swing looks like.
    fn swung(bpm: f32, bars: u16, amount: f64) -> Vec<Onset> {
        let quarter = 60.0 / f64::from(bpm);
        let pair = quarter / 2.0;
        let pairs_per_bar = 8;
        let mut out = Vec::new();
        for bar in 0..i32::from(bars) {
            for index in 0..pairs_per_bar {
                let base = (f64::from(bar) * f64::from(pairs_per_bar) + f64::from(index)) * pair;
                for within in [0.0, amount] {
                    out.push(Onset {
                        at: (base + within * pair) as f32,
                        low: 1.0,
                        body: 0.0,
                        presence: 0.0,
                        air: 0.0,
                        decay: 0.05,
                        strength: 1.0,
                    });
                }
            }
        }
        out
    }

    /// ⛔⛔ **THE READER, AGAINST A SWING IT DID NOT CHOOSE.** Mike, 2026-09-21:
    /// *"i also need that reader for the swing built so that the bass and melody
    /// parts are exact."* A generated `0.62` has to come back as `0.62` — if the
    /// reader can only recognise the straight case it is not a reader.
    #[test]
    fn a_swung_part_reads_back_the_swing_it_was_played_with() {
        for amount in [0.58_f64, 0.62, 0.667] {
            let onsets = swung(120.0, 4, amount);
            let grid = Grid::at(120.0, 4, 4, 4);
            let (kind, read) = read_swing(&onsets, &grid);
            assert_eq!(kind, SwingGrid::Sixteenth, "read the wrong subdivision");
            assert!(
                (f64::from(read) - amount).abs() < 0.02,
                "played {amount}, read {read}"
            );
        }
    }

    /// ⛔⛔ **AND THE NOTES LAND ON EXACT SIXTEENTHS, WHICH IS THE POINT.**
    /// Reading the number is worth nothing if `tick_of` still rounds the hits to
    /// whichever straight division happens to be nearer. Every hit in a swung
    /// pair must come back on its own sixteenth — ⚠ and the test asserts the
    /// STRAIGHT grid gets it wrong on the same input, or it would pass on a
    /// swing map that does nothing.
    #[test]
    fn swung_hits_quantise_to_exact_sixteenths_and_would_not_without_the_map() {
        let amount = 0.65;
        let onsets = swung(120.0, 2, amount);
        let sixteenth = ticks_per_bar_of(4, 4) / 16;

        let straight = Grid::at(120.0, 2, 4, 4);
        let swung_grid = Grid {
            swing: amount as f32,
            swing_grid: SwingGrid::Sixteenth,
            ..straight
        };

        let off = |grid: &Grid| -> u32 {
            onsets
                .iter()
                .filter(|onset| !grid.tick_of(onset.at).is_multiple_of(sixteenth))
                .count() as u32
        };

        assert_eq!(off(&swung_grid), 0, "a swung hit missed its sixteenth");
        assert!(
            off(&straight) > 0,
            "the straight grid placed every swung hit correctly, so this test              proves nothing about the swing map"
        );
    }

    /// Hits at these positions in the bar, over `bars` bars at `bpm`.
    fn hits(bpm: f32, bars: u16, sixteenths: &[u32]) -> (Vec<Onset>, f32) {
        let bar_seconds = 4.0 * 60.0 / bpm;
        let mut out = Vec::new();
        for bar in 0..bars {
            for step in sixteenths {
                out.push(Onset {
                    at: f32::from(bar) * bar_seconds + *step as f32 * bar_seconds / 16.0,
                    low: 1.0,
                    body: 0.0,
                    presence: 0.0,
                    air: 0.0,
                    decay: 0.05,
                    strength: 1.0,
                });
            }
        }
        (out, f32::from(bars) * bar_seconds)
    }

    /// ⛔ **A loop cut off its bar line still has its tempo** (`fit_free`): the
    /// same hits, the file a third of a bar longer — `fit` finds no whole number
    /// of bars, and the hits alone still say 127.
    #[test]
    fn a_loop_cut_off_its_bar_line_reads_its_tempo_from_the_hits() {
        let (onsets, seconds) = hits(127.0, 16, &[0, 2, 4, 6, 8, 10, 12, 14]);
        let seconds = seconds + 4.0 * 60.0 / 127.0 / 3.0;
        assert!(!fit(&onsets, seconds, 120.0, 4, 4).measured);
        let grid = fit_with(&onsets, seconds, 120.0, 4, 4, true);
        assert!(grid.measured, "{grid:?}");
        assert!((grid.bpm - 127.0).abs() < 0.2, "{}", grid.bpm);
        assert!(grid.offset_seconds.abs() < 0.005, "{}", grid.offset_seconds);
    }

    /// ⛔ **A swung loop cut off its bar line keeps its feel.** `fit_free` came
    /// in with `shared-v24` beside the RC line's swing reading, and its grid was
    /// left straight: the tempo was read from the hits and the swing never was.
    /// The beats loud and the off-beats soft, so the loud half sits on the grid.
    #[test]
    fn a_swung_loop_cut_off_its_bar_line_keeps_its_swing() {
        let amount = 0.62;
        let mut onsets = swung(120.0, 4, amount);
        for (at, onset) in onsets.iter_mut().enumerate() {
            onset.strength = if at % 2 == 0 { 1.0 } else { 0.5 };
        }
        // four bars of two seconds, and a third of a bar more
        let seconds = 4.0 * 2.0 + 2.0 / 3.0;
        assert!(!fit(&onsets, seconds, 120.0, 4, 4).measured);
        let grid = fit_with(&onsets, seconds, 120.0, 4, 4, true);
        assert!(grid.measured, "{grid:?}");
        assert_eq!(grid.swing_grid, SwingGrid::Sixteenth, "{grid:?}");
        assert!(
            (f64::from(grid.swing) - amount).abs() < 0.02,
            "played {amount}, read {grid:?}"
        );
    }

    /// ⛔ **Beat one is the beat's, not the nearest sixteenth's**: the same loop
    /// started 0.85 of a sixteenth late (an MP3's decoder delay over a beat
    /// already in) is read starting there, never a sixteenth early.
    #[test]
    fn a_loop_that_starts_late_reads_beat_one_where_the_beat_is() {
        let (mut onsets, seconds) = hits(127.0, 16, &[0, 2, 4, 6, 8, 10, 12, 14]);
        let sixteenth = 60.0 / 127.0 / 4.0;
        let late = 0.85 * sixteenth;
        for onset in &mut onsets {
            // the beats loud, the off-beats soft: the beat is there to be found
            let on_the_beat = ((onset.at / sixteenth).round() as u32).is_multiple_of(4);
            onset.strength = if on_the_beat { 1.0 } else { 0.5 };
            onset.at += late;
        }
        let grid = fit_with(&onsets, seconds + late + 0.3, 120.0, 4, 4, true);
        assert!(grid.measured, "{grid:?}");
        assert!(
            (grid.offset_seconds - late).abs() < 0.005,
            "{grid:?}, late {late}"
        );
    }

    /// ⚠ **Off, it is `fit` exactly** — every other product's reading is untouched.
    #[test]
    fn the_free_reading_is_off_unless_asked_for() {
        let (onsets, seconds) = hits(127.0, 16, &[0, 4, 8, 12]);
        let seconds = seconds + 0.4;
        assert_eq!(
            fit_with(&onsets, seconds, 120.0, 4, 4, false),
            fit(&onsets, seconds, 120.0, 4, 4)
        );
        // and a reading `fit` made is never second-guessed
        let (onsets, seconds) = hits(140.0, 4, &[0, 4, 8, 12]);
        assert_eq!(
            fit_with(&onsets, seconds, 140.0, 4, 4, true),
            fit(&onsets, seconds, 140.0, 4, 4)
        );
    }

    /// ⛔ **No tempo by chance**: too few hits, or hits that fit nothing.
    #[test]
    fn a_handful_of_hits_or_scattered_ones_claim_no_tempo() {
        let (few, seconds) = hits(127.0, 2, &[0, 4, 8, 12]);
        assert_eq!(fit_free(&few, seconds + 0.3, 120.0, 4, 4), None);
        // a fixed scatter, no pulse in it
        let mut seed = 0x2545_f491_u32;
        let scattered: Vec<Onset> = (0..200)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                Onset {
                    at: (seed % 30_000) as f32 / 1_000.0,
                    low: 1.0,
                    body: 0.0,
                    presence: 0.0,
                    air: 0.0,
                    decay: 0.05,
                    strength: 1.0,
                }
            })
            .collect();
        assert_eq!(fit_free(&scattered, 30.0, 120.0, 4, 4), None);
    }

    /// ▶ **A beat under loose notes is read on its loudest hits**: the drums on
    /// the grid, a louder half of notes off it — the quarter finds the beat.
    /// ⚠ The notes scatter, as played ones do: a fixed set of offsets between a
    /// fifth and a half of a sixteenth, early and late. (All of them a third
    /// late would be a grid of their own at half the tempo, and read as one.)
    #[test]
    fn a_beat_under_loose_notes_is_read_on_its_loudest_hits() {
        let (mut onsets, seconds) = hits(127.0, 16, &[0, 4, 8, 12]);
        let sixteenth = 60.0 / 127.0 / 4.0;
        let loose = [0.2_f32, -0.45, 0.35, -0.25, 0.5, -0.3, 0.4, -0.2];
        let notes: Vec<Onset> = (0..96)
            .map(|i| Onset {
                at: (i as f32 * 2.0 + loose[i % loose.len()]) * sixteenth + 0.0,
                low: 0.0,
                body: 1.0,
                presence: 0.0,
                air: 0.0,
                decay: 0.2,
                strength: 0.8,
            })
            .collect();
        onsets.extend(notes);
        onsets.sort_by(|a, b| a.at.total_cmp(&b.at));
        let grid = fit_with(&onsets, seconds + 0.25, 127.0, 4, 4, true);
        assert!(grid.measured, "{grid:?}");
        assert!((grid.bpm - 127.0).abs() < 0.2, "{}", grid.bpm);
    }

    #[test]
    fn the_length_and_the_hits_give_the_tempo() {
        // Four bars at 140 is 6.857 s. Nothing but the file says so.
        let (onsets, seconds) = hits(140.0, 4, &[0, 4, 8, 12]);
        let grid = fit(&onsets, seconds, 140.0, 4, 4);
        assert!((grid.bpm - 140.0).abs() < 0.5, "{}", grid.bpm);
        assert_eq!(grid.bars, 1, "four identical bars are one bar of loop");
    }

    #[test]
    fn a_fill_in_the_last_bar_keeps_the_file_its_own_length() {
        // ⛔⛔ Mike, on the MIDI side: *"some trap drums vary every 4 bars for a
        // verse."* Collapsing A-A-A-B to A deletes the fill, silently.
        let bar_seconds = 4.0 * 60.0 / 140.0;
        let (mut onsets, seconds) = hits(140.0, 4, &[0, 4, 8, 12]);
        onsets.push(Onset {
            at: 3.0 * bar_seconds + bar_seconds * 14.0 / 16.0,
            low: 0.0,
            body: 1.0,
            presence: 0.0,
            air: 0.0,
            decay: 0.05,
            strength: 1.0,
        });
        onsets.sort_by(|a, b| a.at.total_cmp(&b.at));

        let grid = fit(&onsets, seconds, 140.0, 4, 4);
        assert_eq!(grid.bars, 4, "the bar with the fill in it has to survive");
    }

    #[test]
    fn the_session_breaks_the_octave_tie_and_nothing_else_can() {
        // ⛔ Eight bars at 140 and four at 70 are the same file, and every hit
        // lands on the grid either way. There is nothing in the audio to prefer
        // one, so the session decides — the same answer TASK-058E gave for MIDI.
        let (onsets, seconds) = hits(140.0, 8, &[0, 4, 8, 12]);
        assert!((fit(&onsets, seconds, 140.0, 4, 4).bpm - 140.0).abs() < 1.0);
        assert!((fit(&onsets, seconds, 70.0, 4, 4).bpm - 70.0).abs() < 1.0);
    }

    #[test]
    fn the_session_cannot_pull_a_loop_off_its_own_beat() {
        // ⛔ Four bars at 120 is also three bars at 90, and the loud quarter
        // notes land on the grid either way — but the quieter hats between them
        // are eighths at 120 and a sixteenth and a half apart at 90. That is not
        // an octave tie, and the audio, not the session, decides it.
        let (mut onsets, seconds) = hits(120.0, 4, &[0, 4, 8, 12]);
        let (hats, _) = hits(120.0, 4, &[2, 6, 10, 14]);
        onsets.extend(hats.into_iter().map(|hat| Onset {
            strength: 0.3,
            ..hat
        }));
        onsets.sort_by(|a, b| a.at.total_cmp(&b.at));
        let told_90 = fit(&onsets, seconds, 90.0, 4, 4);
        assert!(
            (told_90.bpm - 120.0).abs() < 1.0,
            "told 90: {}",
            told_90.bpm
        );
        // ⚠ and the octave is still the session's: half-time at 60
        let told_60 = fit(&onsets, seconds, 60.0, 4, 4);
        assert!((told_60.bpm - 60.0).abs() < 1.0, "told 60: {}", told_60.bpm);
    }

    #[test]
    fn a_loop_with_no_hits_in_it_claims_nothing() {
        // ⚠ Nothing was measured, so nothing is claimed: the session's tempo, and
        // the length rounded to bars at it.
        let grid = fit(&[], 6.857, 140.0, 4, 4);
        assert_eq!(grid.bpm, 140.0);
        assert_eq!(grid.bars, 4);
    }

    #[test]
    fn a_note_lands_on_the_division_it_was_played_on() {
        let grid = Grid::at(120.0, 2, 4, 4);
        assert_eq!(grid.bar_seconds(), 2.0);
        assert_eq!(grid.tick_of(0.0), 0);
        // The third beat of the second bar: one bar plus half of one.
        assert_eq!(grid.tick_of(3.0), ticks_per_bar_of(4, 4) * 3 / 2);
        // ⚠ Six milliseconds off a division still lands on it.
        assert_eq!(grid.tick_of(3.006), ticks_per_bar_of(4, 4) * 3 / 2);
        assert_eq!(grid.sixteenth_of(3.0), 8);
    }

    #[test]
    fn a_triplet_is_representable_and_a_grid_of_powers_of_two_would_lose_it() {
        // ⛔ Mike's hat rule is *"triplets being heard for hihats"*, so the grid
        // has to be able to hold one at all.
        let grid = Grid::at(120.0, 1, 4, 4);
        // The middle of an eighth-note triplet in beat one: a third of a beat.
        let third = grid.bar_seconds() / 4.0 / 3.0;
        assert_eq!(grid.tick_of(third), PPQ / 3);
    }
}
