//! Standard MIDI File output.
//!
//! A `Pattern` becomes a type-0 SMF (one track, every lane merged); a `Song`
//! becomes type-1 — a conductor track carrying the tempo map and the section
//! markers, then one track per part. PPQ is [`crate::pattern::PPQ`], so the roll
//! subdivisions land on whole ticks.
//!
//! 808 slides are written as **overlapping notes**: the sliding note's
//! note-off comes *after* the destination's note-on. That overlap is the
//! convention every sampler reads as portamento, and it is the whole reason
//! drill and trap basslines sound the way they do — a gap instead of an
//! overlap retriggers the envelope and the slide disappears.

use midly::{
    num::{u15, u24, u28, u4, u7},
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent, TrackEventKind,
};

use crate::pattern::{
    Lane, Note, Part, Pattern, Scale, ScaleCharacter, Section, SectionTiling, Song, PPQ,
};

/// General MIDI drum note numbers, so a drum pattern is auditionable in any
/// DAW without a kit loaded.
///
/// **Every drum lane must map to a distinct note.** Two lanes sharing one key
/// on one channel is not a cosmetic clash: their note-ons and note-offs
/// interleave, so one lane's off silences the other's note and the DAW drops
/// whichever it cannot pair. Trap models layer a snap against a clap routinely
/// (`trap.json` lists both), so the two lanes really do coexist.
pub fn gm_drum_note(lane: Lane) -> u8 {
    match lane {
        Lane::Kick => 36,      // Bass Drum 1
        Lane::Snare => 38,     // Acoustic Snare
        Lane::Clap => 39,      // Hand Clap
        Lane::ClosedHat => 42, // Closed Hi-Hat
        Lane::OpenHat => 46,   // Open Hi-Hat
        Lane::Rim => 37,       // Side Stick
        // Electric Snare, not a second Acoustic Snare: the off-snare is a
        // separate voice on purpose, and sharing 38 with the main snare would
        // collapse it back into the lane it was split out of.
        Lane::OffSnare => 40,
        // Claves, not a second Hand Clap: GM has no finger snap, and 39 is
        // already the clap. A sharp, dry transient is the closest voice, and
        // being audibly separate from the clap is the point.
        Lane::Snap => 75, // Claves
        Lane::Perc => 47, // Low-Mid Tom
        // ⚠ 45 rather than 47: `Perc` already holds Low-Mid Tom, and a tom lane
        // that voices identically to the perc lane is not a second lane.
        Lane::Tom => 45,        // Low Tom
        Lane::Ride => 51,       // Ride Cymbal 1
        Lane::Crash => 49,      // Crash Cymbal 1
        Lane::Shaker => 82,     // Shaker
        Lane::Tambourine => 54, // Tambourine
        Lane::Cowbell => 56,    // Cowbell
        Lane::Woodblock => 76,  // Hi Wood Block
        // ── The lanes TASK-043A added ────────────────────────────────────
        //
        // ⛔ **Every one is a *distinct* GM note, and that is the rule this
        // table is checked against.** Two lanes sharing a note export to the
        // same drum, so the second lane is a lane the producer can see, edit
        // and drag out — and cannot hear apart from the first.
        Lane::SubKick => 35,    // Acoustic Bass Drum, the second kick
        Lane::GhostSnare => 34, // ⚠ GM has no ghost snare; 34 is unassigned in
        // the standard kit, which is better than sharing 38 with the snare it
        // answers — see the rule above.
        Lane::PedalHat => 44,  // Pedal Hi-Hat
        Lane::RideBell => 53,  // Ride Bell
        Lane::TomHigh => 50,   // High Tom
        Lane::TomLow => 41,    // Low Floor Tom
        Lane::Perc2 => 43,     // High Floor Tom — a second generic body
        Lane::Clave => 76 + 1, // Low Wood Block (77); `Snap` already holds 75
        Lane::Conga => 63,     // Open Hi Conga
        Lane::Bongo => 60,     // Hi Bongo
        Lane::Timbale => 65,   // High Timbale
        Lane::Triangle => 81,  // Open Triangle
        // ⚠ **The FX lanes get notes GM leaves to the kit's own devices.**
        // 27–29 are unassigned in the GM percussion map and are where every
        // modern kit puts its record-scratch and effect slots, so exporting
        // them cannot land on a real drum.
        Lane::Riser => 27,
        Lane::Impact => 28,
        Lane::Reverse => 29,
        // Pitched lanes carry their own pitch; this is never consulted.
        Lane::Sub | Lane::SubLow | Lane::Melody | Lane::Counter | Lane::Bass | Lane::Chords => 0,
    }
}

/// Whether a lane's notes carry real pitch or map to a fixed drum voice.
fn is_pitched(lane: Lane) -> bool {
    matches!(
        lane,
        Lane::Sub | Lane::SubLow | Lane::Melody | Lane::Counter | Lane::Bass | Lane::Chords
    )
}

/// MIDI channel 10 (index 9) is percussion by GM convention.
const DRUM_CHANNEL: u8 = 9;

/// The MIDI channel a pitched lane is written on.
///
/// ⛔ **Every pitched part used to be written on channel 0, and that is what
/// made an exported song unusable.** One track per part is only half of a
/// multi-part file: a great many hosts — FL Studio among them — split an
/// imported SMF by **channel** rather than by track, so melody, countermelody,
/// bass and chords all arrived on one instrument playing simultaneously. A bass
/// line an octave below a lead patch, chords underneath it, and every part's
/// note-offs cutting the others' held notes on the same key — which is the exact
/// collision this module's header warns about, arriving through the channel
/// rather than through the key.
///
/// The 808 gets its own rather than riding the drum channel, because it is
/// pitched: on channel 10 its notes would be read as drum voices and a sliding
/// 808 line would come out as a rattle of unrelated percussion.
fn pitched_channel(part: Part, lane: Lane) -> u8 {
    // The 808s are authored inside the drums part but are bass instruments, so
    // they are keyed off the lane rather than the part they travel in.
    //
    // ⛔ **`SubLow` gets 5, not 1.** It was added to `is_pitched` and not here,
    // so it fell through to the drums arm and landed on channel 1 — the same
    // channel as `Sub`. Two pitched basses on one channel is precisely the
    // collision the paragraph above describes: a host that splits by channel
    // merges the 808 and its sub layer into one instrument, their note-offs cut
    // each other on shared keys, and the producer cannot route them apart. It
    // is also the rule the rest of TASK-043A followed — every new lane took a
    // *distinct* GM note so that no two could arrive as one.
    match lane {
        Lane::Sub => return 1,
        Lane::SubLow => return 5,
        _ => {}
    }
    match part {
        Part::Melody => 0,
        Part::Bass => 2,
        Part::Chords => 3,
        Part::Counter => 4,
        // The two pitched lanes inside the drums part returned above; anything
        // else reaching here is unpitched and never asks for this function.
        Part::Drums => 1,
    }
}

/// The channel a **live** note goes out on (TASK-R02).
///
/// ⛔⛔ **Multi-out MIDI, by channel rather than by port.** Mike's sentence is
/// *"so that I can use Omnisphere within my DAW"* — melody to Omnisphere, bass
/// to Serum, drums to our own sampler, each on its own DAW instrument. The
/// roadmap proposes one note **port** per part; `nih-plug`'s `MidiConfig` models
/// exactly one output port and offers no way to declare more, so that route
/// needs a wrapper fork. A channel needs nothing: every host has routed by MIDI
/// channel for forty years.
///
/// ⛔ **And it removes the failure the entry warns about.** *"If a host cannot
/// route our extra ports, say so in the UI rather than emitting notes nobody
/// receives."* There is no dead port here to be silent about — a channel is
/// always delivered, and a producer whose instrument is omni (the default in
/// every DAW) hears exactly what they heard before.
///
/// ⚠ **The SAME mapping the exported song uses**, not a second one. A producer
/// who routes their rack for a dragged-in `.mid` and then presses Play must not
/// find the parts on different instruments — which is what two spellings of this
/// rule would guarantee. [`Layout::Song`] is the right arm because a live
/// session *is* the multi-part case: every part sounds at once.
#[must_use]
pub fn live_channel(part: Part, lane: Lane) -> u8 {
    if is_pitched(lane) {
        pitched_channel(part, lane)
    } else {
        DRUM_CHANNEL
    }
}

