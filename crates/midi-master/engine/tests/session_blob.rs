//! The session a `.mid` carries, and everything it refuses (FMM-W01).
//!
//! ⛔⛔ **THE POINT OF THE WHOLE MECHANISM IS THAT ONE FILE HAS TWO READERS.**
//! A DAW must see an ordinary type-1 `.mid` and lay the parts out as separate
//! tracks; this product must see the blob and restore the session. So the
//! central assertion here is not "the blob comes back" — it is that **the file
//! with a blob and the file without one are the same MIDI file**: same header,
//! same track count, same notes, same markers. Anything else means the escape
//! hatch is not an escape hatch.
//!
//! ⚠ **`engine` carries the container and nothing else.** What a session
//! *document* contains belongs to `plugin/src/state.rs` and to the page, so
//! these use an opaque byte string. The second refusal — a truncated or hostile
//! document — is the deserializer's, and is tested where that lives.

use engine::arrange;
use engine::compose::{session_blob_for_export, session_in_file};
use engine::context::SessionContext;
use engine::midi::{
    drag_spike_pattern, pattern_to_smf, pattern_to_smf_with_session, song_to_smf,
    song_to_smf_with_session, MAX_SESSION_BLOB, SESSION_BLOB_VERSION, SESSION_TAG,
};
use engine::pattern::Song;
use engine::smf_read::session_blob;
use engine::StyleModel;
use midly::{MetaMessage, MidiMessage, Smf, TrackEventKind};

mod common;
use common::shipped_models;

/// A real arranged song rather than a hand-built one: a conductor track with
/// markers on it is where a stray meta event would actually be noticed.
fn song() -> Song {
    let model: StyleModel = shipped_models()
        .remove("trap")
        .expect("no `trap` in the shipped dataset");
    arrange::generate(&model, &SessionContext::default(), 5).expect("trap arranges at seed 5")
}

/// Stand-in for a session document. Not JSON on purpose — the container must
/// not care what is inside it.
const DOC: &[u8] = b"a session document, opaque to the engine";

/// Everything in a file except the session blob: the track count, and every
/// note, marker, tempo and track name in order.
///
/// ⛔ **Compared as a value rather than by re-writing the bytes**, because the
/// blob's own length changes the track chunk length and therefore the bytes —
/// which is exactly what a DAW does not care about and what a naive `assert_eq!`
/// on `Vec<u8>` would report as a difference.
fn musical_shape(bytes: &[u8]) -> (usize, Vec<String>) {
    let smf = Smf::parse(bytes).expect("a file this wrote must parse");
    let mut events = Vec::new();
    for (index, track) in smf.tracks.iter().enumerate() {
        for event in track {
            let delta = event.delta;
            let text = match event.kind {
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOn { key, vel },
                } => format!("{index}:{delta}:on:{channel}:{key}:{vel}"),
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOff { key, vel },
                } => format!("{index}:{delta}:off:{channel}:{key}:{vel}"),
                TrackEventKind::Meta(MetaMessage::Marker(text)) => {
                    format!("{index}:{delta}:marker:{}", String::from_utf8_lossy(text))
                }
                TrackEventKind::Meta(MetaMessage::Tempo(us)) => {
                    format!("{index}:{delta}:tempo:{us}")
                }
                TrackEventKind::Meta(MetaMessage::TrackName(name)) => {
                    format!("{index}:{delta}:name:{}", String::from_utf8_lossy(name))
                }
                // Deliberately skipped: this is the one event that is meant to
                // differ between the two files.
                _ => continue,
            };
            events.push(text);
        }
    }
    (smf.tracks.len(), events)
}

#[test]
fn a_song_with_a_session_is_the_same_midi_file_as_one_without() {
    let song = song();
    let plain = song_to_smf(&song);
    let carrying = song_to_smf_with_session(&song, Some(DOC));

    assert_ne!(plain, carrying, "the blob must actually be in there");
    assert_eq!(
        musical_shape(&plain),
        musical_shape(&carrying),
        "a DAW must see the same tracks, notes and markers either way"
    );
    assert_eq!(&carrying[..4], b"MThd", "still an SMF");
}

#[test]
fn a_pattern_with_a_session_is_the_same_midi_file_as_one_without() {
    let pattern = drag_spike_pattern();
    let plain = pattern_to_smf(&pattern);
    let carrying = pattern_to_smf_with_session(&pattern, Some(DOC));

    assert_ne!(plain, carrying);
    assert_eq!(musical_shape(&plain), musical_shape(&carrying));
}

