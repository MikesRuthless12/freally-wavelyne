//! ⛔⛔ **The wavetable editor's operations** (TASK-663) — every one a pure function over a
//! [`Frames`], and all of it **off the audio thread**.
//!
//! ## What the editor works on
//!
//! A [`Frames`] is the table being edited: up to [`MAX_FRAMES`] frames of [`FRAME`] samples, as
//! the 32-bit floats a `.wav` in the common layout holds — so what the editor shows is exactly
//! what it exports ([`wav::encode`]) and exactly what the oscillator plays once the file is loaded
//! through its slot ([`Frames::build`] is `table::from_samples`, the slot's own path). Each frame
//! also carries whether it is a **keyframe**: a frame the producer made (drawn, written by a
//! formula, imported, pasted) rather than one a morph filled in ([`morph`]).
//!
//! ## The operations, one module each
//!
//! | module | what |
//! |---|---|
//! | here | the frames themselves: insert, duplicate, remove, move, reverse, a seeded shuffle, a sort by a spectral property, keyframes spread over a longer table and the morph removed |
//! | [`draw`] | a frame from points and curves; grid tools (flat, sine, half and quarter sines, slopes, noise); a vertical nudge; mirrored drawing |
//! | [`formula`] | ⛔ a pure math expression filling a frame or the table, in samples or in harmonics — never a scripting language |
//! | [`spectrum`] | each harmonic's magnitude and phase, read and written |
//! | [`morph`] | the frames between keyframes filled: crossfade, spectral, spectral aligned, magnitudes only, and a harmonic wipe |
//! | [`process`] | one frame or the whole table: normalise, remove DC, flips, a zero crossing, edges, a brick-wall low-pass, rate reduction, partials removed, phases zeroed, frame counts halved or doubled, a pulse-width table, spectra copied, taken, subtracted and blurred |
//! | [`import`] | audio into a table: pitch-detected cycles, a pitch average, FFT resynthesis per frame, a spectral split, a constant frame size (a producer's own tables of any frame size, resampled), a single cycle |
//! | [`image`] | an image's brightness read as waveforms or as spectra |
//! | [`wav`] | the export: the common 2,048-sample `.wav` layout, and its frame-size marker read back |
//!
//! ⛔ **The device runs them** (`wavelyne_dsp::devices::wavetable::tables`), hands this crate its
//! FFT (`build::Fourier`) and its pitch detector's answers ([`import::PitchTrack`]), and turns a
//! finished table into a file the oscillator's slot loads. Nothing here touches a voice.

pub mod draw;
pub mod formula;
pub mod image;
pub mod import;
pub mod morph;
pub mod process;
pub mod spectrum;
pub mod wav;

use super::build::{from_samples, Fourier};
use super::{Wavetable, FRAME, MAX_FRAMES};
use crate::noise::Random;

/// ⛔ Why an edit was refused. The table is left as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// A frame the table does not have.
    NoSuchFrame,
    /// The table already has [`MAX_FRAMES`] frames.
    Full,
    /// The last frame cannot be removed: a table has at least one.
    LastFrame,
    /// Samples that are not [`FRAME`] long, or not whole frames.
    WrongLength,
    /// A sample, a point or an amount that is not a number.
    NotANumber,
    /// The morph has no keyframes to work between.
    NoKeys,
    /// A drawing with no points, too many, or points out of order or out of range.
    BadPath,
    /// A range, an amount or a count outside what the operation takes.
    OutOfRange,
}

impl EditError {
    /// ⛔ A stable key for the face to say it in words (`wavetableEditor.errors.<key>`).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::NoSuchFrame => "noSuchFrame",
            Self::Full => "full",
            Self::LastFrame => "lastFrame",
            Self::WrongLength => "wrongLength",
            Self::NotANumber => "notANumber",
            Self::NoKeys => "noKeys",
            Self::BadPath => "badPath",
            Self::OutOfRange => "outOfRange",
        }
    }
}