/// The SMF key signature for a session: accidentals, and whether it is minor.
///
/// Positive counts sharps, negative counts flats — the file format has no way
/// to say more than that. Two consequences worth knowing rather than
/// rediscovering in a DAW:
///
/// - **A mode is written as its parallel major or minor.** There is no way to
///   spell Dorian or Mixolydian in a key signature, so the flag reports the
///   scale's third and the count is the ordinary signature of the tonic. A
///   piano roll then highlights a key that is close rather than exact, which is
///   the best the format allows.
/// - **The spelling is not the model's.** A [`Pattern`] carries `key_root` as a
///   pitch class, so `"Ebm"` and `"D#m"` have already become the same 3 by the
///   time they arrive here. Six accidentals goes to sharps for that reason —
///   there is nothing left to prefer flats by.
fn key_signature(key_root: u8, scale: Scale) -> (i8, bool) {
    // ⛔ **Deferred to `theory::scale_character`, which is the one place that
    // answers "is this scale dark or bright".** This was a hand-written match
    // over every scale — fine at twelve, a drift hazard at forty-one — and then
    // briefly its own interval rule, which promptly disagreed with the character
    // table about the major blues scale: it carries *both* thirds, so "has a
    // minor third" called it minor while the table called it bright. Two rules
    // for one question is how a roll ends up tinting a scale bright over an
    // export that says minor. There is one rule now, and
    // `the_character_decides_the_signature` is what holds them together.
    //
    // Neutral is the only case left to decide here, and the third decides it:
    // the symmetric scales have no dark/bright opinion, so the format gets the
    // nearest thing it can express.
    let degrees = crate::theory::scale_semitones(scale);
    let minor = match crate::theory::scale_character(scale) {
        ScaleCharacter::Dark => true,
        ScaleCharacter::Bright => false,
        ScaleCharacter::Neutral => !degrees.contains(&4),
    };

    // A minor key borrows its signature from the major a minor third above.
    //
    // Reduced *before* the third is added: `key_root` is a `u8` off the wire on
    // the song path, and 253 or above overflowed the addition.
    let key_root = key_root % 12;
    let major_pc = if minor { (key_root + 3) % 12 } else { key_root };

    // Each step clockwise round the circle of fifths adds one sharp, and a
    // fifth is seven semitones.
    let sharps = (u16::from(major_pc) * 7 % 12) as i8;
    // 7 through 11 sharps are the same keys as 5 through 1 flats, spelled with
    // fewer accidentals — C# major is written as D♭.
    if sharps > 6 {
        (sharps - 12, minor)
    } else {
        (sharps, minor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Event {
    tick: u32,
    /// Note-offs sort before note-ons at the same tick, so a re-struck note
    /// does not silence its own retrigger.
    is_on: bool,
    channel: u8,
    key: u8,
    velocity: u8,
    /// The tick the note this event belongs to *started* at — the same value on
    /// the on and its off.
    ///
    /// ⛔ **This is what keeps a pair together when one end is filtered.** The
    /// song export drops notes that start past the end of a section, and
    /// deciding that per *event* dropped the on and kept the off: an unmatched
    /// note-off then landed inside the next section, on the same channel and
    /// key, where a DAW pairs it with that section's own note and cuts it dead.
    /// Judging both ends by the onset is what makes the filter operate on
    /// notes rather than on halves of them.
    origin: u32,
}

/// Where in a sliding note the destination takes over: halfway.
///
/// ⛔ **Shared with the sampler, because the two have to agree.** This is what
/// puts the destination's note-on in the exported file, and
/// `plugin::audio::sampler::glide_window` holds the origin pitch for exactly as
/// long — so the `.mid` and the `.wav` beside it in the same folder start
/// moving at the same instant. Spelled in two places it was one edit away from
/// silently desyncing, with no test that could see it.
pub fn slide_crossover(len_ticks: u32) -> u32 {
    len_ticks / 2
}

/// How far a slide's two notes overlap: a 32nd note.
///
/// Long enough that no sampler reads a gap and retriggers the envelope, short
/// enough that the origin pitch is not still sounding well into the
/// destination.
const SLIDE_OVERLAP_TICKS: u32 = PPQ / 8;

/// Push a note's on and off, both stamped with `origin` — the tick the note the
/// pair belongs to started at. For a slide's second note that is still the
/// *original* note's onset, so the whole gesture is kept or dropped together.
fn push_note(
    events: &mut Vec<Event>,
    channel: u8,
    key: u8,
    velocity: u8,
    on: u32,
    off: u32,
    origin: u32,
) {
    events.push(Event {
        tick: on,
        is_on: true,
        channel,
        key,
        velocity,
        origin,
    });
    events.push(Event {
        tick: off,
        is_on: false,
        channel,
        key,
        velocity: 0,
        origin,
    });
}

/// How a file addresses its channels.
///
/// ⛔ **A multi-part file and a single-clip file want opposite things.** In a
/// song, every part shares one file and hosts that split an import by channel
/// need them separated — that is what `pitched_channel` is for. A stem, or a
/// single pattern, is *one instrument in its own file*: putting it on channel 3
/// means a producer whose sampler listens on channel 1 (the default for most
/// instruments, and for FL's channel-filtered inputs) sees the clip land and
/// hears nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Every part in one file — separate them.
    Song,
    /// One part in its own file — the pitched lane takes channel 1.
    Single,
}

fn events_for(pattern: &Pattern, layout: Layout) -> Vec<Event> {
    let mut events = Vec::new();

    for lane in &pattern.lanes {
        let pitched = is_pitched(lane.lane);
        let channel = match (pitched, layout) {
            (false, _) => DRUM_CHANNEL,
            (true, Layout::Song) => pitched_channel(pattern.part, lane.lane),
            // ⚠ The 808 keeps its own channel even alone, because it travels
            // inside the *drums* pattern beside unpitched lanes — on channel 10
            // its slides would be read as unrelated drum voices.
            (true, Layout::Single) if lane.lane == Lane::Sub => 1,
            (true, Layout::Single) => 0,
        };

        for note in &lane.notes {
            // The clip's own start and end (TASK-041E). A trimmed clip has to
            // *export* trimmed, or the markers are a boundary the producer can
            // see and the file does not have.
            if !pattern.within_clip(note) {
                continue;
            }
            let key = if pitched {
                note.pitch
            } else {
                gm_drum_note(lane.lane)
            };
            let len = note.len_ticks.max(1);
            let velocity = note.vel.clamp(1, 127);

            // Only a pitched lane can slide: a drum lane's key *is* its voice,
            // so "sliding" one would just be a different drum. A slide onto the
            // note's own pitch is a no-op, and emitting it would put two notes
            // on one key — the collision the note-off pairing cannot survive.
            let destination = note
                .slide_to_pitch
                .filter(|d| pitched && *d != key && len >= 4);

            match destination {
                // Two overlapping notes, per this module's header: the
                // destination's note-on lands while the origin is still held,
                // and the origin's note-off follows it. Both stay inside the
                // note's own span, so a slide never lengthens the pattern.
                // ⛔ Saturating throughout: these ticks are untrusted on the song
                // path — `song_smf` takes a whole `Song` from the webview — and
                // `voice.rs` already writes down why that matters here.
                Some(destination) => {
                    let slide_at = note.start_tick.saturating_add(slide_crossover(len));
                    // ⛔ **`slideOverlap`, which three models author and this
                    // constant used to answer for.** Still clamped to a quarter
                    // of the note by the same rule: the overlap has to leave the
                    // destination sounding on its own, and `turbo`'s `"1/8"` on
                    // a 16th-note 808 would otherwise cover the whole gesture.
                    let overlap = note
                        .slide_overlap_ticks
                        .map_or(SLIDE_OVERLAP_TICKS, u32::from)
                        .clamp(1, len / 4);
                    push_note(
                        &mut events,
                        channel,
                        key,
                        velocity,
                        note.start_tick,
                        slide_at.saturating_add(overlap),
                        note.start_tick,
                    );
                    push_note(
                        &mut events,
                        channel,
                        destination,
                        velocity,
                        slide_at,
                        note.start_tick.saturating_add(len),
                        note.start_tick,
                    );
                }
                None => push_note(
                    &mut events,
                    channel,
                    key,
                    velocity,
                    note.start_tick,
                    note.start_tick.saturating_add(len),
                    note.start_tick,
                ),
            }
        }
    }

    // Stable ordering: by tick, then offs before ons. Without the second key a
    // note-off for the previous hit can land after the next note-on at the
    // same tick and cut it dead.
    events.sort_by(|a, b| a.tick.cmp(&b.tick).then(a.is_on.cmp(&b.is_on)));
    events
}

/// Write `events` onto `track` as deltas.
///
/// ⚠ Shared by [`pattern_to_smf`] and [`song_to_smf`], which differ in which
/// events they collect and not at all in how those are encoded.
fn push_events(track: &mut Track<'_>, events: Vec<Event>) {
    let mut last_tick = 0u32;
    for event in events {
        let delta = event.tick.saturating_sub(last_tick);
        last_tick = event.tick;

        let message = if event.is_on {
            MidiMessage::NoteOn {
                key: u7::new(event.key.min(127)),
                vel: u7::new(event.velocity.min(127)),
            }
        } else {
            MidiMessage::NoteOff {
                key: u7::new(event.key.min(127)),
                vel: u7::new(0),
            }
        };

        track.push(TrackEvent {
            delta: u28::new(delta),
            kind: TrackEventKind::Midi {
                channel: u4::new(event.channel),
                message,
            },
        });
    }
}

// ── The session, carried inside the file (FMM-W01) ─────────────────────────
//
// ⛔⛔ **A `.mid` LOSES EVERYTHING EXCEPT THE NOTES**, and the notes are the
// one part of a session that can be regenerated. The model, the seeds, the
// pins, the mood, the locks, the mutes and the pad assignments are what make a
// file *theirs* rather than *somebody's* — and a producer who drags an export
// back in gets an arrangement with no idea behind it.
//
// ▶ **The SMF spec has the escape hatch already.** `FF 7F`, the
// Sequencer-Specific Meta Event, which a reader is *required* to skip when it
// does not recognise it. So one file, two readers: a DAW opens it as an
// ordinary type-1 `.mid` and lays the parts out as separate tracks; this
// product opens it and the whole session comes back.
//
// ⚠ **This degrades gracefully, which is why it beats a sidecar file.** A
// producer who stops using this product still has a working MIDI file, and one
// that cannot be separated from its session by a copy-paste into another
// folder.

/// The four bytes every Freally session blob starts with.
///
/// ⛔ **`0x7D` is the MIDI Manufacturers Association's non-commercial ID** — the
/// one range defined as belonging to no company, so writing here squats on
/// nobody's registered ID. It is also the range most likely to collide with
/// somebody else's private data, which is exactly why the three bytes after it
/// spell `FMM`: a blob that is not ours is skipped rather than parsed.
pub const SESSION_TAG: [u8; 4] = [0x7D, b'F', b'M', b'M'];

/// The blob format's version, written after [`SESSION_TAG`].
///
/// ⛔ **A reader refuses a version it does not know rather than guessing.** A
/// half-applied session is worse than none: the producer would be looking at
/// their own artist name over somebody else's pins with nothing on screen
/// saying which fields survived.
pub const SESSION_BLOB_VERSION: u8 = 1;

/// Tag, version and the document's own length: the bytes before the document.
///
/// ⛔⛔ **THE LENGTH IS IN THE FILE BECAUSE `midly` READS A TRUNCATED ONE
/// WITHOUT COMPLAINING.** Measured 2026-09-16: a song exported with a 4,000-byte
/// session and then cut to its first 200 bytes still *parses*, and the meta
/// event it yields carries **168 bytes** — a document that is real, ours,
/// correctly tagged, correctly versioned, and half there. That is the exact
/// shape FMM-W01 names as the thing never to half-apply.
///
/// ▶ Relying on the document's own parser to notice would work almost always
/// and is the wrong place for it: the container knows how long it wrote, so the
/// container is what refuses. A reader that disagrees with the length returns
/// `None` and the notes import as any other `.mid`.
const SESSION_HEADER: usize = SESSION_TAG.len() + 1 + 4;

/// The largest session blob this will write or read, in bytes.
///
/// ⚠ **The cap on the way *in* is the point.** The blob is page-supplied data
/// coming back out of a file somebody was sent, so the reader has to refuse a
/// length before it allocates against it — the same rule `check_song_for_export`
/// applies to a `Song` from the webview. 4 MiB is far above a real session (a
/// fully arranged song serializes at a few hundred kilobytes) and far below
/// anything that would cost a DAW a pause.
pub const MAX_SESSION_BLOB: usize = 4 * 1024 * 1024;

/// The tempo to declare in a file, with a corrupt one made safe.
///
/// ⛔⛔ **ONE BOUND, BECAUSE THE FILE AND THE AUDIO OUT OF THE SAME DRAG MUST
/// AGREE** (TASK-218). This was spelled out twice here and a third time in
/// `plugin/src/audio/render.rs::tempo`, and the third one differed: it requires
/// `> 1.0` where these accepted `> 0.0`. So a project at 0.5 BPM wrote a `.mid`
/// declaring 0.5 beside a `.wav` rendered at 120 — the two halves of one drag
/// describing different music, which is exactly the defect the `acid` chunk was
/// added to fix, arriving from the other side.
///
/// ⚠ **`> 1.0` is the stricter of the two and therefore the one to keep.** A
/// tempo below one beat a minute is a corrupt project rather than a slow one,
/// and at 0.5 a four-bar loop is eight minutes long.
pub fn usable_tempo(bpm: f32) -> f32 {
    if bpm.is_finite() && bpm > 1.0 {
        bpm
    } else {
        // A file with no usable tempo still has to declare *something*; 120 is
        // the neutral guess and only a corrupt project reaches it.
        120.0
    }
}

/// Wrap a session document as the payload of one `FF 7F` event, or `None` when
/// there is nothing to carry or it is over [`MAX_SESSION_BLOB`].
///
/// ⛔ **Over the cap writes *nothing* rather than a truncated blob.** A
/// truncated JSON document is a file that reads as ours and then fails to
/// parse, which is the half-applied failure this whole path is shaped to avoid.
/// What is written is still a perfectly good `.mid`.
fn session_payload(blob: Option<&[u8]>) -> Option<Vec<u8>> {
    let blob = blob?;
    if blob.is_empty() || blob.len() > MAX_SESSION_BLOB {
        return None;
    }
    let mut payload = Vec::with_capacity(SESSION_HEADER + blob.len());
    payload.extend_from_slice(&SESSION_TAG);
    payload.push(SESSION_BLOB_VERSION);
    payload.extend_from_slice(&(blob.len() as u32).to_be_bytes());
    payload.extend_from_slice(blob);
    Some(payload)
}

/// Encode a pattern as a type-0 SMF.
pub fn pattern_to_smf(pattern: &Pattern) -> Vec<u8> {
    pattern_to_smf_with_session(pattern, None)
}

/// Encode a pattern as a type-0 SMF, carrying `session` in an `FF 7F` event.
///
/// ⚠ **A separate entry point rather than a parameter on [`pattern_to_smf`]**,
/// because the golden snapshots, the roster sweeps and every caller that just
/// wants the notes outnumber the export doors by twenty to one — and a file
/// with no session in it has to stay byte-identical to what those already pin.
pub fn pattern_to_smf_with_session(pattern: &Pattern, session: Option<&[u8]>) -> Vec<u8> {
    pattern_smf(pattern, session, None)
}

/// [`pattern_to_smf`], its track carrying the part's sound (`carrier`, JSON: see
/// [`PART_CARRIER_TAG`], TASK-248) at tick 0, after its name — as each part's
/// track of [`song_to_smf_with_carriers`] does. `None`, or JSON over
/// [`MAX_CARRIER_BYTES`], is [`pattern_to_smf`]'s file byte for byte.
///
/// ⛔ **What a whole-song drag writes, a file a part** (found by the app leg,
/// 2026-11-12): the drag's files carried no sound at all.
#[must_use]
pub fn pattern_to_smf_with_carrier(pattern: &Pattern, carrier: Option<&str>) -> Vec<u8> {
    pattern_smf(pattern, None, carrier.and_then(part_carrier).as_deref())
}

fn pattern_smf(pattern: &Pattern, session: Option<&[u8]>, carrier: Option<&[u8]>) -> Vec<u8> {
    // ⛔ **The rolls are baked here** (TASK-208). A file is static, so a chance
    // has to become a decision somewhere — and `EXPORT_PASS` makes that decision
    // the same one every time, which is why baking does not break the golden
    // snapshots or the byte-identical `web_parity` gate.
    let pattern = &*pattern.resolved(crate::pattern::EXPORT_PASS);
    let mut track = Track::new();

    // ⛔ **First in the track, before the tempo.** A meta event a DAW skips
    // costs nothing wherever it sits, but a *reader* that gives up early — and
    // several do, on a file they only need the header of — finds it here.
    let payload = session_payload(session);
    if let Some(payload) = &payload {
        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::SequencerSpecific(payload)),
        });
    }

    // The key too: drums do not care, but the 808 lane is pitched and the clip
    // is dropped into a project that already has a key — a DAW that reads this
    // transposes and highlights against the right one.
    push_conductor(
        &mut track,
        pattern.bpm,
        (pattern.time_sig_num, pattern.time_sig_den),
        Some((pattern.key_root, pattern.scale)),
    );

    let name = format!("{} — {:?}", style_label(&pattern.artist_id), pattern.part);
    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::TrackName(name.as_bytes())),
    });
    if let Some(carrier) = carrier {
        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::SequencerSpecific(carrier)),
        });
    }

    push_events(&mut track, events_for(pattern, Layout::Single));

    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });

    let smf = Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(PPQ as u16)),
        },
        tracks: vec![track],
    };

    let mut out = Vec::new();
    smf.write(&mut out).expect("writing to a Vec cannot fail");
    out
}