#[test]
fn the_session_comes_back_out_of_both_shapes() {
    assert_eq!(
        session_blob(&song_to_smf_with_session(&song(), Some(DOC))).as_deref(),
        Some(DOC),
        "a song's blob"
    );
    assert_eq!(
        session_blob(&pattern_to_smf_with_session(
            &drag_spike_pattern(),
            Some(DOC)
        ))
        .as_deref(),
        Some(DOC),
        "a pattern's blob"
    );
}

#[test]
fn an_ordinary_midi_file_carries_no_session() {
    assert_eq!(session_blob(&song_to_smf(&song())), None);
    assert_eq!(session_blob(&pattern_to_smf(&drag_spike_pattern())), None);
}

#[test]
fn bytes_that_are_not_a_midi_file_are_a_none_rather_than_a_panic() {
    assert_eq!(session_blob(b""), None);
    assert_eq!(session_blob(b"not a midi file at all"), None);
}

/// ⛔⛔ **A HALF-DOWNLOADED FILE MUST NOT YIELD HALF A SESSION, AND THIS IS
/// THE TEST THAT FOUND IT.** `midly` parses a truncated file *without
/// complaining* — a song exported with a 4,000-byte session and cut to its
/// first 200 bytes still parses, and the event it hands back is correctly
/// tagged, correctly versioned and 168 bytes long. Every cut through the
/// document must be a `None`.
#[test]
fn a_file_cut_through_its_session_yields_nothing() {
    let document = vec![b'z'; 4000];
    let whole = song_to_smf_with_session(&song(), Some(&document));
    let full = session_blob(&whole).expect("the whole file carries its session");
    assert_eq!(full.len(), document.len());

    // Every byte from "nothing" to "one short of the whole document".
    let end = whole
        .windows(document.len())
        .position(|window| window == document.as_slice())
        .expect("the document is in the file verbatim")
        + document.len();
    for cut in (1..end).step_by(7) {
        assert_eq!(
            session_blob(&whole[..cut]),
            None,
            "a file cut at {cut} of {end} handed back a session"
        );
    }
}

#[test]
fn a_blob_over_the_cap_is_never_written() {
    let huge = vec![b'x'; MAX_SESSION_BLOB + 1];
    let song = song();
    assert_eq!(
        song_to_smf_with_session(&song, Some(&huge)),
        song_to_smf(&song),
        "over the cap must write the plain file, not a truncated blob"
    );
    // And an empty document is "there is no session", not a zero-length one.
    assert_eq!(
        song_to_smf_with_session(&song, Some(b"")),
        song_to_smf(&song)
    );
}

/// ⛔ **A file another product wrote into `0x7D` is not ours, and reading it as
/// ours is exactly the collision the three ASCII bytes exist to prevent.**
#[test]
fn somebody_elses_sequencer_specific_event_is_skipped() {
    let foreign = [0x7D, b'X', b'Y', b'Z', 1, b'h', b'i'];
    assert_eq!(session_blob(&with_meta(&foreign)), None);
}

/// ⛔ **An unknown version is refused, not guessed at.** A build that writes
/// version 2 must not have its blob half-read by this one.
#[test]
fn a_version_this_build_does_not_know_is_refused() {
    let mut future = Vec::from(SESSION_TAG);
    future.push(SESSION_BLOB_VERSION + 1);
    future.extend_from_slice(DOC);
    assert_eq!(session_blob(&with_meta(&future)), None);
}

/// ⛔ **A tag with nothing behind it.** `split_at_checked` is what makes this a
/// `None` rather than a slice panic, and the fixture is here so a future rewrite
/// that reaches for `payload[4]` fails this test instead of a producer.
#[test]
fn a_tag_with_no_document_behind_it_is_refused() {
    assert_eq!(session_blob(&with_meta(&SESSION_TAG)), None);
    let mut tag_and_version = Vec::from(SESSION_TAG);
    tag_and_version.push(SESSION_BLOB_VERSION);
    assert_eq!(session_blob(&with_meta(&tag_and_version)), None);
}

/// Write one hand-made `FF 7F` event into an otherwise ordinary file.
///
/// ⚠ Hand-built rather than round-tripped, because every case above is one the
/// writer refuses to produce — which is the point of testing them.
fn with_meta(payload: &[u8]) -> Vec<u8> {
    use midly::num::{u15, u28};
    use midly::{Format, Header, Timing, Track, TrackEvent};
    let track: Track = vec![
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::SequencerSpecific(payload)),
        },
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        },
    ];
    let smf = Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(960)),
        },
        tracks: vec![track],
    };
    let mut out = Vec::new();
    smf.write(&mut out).expect("writing to a Vec cannot fail");
    out
}

// ── The round trip, through the two functions both surfaces share ───────────