/// ⛔ A value as a stored sample: a number narrowed to 32 bits, anything else silence.
#[must_use]
pub fn narrow(value: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = value as f32;
    if narrowed.is_finite() {
        narrowed
    } else {
        0.0
    }
}

/// ⛔⛔ **The table being edited**: `count` frames of [`FRAME`] samples end to end, and which of
/// them are keyframes.
#[derive(Clone, Debug, PartialEq)]
pub struct Frames {
    /// Every frame, end to end.
    samples: Vec<f32>,
    /// Per frame: whether the producer made it (a morph fills only the others).
    keys: Vec<bool>,
}

impl Default for Frames {
    fn default() -> Self {
        Self::silent(1)
    }
}

/// ⛔ The property a sort orders frames by ([`Frames::sort`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    /// The spectral centroid: dull first.
    Brightness,
    /// The frame's RMS: quiet first.
    Loudness,
    /// How much of the frame's energy is its fundamental: least first.
    Fundamental,
    /// How many partials sit within 40 dB of the strongest: fewest first.
    Richness,
}

impl SortKey {
    /// Every key, in the menu's order.
    pub const ALL: [Self; 4] = [
        Self::Brightness,
        Self::Loudness,
        Self::Fundamental,
        Self::Richness,
    ];
}

impl Frames {
    /// ⛔ `count` silent frames (held to `1 ..= MAX_FRAMES`), none of them a keyframe.
    #[must_use]
    pub fn silent(count: usize) -> Self {
        let count = count.clamp(1, MAX_FRAMES);
        Self {
            samples: vec![0.0; count * FRAME],
            keys: vec![false; count],
        }
    }

    /// ⛔ **A table from its samples, end to end** — whole frames only, one to [`MAX_FRAMES`]
    /// of them, every sample a number. Every frame is a keyframe.
    ///
    /// # Errors
    ///
    /// [`EditError::WrongLength`] for a length that is not whole frames (or none, or too many);
    /// [`EditError::NotANumber`] for a sample that is not a number.
    pub fn from_samples(samples: &[f32]) -> Result<Self, EditError> {
        let count = samples.len() / FRAME;
        if count == 0 || count > MAX_FRAMES || !samples.len().is_multiple_of(FRAME) {
            return Err(EditError::WrongLength);
        }
        if samples.iter().any(|value| !value.is_finite()) {
            return Err(EditError::NotANumber);
        }
        Ok(Self {
            samples: samples.to_vec(),
            keys: vec![true; count],
        })
    }

    /// ⛔ A table from frames given as numbers, each [`FRAME`] long (narrowed to 32 bits; a value
    /// that is not a number is silence). Every frame is a keyframe.
    ///
    /// # Errors
    ///
    /// [`EditError::WrongLength`] for no frames, too many, or one of the wrong length.
    pub fn from_frames(frames: &[Vec<f64>]) -> Result<Self, EditError> {
        if frames.is_empty() || frames.len() > MAX_FRAMES {
            return Err(EditError::WrongLength);
        }
        let mut samples = Vec::with_capacity(frames.len() * FRAME);
        for frame in frames {
            if frame.len() != FRAME {
                return Err(EditError::WrongLength);
            }
            samples.extend(frame.iter().map(|value| narrow(*value)));
        }
        Ok(Self {
            samples,
            keys: vec![true; frames.len()],
        })
    }

    /// How many frames.
    #[must_use]
    pub fn count(&self) -> usize {
        self.keys.len()
    }

    /// Every sample, frame after frame — what the export writes.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// ⛔ Frame `index`'s samples, or `None` past the end.
    #[must_use]
    pub fn frame(&self, index: usize) -> Option<&[f32]> {
        self.samples.get(index * FRAME..(index + 1) * FRAME)
    }

    /// Frame `index` as numbers, or `None` past the end.
    #[must_use]
    pub fn frame_f64(&self, index: usize) -> Option<Vec<f64>> {
        self.frame(index)
            .map(|frame| frame.iter().map(|value| f64::from(*value)).collect())
    }