/// One part of a multi-part file, with the name its track carries.
#[derive(Debug, Clone, Copy)]
pub struct NamedPart<'a> {
    pub pattern: &'a Pattern,
    /// The track's name, as the DAW shows it.
    pub name: &'a str,
}

/// The tempo (microseconds a quarter note), the meter (its denominator as a
/// power of two) and, when one is known, the key — the meta events every file
/// this module writes opens its first track with.
fn push_conductor(track: &mut Track<'_>, bpm: f32, (num, den): (u8, u8), key: Option<(u8, Scale)>) {
    let bpm = usable_tempo(bpm);
    let us_per_quarter = (60_000_000.0 / bpm).round().clamp(1.0, 16_777_215.0) as u32;
    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::Tempo(u24::new(us_per_quarter))),
    });
    let den_pow = match den {
        1 => 0,
        2 => 1,
        8 => 3,
        16 => 4,
        32 => 5,
        _ => 2,
    };
    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::TimeSignature(num.max(1), den_pow, 24, 8)),
    });
    if let Some((root, scale)) = key {
        let (sharps, minor) = key_signature(root, scale);
        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::KeySignature(sharps, minor)),
        });
    }
}

/// Encode `parts` as a **type-1** SMF, each part a track named as the caller
/// says, at one tempo and meter — and with a key signature **only when `key`
/// is given**.
///
/// ▶ **Why it exists: Freally Flipcopy (its TASK-039), tag `shared-v6`.** A
/// copy of an audio loop is one `.mid` per layer it found plus one of every
/// layer together, and each must be named as its file is (*Loop - Bass - 120
/// BPM, C# Minor*) so the DAW's track says what the producer dragged.
/// [`pattern_to_smf`] names a track after a style and [`song_to_smf`] after the
/// product, and both write a key signature whatever the pattern carries — on a
/// part read out of audio, whose `key_root` nobody measured, that would be a
/// key presented where none was read.
///
/// ⚠ **One part is one track**, carrying the tempo, the meter and the notes,
/// on the single-clip channels ([`Layout::Single`]): a producer's sampler on
/// channel 1 hears it. **Several are a conductor track and one track per
/// part**, on the song's channels ([`Layout::Song`]), so a host that splits an
/// import by channel keeps the parts apart — exactly as [`song_to_smf`] lays
/// them out.
///
/// ⚠ A pure addition: nothing that already writes a file calls it.
pub fn parts_to_smf(
    parts: &[NamedPart<'_>],
    bpm: f32,
    time_sig: (u8, u8),
    key: Option<(u8, Scale)>,
) -> Vec<u8> {
    let resolved: Vec<_> = parts
        .iter()
        .map(|part| {
            (
                part.pattern.resolved(crate::pattern::EXPORT_PASS),
                part.name,
            )
        })
        .collect();
    fn named(name: &str) -> TrackEvent<'_> {
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::TrackName(name.as_bytes())),
        }
    }
    let end = TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    };

    let mut tracks: Vec<Track<'_>> = Vec::new();
    if let [(pattern, name)] = resolved.as_slice() {
        let mut track = Track::new();
        push_conductor(&mut track, bpm, time_sig, key);
        track.push(named(name));
        push_events(&mut track, events_for(pattern, Layout::Single));
        track.push(end);
        tracks.push(track);
    } else {
        let mut conductor = Track::new();
        push_conductor(&mut conductor, bpm, time_sig, key);
        conductor.push(end);
        tracks.push(conductor);
        for (pattern, name) in &resolved {
            let mut track = Track::new();
            track.push(named(name));
            push_events(&mut track, events_for(pattern, Layout::Song));
            track.push(end);
            tracks.push(track);
        }
    }

    let smf = Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(PPQ as u16)),
        },
        tracks,
    };
    let mut out = Vec::new();
    smf.write(&mut out).expect("writing to a Vec cannot fail");
    out
}

