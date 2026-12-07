//! ⛔⛔ **Scala scales (`.scl`) and keyboard maps (`.kbm`), read safely** (TASK-672).
//!
//! ▶ Both are open text formats, read here from their published description: a scale is a
//! description line, a count, then that many pitches — each in cents (it has a `.`) or a ratio
//! (`3/2`, or a whole number `2`) above the unison, the last being the period it repeats at; a
//! keyboard map is seven numbers (the pattern's size, the first and last keys retuned, the middle
//! key where the pattern's first entry sits, a reference key and its frequency, and the scale
//! degree each repetition of the pattern climbs by) and then the pattern itself, one scale degree
//! per key or `x` for a key that does not play. Lines starting with `!` are comments.
//!
//! ⛔ **Untrusted text** (a producer's download): every count and number is bounded before it is
//! trusted, and anything not whole is refused with the reason ([`ScalaError`]) — never a panic,
//! never a guess. Off the audio thread: what the engine plays is [`super::Tuning`], a table built
//! once from these ([`frequencies`]).

/// ⛔ The most text either file may be: a quarter of a megabyte.
pub const MAX_TEXT: usize = 256 * 1024;

/// ⛔ The most pitches a scale may have.
pub const MAX_DEGREES: usize = 512;

/// The most bytes of a scale's description kept (cut at a character).
pub const MAX_DESCRIPTION: usize = 255;

/// ⛔ The most entries a keyboard map's pattern may have — one per key.
pub const MAX_MAP: usize = 128;

/// The furthest a pitch may sit from the unison, in cents (a hundred octaves).
pub const MAX_CENTS: f64 = 120_000.0;

/// The lowest and highest frequency a key is given, in hertz; a scale whose far keys pass them
/// holds them there rather than being refused.
pub const AUDIBLE: (f64, f64) = (0.001, 100_000.0);

/// Middle C's frequency in equal temperament at A4 = 440 Hz — where an unmapped scale starts.
pub const MIDDLE_C_HZ: f64 = 261.625_565_300_598_6;

/// Why a scale or map was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScalaError {
    /// Longer than [`MAX_TEXT`].
    TooLong,
    /// A line it needs is not there (which one).
    Missing(&'static str),
    /// A number it could not read (the line, counted from one).
    BadNumber(usize),
    /// A ratio that is not two positive whole numbers.
    BadRatio(usize),
    /// More than [`MAX_DEGREES`] pitches, or none.
    DegreeCount,
    /// A pitch past [`MAX_CENTS`].
    OutOfRange(usize),
    /// A period at or below the unison: the scale would never climb.
    BadPeriod,
    /// A key number past 127, or a first key above the last.
    BadKey,
    /// A map pattern longer than [`MAX_MAP`].
    MapTooLong,
    /// A reference frequency that is not a positive number.
    BadFrequency,
    /// The reference key is not mapped, so nothing says where the scale sits.
    ReferenceUnmapped,
    /// A frequency came out as no number at all.
    Unplayable,
}

/// ⛔ **A scale**: its description and each degree's pitch above the unison, in cents; the last
/// is the period.
#[derive(Clone, Debug, PartialEq)]
pub struct Scale {
    /// What its file says it is.
    description: String,
    /// Degrees 1 to N, in cents; degree 0 (the unison) is implied.
    cents: Vec<f64>,
}

impl Default for Scale {
    fn default() -> Self {
        Self::equal(12, 1_200.0)
    }
}

/// The text's lines that are not comments, each with its number (from one).
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split('\n')
        .enumerate()
        .map(|(at, line)| (at + 1, line.strip_suffix('\r').unwrap_or(line)))
        .filter(|(_, line)| !line.trim_start().starts_with('!'))
}

/// The first whitespace-separated word of a line.
fn first_word(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

/// A whole number of at most nine digits.
fn whole(word: &str, line: usize) -> Result<u32, ScalaError> {
    if word.is_empty() || word.len() > 9 || !word.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ScalaError::BadNumber(line));
    }
    word.parse().map_err(|_| ScalaError::BadNumber(line))
}