    /// ⛔ **Write frame `index`** and make it a keyframe.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFrame`], or [`EditError::WrongLength`] for values not [`FRAME`] long.
    pub fn write(&mut self, index: usize, values: &[f64]) -> Result<(), EditError> {
        self.put(index, values)?;
        if let Some(key) = self.keys.get_mut(index) {
            *key = true;
        }
        Ok(())
    }

    /// Write frame `index` without touching whether it is a keyframe (a morph's, a process's).
    fn put(&mut self, index: usize, values: &[f64]) -> Result<(), EditError> {
        if values.len() != FRAME {
            return Err(EditError::WrongLength);
        }
        let out = self
            .samples
            .get_mut(index * FRAME..(index + 1) * FRAME)
            .ok_or(EditError::NoSuchFrame)?;
        for (slot, value) in out.iter_mut().zip(values) {
            *slot = narrow(*value);
        }
        Ok(())
    }

    /// Whether frame `index` is a keyframe.
    #[must_use]
    pub fn is_key(&self, index: usize) -> bool {
        self.keys.get(index).copied().unwrap_or(false)
    }

    /// The keyframes' indices, in order.
    #[must_use]
    pub fn keys(&self) -> Vec<usize> {
        self.keys
            .iter()
            .enumerate()
            .filter_map(|(index, key)| key.then_some(index))
            .collect()
    }

    /// ⛔ Make frame `index` a keyframe, or not.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFrame`].
    pub fn set_key(&mut self, index: usize, key: bool) -> Result<(), EditError> {
        let slot = self.keys.get_mut(index).ok_or(EditError::NoSuchFrame)?;
        *slot = key;
        Ok(())
    }

    /// The largest magnitude anywhere in the table.
    #[must_use]
    pub fn peak(&self) -> f64 {
        self.samples
            .iter()
            .fold(0.0_f64, |peak, value| peak.max(f64::from(value.abs())))
    }

    /// ⛔⛔ **The table the oscillator plays** — built by `table::from_samples`, the very path a
    /// file in the oscillator's slot takes, so the editor's sound and the exported file's are the
    /// same bits. Off the audio thread.
    #[must_use]
    pub fn build(&self, fourier: &mut dyn Fourier) -> Wavetable {
        from_samples(&self.samples, fourier).unwrap_or_else(|| Wavetable::empty(1))
    }

    // ── The frame operations ─────────────────────────────────────────────────────────────

    /// ⛔ **Insert a frame before `at`** (`at` = the count appends): a copy of `values`, a
    /// keyframe, or a silent frame that is not one.
    ///
    /// # Errors
    ///
    /// [`EditError::Full`], [`EditError::NoSuchFrame`] for `at` past the end,
    /// [`EditError::WrongLength`] for values not [`FRAME`] long, [`EditError::NotANumber`].
    pub fn insert(&mut self, at: usize, values: Option<&[f32]>) -> Result<(), EditError> {
        if self.count() >= MAX_FRAMES {
            return Err(EditError::Full);
        }
        if at > self.count() {
            return Err(EditError::NoSuchFrame);
        }
        let frame: Vec<f32> = match values {
            Some(values) if values.len() != FRAME => return Err(EditError::WrongLength),
            Some(values) if values.iter().any(|value| !value.is_finite()) => {
                return Err(EditError::NotANumber)
            }
            Some(values) => values.to_vec(),
            None => vec![0.0; FRAME],
        };
        let start = at * FRAME;
        self.samples.splice(start..start, frame);
        self.keys.insert(at, values.is_some());
        Ok(())
    }

    /// ⛔ Copy frame `index` in after itself.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFrame`], [`EditError::Full`].
    pub fn duplicate(&mut self, index: usize) -> Result<(), EditError> {
        let copy = self.frame(index).ok_or(EditError::NoSuchFrame)?.to_vec();
        self.insert(index + 1, Some(&copy))
    }