/// The tracks a song is written as, in the order they appear in the file.
///
/// Fixed rather than "whichever parts turned up", so two songs from the same
/// artist import into a DAW with their tracks in the same rows.
const TRACK_ORDER: [Part; 5] = [
    Part::Drums,
    Part::Chords,
    Part::Melody,
    Part::Counter,
    Part::Bass,
];

/// How a style model is written wherever it leaves this app on a **file**.
///
/// ⛔⛔ **A BARE PERFORMER NAME ON A FILE IS A BADGE OF ORIGIN.** That is the
/// form trademark and right-of-publicity law actually reaches — a file called
/// `Dark Trap 2010s · 130 BPM · music box pluck - Drums.mid`, or one whose embedded track name says `Dark Trap 2010s · 130 BPM · music box pluck`,
/// is indistinguishable from a file *by* Dark Trap 2010s · 130 BPM · music box pluck once it is sitting in
/// somebody else's project folder. The same name used to say **what a style
/// sounds like** is nominative use, which is the ground this product stands on
/// and what `docs/legal/disclaimer.md` says it is doing. `ArtistPane` made that
/// true on screen; this makes it true on everything that outlives the screen.
///
/// ⚠ **The compact form of the on-screen sentence, not a third wording.** The
/// UI says `Style of {name}` and `the {name} style`; a filename cannot carry
/// either without becoming unreadable at the width a producer browses a folder
/// at, so it carries the two-word tail of the same claim.
///
/// ⛔ **In `engine` rather than in either front end**, because the plugin, the
/// standalone and the browser all export, and a rule that lived in one of them
/// would be a rule the other two could ship without — which is exactly how
/// `wasm/src/bridge.rs` came to name a download after a performer while the
/// plugin's own template was being argued over.
pub fn style_label(artist_id: &str) -> String {
    format!("{artist_id} style")
}

/// The name US-011 gives this part's track.
///
/// ⛔ Public because the *stem* files are named from it too (`plugin/src/export.rs`).
/// A second table would let `FMM Melody.mid` carry a track called something else
/// — the file name and the file contradicting each other.
pub fn part_track_name(part: Part) -> &'static str {
    // US-011 names these exactly: "FMM Drums", ... — the producer sees which
    // rows came from this plugin in a project that already has twenty.
    match part {
        Part::Drums => "FMM Drums",
        Part::Chords => "FMM Chords",
        Part::Melody => "FMM Melody",
        Part::Counter => "FMM Counter",
        Part::Bass => "FMM Bass",
    }
}

fn section_marker(section: &Section) -> String {
    format!("{:?}", section.kind).to_uppercase()
}

/// Every event one part contributes across the whole song.
///
/// ⛔ **A section plays its clip on a loop, so the clip is tiled rather than
/// placed once.** A sixteen-bar verse over a four-bar pattern is that pattern
/// four times; writing it once would export three bars of silence out of every
/// four, which is the bug that makes an exported song sound like it is missing
/// most of itself.
fn song_events_for(song: &Song, part: Part) -> Vec<Event> {
    let mut events: Vec<Event> = Vec::new();

    for section in &song.sections {
        let Some(reference) = section.patterns.get(&part) else {
            continue;
        };
        let Some(pattern) = song.pattern(reference) else {
            continue;
        };

        // ⛔ **The geometry comes from `SectionTiling`, which the transport also
        // reads.** The drop-out span, the repeat count and the decay ramp were
        // all computed here once, and all three had to be got right twice — the
        // second time by the code that plays the song rather than exports it.
        // Two walks over the same fields are free to disagree, and then what a
        // producer hears is not what they exported.
        let tiling = SectionTiling::of(song, section, reference, pattern);

        // Computed once and reused for every repeat: `events_for` allocates,
        // walks every note and sorts, and it is a pure function of the pattern —
        // so recomputing it per tile was doing that work up to four times per
        // section for an identical answer, which the outer sort then discarded
        // anyway.
        let mut clip_events = events_for(pattern, Layout::Song);

        // ⛔ **A slide's destination that starts past a resized clip's end is
        // dropped with its off.** The loop-point trim below pulls every off back
        // to the clip end, but a destination on sits *after* its note's onset —
        // left where it was, it landed past its own pulled-back off and the key
        // hung into the next repeat. A no-op for a clip nobody resized.
        let past_end: Vec<(u8, u8, u32)> = clip_events
            .iter()
            .filter(|event| {
                event.is_on
                    && event.tick > event.origin
                    && event.tick
                        >= event
                            .origin
                            .saturating_add(tiling.held_within(event.origin, u32::MAX))
            })
            .map(|event| (event.channel, event.key, event.origin))
            .collect();
        if !past_end.is_empty() {
            clip_events
                .retain(|event| !past_end.contains(&(event.channel, event.key, event.origin)));
        }

        for repeat in 0..tiling.repeats {
            let offset = tiling.offset(repeat);
            for event in clip_events.iter().copied() {
                if !tiling.sounds(repeat, event.origin) {
                    continue;
                }
                // ⛔ **Trimmed at the loop point, exactly as `flatten_parts`
                // trims the note length** — see `SectionTiling::held_within`.
                // These events are already split into on and off, so the rule
                // lands on the *tick* here rather than on a length: an off (or a
                // slide's destination on) that would fall past the end of a
                // resized repeat is pulled back to the loop point instead of
                // being written inside the next one, where the same pitch has
                // been re-struck. Without this the file and the transport
                // disagree, which is the one thing this module shares
                // `SectionTiling` to prevent.
                let within = event.origin.saturating_add(
                    tiling.held_within(event.origin, event.tick.saturating_sub(event.origin)),
                );
                let tick = tiling
                    .section_start
                    .saturating_add(offset)
                    .saturating_add(if event.is_on { event.tick } else { within });
                // ⚠ Only the note-*on* carries the fade. A note-off's velocity
                // is a release value no sampler reads as loudness, and scaling
                // it would ramp a number that means nothing.
                //
                // ⛔ **Sampled at `origin`, not at `tick`, so the file agrees
                // with what plays.** `flatten_parts` evaluates the ramp once at
                // each note's onset; the two coincide for a plain note, but an
                // 808 slide emits its destination note-on at `start + len / 2`,
                // so sampling `event.tick` read the ramp half a note later and
                // wrote a quieter value than the transport and the stem files
                // carry. Measured at 1–8 divergences per song across every
                // shipped model — small, reproducible, and exactly the class of
                // "the export is not what you heard" this module now shares
                // `SectionTiling` to prevent.
                let velocity = if event.is_on {
                    tiling.velocity(repeat, event.origin, event.velocity)
                } else {
                    event.velocity
                };
                events.push(Event {
                    tick,
                    velocity,
                    ..event
                });
            }
        }
    }

    events.sort_by(|a, b| a.tick.cmp(&b.tick).then(a.is_on.cmp(&b.is_on)));
    events
}

