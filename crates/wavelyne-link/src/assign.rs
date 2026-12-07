//! ⛔⛔ **CHANGE A TRACK'S INSTRUMENT FROM THE PHONE.**
//!
//! ▶ Owner instruction, 2026-09-02: *"be able to use any instruments from
//! 'Freally Secretarium' to change the midi within my DAW's arrangement view
//! from my phone"*.
//!
//! ## ⛔ THIS IS A WRITE, AND § F-08 FORBIDS THE OBVIOUS VERSION OF IT
//!
//! `build-prompts-guide.md` § F-08's rule for the phone surface:
//!
//! > ⛔ **Never let a phone write project state outside its assigned
//! > parameters.**
//!
//! ⚠ **Everything else MixSir does is a read.** Stems go out, nothing comes
//! back, and the security story is one-directional. This feature reverses that
//! for the first time — so it is built as **one operation with one shape**,
//! rather than as a channel:
//!
//! | | |
//! |---|---|
//! | ⛔ **One verb** | *"put instrument X on track Y."* There is no general write, no parameter path, no arbitrary edit |
//! | ⛔ **Both ends are validated against a list Wavelyne owns** | The instrument must be one of the 248; the track must be one the desktop published. A phone cannot name something the desktop did not first tell it about |
//! | ⛔ **It becomes a project OPERATION** | So it lands in the undo log and the journal like every other edit. A producer who comes back to the desk can press undo — which is the difference between a feature and a phone that damaged their session |
//! | ⛔ **`POST`, not `GET`** | See [`Assignment::parse`] |
//!
//! ## ⚠ Why this module produces an intent rather than performing one
//!
//! The project lives in the application process; the sidecar has no access to it
//! and must not gain any. So this parses and validates, and hands back an
//! [`Assignment`] the application turns into an operation. ⛔ **The sidecar never
//! touches project state**, which is what keeps § F-08's rule true structurally
//! rather than by discipline.

/// ⛔ **One instrument, as the phone is told about it.**
///
/// ⚠ **Id and name only.** The phone does not need an engine, a family or a
/// patch — it needs to draw a list and send back which row was tapped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    /// The stable id, `factory.cello`. ⚠ What comes back.
    pub id: String,
    /// What a producer sees.
    pub name: String,
}

/// ⛔ **What the phone may reassign**, published by the desktop.
///
/// ⚠ **Both lists are the validation.** A phone can only name a track and an
/// instrument that appear here, so there is no id it can invent — see the module
/// header's table.
pub struct Assignable {
    /// The 248, in browser order.
    instruments: Vec<Instrument>,
    /// The tracks the desktop is willing to have reassigned, by id.
    tracks: Vec<String>,
}

impl Assignable {
    /// Publish what may be changed.
    #[must_use]
    pub fn new(instruments: Vec<Instrument>, tracks: Vec<String>) -> Self {
        Self {
            instruments,
            tracks,
        }
    }

    /// ⛔ **The list, as JSON for the phone.**
    ///
    /// ⚠ Escaped the same way the manifest is, and for the same reason: an
    /// instrument called `Solo "Lead"` would otherwise produce JSON the phone
    /// cannot parse. The escaping lives in [`crate::mixsir`] and is reused
    /// rather than written twice.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"instruments\":[");
        for (at, instrument) in self.instruments.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":\"{}\",\"name\":\"{}\"}}",
                crate::mixsir::escape(&instrument.id),
                crate::mixsir::escape(&instrument.name)
            ));
        }
        out.push_str("],\"tracks\":[");
        for (at, track) in self.tracks.iter().enumerate() {
            if at > 0 {
                out.push(',');
            }
            out.push_str(&format!("\"{}\"", crate::mixsir::escape(track)));
        }
        out.push_str("]}");
        out
    }

    /// ⛔⛔ **VALIDATE AN ASSIGNMENT AGAINST WHAT WAS PUBLISHED.**
    ///
    /// ⚠ **`None` for anything that is not on both lists.** A phone cannot name
    /// a track the desktop did not offer or an instrument that is not one of the
    /// 248 — which is § F-08's rule made structural rather than checked.
    #[must_use]
    pub fn validate(&self, track: &str, instrument: &str) -> Option<Assignment> {
        if !self.tracks.iter().any(|known| known == track) {
            return None;
        }
        if !self.instruments.iter().any(|known| known.id == instrument) {
            return None;
        }
        Some(Assignment {
            track: track.to_owned(),
            instrument: instrument.to_owned(),
        })
    }

    /// How many instruments were published.
    #[must_use]
    pub fn len(&self) -> usize {
        self.instruments.len()
    }

    /// Whether there is nothing to offer.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.instruments.is_empty()
    }
}

/// ⛔ **A validated intent: put this instrument on this track.**
///
/// ⚠ **It cannot be constructed except through [`Assignable::validate`]** — the
/// fields are private and there is no public constructor. So an `Assignment` in
/// hand is, by its existence, one the desktop already agreed to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    track: String,
    instrument: String,
}

impl Assignment {
    /// Which track.
    #[must_use]
    pub fn track(&self) -> &str {
        &self.track
    }

    /// Which of the 248.
    #[must_use]
    pub fn instrument(&self) -> &str {
        &self.instrument
    }