/// A decimal number, finite.
fn decimal(word: &str, line: usize) -> Result<f64, ScalaError> {
    let plain = word.len() <= 40
        && !word.is_empty()
        && word
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+'));
    let value: f64 = if plain {
        word.parse().map_err(|_| ScalaError::BadNumber(line))?
    } else {
        return Err(ScalaError::BadNumber(line));
    };
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ScalaError::BadNumber(line))
    }
}

/// One pitch line: cents if it has a point, else a ratio of positive whole numbers.
fn pitch(word: &str, line: usize) -> Result<f64, ScalaError> {
    let cents = if word.contains('.') {
        decimal(word, line)?
    } else {
        let (top, bottom) = word.split_once('/').unwrap_or((word, "1"));
        let digits = |part: &str| {
            !part.is_empty() && part.len() <= 30 && part.bytes().all(|b| b.is_ascii_digit())
        };
        if !digits(top) || !digits(bottom) {
            return Err(ScalaError::BadRatio(line));
        }
        let (top, bottom): (f64, f64) = (
            top.parse().map_err(|_| ScalaError::BadRatio(line))?,
            bottom.parse().map_err(|_| ScalaError::BadRatio(line))?,
        );
        if top <= 0.0 || bottom <= 0.0 {
            return Err(ScalaError::BadRatio(line));
        }
        1_200.0 * (top / bottom).log2()
    };
    if cents.is_finite() && cents.abs() <= MAX_CENTS {
        Ok(cents)
    } else {
        Err(ScalaError::OutOfRange(line))
    }
}

impl Scale {
    /// ⛔ **A scale from its degrees in cents**, checked: one to [`MAX_DEGREES`] of them, each
    /// finite and inside [`MAX_CENTS`], the last (the period) above the unison.
    ///
    /// # Errors
    ///
    /// The first thing that is not whole.
    pub fn new(description: &str, cents: Vec<f64>) -> Result<Self, ScalaError> {
        if cents.is_empty() || cents.len() > MAX_DEGREES {
            return Err(ScalaError::DegreeCount);
        }
        for (at, value) in cents.iter().enumerate() {
            if !value.is_finite() || value.abs() > MAX_CENTS {
                return Err(ScalaError::OutOfRange(at + 1));
            }
        }
        if cents.last().is_none_or(|period| *period <= 0.0) {
            return Err(ScalaError::BadPeriod);
        }
        let mut end = description.len().min(MAX_DESCRIPTION);
        while !description.is_char_boundary(end) {
            end -= 1;
        }
        Ok(Self {
            description: description[..end].to_owned(),
            cents,
        })
    }

    /// `steps` equal steps to a period of `period` cents.
    #[must_use]
    pub fn equal(steps: usize, period: f64) -> Self {
        let steps = steps.clamp(1, MAX_DEGREES);
        Self {
            description: String::new(),
            cents: (1..=steps)
                .map(|step| period * step as f64 / steps as f64)
                .collect(),
        }
    }

    /// ⛔⛔ **Read a `.scl` file's text**, whole or refused.
    ///
    /// # Errors
    ///
    /// The first thing that is not whole — see [`ScalaError`].
    pub fn parse(text: &str) -> Result<Self, ScalaError> {
        if text.len() > MAX_TEXT {
            return Err(ScalaError::TooLong);
        }
        let mut lines = lines(text);
        // ⚠ The description may be blank; after it, a blank line is nothing.
        let (_, description) = lines.next().ok_or(ScalaError::Missing("description"))?;
        let mut lines = lines.filter(|(_, line)| !line.trim().is_empty());
        let (at, count) = lines.next().ok_or(ScalaError::Missing("count"))?;
        let count = whole(first_word(count), at)? as usize;
        if count == 0 || count > MAX_DEGREES {
            return Err(ScalaError::DegreeCount);
        }
        let mut cents = Vec::with_capacity(count);
        for _ in 0..count {
            let (at, line) = lines.next().ok_or(ScalaError::Missing("a pitch"))?;
            cents.push(pitch(first_word(line), at)?);
        }
        Self::new(description.trim(), cents)
    }