    /// ⛔ Take frame `index` out.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFrame`], or [`EditError::LastFrame`] for a table's only frame.
    pub fn remove(&mut self, index: usize) -> Result<(), EditError> {
        if index >= self.count() {
            return Err(EditError::NoSuchFrame);
        }
        if self.count() == 1 {
            return Err(EditError::LastFrame);
        }
        self.samples.drain(index * FRAME..(index + 1) * FRAME);
        self.keys.remove(index);
        Ok(())
    }

    /// ⛔ Move frame `from` so it sits at `to` (dragged to reorder).
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFrame`] for either index past the end.
    pub fn move_frame(&mut self, from: usize, to: usize) -> Result<(), EditError> {
        if from >= self.count() || to >= self.count() {
            return Err(EditError::NoSuchFrame);
        }
        let frame: Vec<f32> = self
            .samples
            .drain(from * FRAME..(from + 1) * FRAME)
            .collect();
        let key = self.keys.remove(from);
        self.samples.splice(to * FRAME..to * FRAME, frame);
        self.keys.insert(to, key);
        Ok(())
    }

    /// Put frames in the order `order` names (a permutation of `0 .. count`).
    fn reorder(&mut self, order: &[usize]) {
        let mut samples = Vec::with_capacity(self.samples.len());
        let mut keys = Vec::with_capacity(self.keys.len());
        for index in order {
            if let Some(frame) = self.frame(*index) {
                samples.extend_from_slice(frame);
                keys.push(self.is_key(*index));
            }
        }
        if keys.len() == self.keys.len() {
            self.samples = samples;
            self.keys = keys;
        }
    }

    /// ⛔ The table played backwards: its last frame first.
    pub fn reverse(&mut self) {
        let order: Vec<usize> = (0..self.count()).rev().collect();
        self.reorder(&order);
    }

    /// ⛔ **The frames in a random order** — seeded, so the same seed shuffles the same way.
    pub fn shuffle(&mut self, seed: u64) {
        let mut order: Vec<usize> = (0..self.count()).collect();
        let mut random = Random::new(seed);
        for last in (1..order.len()).rev() {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pick = ((random.unit() * (last + 1) as f64) as usize).min(last);
            order.swap(last, pick);
        }
        self.reorder(&order);
    }

    /// ⛔ **The frames sorted by a spectral property** ([`SortKey`]), smallest first or largest
    /// first. Frames that measure the same keep their order.
    pub fn sort(&mut self, by: SortKey, descending: bool, fourier: &mut dyn Fourier) {
        let measure: Vec<f64> = (0..self.count())
            .map(|index| {
                self.frame(index)
                    .map_or(0.0, |frame| spectrum::measure(frame, by, fourier))
            })
            .collect();
        let mut order: Vec<usize> = (0..self.count()).collect();
        order.sort_by(|a, b| {
            let ordering = measure[*a].total_cmp(&measure[*b]);
            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        });
        self.reorder(&order);
    }

    /// ⛔ **The keyframes spread over a table of `count` frames**: the first keyframe first, the
    /// last last, the others evenly between, and every frame between them silent and not a
    /// keyframe — ready for a morph to fill ([`morph::fill`]).
    ///
    /// # Errors
    ///
    /// [`EditError::NoKeys`], or [`EditError::OutOfRange`] for a count under the keyframes'
    /// or over [`MAX_FRAMES`].
    pub fn spread_keys(&mut self, count: usize) -> Result<(), EditError> {
        let keys = self.keys();
        if keys.is_empty() {
            return Err(EditError::NoKeys);
        }
        if count < keys.len() || count > MAX_FRAMES {
            return Err(EditError::OutOfRange);
        }
        let mut spread = Self::silent(count);
        for (rank, key) in keys.iter().enumerate() {
            let at = if keys.len() == 1 {
                0
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at =
                    (rank as f64 * (count - 1) as f64 / (keys.len() - 1) as f64).round() as usize;
                at
            };
            if let Some(frame) = self.frame(*key) {
                spread.samples[at * FRAME..(at + 1) * FRAME].copy_from_slice(frame);
                spread.keys[at] = true;
            }
        }
        *self = spread;
        Ok(())
    }

    /// ⛔ **The morph removed**: only the keyframes kept.
    ///
    /// # Errors
    ///
    /// [`EditError::NoKeys`] for a table with none (it would be left with no frames).
    pub fn keep_keys(&mut self) -> Result<(), EditError> {
        let keys = self.keys();
        if keys.is_empty() {
            return Err(EditError::NoKeys);
        }
        self.reorder_subset(&keys);
        Ok(())
    }

    /// Keep only the frames `indices` names, in that order.
    fn reorder_subset(&mut self, indices: &[usize]) {
        let mut samples = Vec::with_capacity(indices.len() * FRAME);
        let mut keys = Vec::with_capacity(indices.len());
        for index in indices {
            if let Some(frame) = self.frame(*index) {
                samples.extend_from_slice(frame);
                keys.push(self.is_key(*index));
            }
        }
        if !keys.is_empty() {
            self.samples = samples;
            self.keys = keys;
        }
    }

    /// Replace every frame (a process that changes the count), each a keyframe or not.
    fn replace(&mut self, frames: Vec<Vec<f64>>, keys: Vec<bool>) -> Result<(), EditError> {
        let mut table = Self::from_frames(&frames)?;
        if keys.len() == table.keys.len() {
            table.keys = keys;
        }
        *self = table;
        Ok(())
    }
}

/// ⛔ Which frames an operation works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// One frame.
    Frame(usize),
    /// Every frame.
    Whole,
}

impl Target {
    /// The frames it names in a table of `count`.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFrame`] for a frame past the end.
    pub fn range(self, count: usize) -> Result<core::ops::Range<usize>, EditError> {
        match self {
            Self::Frame(index) if index < count => Ok(index..index + 1),
            Self::Frame(_) => Err(EditError::NoSuchFrame),
            Self::Whole => Ok(0..count),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestFourier;

    /// A frame of harmonic `h` alone at `amplitude`.
    pub(super) fn partial(h: usize, amplitude: f64) -> Vec<f64> {
        (0..FRAME)
            .map(|n| amplitude * (core::f64::consts::TAU * (h * n) as f64 / FRAME as f64).sin())
            .collect()
    }

    /// A table whose frame `i` holds harmonic `i + 1`.
    fn ladder(count: usize) -> Frames {
        let frames: Vec<Vec<f64>> = (0..count).map(|i| partial(i + 1, 0.5)).collect();
        Frames::from_frames(&frames).expect("whole frames")
    }

    #[test]
    fn a_table_is_whole_frames_of_numbers_or_it_is_refused() {
        assert_eq!(Frames::from_samples(&[]), Err(EditError::WrongLength));
        assert_eq!(
            Frames::from_samples(&vec![0.0; FRAME + 3]),
            Err(EditError::WrongLength)
        );
        assert_eq!(
            Frames::from_samples(&vec![0.0; FRAME * (MAX_FRAMES + 1)]),
            Err(EditError::WrongLength)
        );
        let mut broken = vec![0.0; FRAME * 2];
        broken[9] = f32::INFINITY;
        assert_eq!(Frames::from_samples(&broken), Err(EditError::NotANumber));
        let table = Frames::from_samples(&vec![0.25; FRAME * 3]).expect("three frames");
        assert_eq!(table.count(), 3);
        assert_eq!(table.keys(), vec![0, 1, 2]);
        assert_eq!(Frames::silent(0).count(), 1);
        assert_eq!(Frames::silent(9_999).count(), MAX_FRAMES);
        assert!(Frames::silent(4).keys().is_empty());
    }

    #[test]
    fn frames_are_inserted_copied_removed_and_moved() {
        let mut table = ladder(3);
        let first = table.frame(0).expect("a frame").to_vec();
        table.duplicate(0).expect("room");
        assert_eq!(table.count(), 4);
        assert_eq!(table.frame(1), Some(first.as_slice()));
        table.insert(4, None).expect("room");
        assert!(!table.is_key(4));
        assert!(table.frame(4).expect("a frame").iter().all(|v| *v == 0.0));
        let third = table.frame(3).expect("a frame").to_vec();
        table.move_frame(3, 0).expect("both there");
        assert_eq!(table.frame(0), Some(third.as_slice()));
        table.remove(0).expect("there");
        assert_eq!(table.frame(0), Some(first.as_slice()));
        assert_eq!(table.remove(9), Err(EditError::NoSuchFrame));
        assert_eq!(table.insert(99, None), Err(EditError::NoSuchFrame));
        assert_eq!(
            table.insert(0, Some(&[0.0; 5])),
            Err(EditError::WrongLength)
        );
        let mut single = Frames::silent(1);
        assert_eq!(single.remove(0), Err(EditError::LastFrame));
        let mut full = Frames::silent(MAX_FRAMES);
        assert_eq!(full.insert(0, None), Err(EditError::Full));
    }

    #[test]
    fn a_reversed_or_shuffled_table_keeps_every_frame_and_a_seed_shuffles_alike() {
        let table = ladder(9);
        let mut backwards = table.clone();
        backwards.reverse();
        assert_eq!(backwards.frame(0), table.frame(8));
        backwards.reverse();
        assert_eq!(backwards, table);
        let (mut one, mut two, mut other) = (table.clone(), table.clone(), table.clone());
        one.shuffle(7);
        two.shuffle(7);
        other.shuffle(8);
        assert_eq!(one, two);
        assert_ne!(one, table);
        assert_ne!(one, other);
        // Every frame is still there exactly once.
        for index in 0..9 {
            let frame = table.frame(index).expect("a frame");
            let found = (0..9).filter(|at| one.frame(*at) == Some(frame)).count();
            assert_eq!(found, 1, "frame {index}");
        }
    }

    #[test]
    fn a_sort_by_brightness_orders_frames_by_their_partials() {
        // Frame i holds harmonic i + 1: shuffled, then sorted bright last.
        let mut table = ladder(6);
        table.shuffle(3);
        table.sort(SortKey::Brightness, false, &mut TestFourier);
        assert_eq!(table, ladder(6));
        table.sort(SortKey::Brightness, true, &mut TestFourier);
        let mut backwards = ladder(6);
        backwards.reverse();
        assert_eq!(table, backwards);
        // Loudness: a quieter frame first.
        let mut loud = Frames::from_frames(&[partial(1, 0.9), partial(1, 0.1)]).expect("two");
        loud.sort(SortKey::Loudness, false, &mut TestFourier);
        assert!(loud.frame(0).expect("a frame")[512] < 0.2);
    }

    #[test]
    fn keyframes_spread_over_a_longer_table_and_the_morph_comes_back_off() {
        let mut table = ladder(3);
        table.spread_keys(9).expect("room");
        assert_eq!(table.count(), 9);
        assert_eq!(table.keys(), vec![0, 4, 8]);
        assert_eq!(table.frame(4), ladder(3).frame(1));
        assert!(table.frame(2).expect("a frame").iter().all(|v| *v == 0.0));
        table.keep_keys().expect("keys");
        assert_eq!(table, ladder(3));
        assert_eq!(Frames::silent(3).keep_keys(), Err(EditError::NoKeys));
        assert_eq!(ladder(3).spread_keys(2), Err(EditError::OutOfRange));
    }

    #[test]
    fn the_editors_table_is_built_by_the_slots_own_path() {
        let table = ladder(4);
        let built = table.build(&mut TestFourier);
        let through_a_file =
            crate::table::from_samples(table.samples(), &mut TestFourier).expect("whole frames");
        assert_eq!(built, through_a_file);
        assert_eq!(built.frames(), 4);
    }
}