/// The session document as the page actually sends it — every field in
/// `SAVED_FIELDS`, with the arrangement it was exported with.
///
/// ⛔ **Hand-written from `src/state/session.ts`'s own list rather than
/// generated**, because the thing under test is that a field survives *verbatim*.
/// A fixture derived from the same struct the reader deserializes into could not
/// fail the way this is here to catch: a field one surface has and the other
/// does not being quietly dropped on the way through.
fn document(song: &Song) -> serde_json::Value {
    serde_json::json!({
        "selectedId": "trap-2000s-140-soft-keys",
        "seed": "ab12cd",
        "songSeed": "77ff00",
        "seedPinned": true,
        "bars": 8,
        "pins": { "bpm": 142.0, "keyRoot": 3, "scale": "minor", "swing": 0.56 },
        "autoSync": false,
        "complexity": "busy",
        "mood": "minor-key",
        "base": "uk-drill",
        "audioEnabled": true,
        "mutedLanes": ["closedHat", "openHat"],
        "soloedLanes": ["kick"],
        "lockedLanes": ["snare"],
        // ⚠ The field a native session has no home for. It is in here because
        // dropping it is the exact failure a re-serialize would cause.
        "lockedParams": ["kick:gain", "snare:decay"],
        "partsOff": ["counter"],
        "edited": true,
        "song": song,
        "songEdited": true,
    })
}

#[test]
fn every_field_a_session_carries_comes_back_out_of_the_file() {
    let song = song();
    let sent = document(&song);
    let blob = session_blob_for_export(Some(&sent)).expect("a real session is writable");
    let file = song_to_smf_with_session(&song, Some(&blob));

    let back = session_in_file(&file).expect("the file carries its session");
    assert_eq!(back, sent, "a field did not survive the round trip");
}

#[test]
fn a_document_that_is_not_an_object_is_never_written_and_never_read() {
    for not_a_session in [
        serde_json::json!(null),
        serde_json::json!(7),
        serde_json::json!("a session"),
        serde_json::json!([1, 2, 3]),
        serde_json::json!({}),
    ] {
        assert_eq!(
            session_blob_for_export(Some(&not_a_session)),
            None,
            "{not_a_session} was written"
        );
    }
    // And on the way in, where the bytes did not come from this writer.
    let song = song();
    for hostile in [
        b"null".as_slice(),
        b"7",
        b"\"a session\"",
        b"[1,2,3]",
        b"{ not json at all",
        b"",
    ] {
        let file = song_to_smf_with_session(&song, Some(hostile));
        assert_eq!(
            session_in_file(&file),
            None,
            "a hostile document was read back"
        );
    }
}

/// ⛔⛔ **THE BOUND `check_song_for_export` GIVES A `Song` FROM THE WEBVIEW,
/// APPLIED TO ONE ARRIVING IN A FILE.** The blob is page-supplied data coming
/// back out of a file somebody was *sent*, and an arrangement inside it reaches
/// the same tick arithmetic. A session whose song is out of bounds is refused
/// **whole** — not stripped of its song and applied anyway, which would be the
/// half-application this path exists to prevent.
#[test]
fn a_session_carrying_an_impossible_arrangement_is_refused_whole() {
    let mut impossible = song();
    impossible.bpm = f32::INFINITY;
    let sent = document(&impossible);
    let blob = session_blob_for_export(Some(&sent)).expect("it is still a JSON object");

    // The *writer* does not judge the arrangement: it is the page's own session,
    // and the page has already been through `check_song_for_export` to get here.
    let file = song_to_smf_with_session(&song(), Some(&blob));
    assert_eq!(
        session_in_file(&file),
        None,
        "the reader must refuse the whole session, song and all"
    );
}

/// ⚠ **A session with no arrangement in it is the ordinary case**, not an
/// error: `send` only stores a song the seed cannot reproduce.
#[test]
fn a_session_with_no_arrangement_reads_back_fine() {
    let sent = serde_json::json!({ "selectedId": "trap-2000s-140-soft-keys", "seed": "ab12cd", "song": null });
    let blob = session_blob_for_export(Some(&sent)).expect("writable");
    let file = song_to_smf_with_session(&song(), Some(&blob));
    assert_eq!(session_in_file(&file).as_ref(), Some(&sent));
}