    /// What its file says it is.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Degrees 1 to N, in cents.
    #[must_use]
    pub fn cents(&self) -> &[f64] {
        &self.cents
    }

    /// How many degrees before it repeats.
    #[must_use]
    pub fn len(&self) -> usize {
        self.cents.len()
    }

    /// Never: a scale has at least its period.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cents.is_empty()
    }

    /// The period, in cents.
    #[must_use]
    pub fn period(&self) -> f64 {
        self.cents.last().copied().unwrap_or(1_200.0)
    }

    /// ⛔ **Degree `degree`'s pitch above the unison**, in cents — any whole degree, the scale
    /// repeating at its period both ways.
    #[must_use]
    pub fn cents_of(&self, degree: i64) -> f64 {
        let size = i64::try_from(self.cents.len()).unwrap_or(1).max(1);
        let periods = degree.div_euclid(size);
        let within = usize::try_from(degree.rem_euclid(size)).unwrap_or(0);
        let base = if within == 0 {
            0.0
        } else {
            self.cents[within - 1]
        };
        base + periods as f64 * self.period()
    }
}

/// ⛔ **A keyboard map**: which key plays which degree, and where the scale sits.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardMap {
    /// The first key retuned; the keys below it do not play.
    pub first: u8,
    /// The last key retuned; the keys above it do not play.
    pub last: u8,
    /// The key the pattern's first entry sits on.
    pub middle: u8,
    /// The key the reference frequency is given for.
    pub reference: u8,
    /// Its frequency, in hertz.
    pub frequency: f64,
    /// The degree each repetition of the pattern climbs by (`0`: the scale's own size).
    pub octave_degree: u16,
    /// ⛔ The pattern: each key's degree, `None` for a key that does not play. Empty: every key
    /// its own degree in order (a linear map).
    pub entries: Vec<Option<u16>>,
}

impl Default for KeyboardMap {
    /// ⛔ **The map a scale with none plays on**: linear, the scale's unison on middle C at its
    /// equal-tempered frequency, every key playing.
    fn default() -> Self {
        Self {
            first: 0,
            last: 127,
            middle: 60,
            reference: 60,
            frequency: MIDDLE_C_HZ,
            octave_degree: 0,
            entries: Vec::new(),
        }
    }
}

impl KeyboardMap {
    /// ⛔ **A map from its fields**, checked: keys inside 0–127 with the first not above the
    /// last, a positive finite frequency, a pattern of at most [`MAX_MAP`] entries.
    ///
    /// # Errors
    ///
    /// The first thing that is not whole.
    pub fn new(
        (first, last, middle, reference): (u32, u32, u32, u32),
        frequency: f64,
        octave_degree: u32,
        entries: Vec<Option<u16>>,
    ) -> Result<Self, ScalaError> {
        let key = |value: u32| u8::try_from(value).ok().filter(|key| *key <= 127);
        let (Some(first), Some(last), Some(middle), Some(reference)) =
            (key(first), key(last), key(middle), key(reference))
        else {
            return Err(ScalaError::BadKey);
        };
        if first > last {
            return Err(ScalaError::BadKey);
        }
        if !frequency.is_finite() || frequency <= 0.0 || frequency > AUDIBLE.1 {
            return Err(ScalaError::BadFrequency);
        }
        if entries.len() > MAX_MAP {
            return Err(ScalaError::MapTooLong);
        }
        let octave_degree = u16::try_from(octave_degree).map_err(|_| ScalaError::BadKey)?;
        Ok(Self {
            first,
            last,
            middle,
            reference,
            frequency,
            octave_degree,
            entries,
        })
    }

