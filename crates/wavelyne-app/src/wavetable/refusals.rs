//! ⛔⛔ **Wavelyne Wavetable's file refusals, said in the producer's language** — TASK-676.2's
//! review (charter rule 6): a picture, a tuning file or a file too large to read was refused in an
//! English sentence, and a tuning's with Rust's own debug text (*"that scale file cannot be read
//! (BadNumber(3))"*). Each is a keyed refusal now ([`crate::refusal::keyed`]), the page's
//! `refusalText` saying it from the catalogues; a line number goes as its argument.

use wavelyne_dsp::devices::wavetable::engine::tuning::scala::ScalaError;
use wavelyne_dsp::devices::wavetable::spectral::ImageError;

use crate::refusal::keyed;

/// ⛔ Every key these refusals use, each in the catalogues (`every_key_is_in_the_catalogue`).
pub const KEYS: &[&str] = &[
    "wavetable.file.tooLarge",
    "wavetable.file.unreadable",
    "wavetable.file.notText",
    "wavetable.picture.tooLarge",
    "wavetable.picture.malformed",
    "wavetable.picture.empty",
    "wavetable.picture.patch",
    "wavetable.tuning.needsScale",
    "wavetable.tuning.tooLong",
    "wavetable.tuning.missingDescription",
    "wavetable.tuning.missingCount",
    "wavetable.tuning.missingPitch",
    "wavetable.tuning.missingMapSize",
    "wavetable.tuning.missingReference",
    "wavetable.tuning.missingLine",
    "wavetable.tuning.badNumber",
    "wavetable.tuning.badRatio",
    "wavetable.tuning.degreeCount",
    "wavetable.tuning.outOfRange",
    "wavetable.tuning.badPeriod",
    "wavetable.tuning.badKey",
    "wavetable.tuning.mapTooLong",
    "wavetable.tuning.badFrequency",
    "wavetable.tuning.referenceUnmapped",
    "wavetable.tuning.unplayable",
];

/// A file past what may be read for it.
#[must_use]
pub fn file_too_large() -> String {
    keyed("wavetable.file.tooLarge", &[])
}

/// A file the system would not hand over.
#[must_use]
pub fn file_unreadable() -> String {
    keyed("wavetable.file.unreadable", &[])
}

/// A tuning file that is not text.
#[must_use]
pub fn not_text() -> String {
    keyed("wavetable.file.notText", &[])
}

/// A keyboard map chosen without its scale.
#[must_use]
pub fn needs_scale() -> String {
    keyed("wavetable.tuning.needsScale", &[])
}

/// ⛔ A picture's refusal.
#[must_use]
pub fn picture(error: ImageError) -> String {
    keyed(
        match error {
            ImageError::TooLarge => "wavetable.picture.tooLarge",
            ImageError::Malformed => "wavetable.picture.malformed",
            ImageError::Empty => "wavetable.picture.empty",
            ImageError::Patch => "wavetable.picture.patch",
        },
        &[],
    )
}

/// ⛔ A scale's or a keyboard map's refusal, its line where it has one.
#[must_use]
pub fn tuning(error: &ScalaError) -> String {
    let line = |key: &str, at: usize| keyed(key, &[("line", at.to_string())]);
    match error {
        ScalaError::TooLong => keyed("wavetable.tuning.tooLong", &[]),
        ScalaError::Missing(what) => keyed(
            match *what {
                "description" => "wavetable.tuning.missingDescription",
                "count" => "wavetable.tuning.missingCount",
                "a pitch" => "wavetable.tuning.missingPitch",
                "the map size" => "wavetable.tuning.missingMapSize",
                "the reference frequency" => "wavetable.tuning.missingReference",
                _ => "wavetable.tuning.missingLine",
            },
            &[],
        ),
        ScalaError::BadNumber(at) => line("wavetable.tuning.badNumber", *at),
        ScalaError::BadRatio(at) => line("wavetable.tuning.badRatio", *at),
        ScalaError::DegreeCount => keyed("wavetable.tuning.degreeCount", &[]),
        ScalaError::OutOfRange(at) => line("wavetable.tuning.outOfRange", *at),
        ScalaError::BadPeriod => keyed("wavetable.tuning.badPeriod", &[]),
        ScalaError::BadKey => keyed("wavetable.tuning.badKey", &[]),
        ScalaError::MapTooLong => keyed("wavetable.tuning.mapTooLong", &[]),
        ScalaError::BadFrequency => keyed("wavetable.tuning.badFrequency", &[]),
        ScalaError::ReferenceUnmapped => keyed("wavetable.tuning.referenceUnmapped", &[]),
        ScalaError::Unplayable => keyed("wavetable.tuning.unplayable", &[]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key a keyed refusal carries.
    fn key_of(refusal: &str) -> String {
        let value: serde_json::Value = serde_json::from_str(refusal).expect("a keyed refusal");
        value["key"].as_str().expect("a key").to_owned()
    }

    #[test]
    fn every_key_is_in_the_catalogue() {
        let english: serde_json::Value =
            serde_json::from_str(include_str!("../../../../src/i18n/locales/en.json"))
                .expect("the English catalogue");
        for key in KEYS {
            let mut at = &english;
            for part in key.split('.') {
                at = &at[part];
            }
            assert!(at.is_string(), "{key} is not in en.json");
        }
    }

    #[test]
    fn every_refusal_says_a_key_of_its_own() {
        let mut said: Vec<String> = [
            file_too_large(),
            file_unreadable(),
            not_text(),
            needs_scale(),
            picture(ImageError::TooLarge),
            picture(ImageError::Malformed),
            picture(ImageError::Empty),
            picture(ImageError::Patch),
        ]
        .iter()
        .chain(
            [
                ScalaError::TooLong,
                ScalaError::Missing("description"),
                ScalaError::Missing("count"),
                ScalaError::Missing("a pitch"),
                ScalaError::Missing("the map size"),
                ScalaError::Missing("the reference frequency"),
                ScalaError::Missing("anything else"),
                ScalaError::BadNumber(3),
                ScalaError::BadRatio(4),
                ScalaError::DegreeCount,
                ScalaError::OutOfRange(5),
                ScalaError::BadPeriod,
                ScalaError::BadKey,
                ScalaError::MapTooLong,
                ScalaError::BadFrequency,
                ScalaError::ReferenceUnmapped,
                ScalaError::Unplayable,
            ]
            .iter()
            .map(tuning)
            .collect::<Vec<_>>()
            .iter(),
        )
        .map(|refusal| key_of(refusal))
        .collect();
        said.sort();
        let mut keys: Vec<String> = KEYS.iter().map(|key| (*key).to_owned()).collect();
        keys.sort();
        assert_eq!(said, keys, "each refusal its own key, and every key used");
        // A line number goes as its argument, never in the words.
        let value: serde_json::Value =
            serde_json::from_str(&tuning(&ScalaError::BadNumber(3))).expect("keyed");
        assert_eq!(value["args"]["line"], "3");
    }

    #[test]
    fn a_refused_picture_or_scale_reaches_the_page_keyed() {
        // ⛔ Through the app's own callers: a picture that is not one, a scale with a bad number.
        let refused = crate::wavetable::patch::read_image(b"not a png").expect_err("refused");
        assert_eq!(key_of(&refused), "wavetable.picture.malformed");
        // ⚠ A cents line (it has a point) that is no number: line 3.
        let refused = crate::wavetable::patch::scale_and_map("a scale\n1\n1.2.3\n", None)
            .expect_err("refused");
        assert_eq!(key_of(&refused), "wavetable.tuning.badNumber");
    }
}