/// ⛔⛔ **THE SOUND CHOICES TRAVEL, AND THE PAGE CANNOT AUTHOR THEM** (TASK-205).
/// `sessionDocument` is built from `SAVED_FIELDS`, which carries neither
/// `partSounds` nor `oneShots` — both are plugin-owned, deliberately. So a blob
/// built from the page's document alone restored the artist, the seeds, the pins,
/// the locks and the mutes, and put the **default instrument** on every
/// generator. The host side merges its own fields in at the export door.
#[test]
fn the_host_side_fields_are_merged_into_the_blob() {
    let song = song();
    let page = document(&song);
    let host = serde_json::json!({
        "partSounds": { "melody": { "preset": "0.0.0.0.0" } },
        "oneShots": { "snare": "C:/samples/snare.wav" },
        "oneShotsReversed": { "snare": true },
    });

    let blob = engine::compose::session_blob_merging(Some(&page), Some(&host))
        .expect("a real session is writable");
    let back = session_in_file(&song_to_smf_with_session(&song, Some(&blob)))
        .expect("the file carries its session");

    // Every field the page sent.
    assert_eq!(back["selectedId"], page["selectedId"]);
    assert_eq!(back["lockedParams"], page["lockedParams"]);
    // And every field only the host knew.
    assert_eq!(back["partSounds"], host["partSounds"]);
    assert_eq!(back["oneShots"], host["oneShots"]);
    // ⚠ **`oneShotsReversed` rides with `oneShots`**, because `state.rs` records
    // it being added once without being carried: *"the pad came back playing
    // forwards, silently"*.
    assert_eq!(back["oneShotsReversed"], host["oneShotsReversed"]);
}

/// ⚠ **Nothing to merge is the ordinary case**, and must be identical to what
/// the page alone produces — every caller written before TASK-205 sends `None`.
#[test]
fn merging_nothing_is_the_page_document_unchanged() {
    let page = document(&song());
    assert_eq!(
        engine::compose::session_blob_merging(Some(&page), None),
        session_blob_for_export(Some(&page)),
    );
}

/// ⛔ **The host side wins a collision**, which cannot happen today and is the
/// right way round if it ever does: the side that owns a field decides it.
#[test]
fn the_side_that_owns_a_field_decides_it() {
    let page = serde_json::json!({ "seed": "page", "partSounds": {} });
    let host = serde_json::json!({ "partSounds": { "melody": { "preset": "1.0.0.0.0" } } });
    let blob = engine::compose::session_blob_merging(Some(&page), Some(&host)).expect("writable");
    let back: serde_json::Value = serde_json::from_slice(&blob).expect("json");
    assert_eq!(back["seed"], "page");
    assert_eq!(back["partSounds"], host["partSounds"]);
}

/// ⛔⛔ **EACH PART'S SOUND RIDES ON ITS OWN TRACK, AND A DAW SEES THE SAME FILE**
/// (TASK-248, agreed with Freally Wavelyne). A carrier is one `FF 7F` at tick 0
/// of a part's track; the notes, markers and tempo must not move, and the
/// conductor's session blob must still come back as it went in.
#[test]
fn a_song_carrying_its_sounds_is_the_same_midi_file_and_reads_back() {
    use engine::midi::{read_part_carriers, song_to_smf_with_carriers, MAX_CARRIER_BYTES};
    use engine::pattern::Part;
    use std::collections::BTreeMap;

    let song = song();
    let drums = r#"{"preset":"kit.trap.1","library":"shared-v27","recipe":{"lane":"kick"}}"#;
    // ⚠ Chords, not Bass: trap's low end is its drums' 808 lane, so this song
    // has no Bass track to carry anything.
    let chords = r#"{"preset":"keys.trap.1.sustain.dark","library":"shared-v27"}"#;
    let carriers = BTreeMap::from([
        (Part::Drums, drums.to_owned()),
        (Part::Chords, chords.to_owned()),
        (Part::Bass, r#"{"preset":"bass.trap.1"}"#.to_owned()),
        // Over the bound: the other side would refuse it, so it is never written.
        (
            Part::Melody,
            format!(r#"{{"preset":"{}"}}"#, "x".repeat(MAX_CARRIER_BYTES)),
        ),
    ]);
    let plain = song_to_smf_with_session(&song, Some(DOC));
    let carrying = song_to_smf_with_carriers(&song, Some(DOC), &carriers);

    assert_ne!(plain, carrying, "the carriers must actually be in there");
    assert_eq!(
        musical_shape(&plain),
        musical_shape(&carrying),
        "a DAW must see the same tracks, notes and markers either way"
    );
    assert_eq!(
        read_part_carriers(&carrying),
        vec![
            ("FMM Drums".to_owned(), drums.to_owned()),
            ("FMM Chords".to_owned(), chords.to_owned()),
        ],
        "each carrier on its own part's track, in track order; the oversized one          skipped, and a part with no track carries nothing"
    );
    assert_eq!(
        session_blob(&carrying).as_deref(),
        Some(DOC),
        "the conductor's session is a different tag and must come back untouched"
    );
    assert!(
        read_part_carriers(&plain).is_empty(),
        "no carrier, nothing read"
    );
    assert!(read_part_carriers(b"not a midi file").is_empty());
}