/// The five bytes every part's sound carrier starts with: the non-commercial
/// manufacturer ID and `FMMP` ("P" for preset), so a reader tells it from the
/// conductor's session blob ([`SESSION_TAG`]) by the fifth byte.
///
/// ⛔ **Agreed with Freally Wavelyne, 2026-11-02** (its TASK-398A, our TASK-248):
/// at tick 0 of each part's own track, `FF 7F` whose data is this tag, the
/// version byte [`PART_CARRIER_VERSION`], then UTF-8 JSON
/// `{"preset": "<address>", "library": "shared-vNN"}`, with a `"recipe"` when
/// the part's sound was rebuilt from a reference (a cloned kit or a matched
/// patch). A reader ignores keys it does not know.
pub const PART_CARRIER_TAG: [u8; 5] = [0x7D, b'F', b'M', b'M', b'P'];

/// The carrier's version byte.
pub const PART_CARRIER_VERSION: u8 = 1;

/// The most a carrier's JSON may be: Wavelyne bounds what it reads at 64 KiB
/// against hostile files, and a recipe is a few kilobytes.
pub const MAX_CARRIER_BYTES: usize = 64 * 1024;

/// One part's carrier, ready to write: `None` when the JSON is over the bound,
/// so a drag never carries what the other side would refuse.
#[must_use]
pub fn part_carrier(json: &str) -> Option<Vec<u8>> {
    (json.len() <= MAX_CARRIER_BYTES).then(|| {
        let mut out = PART_CARRIER_TAG.to_vec();
        out.push(PART_CARRIER_VERSION);
        out.extend_from_slice(json.as_bytes());
        out
    })
}

/// Every part carrier in a `.mid`, by its track's name, as JSON text.
///
/// The other half of [`part_carrier`]: what a host reading the drag sees. A
/// payload that is not ours, a version this does not know, or JSON over the
/// bound is skipped.
#[must_use]
pub fn read_part_carriers(bytes: &[u8]) -> Vec<(String, String)> {
    let Ok(smf) = Smf::parse(bytes) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for track in &smf.tracks {
        let mut name = String::new();
        for event in track {
            match event.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(text)) => {
                    name = String::from_utf8_lossy(text).into_owned();
                }
                TrackEventKind::Meta(MetaMessage::SequencerSpecific(data))
                    if data.len() > PART_CARRIER_TAG.len()
                        && data[..PART_CARRIER_TAG.len()] == PART_CARRIER_TAG
                        && data[PART_CARRIER_TAG.len()] == PART_CARRIER_VERSION
                        && data.len() - PART_CARRIER_TAG.len() - 1 <= MAX_CARRIER_BYTES =>
                {
                    if let Ok(json) = std::str::from_utf8(&data[PART_CARRIER_TAG.len() + 1..]) {
                        out.push((name.clone(), json.to_owned()));
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Encode a whole song as a type-1 SMF: a conductor track, then one per part.
///
/// This is what US-011's "one drag lays the whole song on the DAW timeline"
/// means, and the reason [`Section::drop_out_beats`] and [`Section::decay`] are
/// fields rather than decoration — they are read here, so a transition the
/// timeline draws is a transition the file contains.
pub fn song_to_smf(song: &Song) -> Vec<u8> {
    song_to_smf_with_session(song, None)
}

/// Encode a whole song, carrying `session` in an `FF 7F` event on the conductor
/// track (FMM-W01). See [`pattern_to_smf_with_session`] for why this is its own
/// entry point.
pub fn song_to_smf_with_session(song: &Song, session: Option<&[u8]>) -> Vec<u8> {
    song_to_smf_with_carriers(song, session, &std::collections::BTreeMap::new())
}

/// [`song_to_smf_with_session`], each part's track carrying its sound
/// (`carriers`, JSON by part: see [`PART_CARRIER_TAG`], TASK-248). A part with
/// no carrier, or one over [`MAX_CARRIER_BYTES`], is written as before.
pub fn song_to_smf_with_carriers(
    song: &Song,
    session: Option<&[u8]>,
    carriers: &std::collections::BTreeMap<Part, String>,
) -> Vec<u8> {
    // ⛔ **The rolls are baked here too** — see `pattern_to_smf_with_session`.
    let song = &*song.resolved(crate::pattern::EXPORT_PASS);
    let ticks_per_bar = song.ticks_per_bar();

    // ── The conductor track: tempo, meter, key, and where the sections are.
    let mut conductor = Track::new();

    // ⚠ **On the conductor track, which is the one track a type-1 file always
    // has.** The part tracks come and go with what the arrangement plays; the
    // reader would otherwise have to guess where to look.
    let payload = session_payload(session);
    if let Some(payload) = &payload {
        conductor.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::SequencerSpecific(payload)),
        });
    }
    push_conductor(
        &mut conductor,
        song.bpm,
        (song.time_sig_num, song.time_sig_den),
        Some((song.key_root, song.scale)),
    );

    let title = format!("{} — song", style_label(&song.artist_id));
    conductor.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::TrackName(title.as_bytes())),
    });

    // Markers are how the arrangement survives the export: a producer opening
    // the file sees INTRO / VERSE / HOOK on the DAW's own ruler rather than one
    // undifferentiated run of bars.
    let mut last_tick = 0u32;
    let mut markers: Vec<(u32, String)> = song
        .sections
        .iter()
        .map(|section| {
            (
                section.start_bar.saturating_mul(ticks_per_bar),
                section_marker(section),
            )
        })
        .collect();
    markers.extend(song.sections.iter().flat_map(|s| {
        s.markers
            .iter()
            .map(|m| (s.start_bar.saturating_mul(ticks_per_bar), m.clone()))
    }));
    // Stable, so a section's own kind marker stays ahead of any custom marker
    // sharing its tick.
    markers.sort_by_key(|(tick, _)| *tick);
    for (tick, text) in &markers {
        conductor.push(TrackEvent {
            delta: u28::new(tick.saturating_sub(last_tick)),
            kind: TrackEventKind::Meta(MetaMessage::Marker(text.as_bytes())),
        });
        last_tick = *tick;
    }
    conductor.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });

    let mut tracks = vec![conductor];
    // ⚠ Built before the tracks, which borrow them until the file is written.
    let sounds: std::collections::BTreeMap<Part, Vec<u8>> = carriers
        .iter()
        .filter_map(|(part, json)| part_carrier(json).map(|bytes| (*part, bytes)))
        .collect();

    // ── One track per part that plays anywhere in the song.
    for part in TRACK_ORDER {
        let events = song_events_for(song, part);
        if events.is_empty() {
            continue;
        }

        let mut track = Track::new();
        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::TrackName(part_track_name(part).as_bytes())),
        });
        if let Some(payload) = sounds.get(&part) {
            track.push(TrackEvent {
                delta: u28::new(0),
                kind: TrackEventKind::Meta(MetaMessage::SequencerSpecific(payload)),
            });
        }

        push_events(&mut track, events);

        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        });
        tracks.push(track);
    }

    let smf = Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(PPQ as u16)),
        },
        tracks,
    };

    let mut out = Vec::new();
    smf.write(&mut out).expect("writing to a Vec cannot fail");
    out
}