    /// ⛔⛔ **Read a `.kbm` file's text**, whole or refused.
    ///
    /// ⚠ A pattern with fewer entries than its size leaves the rest unmapped, as the format
    /// allows; entries past the size are ignored.
    ///
    /// # Errors
    ///
    /// The first thing that is not whole — see [`ScalaError`].
    pub fn parse(text: &str) -> Result<Self, ScalaError> {
        if text.len() > MAX_TEXT {
            return Err(ScalaError::TooLong);
        }
        let mut lines = lines(text).filter(|(_, line)| !line.trim().is_empty());
        let mut field = |name: &'static str| {
            lines
                .next()
                .map(|(at, line)| (at, first_word(line)))
                .ok_or(ScalaError::Missing(name))
        };
        let (at, size) = field("the map size")?;
        let size = whole(size, at)? as usize;
        if size > MAX_MAP {
            return Err(ScalaError::MapTooLong);
        }
        let mut key = |name: &'static str| -> Result<u32, ScalaError> {
            let (at, word) = field(name)?;
            whole(word, at)
        };
        let keys = (
            key("the first key")?,
            key("the last key")?,
            key("the middle key")?,
            key("the reference key")?,
        );
        let (at, frequency) = field("the reference frequency")?;
        let frequency = decimal(frequency, at)?;
        let (at, octave) = field("the octave degree")?;
        let octave = whole(octave, at)?;
        let mut entries = Vec::with_capacity(size);
        while entries.len() < size {
            match field("an entry") {
                Ok((_, "x" | "X")) => entries.push(None),
                Ok((at, word)) => {
                    let degree = whole(word, at)?;
                    entries.push(Some(
                        u16::try_from(degree).map_err(|_| ScalaError::BadNumber(at))?,
                    ));
                }
                Err(_) => break,
            }
        }
        // ⚠ A short pattern: the keys it does not reach do not play.
        entries.resize(size, None);
        let map = Self::new(keys, frequency, octave, entries)?;
        // A map of size zero is linear; it keeps no entries.
        Ok(map)
    }

    /// ⛔ Key `key`'s degree, or `None` when it does not play.
    #[must_use]
    pub fn degree_of(&self, key: u8, scale: &Scale) -> Option<f64> {
        let offset = i64::from(key) - i64::from(self.middle);
        if self.entries.is_empty() {
            return Some(scale.cents_of(offset));
        }
        let size = i64::try_from(self.entries.len()).unwrap_or(1);
        let repeat = offset.div_euclid(size);
        let at = usize::try_from(offset.rem_euclid(size)).unwrap_or(0);
        let degree = self.entries.get(at).copied().flatten()?;
        let octave = if self.octave_degree == 0 {
            scale.period()
        } else {
            scale.cents_of(i64::from(self.octave_degree))
        };
        Some(scale.cents_of(i64::from(degree)) + repeat as f64 * octave)
    }
}