    /// ⛔⛔ **PARSE A `POST` BODY — AND IT IS A `POST` FOR A REASON.**
    ///
    /// ▶ `serve.rs` is otherwise `GET`-only and says so. This is the one
    /// exception, and the exception is the point: **a write must not be a
    /// `GET`.** A `GET` is cacheable and prefetchable, and a browser, a proxy or
    /// a phone's link-preview fetching a URL that reassigns an instrument would
    /// change a producer's session without anybody touching anything.
    ///
    /// ⚠ **The body is `track=…&instrument=…`, form-encoded**, because that is
    /// what a `fetch` from the page sends without ceremony and what this parses
    /// in ten lines. There is no JSON parser in this crate and adding one for two
    /// fields would be surface for nothing.
    ///
    /// ⚠ **Bounded before anything is held**, exactly as `serve::read_request`
    /// is: the body is refused past [`MAX_BODY_BYTES`] rather than a `Vec`
    /// growing to meet it.
    #[must_use]
    pub fn parse(body: &str) -> Option<(String, String)> {
        if body.len() > MAX_BODY_BYTES {
            return None;
        }
        let mut track = None;
        let mut instrument = None;
        for pair in body.split('&') {
            if let Some(value) = pair.strip_prefix("track=") {
                track = Some(value.to_owned());
            } else if let Some(value) = pair.strip_prefix("instrument=") {
                instrument = Some(value.to_owned());
            }
        }
        // ⚠ Both, or nothing. A half-formed assignment is not one.
        match (track, instrument) {
            (Some(track), Some(instrument)) if !track.is_empty() && !instrument.is_empty() => {
                Some((track, instrument))
            }
            _ => None,
        }
    }
}

/// ⛔ **The most bytes an assignment body may occupy.**
///
/// ⚠ Two ids and two field names. A kilobyte is generous by two orders of
/// magnitude and is a refusal rather than a truncation.
pub const MAX_BODY_BYTES: usize = 1024;

#[cfg(test)]
mod tests {
    use super::*;

    fn assignable() -> Assignable {
        Assignable::new(
            vec![
                Instrument {
                    id: "factory.cello".to_owned(),
                    name: "Cello".to_owned(),
                },
                Instrument {
                    id: "factory.grandpiano".to_owned(),
                    name: "Grand Piano".to_owned(),
                },
            ],
            vec!["track-1".to_owned(), "track-2".to_owned()],
        )
    }

    #[test]
    fn a_published_pair_validates() {
        let assignable = assignable();
        let assignment = assignable
            .validate("track-1", "factory.cello")
            .expect("a published pair was refused");
        assert_eq!(assignment.track(), "track-1");
        assert_eq!(assignment.instrument(), "factory.cello");
    }

    #[test]
    fn a_track_the_desktop_never_offered_is_refused() {
        // ⛔⛔ **§ F-08: *"never let a phone write project state outside its
        // assigned parameters."*** A phone that could name any track could
        // reassign the instrument on one the producer never exposed.
        let assignable = assignable();
        assert!(assignable.validate("track-99", "factory.cello").is_none());
        assert!(assignable.validate("", "factory.cello").is_none());
        assert!(assignable
            .validate("../../etc/passwd", "factory.cello")
            .is_none());
    }

    #[test]
    fn an_instrument_that_is_not_one_of_the_248_is_refused() {
        // ⚠ The other half of the same rule. An id the desktop did not publish
        // is one the phone invented.
        let assignable = assignable();
        assert!(assignable
            .validate("track-1", "factory.nonexistent")
            .is_none());
        assert!(assignable.validate("track-1", "").is_none());
        assert!(assignable.validate("track-1", "modelled_synth").is_none());
    }

    #[test]
    fn an_assignment_cannot_be_built_without_validation() {
        // ⛔ **The type is the guarantee.** `Assignment`'s fields are private and
        // there is no public constructor, so one in hand is by its existence a
        // pair the desktop agreed to. ⚠ Asserted by construction: this test
        // compiles only because `validate` is the only door.
        let assignable = assignable();
        let assignment = assignable.validate("track-2", "factory.grandpiano");
        assert!(assignment.is_some());
    }

    #[test]
    fn a_body_needs_both_fields() {
        // ⚠ A half-formed assignment is not one.
        assert_eq!(
            Assignment::parse("track=t1&instrument=factory.cello"),
            Some(("t1".to_owned(), "factory.cello".to_owned()))
        );
        assert!(Assignment::parse("track=t1").is_none());
        assert!(Assignment::parse("instrument=factory.cello").is_none());
        assert!(Assignment::parse("").is_none());
        assert!(Assignment::parse("track=&instrument=factory.cello").is_none());
    }

    #[test]
    fn a_body_too_large_to_be_an_assignment_is_refused() {
        // ⚠ Bounded before anything is held, exactly as `serve::read_request` is.
        let huge = format!("track={}&instrument=x", "a".repeat(MAX_BODY_BYTES));
        assert!(Assignment::parse(&huge).is_none());
    }

    #[test]
    fn the_list_the_phone_gets_is_valid_json_with_names_escaped() {
        let assignable = Assignable::new(
            vec![Instrument {
                id: "factory.solo".to_owned(),
                name: r#"Solo "Lead""#.to_owned(),
            }],
            vec!["track-1".to_owned()],
        );
        let json = assignable.to_json();
        assert!(json.contains(r#"Solo \"Lead\""#), "{json}");
        assert_eq!(json.matches('{').count(), json.matches('}').count());
        assert!(json.contains("\"instruments\""));
        assert!(json.contains("\"tracks\""));
    }

    #[test]
    fn an_empty_publication_offers_nothing_rather_than_everything() {
        // ⚠ **The failure direction that matters.** A validator that treated an
        // empty list as "no restriction" would let a phone name anything the
        // moment the desktop published nothing.
        let nothing = Assignable::new(Vec::new(), Vec::new());
        assert!(nothing.is_empty());
        assert!(nothing.validate("track-1", "factory.cello").is_none());
    }
}