/// A short, valid pattern for exercising the export and drag paths before the
/// generators exist. Real, not a stub: four bars of kick, snare and hats that
/// a DAW will happily play.
pub fn drag_spike_pattern() -> Pattern {
    use crate::pattern::{LaneTrack, Part, Scale};

    let sixteenth = PPQ / 4;
    let bar = PPQ * 4;
    let mut kick = Vec::new();
    let mut snare = Vec::new();
    let mut hats = Vec::new();

    for b in 0..4u32 {
        let start = b * bar;
        // Kick on 1 and the "and" of 3 — a plain trap skeleton.
        for offset in [0, bar / 2 + PPQ / 2] {
            kick.push(Note {
                model_vel: None,
                start_tick: start + offset,
                len_ticks: PPQ / 2,
                pitch: 36,
                vel: 112,
                slide_to_pitch: None,
                slide_ms: None,
                slide_overlap_ticks: None,
                timing_locked: false,
                articulation: None,
                reversed: false,
                chance: None,
                vel_range: None,
            });
        }
        // Snare on beat 3 only: half-time.
        snare.push(Note {
            model_vel: None,
            start_tick: start + PPQ * 2,
            len_ticks: PPQ / 2,
            pitch: 38,
            vel: 118,
            slide_to_pitch: None,
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        });
        // Straight 16th hats.
        for i in 0..16u32 {
            hats.push(Note {
                model_vel: None,
                start_tick: start + i * sixteenth,
                len_ticks: sixteenth / 2,
                pitch: 42,
                vel: if i % 4 == 0 { 100 } else { 72 },
                slide_to_pitch: None,
                slide_ms: None,
                slide_overlap_ticks: None,
                timing_locked: false,
                articulation: None,
                reversed: false,
                chance: None,
                vel_range: None,
            });
        }
    }

    Pattern {
        loop_region: None,
        clip_region: None,
        id: "drag-spike".into(),
        part: Part::Drums,
        artist_id: "spike".into(),
        seed: 0,
        song_seed: 0,
        bars: 4,
        bpm: 140.0,
        time_sig_num: 4,
        time_sig_den: 4,
        key_root: 0,
        scale: Scale::NaturalMinor,
        lanes: vec![
            LaneTrack {
                lane: Lane::Kick,
                notes: kick,
            },
            LaneTrack {
                lane: Lane::Snare,
                notes: snare,
            },
            LaneTrack {
                lane: Lane::ClosedHat,
                notes: hats,
            },
        ],
        ppq: PPQ,
        mood: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::{LaneTrack, Part, Scale};

    fn tiny(lane: Lane, notes: Vec<Note>) -> Pattern {
        Pattern {
            loop_region: None,
            clip_region: None,
            id: "t".into(),
            part: Part::Drums,
            artist_id: "t".into(),
            seed: 1,
            song_seed: 1,
            bars: 1,
            bpm: 140.0,
            time_sig_num: 4,
            time_sig_den: 4,
            key_root: 0,
            scale: Scale::NaturalMinor,
            lanes: vec![LaneTrack { lane, notes }],
            ppq: PPQ,
            mood: None,
        }
    }

    fn note(start: u32, len: u32, pitch: u8) -> Note {
        Note {
            model_vel: None,
            start_tick: start,
            len_ticks: len,
            pitch,
            vel: 100,
            slide_to_pitch: None,
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        }
    }

    // ── `parts_to_smf` (Freally Flipcopy, `shared-v6`) ─────────────────────

    /// A written file's format, each track's name and note channels, whether it
    /// declares a key, and its tempo.
    type ReadBack = (Format, Vec<(Option<String>, Vec<u8>)>, bool, Option<u32>);

    fn read_back(bytes: &[u8]) -> ReadBack {
        let smf = Smf::parse(bytes).expect("a file parts_to_smf wrote must parse");
        let mut keyed = false;
        let mut tempo = None;
        let tracks = smf
            .tracks
            .iter()
            .map(|track| {
                let mut name = None;
                let mut channels = Vec::new();
                for event in track {
                    match event.kind {
                        TrackEventKind::Meta(MetaMessage::TrackName(n)) => {
                            name = Some(String::from_utf8_lossy(n).into_owned());
                        }
                        TrackEventKind::Meta(MetaMessage::KeySignature(..)) => keyed = true,
                        TrackEventKind::Meta(MetaMessage::Tempo(t)) => tempo = Some(t.as_int()),
                        TrackEventKind::Midi { channel, .. }
                            if !channels.contains(&channel.as_int()) =>
                        {
                            channels.push(channel.as_int());
                        }
                        _ => {}
                    }
                }
                (name, channels)
            })
            .collect();
        (smf.header.format, tracks, keyed, tempo)
    }

    fn part(part: Part, lane: Lane, notes: Vec<Note>) -> Pattern {
        Pattern {
            part,
            ..tiny(lane, notes)
        }
    }

    /// ▶ Flipcopy's layer page: one part is one track, named as its file is, on
    /// the single-clip channel — and no key signature unless a key was read.
    #[test]
    fn one_part_is_one_named_track_with_no_key_unless_one_is_given() {
        let bass = part(
            Part::Bass,
            Lane::Bass,
            vec![note(0, 480, 37), note(960, 480, 40)],
        );
        let bytes = parts_to_smf(
            &[NamedPart {
                pattern: &bass,
                name: "Loop - Bassline - 120 BPM",
            }],
            120.0,
            (4, 4),
            None,
        );
        let (format, tracks, keyed, tempo) = read_back(&bytes);
        assert_eq!(format, Format::Parallel, "type 1, even for one part");
        assert_eq!(
            tracks,
            vec![(Some("Loop - Bassline - 120 BPM".to_owned()), vec![0])]
        );
        assert!(!keyed, "a key nobody read was declared");
        assert_eq!(tempo, Some(500_000));

        let keyed_bytes = parts_to_smf(
            &[NamedPart {
                pattern: &bass,
                name: "Loop - Bassline - 120 BPM, C# Minor",
            }],
            120.0,
            (4, 4),
            Some((1, Scale::NaturalMinor)),
        );
        assert!(read_back(&keyed_bytes).2, "a key that was read is declared");
    }

    /// ▶ Flipcopy's Complete mix: a conductor, then a named track per part on
    /// the song's channels (drums on 10), so a host that splits by channel
    /// keeps the parts apart — and every note reads back through `smf_read`.
    #[test]
    fn several_parts_are_a_conductor_and_a_named_track_each() {
        let drums = part(
            Part::Drums,
            Lane::Kick,
            vec![note(0, 120, 0), note(960, 120, 0)],
        );
        let bass = part(Part::Bass, Lane::Bass, vec![note(0, 480, 37)]);
        let melody = part(Part::Melody, Lane::Melody, vec![note(480, 240, 73)]);
        let bytes = parts_to_smf(
            &[
                NamedPart {
                    pattern: &drums,
                    name: "Drums",
                },
                NamedPart {
                    pattern: &bass,
                    name: "Bassline",
                },
                NamedPart {
                    pattern: &melody,
                    name: "Melody",
                },
            ],
            127.0,
            (4, 4),
            None,
        );
        let (format, tracks, keyed, _) = read_back(&bytes);
        assert_eq!(format, Format::Parallel);
        assert_eq!(
            tracks,
            vec![
                (None, vec![]),
                (Some("Drums".to_owned()), vec![9]),
                (Some("Bassline".to_owned()), vec![2]),
                (Some("Melody".to_owned()), vec![0]),
            ]
        );
        assert!(!keyed);
        let facts = crate::smf_read::read_facts(&bytes).expect("it reads back");
        assert_eq!(facts.notes.len(), 4, "every note, none dropped");
    }

    #[test]
    fn the_output_is_a_valid_smf_that_parses_back() {
        let bytes = pattern_to_smf(&drag_spike_pattern());
        assert_eq!(&bytes[0..4], b"MThd", "must start with a MIDI header chunk");

        let parsed = Smf::parse(&bytes).expect("our own output must parse");
        assert_eq!(parsed.header.format, Format::SingleTrack);
        assert_eq!(parsed.header.timing, Timing::Metrical(u15::new(PPQ as u16)));
        assert_eq!(parsed.tracks.len(), 1);
    }

    #[test]
    fn the_spike_pattern_carries_real_notes() {
        let p = drag_spike_pattern();
        // 4 bars: 2 kicks + 1 snare + 16 hats each.
        assert_eq!(p.note_count(), 4 * (2 + 1 + 16));

        // The pattern spans four bars, but the last hat is a 16th that ends
        // before the barline — a clip does not have to end on it.
        let four_bars = PPQ * 16;
        assert!(p.end_tick() <= four_bars, "must not overrun four bars");
        assert!(
            p.end_tick() > four_bars - PPQ,
            "the last bar must actually be played, ended at {}",
            p.end_tick()
        );
    }

    #[test]
    fn drum_lanes_are_written_on_the_percussion_channel() {
        let bytes = pattern_to_smf(&tiny(Lane::Kick, vec![note(0, 240, 60)]));
        let parsed = Smf::parse(&bytes).unwrap();
        let channels: Vec<u8> = parsed.tracks[0]
            .iter()
            .filter_map(|e| match e.kind {
                TrackEventKind::Midi { channel, .. } => Some(channel.as_int()),
                _ => None,
            })
            .collect();
        assert!(
            channels.iter().all(|c| *c == DRUM_CHANNEL),
            "drums belong on channel 10 (index 9), got {channels:?}"
        );
    }

    #[test]
    fn a_drum_lanes_pitch_is_replaced_by_its_gm_voice() {
        // The lane decides the drum voice, not whatever pitch the generator
        // happened to put in the note.
        let bytes = pattern_to_smf(&tiny(Lane::Snare, vec![note(0, 240, 99)]));
        let parsed = Smf::parse(&bytes).unwrap();
        let keys: Vec<u8> = parsed.tracks[0]
            .iter()
            .filter_map(|e| match e.kind {
                TrackEventKind::Midi {
                    message: MidiMessage::NoteOn { key, .. },
                    ..
                } => Some(key.as_int()),
                _ => None,
            })
            .collect();
        assert_eq!(keys, vec![38], "snare should be GM 38, not the note's 99");
    }

    #[test]
    fn pitched_lanes_keep_their_pitch_and_stay_off_the_drum_channel() {
        let bytes = pattern_to_smf(&tiny(Lane::Sub, vec![note(0, 960, 29)]));
        let parsed = Smf::parse(&bytes).unwrap();
        for event in parsed.tracks[0].iter() {
            if let TrackEventKind::Midi {
                channel,
                message: MidiMessage::NoteOn { key, .. },
            } = event.kind
            {
                assert_ne!(channel.as_int(), DRUM_CHANNEL);
                assert_eq!(key.as_int(), 29);
            }
        }
    }

    #[test]
    fn every_pitched_lane_gets_a_channel_of_its_own() {
        // ⛔⛔ **`SubLow` shared channel 1 with `Sub`.** It was added to
        // `is_pitched` and not to `pitched_channel`, so it fell through to the
        // drums arm and onto the 808's channel — and a host that splits an
        // imported SMF by channel (FL Studio does) merges the 808 and its sub
        // layer into one instrument whose note-offs cut each other. Asserted
        // over the whole set rather than on the one lane, because this is the
        // failure that arrives every time a pitched lane is added.
        let pitched = [
            (Part::Drums, Lane::Sub),
            (Part::Drums, Lane::SubLow),
            (Part::Melody, Lane::Melody),
            (Part::Counter, Lane::Counter),
            (Part::Bass, Lane::Bass),
            (Part::Chords, Lane::Chords),
        ];
        let mut seen: Vec<u8> = pitched
            .iter()
            .map(|(part, lane)| {
                assert!(is_pitched(*lane), "{lane:?} must be pitched to be here");
                let channel = pitched_channel(*part, *lane);
                assert_ne!(channel, DRUM_CHANNEL, "{lane:?} landed on the drum channel");
                channel
            })
            .collect();
        let total = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), total, "two pitched lanes shared a channel");
    }

    #[test]
    fn note_offs_sort_before_note_ons_at_the_same_tick() {
        // Two hits back to back: the first note ends exactly where the second
        // begins. If the off were emitted after the on, the second hit would be
        // silenced immediately.
        let p = tiny(Lane::Kick, vec![note(0, 480, 36), note(480, 480, 36)]);
        let kinds: Vec<bool> = events_for(&p, Layout::Single)
            .iter()
            .filter(|e| e.tick == 480)
            .map(|e| e.is_on)
            .collect();
        assert_eq!(
            kinds,
            vec![false, true],
            "off must precede on at a shared tick"
        );
    }

    #[test]
    fn tempo_is_written_as_microseconds_per_quarter() {
        let bytes = pattern_to_smf(&tiny(Lane::Kick, vec![note(0, 240, 36)]));
        let parsed = Smf::parse(&bytes).unwrap();
        let tempo = parsed.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::Tempo(t)) => Some(t.as_int()),
            _ => None,
        });
        // 140 BPM -> 60_000_000 / 140 = 428571.4 -> 428571
        assert_eq!(tempo, Some(428_571));
    }

    fn written_key_signature(key_root: u8, scale: Scale) -> (i8, bool) {
        let mut p = tiny(Lane::Sub, vec![note(0, 240, 36)]);
        p.key_root = key_root;
        p.scale = scale;
        let bytes = pattern_to_smf(&p);
        Smf::parse(&bytes).unwrap().tracks[0]
            .iter()
            .find_map(|e| match e.kind {
                TrackEventKind::Meta(MetaMessage::KeySignature(sharps, minor)) => {
                    Some((sharps, minor))
                }
                _ => None,
            })
            .expect("a key signature must be written")
    }

    #[test]
    fn the_key_signature_reaches_the_file_and_names_the_session_key() {
        // The three spellings the dataset actually authors, as pitch classes.
        assert_eq!(
            written_key_signature(6, Scale::NaturalMinor),
            (3, true),
            "F# minor is three sharps"
        );
        assert_eq!(
            written_key_signature(7, Scale::Major),
            (1, false),
            "G major is one sharp"
        );
        assert_eq!(
            written_key_signature(10, Scale::NaturalMinor),
            (-5, true),
            "B♭ minor is five flats"
        );
        assert_eq!(written_key_signature(0, Scale::Major), (0, false));
    }

    #[test]
    fn every_key_stays_inside_the_circle_and_names_its_own_tonic() {
        // Both halves matter: an accidental count outside ±7 is not a legal key
        // signature at all, and a count that does not lead back to the tonic is
        // a legal signature for the wrong key — which no parser would flag.
        for key_root in 0..12u8 {
            for (scale, minor_expected) in [(Scale::Major, false), (Scale::NaturalMinor, true)] {
                let (sharps, minor) = key_signature(key_root, scale);
                assert_eq!(minor, minor_expected, "{key_root} {scale:?}");
                assert!((-7..=7).contains(&sharps), "{key_root} {scale:?}: {sharps}");

                // Walk the circle back: seven semitones per step, and a minor
                // key sits a minor third below the major it borrowed from.
                let major_pc = (i16::from(sharps) * 7).rem_euclid(12) as u8;
                let tonic = if minor { (major_pc + 9) % 12 } else { major_pc };
                assert_eq!(
                    tonic, key_root,
                    "{sharps} sharps says {tonic}, not {key_root}"
                );
            }
        }
    }

    #[test]
    fn a_mode_is_written_as_the_parallel_key_of_its_third() {
        // SMF cannot spell a mode, so the flag reports the third and the count
        // is the tonic's own signature. D dorian is written as D minor rather
        // than as the C major it is diatonic to — the tonic is what the clip is
        // actually centred on.
        assert_eq!(written_key_signature(2, Scale::Dorian), (-1, true));
        assert_eq!(written_key_signature(7, Scale::Mixolydian), (1, false));
        assert_eq!(written_key_signature(9, Scale::MinorPentatonic), (0, true));
        // Phrygian dominant is the exception argued in `key_signature`: a major
        // third, written minor, because its ♭2 and ♭6 land there.
        assert_eq!(written_key_signature(4, Scale::PhrygianDominant), (1, true));
    }

    #[test]
    fn a_nonsense_tempo_does_not_produce_a_corrupt_file() {
        let mut p = tiny(Lane::Kick, vec![note(0, 240, 36)]);
        p.bpm = 0.0;
        let bytes = pattern_to_smf(&p);
        assert!(
            Smf::parse(&bytes).is_ok(),
            "a bad BPM must not corrupt the file"
        );
    }

    #[test]
    fn a_zero_length_note_still_produces_an_off() {
        // Otherwise the note hangs forever in the DAW.
        let p = tiny(Lane::Kick, vec![note(0, 0, 36)]);
        let events = events_for(&p, Layout::Single);
        assert_eq!(events.len(), 2);
        assert!(
            events[1].tick > events[0].tick,
            "the off must come after the on"
        );
    }

    /// Where the generated Drum Packs read the lane table from.
    ///
    /// ⛔⛔ **A SECOND COPY OF THIS TABLE IS HOW ONE OF THEM STARTS BEING
    /// WRONG.** `LANE_ORDER`'s own header says exactly that, and the Drum Packs
    /// are written by a Python generator that cannot call
    /// [`gm_drum_note`]. So the table is exported once, committed, and **checked
    /// against the engine by the test below** — a drum note changed here without
    /// regenerating the file fails the build rather than silently writing five
    /// thousand loops onto the wrong lanes.
    ///
    /// ⚠ Mike, 2026-09-01: *"if i try to drop that in my Drum Pattern Generator
    /// is it going to split it into the right categories and right instruments"*
    /// — it is, and this is what keeps that true.
    /// ⚠ Beside the engine since it came into Wavelyne (TASK-1340.9, 2026-12-04): MIDI Master
    /// kept it under its private `research/`, but it is written from [`gm_drum_note`] alone.
    const LANE_TABLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/gm-drum-lanes.json");

    fn lane_table_from_engine() -> String {
        let mut lines: Vec<String> = Vec::new();
        for lane in crate::generators::drums::LANE_ORDER {
            let note = gm_drum_note(*lane);
            // ⛔ **Zero is the sentinel for "not a drum lane"** — `gm_drum_note`
            // returns it for `Sub`, `SubLow`, `Melody`, `Counter`, `Bass` and
            // `Chords`, which are pitched. Exporting one would hand the Drum
            // Pack generator a lane it could write at note 0, and the inverse
            // lookup in `smf_read` would route that hit onto a *pitched* lane.
            if note == 0 {
                continue;
            }
            lines.push(format!("  \"{lane:?}\": {note}"));
        }
        format!("{{\n{}\n}}\n", lines.join(",\n"))
    }

    /// ⚠ Ignored: it writes into the working tree. Run it after changing
    /// [`gm_drum_note`], then commit what it wrote.
    #[test]
    #[ignore = "writes the lane table into the tree"]
    fn zz_write_the_lane_table() {
        std::fs::write(LANE_TABLE, lane_table_from_engine()).expect("write the lane table");
    }

    #[test]
    fn the_lane_table_on_disk_matches_the_engine() {
        let on_disk = std::fs::read_to_string(LANE_TABLE)
            .expect("research/style/gm-drum-lanes.json is missing - run zz_write_the_lane_table");
        assert_eq!(
            on_disk.replace("\r\n", "\n"),
            lane_table_from_engine(),
            "the committed lane table has drifted from `gm_drum_note` - run \
             `cargo test -p engine zz_write_the_lane_table -- --ignored` and commit the result"
        );
    }

    #[test]
    fn every_drum_lane_maps_to_a_distinct_gm_note() {
        // Two lanes on one key + one channel is not a cosmetic clash: their
        // note-offs pair against the wrong note-ons, so one lane silences the
        // other. Clap and Snap both sat on 39 and trap models use both.
        use std::collections::BTreeMap;
        let drums = [
            Lane::Kick,
            Lane::Snare,
            Lane::Clap,
            Lane::ClosedHat,
            Lane::OpenHat,
            Lane::Rim,
            Lane::Snap,
            Lane::Perc,
        ];
        let mut by_note: BTreeMap<u8, Vec<Lane>> = BTreeMap::new();
        for lane in drums {
            by_note.entry(gm_drum_note(lane)).or_default().push(lane);
        }
        let clashes: Vec<_> = by_note.iter().filter(|(_, v)| v.len() > 1).collect();
        assert!(clashes.is_empty(), "lanes sharing a GM note: {clashes:?}");
    }

    #[test]
    fn a_clap_and_a_snap_survive_each_other_in_one_pattern() {
        // The end-to-end shape of the collision: overlapping hits in the two
        // lanes must produce four independently pairable events.
        let mut p = tiny(Lane::Clap, vec![note(0, 480, 0)]);
        p.lanes.push(LaneTrack {
            lane: Lane::Snap,
            notes: vec![note(240, 480, 0)],
        });

        let events = events_for(&p, Layout::Single);
        let clap = gm_drum_note(Lane::Clap);
        let snap = gm_drum_note(Lane::Snap);
        assert_ne!(clap, snap);

        // Each key gets exactly one on and one off, in that order.
        for key in [clap, snap] {
            let for_key: Vec<bool> = events
                .iter()
                .filter(|e| e.key == key)
                .map(|e| e.is_on)
                .collect();
            assert_eq!(
                for_key,
                vec![true, false],
                "key {key} is not cleanly paired"
            );
        }
    }

    #[test]
    fn a_slide_is_written_as_two_overlapping_notes() {
        // The module header promises this encoding and nothing used to emit it:
        // slide_to_pitch was dropped on the floor, so every 808 glide exported
        // as a flat retrigger.
        let slide = Note {
            model_vel: None,
            start_tick: 0,
            len_ticks: 960,
            pitch: 33,
            vel: 100,
            slide_to_pitch: Some(40),
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        };
        let events = events_for(&tiny(Lane::Sub, vec![slide]), Layout::Single);

        let on = |key: u8| {
            events
                .iter()
                .find(|e| e.key == key && e.is_on)
                .unwrap()
                .tick
        };
        let off = |key: u8| {
            events
                .iter()
                .find(|e| e.key == key && !e.is_on)
                .unwrap()
                .tick
        };

        assert_eq!(events.len(), 4, "origin and destination, on and off each");
        // The overlap IS the portamento: the destination starts before the
        // origin ends. A gap here retriggers the envelope and the glide is gone.
        assert!(
            on(40) < off(33),
            "destination must start before the origin ends: on {} vs off {}",
            on(40),
            off(33)
        );
        assert!(on(33) < on(40), "the origin sounds first");
        assert!(off(33) < off(40), "the origin releases first");
        // A slide must not stretch the note beyond its own span.
        assert_eq!(off(40), 960);
    }

    #[test]
    fn an_authored_overlap_widens_the_pair_the_writer_emits() {
        // `drums.bass808.slideOverlap` — three models author a note value and
        // `SLIDE_OVERLAP_TICKS` answered for all of them. The default is a 32nd;
        // trap's `"1/16"` is twice that, and the origin has to hold that much
        // longer past the destination's note-on.
        let sliding = |overlap: Option<u16>| {
            let note = Note {
                model_vel: None,
                start_tick: 0,
                len_ticks: 1920,
                pitch: 33,
                vel: 100,
                slide_to_pitch: Some(40),
                slide_ms: None,
                slide_overlap_ticks: overlap,
                timing_locked: false,
                articulation: None,
                reversed: false,
                chance: None,
                vel_range: None,
            };
            let events = events_for(&tiny(Lane::Sub, vec![note]), Layout::Single);
            let at = |key: u8, on: bool| {
                events
                    .iter()
                    .find(|e| e.key == key && e.is_on == on)
                    .expect("both ends of both notes")
                    .tick
            };
            at(33, false) - at(40, true)
        };

        assert_eq!(
            sliding(None),
            SLIDE_OVERLAP_TICKS,
            "the writer's own default"
        );
        assert_eq!(sliding(Some(240)), 240, "a 16th, as trap authors it");
        // ⚠ Still a quarter of the note at most. `turbo` authors `"1/8"`, and on
        // a short 808 that would leave the destination covered for the whole of
        // its own sounding.
        assert_eq!(sliding(Some(9_000)), 1920 / 4, "clamped to the note");
    }

    #[test]
    fn a_slide_onto_the_same_pitch_stays_a_single_note() {
        // Otherwise it emits two notes on one key, which is the collision the
        // note-off pairing cannot survive.
        let flat = Note {
            model_vel: None,
            start_tick: 0,
            len_ticks: 960,
            pitch: 33,
            vel: 100,
            slide_to_pitch: Some(33),
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        };
        assert_eq!(
            events_for(&tiny(Lane::Sub, vec![flat]), Layout::Single).len(),
            2
        );
    }

    #[test]
    fn a_drum_lane_ignores_a_slide_target() {
        // A drum lane's key is its voice, so sliding one would just be a
        // different drum.
        let hit = Note {
            model_vel: None,
            start_tick: 0,
            len_ticks: 480,
            pitch: 36,
            vel: 100,
            slide_to_pitch: Some(60),
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        };
        let events = events_for(&tiny(Lane::Kick, vec![hit]), Layout::Single);
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.key == gm_drum_note(Lane::Kick)));
    }

    #[test]
    fn deltas_are_relative_and_reconstruct_the_original_timing() {
        let pattern = drag_spike_pattern();
        let bytes = pattern_to_smf(&pattern);
        let parsed = Smf::parse(&bytes).unwrap();

        // Summing the deltas must land exactly on the pattern's last event.
        // A drift here means every note after it is in the wrong place.
        let total: u32 = parsed.tracks[0].iter().map(|e| e.delta.as_int()).sum();
        assert_eq!(total, pattern.end_tick());
    }
}