/// ⛔⛔ **Every key's frequency, and which keys play**, from a scale on a keyboard map.
///
/// ⚠ A key that does not play (outside the map's range, or `x`) is still given a frequency — the
/// equal-tempered one from its neighbours' reference — so a glide or a bend through it moves
/// smoothly; the engine does not start a note on it.
///
/// # Errors
///
/// [`ScalaError::ReferenceUnmapped`] when the reference key has no degree;
/// [`ScalaError::Unplayable`] when a frequency comes out as no number.
pub fn frequencies(scale: &Scale, map: &KeyboardMap) -> Result<([f64; 128], u128), ScalaError> {
    let reference = map
        .degree_of(map.reference, scale)
        .ok_or(ScalaError::ReferenceUnmapped)?;
    let mut out = [0.0; 128];
    let mut plays = 0_u128;
    for key in 0..=127_u8 {
        let inside = key >= map.first && key <= map.last;
        let cents = match map.degree_of(key, scale).filter(|_| inside) {
            Some(cents) => {
                plays |= 1 << key;
                cents - reference
            }
            None => 100.0 * (f64::from(key) - f64::from(map.reference)),
        };
        let frequency = map.frequency * (cents / 1_200.0).exp2();
        if frequency.is_nan() {
            return Err(ScalaError::Unplayable);
        }
        out[usize::from(key)] = frequency.clamp(AUDIBLE.0, AUDIBLE.1);
    }
    Ok((out, plays))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A just-intonation major scale, written the way the files in the wild are.
    const JUST: &str = "! just.scl\n!\n Just intonation, five-limit major\n 7\n!\n 9/8\n 5/4\n 4/3\n 3/2 the fifth\n 5/3\n 15/8\n 2/1\n";

    #[test]
    fn a_scale_of_ratios_and_cents_is_read() {
        let scale = Scale::parse(JUST).expect("a sound file");
        assert_eq!(scale.description(), "Just intonation, five-limit major");
        assert_eq!(scale.len(), 7);
        assert!((scale.cents()[3] - 701.955_000_865_387_4).abs() < 1e-9);
        assert!((scale.period() - 1_200.0).abs() < 1e-12);
        let cents = Scale::parse("nineteen\n2\n63.15789\n1200.0\r\n").expect("cents");
        assert_eq!(cents.cents(), &[63.15789, 1_200.0]);
        // A whole number is a ratio over one.
        assert!((Scale::parse("\n1\n2\n").expect("an octave").period() - 1_200.0).abs() < 1e-12);
        // Degree arithmetic, both ways round the period.
        assert!((scale.cents_of(8) - (1_200.0 + 1_200.0 * (9.0_f64 / 8.0).log2())).abs() < 1e-9);
        assert!((scale.cents_of(-1) - (1_200.0 * (15.0_f64 / 8.0).log2() - 1_200.0)).abs() < 1e-9);
        assert_eq!(scale.cents_of(0), 0.0);
    }

    #[test]
    fn a_hostile_scale_is_refused_with_its_reason() {
        let refused = |text: &str| Scale::parse(text).expect_err(text);
        assert_eq!(refused(""), ScalaError::Missing("count"));
        assert_eq!(refused("d\n"), ScalaError::Missing("count"));
        assert_eq!(refused("d\nseven\n"), ScalaError::BadNumber(2));
        assert_eq!(refused("d\n0\n"), ScalaError::DegreeCount);
        assert_eq!(refused("d\n100000\n"), ScalaError::DegreeCount);
        assert_eq!(
            refused("d\n3\n100.0\n200.0\n"),
            ScalaError::Missing("a pitch")
        );
        assert_eq!(refused("d\n1\n-3/2\n"), ScalaError::BadRatio(3));
        assert_eq!(refused("d\n1\n0/2\n"), ScalaError::BadRatio(3));
        assert_eq!(refused("d\n1\n3/0\n"), ScalaError::BadRatio(3));
        assert_eq!(refused("d\n1\nabc\n"), ScalaError::BadRatio(3));
        assert_eq!(refused("d\n1\n1e400.0\n"), ScalaError::BadNumber(3));
        assert_eq!(refused("d\n1\nNaN.0\n"), ScalaError::BadNumber(3));
        assert_eq!(refused("d\n1\n9999999.0\n"), ScalaError::OutOfRange(3));
        assert_eq!(refused("d\n1\n-100.0\n"), ScalaError::BadPeriod);
        assert_eq!(refused("d\n1\n1/2\n"), ScalaError::BadPeriod);
        // A ratio of huge numbers is read as the ratio it is, or refused past the bound.
        let huge = format!("d\n1\n{}/1\n", "9".repeat(31));
        assert_eq!(refused(&huge), ScalaError::BadRatio(3));
        assert_eq!(refused(&"!\n".repeat(MAX_TEXT)), ScalaError::TooLong);
        // A description past its bound is cut at a character, never refused.
        let long = format!("{}\n1\n2/1\n", "é".repeat(400));
        let scale = Scale::parse(&long).expect("a long description");
        assert!(scale.description().len() <= MAX_DESCRIPTION);
        assert!(scale.description().chars().all(|c| c == 'é'));
    }

    #[test]
    fn a_keyboard_map_is_read_and_a_hostile_one_refused() {
        let text = "! white keys.kbm\n7\n0\n127\n60\n69\n440.0\n7\n0\n1\n2\n3\n4\n5\nx\n";
        let map = KeyboardMap::parse(text).expect("a sound map");
        assert_eq!(map.middle, 60);
        assert_eq!(map.reference, 69);
        assert_eq!(map.octave_degree, 7);
        assert_eq!(map.entries.len(), 7);
        assert_eq!(map.entries[6], None);
        assert_eq!(map.entries[2], Some(2));
        let refused = |text: &str| KeyboardMap::parse(text).expect_err(text);
        assert_eq!(refused(""), ScalaError::Missing("the map size"));
        assert_eq!(
            refused("0\n0\n127\n60\n69\n"),
            ScalaError::Missing("the reference frequency")
        );
        assert_eq!(refused("0\n0\n128\n60\n69\n440.0\n0\n"), ScalaError::BadKey);
        assert_eq!(
            refused("0\n100\n50\n60\n69\n440.0\n0\n"),
            ScalaError::BadKey
        );
        assert_eq!(
            refused("0\n0\n127\n60\n69\n-440.0\n0\n"),
            ScalaError::BadFrequency
        );
        assert_eq!(
            refused("0\n0\n127\n60\n69\n0.0\n0\n"),
            ScalaError::BadFrequency
        );
        assert_eq!(
            refused("129\n0\n127\n60\n69\n440.0\n0\n"),
            ScalaError::MapTooLong
        );
        assert_eq!(
            refused("2\n0\n127\n60\n69\n440.0\n2\n0\n99999999\n"),
            ScalaError::BadNumber(9)
        );
        // A short pattern: the rest do not play.
        let short = KeyboardMap::parse("3\n0\n127\n60\n60\n261.0\n3\n0\n").expect("short");
        assert_eq!(short.entries, vec![Some(0), None, None]);
    }

    #[test]
    fn twelve_equal_steps_on_the_standard_map_are_equal_temperament() {
        let (table, plays) =
            frequencies(&Scale::default(), &KeyboardMap::default()).expect("sound");
        assert_eq!(plays, u128::MAX);
        for key in 0..=127_u8 {
            let expected = 440.0 * ((f64::from(key) - 69.0) / 12.0).exp2();
            assert!(
                (table[usize::from(key)] / expected - 1.0).abs() < 1e-12,
                "{key}"
            );
        }
    }

    #[test]
    fn a_map_with_holes_and_a_reference_lands_where_it_says() {
        // The just scale on the white keys of a 12-key pattern, A4 at 440: the black keys do
        // not play, and every white key is its ratio from C, scaled so A sits on 440.
        let scale = Scale::parse(JUST).expect("a scale");
        let map = KeyboardMap::parse(
            "12\n0\n127\n60\n69\n440.0\n7\n0\nx\n1\nx\n2\n3\nx\n4\nx\n5\nx\n6\n",
        )
        .expect("a map");
        let (table, plays) = frequencies(&scale, &map).expect("sound");
        assert_eq!(plays & (1 << 61), 0, "C# does not play");
        assert_ne!(plays & (1 << 60), 0);
        let c = 440.0 * 3.0 / 5.0;
        for (key, ratio) in [
            (60, 1.0),
            (62, 9.0 / 8.0),
            (64, 5.0 / 4.0),
            (67, 1.5),
            (69, 5.0 / 3.0),
            (72, 2.0),
            (48, 0.5),
        ] {
            let got = table[key];
            let cents = 1_200.0 * (got / (c * ratio)).log2();
            assert!(cents.abs() < 1e-9, "key {key}: {cents} cents out");
        }
        // The reference unmapped: refused.
        let mut lost = map;
        lost.reference = 61;
        assert_eq!(
            frequencies(&scale, &lost),
            Err(ScalaError::ReferenceUnmapped)
        );
    }
}
