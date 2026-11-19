//! ⛔⛔ **WHAT THE BROWSER'S PREVIEW PLAYER SHOWS.**
//!
//! ▶ The player itself is [`wavelyne_audio::preview`] — a voice mixed after the
//! graph. These are the two shapes the panel reads: what it is *doing*, polled
//! while it plays, and what it *looks like*, fetched once per sound and again
//! on a resize.
//!
//! ⚠ They live in this crate rather than beside the Tauri commands because this
//! is where every other type the webview sees is declared, and because a type
//! with `ts_rs` on it belongs where `ts_rs` is a dependency.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// ⛔⛔ **THE FOLDERS THE PRODUCER HAS ACTUALLY CHOSEN.**
///
/// ▶ `SECURITY.md`: *a file path that arrives from the interface is only ever
/// accepted if Wavelyne already has a record of it.* A browser needs to accept
/// paths from the page — that is what browsing is — so it needs a record. This
/// is that record: roots picked in a **native dialog**, which a page cannot
/// open and cannot choose for somebody.
///
/// ⚠ **Nothing outside a chosen root is reachable**, and that is checked by
/// canonicalising both sides rather than by comparing the strings. A page that
/// sends `…/samples/../../../../etc/passwd` gets `None`, and so does one that
/// sends a path through a symlink pointing out of the tree.
#[derive(Debug, Default)]
pub struct Roots {
    roots: Vec<PathBuf>,
    /// ⛔⛔ **THE FOLDERS WAVELYNE SHIPS, WHICH ARE NOT FOLDERS A PRODUCER CHOSE.**
    ///
    /// ▶ The drum packs live beside the application. [`knows`](Self::knows)
    /// has to answer for them or none of the 407 samples can be previewed — but
    /// they must not appear in the *Add folder* list, count against its limit,
    /// or be removable, because none of those is a thing a producer did.
    ///
    /// ⚠ **This does NOT weaken the rule `preview_browse` rests on.** That rule
    /// is *"a path from the interface is accepted only if Wavelyne already has a
    /// record of it"*, and the record for a user folder is a native dialog the
    /// page cannot open. The record here is **Wavelyne's own resource directory**,
    /// computed by the application from its own installation — the page cannot
    /// name it, add to it, or influence what is in it. A second kind of record,
    /// with the same property, stated rather than smuggled in.
    shipped: Vec<PathBuf>,
}

/// ⛔⛔ **HOW MANY FOLDERS A PRODUCER MAY ADD.**
///
/// ▶ **The eight-folder rule is reversed.** It was a layout constraint wearing
/// a product rule's clothes — the roots were drawn as a horizontal tab strip,
/// and eight was as many names as fit across the rail. As a vertical scrolling
/// list there is no such ceiling. *"You can add as many folders as you want."*
///
/// ⛔ **A bound against a hostile or corrupt file, NOT a product limit** — the
/// same distinction [`wavelyne_project::track::MAX_CHAIN_LENGTH`] draws. Nothing
/// in the interface disables anything until it is reached.
///
/// ⚠ **The number is a consequence of a measurement, not a constant copied
/// from the other product.** The panel polls the host for library state at
/// **1 Hz** — `POLL_MS = 1_000` in `state/audio.ts` and again in
/// `TransportBar.tsx` — and each poll costs **one directory stat per root**.
/// At 128 roots that is 128 stats/second against a local disk: microseconds,
/// and two-fifths of the figure the same bound was measured against in Freally
/// MIDI Master, whose plugin panel polls at 2.5 Hz because it has to notice a
/// host-side change nobody told it about. **Wavelyne is told** — every library
/// edit goes through a command and bumps `signals.seam` — so the poll here is a
/// backstop rather than the mechanism.
///
/// ⛔ **If the roots poll is ever written at `SCAN_POLL_MS`'s rate (250 ms, and
/// allowed to be four times faster because a plugin scan is a transient the
/// producer is watching finish) or moved into the render loop, MEASURE THIS
/// AGAIN.** The bound is a consequence of the rate and moves with it.
pub const MAX_ROOTS_ADDED: usize = 128;

/// ⛔⛔ **HOW MANY FOLDERS A STORED FILE MAY LEGITIMATELY CARRY.**
///
/// ⛔⛔ **THIS MUST ALWAYS BE STRICTLY GREATER THAN [`MAX_ROOTS_ADDED`], AND
/// THE TWO MOVE TOGETHER.** Raising what a producer may *add* without raising
/// what a file may *carry* silently deletes the difference on the next save.
/// ▶ This family of projects has paid for that exact bug once already, in the
/// other direction: the stored bound was lowered below the added one, existing
/// libraries were truncated on read, **and the truncated list was written
/// straight back**. ⚠ If you change one of these numbers, change both in the
/// same commit — `the_two_bounds_move_together` is the test that says so, and
/// it is one line and the most valuable assertion in this file.
pub const MAX_ROOTS_CARRIED: usize = 256;

/// ⛔⛔ **§ 9 GATE 6, AS A COMPILE ERROR RATHER THAN A TEST FAILURE.**
///
/// ▶ The data-loss gate is *"may be carried is strictly greater than may be
/// added"*, and this is the strongest form it can take: a build in which the
/// two have been moved apart **does not compile**, so the ordering cannot be
/// broken on a branch, in a stash, or in a commit whose tests nobody ran.
///
/// ⚠ `the_two_bounds_move_together` below says the same thing at runtime, with
/// the sentence a human needs when it fires. Both are kept: this one cannot be
/// skipped, and that one can be read.
const _: () = assert!(
    MAX_ROOTS_CARRIED > MAX_ROOTS_ADDED,
    "a stored library must be allowed to carry MORE folders than the interface will add, or the difference is silently deleted on the next save"
);

impl Roots {
    /// Nothing chosen yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// ⛔ **Record a folder the producer picked.** Canonicalised on the way in,
    /// so every later comparison is against a real, resolved path.
    ///
    /// Answers the canonical form, or `None` if it is not a directory that
    /// exists.
    pub fn remember(&mut self, path: impl AsRef<Path>) -> Option<PathBuf> {
        let canonical = fs::canonicalize(path.as_ref()).ok()?;
        if !canonical.is_dir() {
            return None;
        }
        if !self.roots.contains(&canonical) {
            // ⛔ **The safety bound, checked only on a folder that is NOT
            // already listed.** Re-picking a folder already in the library has
            // to keep working at the ceiling — it adds nothing, so there is
            // nothing to refuse, and refusing it would read as "that folder is
            // broken" rather than "the list is full".
            if self.roots.len() >= MAX_ROOTS_ADDED {
                return None;
            }
            self.roots.push(canonical.clone());
        }
        Some(canonical)
    }

    /// ⛔⛔ **EVERYWHERE A SAMPLE MAY BE LOOKED FOR** — the producer's folders
    /// **and** the ones Wavelyne ships.
    ///
    /// ⚠ **[`Self::all`] is the wrong answer for a search**, and that is the
    /// distinction this method exists to make. `all` is *"the folders a producer
    /// chose"* — right for the *Add folder* list, which must not offer to remove
    /// Wavelyne's own drum packs. A search wants every place a file could honestly
    /// be, which is the same set [`Self::knows`] answers over.
    ///
    /// ▶ **Found by review:** `relink` and the pack badge both used `all`, so a
    /// project built out of Wavelyne's own 407 shipped samples — bytes that *every*
    /// install owns — resolved to nothing on the far side, played silent, and was
    /// listed in the *"Samples you need"* panel as something to go and buy.
    #[must_use]
    pub fn searchable(&self) -> Vec<PathBuf> {
        let mut every: Vec<PathBuf> = self.roots.clone();
        every.extend(self.shipped.iter().cloned());
        every
    }

    /// ⛔ **Is the library at [`MAX_ROOTS_ADDED`]?**
    ///
    /// ⚠ Exists so a refusal can be *said* rather than being a click that did
    /// nothing. [`Self::remember`] answers `None` for a path that is not a
    /// directory and for a full list alike, and those are different sentences.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.roots.len() >= MAX_ROOTS_ADDED
    }

    /// ⛔⛔ **READ A STORED LIST, TRUNCATING AT [`MAX_ROOTS_CARRIED`].**
    ///
    /// ⚠ **Truncated on read and NOT written back.** That is the whole
    /// distinction: a file carrying more than this host will build is clamped
    /// for *this run*, and the file on disk is left alone. Writing the clamped
    /// list back is how a corrupt-looking file becomes a permanently shortened
    /// library — this family of projects has shipped that once and it is what
    /// `a_stored_list_is_truncated_on_read_and_not_written_back` exists for.
    ///
    /// ⚠ **Paths are not canonicalised here and are not filtered for
    /// existence.** A root on a drive that is unplugged at launch must keep its
    /// place — § 3 — and `Root::available` is what says so on screen.
    #[must_use]
    pub fn from_stored(stored: Vec<PathBuf>) -> Self {
        let mut roots = stored;
        roots.truncate(MAX_ROOTS_CARRIED);
        roots.dedup();
        Self {
            roots,
            shipped: Vec::new(),
        }
    }

    /// ⛔ **Record a folder Wavelyne ships**, such as the drum packs.
    ///
    /// ⚠ Kept apart from [`all`](Self::all) on purpose — see [`Self::shipped`].
    /// A shipped root is browsable and is not listed, counted or removable.
    pub fn remember_shipped(&mut self, path: impl AsRef<Path>) -> Option<PathBuf> {
        let canonical = fs::canonicalize(path.as_ref()).ok()?;
        if !canonical.is_dir() {
            return None;
        }
        if !self.shipped.contains(&canonical) {
            self.shipped.push(canonical.clone());
        }
        Some(canonical)
    }

    /// What has been chosen. ⚠ The producer's own only — see [`Self::shipped`].
    #[must_use]
    pub fn all(&self) -> &[PathBuf] {
        &self.roots
    }

    /// ⛔ **Stop browsing a folder.**
    ///
    /// ▶ *"Right-click a folder, or press Delete, to stop browsing it."* ⚠ It
    /// has to be possible: a producer who points Wavelyne at the wrong drive
    /// should not have to live with the row. ⚠ It removes the **record**, not
    /// the folder — nothing on disk is touched, and that distinction is why
    /// this is not called `delete`.
    pub fn forget(&mut self, path: &str) -> bool {
        let before = self.roots.len();
        // ⚠ Compared canonically, because the page sends back the string the
        // listing gave it and a root was canonicalised on the way in.
        //
        // ⛔ CRAPP17 — **but only a LOCAL path is resolved.** The page sent this
        // string, and canonicalising `\\attacker\share` is itself the request
        // that leaks the producer's NetNTLMv2 exchange. A root that is not local
        // is still forgotten, by the string it is stored under.
        let target = wavelyne_explorer::peaks::is_local_file(Path::new(path))
            .then(|| fs::canonicalize(path).ok())
            .flatten();
        self.roots.retain(|root| match &target {
            Some(canonical) => root != canonical,
            None => root.to_string_lossy() != path,
        });
        self.roots.len() != before
    }

    /// ⛔⛔ **DOES WAVELYNE HAVE A RECORD OF THIS PATH?**
    ///
    /// ▶ The same question `Session::knows` asks about a project, asked about a
    /// browsed file. Answers the canonical path when it resolves to something
    /// inside a root the producer chose, and `None` otherwise.
    ///
    /// ⚠ **`Path::starts_with` is component-wise**, which is the reason this is
    /// not a string prefix test: `/music-private` does not start with `/music`
    /// as a path, and does as a string.
    #[must_use]
    pub fn knows(&self, path: impl AsRef<Path>) -> Option<PathBuf> {
        let path = path.as_ref();
        // ⛔⛔ CRAPP17 — **THE LOCAL CHECK BEFORE `canonicalize`.** The page
        // hands this any string, and on Windows canonicalising
        // `\\attacker\share\x` IS the SMB request that leaks the producer's
        // NetNTLMv2 exchange, whatever the answer. ⚠ The one exception is a path
        // that already lies, word for word and with no `..`, inside a root the
        // producer picked in a native dialog — a library on their own NAS —
        // because resolving that is a request they chose to allow.
        if !wavelyne_explorer::peaks::is_local_file(path) && !self.lexically_inside(path) {
            return None;
        }
        let canonical = fs::canonicalize(path).ok()?;
        self.roots
            .iter()
            // ⚠ **Shipped roots answer here too**, or none of the drum packs'
            // 407 samples could be previewed. They are deliberately absent from
            // every *other* answer this type gives.
            .chain(self.shipped.iter())
            .any(|root| canonical.starts_with(root))
            .then_some(canonical)
    }

    /// ⚠ **Inside a chosen root as WRITTEN** — component-wise, and with no
    /// `..` that could climb back out before anything is resolved. See
    /// [`Self::knows`].
    fn lexically_inside(&self, path: &Path) -> bool {
        !path
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
            && self
                .roots
                .iter()
                .chain(self.shipped.iter())
                .any(|root| path.starts_with(root))
    }
}

/// Where the producer's library of folders is kept between runs.
///
/// ⚠ **A per-machine document, not part of a `.wavelyne`.** A library is a fact
/// about this computer's disks — carrying it inside a project would mean
/// opening a collaborator's session and being shown folder names off a drive
/// that is not yours. Same reasoning, same directory and same shape as
/// `recent-projects.json`.
pub const ROOTS_FILE: &str = "library-roots.json";

/// ⛔ **Read the stored library.**
///
/// ⚠ Clamped by [`Roots::from_stored`] at [`MAX_ROOTS_CARRIED`], and a document
/// that will not parse yields an empty library rather than refusing to start —
/// the rule [`crate::session::read_template`] follows, for its reason.
#[must_use]
pub fn read_roots() -> Roots {
    let stored: Vec<PathBuf> = crate::store::read_document(ROOTS_FILE)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    Roots::from_stored(stored)
}

/// ⛔ **Write the stored library.**
///
/// ⚠ **Only what the producer chose**, never [`Roots::shipped`] — the drum
/// packs live beside the application and are found again every launch, so
/// writing them down would pin a path that a reinstall moves.
pub fn write_roots(roots: &Roots) {
    if let Ok(text) = serde_json::to_string_pretty(roots.all()) {
        let _ = crate::store::write_document(ROOTS_FILE, &text);
    }
}

/// ⛔⛔ **WHAT A `.mid` SOUNDS LIKE, AND IT IS NAMED IN EXACTLY ONE PLACE.**
///
/// ▶ `build-explorer-prompts.md` § 4A: *"the midi plays with a 'default' sound
/// like in Ableton for midi files"*, and *"the default is named in one place,
/// so the browser and any later 'preview with' control cannot disagree about
/// what 'default' means."* This is that place.
///
/// ⛔ **From the roster, never a second synth shipped for the browser** — the
/// rule `Wavelyne Modelled Synth` follows: *"there is no Wavelyne instrument-DSP work and there
/// must never be."* `factory.grandpiano` is one of the factory library's 248,
/// built through `registry::build` like any other device.
///
/// ⚠ **A grand piano because that is what a producer expects**, and because it
/// is the one sound that says *"this is the notes, not the instrument"* — which
/// is exactly what a `.mid` preview is for. Owner's choice, 2026-09-03.
pub const MIDI_DEFAULT_INSTRUMENT: &str = "factory.grandpiano";

/// ⛔ **How long a `.mid` preview may run.**
///
/// ⚠ Thirty seconds, the same bound `preview_file` puts on a `.wav`, and for
/// the same reason: a producer clicking an eight-minute arrangement wants to
/// hear the start of it, not wait for the whole thing to render. ▶ Both are
/// this number so a producer never has to learn two.
pub const MIDI_MAX_SECONDS: f64 = 30.0;

/// ⛔ **The release tail rendered past the last note.**
///
/// ⚠ **Rendered, but NOT part of the clip's length** — see
/// [`wavelyne_dsp::audition::render_sequence`]. A piano's last chord rings for
/// seconds after the key comes up, and cutting the buffer at the final note-off
/// would chop it. ⛔ It is a separate number precisely so the playhead can be
/// driven by the music's length rather than the buffer's, which is the second
/// of the two ways Freally MIDI Master got the preview playhead wrong.
pub const MIDI_TAIL_SECONDS: f64 = 2.0;

/// ⛔ **What the page gets back for a `.mid`** — TASK-093.
///
/// ⚠ **Two fields and neither is the buffer's length.** `seconds` is the
/// music's, and it is what the playhead divides by; `shape` is what to draw.
/// The rendered buffer is longer than both, by the release tail, and nothing on
/// the page is ever told that number — which makes the second of the two
/// recorded playhead bugs unreachable rather than merely fixed.
///
/// ⚠ `Default` is no notes at all — an audition the page draws as a waveform.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MidiPreview {
    /// The music's own length in seconds.
    pub seconds: f64,
    /// The clip to draw.
    pub shape: wavelyne_explorer::midi_preview::MidiShape,
}

/// Seconds as whole frames at `sample_rate`, never fewer than none — the one
/// rounding a `.mid` preview and a phrase are both sequenced by.
fn frames_in(seconds: f64, sample_rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        (seconds.max(0.0) * sample_rate).round() as usize
    }
}

/// ⛔⛔ **RENDER A `.mid` THROUGH THE DEFAULT INSTRUMENT.**
///
/// Answers the interleaved stereo buffer, the rate, and **the music's own
/// length in seconds** — which is shorter than the buffer, by the tail.
///
/// ⚠ `None` when the file will not read or the default instrument is not in
/// this build. Both are answers the caller has to be able to say out loud.
#[must_use]
pub fn render_midi(
    bytes: &[u8],
    sample_rate: f64,
) -> Option<(
    Vec<f32>,
    f64,
    f64,
    wavelyne_explorer::midi_preview::MidiShape,
)> {
    let midi = wavelyne_explorer::smf::read(bytes).ok()?;
    if midi.notes.is_empty() {
        return None;
    }
    let seconds = midi.seconds.min(MIDI_MAX_SECONDS);
    // ⚠ **The clip is shaped from the SAME read** — TASK-093. Reading the file
    // twice would be two answers about one `.mid`, and the drawing is the thing
    // a producer checks the playhead against.
    //
    // ⛔⛔ CRAPP10 — **AND OVER THE SAME WINDOW THAT PLAYS.** The audio was
    // capped at `MIDI_MAX_SECONDS` and the shape was not, so a sixty-second
    // file drew all sixty across the strip while the playhead divided by
    // thirty — it crossed the drawing at twice the speed of the music. The
    // notes that start inside the window are drawn, clipped at its end, the
    // same rule the render below follows.
    let shape = if midi.seconds > seconds {
        wavelyne_explorer::midi_preview::shape_from(&wavelyne_explorer::smf::Midi {
            notes: midi
                .notes
                .iter()
                .filter(|note| note.start < seconds)
                .copied()
                .collect(),
            seconds,
        })
    } else {
        wavelyne_explorer::midi_preview::shape_from(&midi)
    };
    let frames_at = |time: f64| frames_in(time, sample_rate);
    let music_frames = frames_at(seconds);

    let notes: Vec<wavelyne_dsp::audition::SequencedNote> = midi
        .notes
        .iter()
        // ⚠ **Dropped by START, not clipped by end.** A note that begins inside
        // the window and runs past it keeps its full length and is cut by the
        // buffer — which is what a producer hears when they stop a track.
        .filter(|note| note.start < seconds)
        .map(|note| wavelyne_dsp::audition::SequencedNote {
            frame: frames_at(note.start),
            frames: frames_at(note.duration).max(1),
            note: note.key,
            velocity: note.velocity,
            // ⚠ A `.mid` keeps no pan or fine pitch per note.
            pan: 0,
            fine: 0,
        })
        .collect();
    if notes.is_empty() {
        return None;
    }

    let mut device = wavelyne_dsp::registry::build(MIDI_DEFAULT_INSTRUMENT, sample_rate, 512)?;
    let mut rendered = wavelyne_dsp::audition::render_sequence(
        device.as_mut(),
        &notes,
        music_frames,
        frames_at(MIDI_TAIL_SECONDS),
        sample_rate,
    );
    // ⚠ Brought to the same peak every other audition is, so walking a folder
    // of `.mid` and `.wav` is not a volume ride.
    rendered.match_level(wavelyne_dsp::audition::AUDITION_PEAK);

    Some((rendered.samples, sample_rate, seconds, shape))
}

// ── ⛔⛔ MOVING ONTO AN INSTRUMENT PLAYS THE TRACK'S OWN MIDI — TASK-382 ──────
//
// ▶ FR-102 and § 8.13: *"moving onto an instrument plays the track's own MIDI
// through it"*. A producer choosing a bass for a bassline wants to hear THAT
// bassline on each candidate, not middle C — so with a MIDI track selected the
// browser's audition is a stretch of the track's own notes, rendered offline
// through the row's instrument and handed to the preview voice like any other
// clip. ⚠ **Off the project's graph and off the audio thread**: nothing is
// added to the track, the render runs on a command's blocking worker, and the
// audio thread receives a finished buffer through the preview's hand-off.

/// ⛔ **How much of the track a phrase is.** ⚠ Long enough to hear a bar or two
/// of a part at any tempo a producer uses, short enough that walking a list of
/// instruments renders one row in the time it takes to reach the next.
pub const PHRASE_SECONDS: f64 = 8.0;

/// ⛔ **The release rendered past a phrase's last note**, as a `.mid` preview's.
pub const PHRASE_TAIL_SECONDS: f32 = 1.5;

/// ⚠ The most notes one phrase carries — a bound on what one render can cost,
/// whatever a dense clip holds.
pub const MAX_PHRASE_NOTES: usize = 1_024;

/// ⛔ **A stretch of a track's own notes, in seconds from its first.**
#[derive(Clone, Debug, PartialEq)]
pub struct Phrase {
    /// The notes, in time order. ⚠ `freally-library`'s own shape, so the
    /// factory path hands them to its renderer as they are.
    pub notes: Vec<wavelyne_dsp::secretarium::NoteEvent>,
    /// ⛔ The music's own length — to the end of the last note, at most
    /// [`PHRASE_SECONDS`]. ⚠ Shorter than the render by its tail, which is the
    /// number the preview's playhead divides by (see [`MidiPreview`]).
    pub seconds: f64,
}

/// ⛔⛔ **THE PHRASE A TRACK PLAYS FROM `from_tick`** — or, when nothing starts
/// at or after it, from the track's first note.
///
/// ⚠ **The rules are the ones a track plays by**: `clipwindow::placed_notes`
/// (a muted clip plays nothing; a trim hides what it cut; transposed by the
/// placement), a kit's muted lanes are silent, and each note's chance and
/// velocity deviation are asked at the coordinate `playback` uses on its first
/// pass — so the audition is what the producer hears when they press play.
///
/// ⚠ It starts at the first note rather than at the playhead itself, so a
/// playhead parked in the silence before a part does not audition that silence.
///
/// `None` for a track that is not a MIDI track, or that has no notes to play.
#[must_use]
pub fn track_phrase(
    project: &wavelyne_project::project::Project,
    track: wavelyne_project::id::TrackId,
    from_tick: u64,
) -> Option<Phrase> {
    use wavelyne_project::track::TrackKind;

    let found = project.track(track)?;
    if found.kind != TrackKind::Midi {
        return None;
    }
    let placed = notes_as_heard(
        crate::clipwindow::kit_lanes(found),
        project
            .clips_on(track)
            .into_iter()
            .flat_map(|clip| crate::clipwindow::placed_notes(project, clip)),
    );
    // ⛔ From the first note at or after the playhead; past the last, from the
    // track's first note — a playhead parked at the end of a song still hears
    // the part rather than silence.
    let start = placed
        .iter()
        .find(|note| note.0 >= from_tick)
        .or_else(|| placed.first())?
        .0;
    phrase_from(
        project,
        start,
        placed.into_iter().filter(|note| note.0 >= start),
        PHRASE_SECONDS,
    )
}

/// ⛔ **Placed notes as a track's first pass plays them** — `(on, off, pitch, velocity)` in
/// project ticks, sorted. ⚠ The kit's lanes as playback hears them: a muted one silent, and a
/// soloed one silencing the rest (TASK-380A, `kit_plays`) — `lanes` is empty unless the track is
/// a kit (R4-9, `clipwindow::kit_lanes`); each note's chance and velocity deviation are asked at
/// the coordinate `playback` uses on its first pass.
pub(crate) fn notes_as_heard<'a>(
    lanes: &[wavelyne_project::track::DrumLane],
    placed: impl Iterator<Item = crate::clipwindow::PlacedNote<'a>>,
) -> Vec<(u64, u64, u8, u8)> {
    const PER: u64 = wavelyne_audio::transport::SUBTICKS_PER_TICK;
    let mut heard: Vec<(u64, u64, u8, u8)> = placed
        .filter(|placed| wavelyne_project::track::kit_plays(lanes, placed.pitch))
        .filter(|placed| placed.note.plays_at(placed.on_tick.saturating_mul(PER), 0))
        .map(|placed| {
            (
                placed.on_tick,
                placed.off_tick,
                placed.pitch,
                placed.note.struck_at(placed.on_tick.saturating_mul(PER), 0),
            )
        })
        .collect();
    heard.sort_unstable();
    heard
}

/// ⛔ **Notes `(on, off, pitch, velocity)` in project ticks, in the order given, as a phrase in
/// seconds from `origin_tick`** — cut at `cap_seconds` and [`MAX_PHRASE_NOTES`]. `None` when none
/// is left.
pub(crate) fn phrase_from(
    project: &wavelyne_project::project::Project,
    origin_tick: u64,
    placed: impl IntoIterator<Item = (u64, u64, u8, u8)>,
    cap_seconds: f64,
) -> Option<Phrase> {
    let origin = project.seconds_at(origin_tick);
    let mut notes = Vec::new();
    let mut seconds = 0.0_f64;
    for (on, off, pitch, velocity) in placed {
        let at = project.seconds_at(on) - origin;
        if at >= cap_seconds || notes.len() >= MAX_PHRASE_NOTES {
            break;
        }
        // ⚠ A note that runs past the phrase is let go at its end, so the
        // render stops where the phrase does and its tail is the release.
        let hold = ((project.seconds_at(off) - origin).min(cap_seconds) - at).max(0.001);
        seconds = seconds.max(at + hold);
        notes.push(wavelyne_dsp::secretarium::NoteEvent {
            at,
            hold,
            pitch,
            velocity: velocity.clamp(1, 127),
        });
    }
    (!notes.is_empty()).then_some(Phrase { notes, seconds })
}

/// ⛔ **What the strip draws for a phrase** — its notes as a clip, as a `.mid`
/// preview draws its own (TASK-093), and the music's length for the playhead.
#[must_use]
pub fn phrase_preview(phrase: &Phrase) -> MidiPreview {
    let midi = wavelyne_explorer::smf::Midi {
        notes: phrase
            .notes
            .iter()
            .map(|note| wavelyne_explorer::smf::Note {
                start: note.at,
                duration: note.hold,
                key: note.pitch,
                velocity: note.velocity,
            })
            .collect(),
        seconds: phrase.seconds,
    };
    MidiPreview {
        seconds: phrase.seconds,
        shape: wavelyne_explorer::midi_preview::shape_from(&midi),
    }
}

/// ⛔ **A render, levelled for the browser** — or `None` when it is silent or
/// not a number. ⚠ The same peak every audition is brought to
/// (`audition::AUDITION_PEAK`).
fn levelled(samples: Vec<f32>, sample_rate: f64) -> Option<Vec<f32>> {
    if !samples.iter().all(|sample| sample.is_finite()) {
        return None;
    }
    let raw_peak = samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    let mut rendered = wavelyne_dsp::audition::Rendered {
        samples,
        sample_rate,
        raw_peak,
    };
    if !rendered.is_audible() {
        return None;
    }
    rendered.match_level(wavelyne_dsp::audition::AUDITION_PEAK);
    Some(rendered.samples)
}

/// ⛔⛔ **A PHRASE THROUGH AN INSTRUMENT, LEVELLED FOR THE BROWSER.**
///
/// ▶ Two roads, one answer:
/// - **A factory instrument with no settings of its own** — a row of the
///   browser — goes through `freally-library`'s note renderer
///   (`wavelyne_dsp::secretarium::render_phrase`): the library's audition, one
///   warm engine, a patch swap per row.
/// - **Anything with settings** — a saved sound — is built with them
///   (`registry::build_with`) and played by `audition::render_sequence`, the
///   road a `.mid` preview takes, so the producer hears their sound and not
///   the preset it started from.
///
/// ⚠ Brought to the same peak every other audition is, so walking from a
/// sample to an instrument is not a volume ride. Answers interleaved stereo, or
/// `None` when nothing audible came out.
#[must_use]
pub fn hear_phrase(
    type_id: &str,
    settings: Option<&[f64]>,
    phrase: &Phrase,
    sample_rate: f64,
) -> Option<Vec<f32>> {
    let tail = PHRASE_TAIL_SECONDS;
    let raw = match settings {
        None => {
            wavelyne_dsp::secretarium::render_phrase(type_id, &phrase.notes, tail, sample_rate)?
        }
        Some(settings) => {
            let frames_at = |seconds: f64| frames_in(seconds, sample_rate);
            let notes: Vec<wavelyne_dsp::audition::SequencedNote> = phrase
                .notes
                .iter()
                .map(|note| wavelyne_dsp::audition::SequencedNote {
                    frame: frames_at(note.at),
                    frames: frames_at(note.hold).max(1),
                    note: note.pitch,
                    velocity: note.velocity,
                    // ⚠ A phrase is `freally-library`'s `NoteEvent`, which
                    // keeps no pan or fine pitch: the factory half could not
                    // play them, and one phrase auditioned two ways is two
                    // answers (TASK-398C).
                    pan: 0,
                    fine: 0,
                })
                .collect();
            let mut device = built_with(type_id, settings, sample_rate)?;
            wavelyne_dsp::audition::render_sequence(
                device.as_mut(),
                &notes,
                frames_at(phrase.seconds),
                frames_at(f64::from(tail)),
                sample_rate,
            )
            .samples
        }
    };
    levelled(raw, sample_rate)
}

/// ⛔ **An instrument built with saved settings** — `registry::build_with`,
/// which applies them and settles the smoothing (CRD16), so the render starts
/// where the producer left every control rather than gliding there.
fn built_with(
    type_id: &str,
    settings: &[f64],
    sample_rate: f64,
) -> Option<Box<dyn wavelyne_dsp::device::StockDevice>> {
    let params: Vec<(usize, f64)> = settings.iter().copied().enumerate().collect();
    wavelyne_dsp::registry::build_with(type_id, &params, sample_rate, 512)
}

/// ⛔ **A saved sound on its own** — its instrument's own audition note, held
/// as `freally-library`'s audition holds one, through the instrument built
/// with the sound's settings. For a sound auditioned with no MIDI track
/// selected. Answers interleaved stereo, levelled, or `None`.
#[must_use]
pub fn hear_alone(type_id: &str, settings: &[f64], sample_rate: f64) -> Option<Vec<f32>> {
    // ⚠ The note the instrument sounds most like itself on: the taxonomy's own
    // for a factory instrument, the spec's declared audition for one of the
    // roster's. Neither is a sound with nothing to play.
    let audition = match wavelyne_dsp::secretarium::find(type_id) {
        Some(row) => wavelyne_dsp::device::Audition {
            note: row.note,
            velocity: 100,
            // ⚠ `freally-library`'s audition lengths (`AUDITION_GATE_SECS`,
            // `AUDITION_TAIL_SECS`): long enough to hear an organ or a pad.
            hold_ms: 1_500,
            tail_ms: 2_500,
        },
        None => wavelyne_dsp::registry::find(type_id)?.audition?,
    };
    let mut device = built_with(type_id, settings, sample_rate)?;
    let rendered = wavelyne_dsp::audition::render_device(device.as_mut(), audition, sample_rate);
    levelled(rendered.samples, sample_rate)
}

/// ⛔ **The rows of the Starred place** — each star as its instrument's own
/// browser row, by name. ⚠ A star this build cannot resolve is not drawn; it
/// is kept in the book (`crate::soundbook`), because a newer Wavelyne may know it.
#[must_use]
pub fn starred_rows(stars: &[String]) -> Vec<DeviceRow> {
    let mut rows: Vec<DeviceRow> = stars
        .iter()
        .filter_map(|star| wavelyne_dsp::secretarium::find(star))
        .map(factory_row)
        .collect();
    rows.sort_by_cached_key(|row| row.name.to_lowercase());
    rows
}

/// ⛔ **A factory instrument as a browser row** — one function, so a shelf's
/// row and a starred row are the same row (Add, the drag and the audition
/// behave the same on both).
fn factory_row(i: &wavelyne_dsp::secretarium::Instrument) -> DeviceRow {
    DeviceRow {
        // ⚠ Every one of the 248 is an instrument — that is what makes it one
        // of the 248.
        domain: crate::plugins::domain_name(wavelyne_project::track::Domain::Instrument)
            .to_owned(),
        family: i.family.name().to_owned(),
        roles: crate::tags::roles_of(i.instrument),
        // ⚠ The one allocation this row actually needs. The instrument itself
        // is borrowed from the built-once catalogue.
        type_id: i.id.clone(),
        name: i.name.to_owned(),
        what_it_is: i.family.name().to_owned(),
        can_hear: true,
        needs_sample: false,
        pitch_mod: i.pitch_mod,
    }
}

/// ⛔⛔ **WHICH DEVICES HAVE ANYTHING TO PREVIEW, AND WHICH KIND OF NOTHING.**
///
/// ▶ **Three cases, and the browser has to tell them apart.** A device that
/// plays; a sampler that would play once a file were in it; and the
/// sixty-four effects and note devices that have no voice at all and never
/// will. ⚠ Showing a play button on all seventy-five means sixty-four buttons
/// that refuse, and a refusal message that has to guess which refusal it is —
/// which is exactly what shipped for one build: clicking `Wavelyne EQ`, a
/// compressor, answered *"this instrument is silent until you load a sample
/// into it"*.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Auditionable {
    /// Type ids that sound as they are.
    pub plays: Vec<String>,
    /// Type ids that are instruments but need a file loaded first.
    pub needs_sample: Vec<String>,
}

/// ⛔ **The roster, split into those three cases.**
///
/// ⚠ Computed from the registry rather than listed, so a device added tomorrow
/// is in the right bucket without anybody remembering this function.
#[must_use]
pub fn auditionable() -> Auditionable {
    let mut plays = Vec::new();
    let mut needs_sample = Vec::new();
    for spec in wavelyne_dsp::registry::ALL {
        if spec.status != wavelyne_dsp::device::Status::Built {
            continue;
        }
        match audition_of(spec) {
            (true, _) => plays.push(spec.type_id.to_owned()),
            (false, true) => needs_sample.push(spec.type_id.to_owned()),
            (false, false) => {}
        }
    }
    Auditionable {
        plays,
        needs_sample,
    }
}

/// ⚠ **Which of the three cases one BUILT spec is** — whether it sounds as it
/// is, and whether it is an instrument that needs a file loaded first. The one
/// test [`auditionable`] and [`devices_in`] both ask.
fn audition_of(spec: &wavelyne_dsp::device::DeviceSpec) -> (bool, bool) {
    let plays = spec.audition.is_some();
    // ⛔ SP9 — **ONE definition of "needs a sample".** This was a third copy of
    // `clipconvert::needs_sample`'s rule, written again beside the browser's;
    // three answers to one question drift. It is asked there, and narrowed
    // here only by "it already plays".
    let needs_sample = !plays && crate::clipconvert::needs_sample(spec.type_id);
    (plays, needs_sample)
}

/// ⛔⛔ **THE BROWSER'S HOME SCREEN, THE WAY ABLETON'S IS.**
///
/// ▶ Owner instruction: *"it should have a list like Plugins, Instruments, then
/// a button to Add Folder … just like Ableton's browser is set up"*. So the
/// browser is not one flat list of files: it is a small number of **places**
/// you navigate into, and the folders a producer has added are places too.
///
/// ⚠ **These are Wavelyne's own four buckets, not invented ones.** `Instruments`
/// is `Category::Instrument`; `Audio Effects` is the core effects and the
/// signature ones together, because a producer reaching for a compressor does
/// not care which list a spec put it in; `MIDI Effects` is `Category::NoteEffect`;
/// `Plugins` is what the scanner found on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Place {
    /// Everything that makes a sound from notes.
    Instruments,
    /// Everything that changes audio — core and signature together.
    AudioEffects,
    /// Everything that changes notes.
    MidiEffects,
    /// What the scanner found: VST 3 and CLAP.
    Plugins,
    /// ⛔⛔ **THE FOUR FACTORY EXPANSIONS** — 350 pitchable instruments each.
    ///
    /// ▶ Owner instruction, 2026-09-05: *"you need to get the factory expansions
    /// from 'Freally MIDI Master' so i can test them in my DAW (Freally
    /// Wavelyne)"*, of *"those are Factory Expansions that I made last night"*.
    ///
    /// ⛔ **Their own shelves, not folders inside `Instruments`** — the
    /// upstream's decision, imported with them: they are *"their own shelves in
    /// the browser rather than being poured into folders a producer already
    /// knows, so Instruments still holds exactly what it held yesterday"*. A
    /// producer who knows where their Cello is still finds it in the same place
    /// after 1,400 sounds arrived.
    ///
    /// ⚠ **Four variants rather than one carrying a `Collection`**, because a
    /// `Place` is what a click navigates to and the browser draws one row per
    /// place. One variant with a payload would need the page to know how to
    /// enumerate the payload — which is the taxonomy leaking onto the screen.
    ///
    /// ⛔ **`Expansion` is unnumbered and the rest count from two.** Owner,
    /// 2026-09-04, upstream: *"call them 'Factory Expansion 2', 'Factory
    /// Expansion 3' and 'Factory Expansion 4'"*. It reads oddly written down and
    /// correctly on screen, which is the only place it is read.
    Expansion,
    /// FM and early-digital character. See [`Self::Expansion`].
    Expansion2,
    /// Texture, tape and dust. See [`Self::Expansion`].
    Expansion3,
    /// Voice, world bodies and the two extreme registers. See [`Self::Expansion`].
    Expansion4,
    /// ⛔⛔ **THE INSTRUMENTS THIS PRODUCER STARRED** — TASK-382, FR-102.
    ///
    /// ▶ § 8.13: *"all 1,648 instruments in categories, folders and chips, in
    /// virtualised rows, with search and stars"*. ⚠ A place, so a star is one
    /// click from the home screen whichever shelf the instrument sits on — the
    /// row stays on its shelf as well; a star marks, it never moves.
    ///
    /// ⚠ **Answered by the producer's own book, not by the registry** —
    /// [`devices_in`] answers nothing here and the command reads
    /// `crate::soundbook`, exactly as `Plugins` is the scanner's.
    Starred,
    /// ⛔⛔ **THE SOUNDS THIS PRODUCER SAVED** — TASK-382, *save a sound*: an
    /// instrument with its settings, under a name and a folder they picked.
    /// ⚠ Answered by `crate::soundbook`, like [`Self::Starred`].
    Sounds,
    /// ⛔⛔ **THE FACTORY CHAINS** — TASK-374A: a whole rack Wavelyne ships,
    /// loaded onto the selected MIDI track as one undo step (the Overdriven and
    /// the Distortion Guitar). ⚠ Answered by `crate::chains`, never by the
    /// registry: a chain is several devices, not a row of one, so the page
    /// draws the shelf's own rows as it draws *My Sounds*.
    Chains,
    /// ⛔⛔ **THE DRUM PACKS** — eleven kits, 407 one-shots.
    ///
    /// ▶ Owner instruction, 2026-09-02: *"don't forget the 'Drum Packs' and
    /// 'Drum One Shots' libraries that 'Freally MIDI Master' has, so that way i
    /// can have an actual good 'Drum' library for my app"*.
    ///
    /// ⚠ **One place, not two, and the second is what you get by opening the
    /// first.** A pack IS a folder of one-shots; a separate flat list of all 407
    /// would be the same audio under a second name, and a producer would have to
    /// know which of the two copies of `trap kick.wav` to reach for.
    DrumPacks,
}

impl Place {
    /// ⛔ **What a lane must be able to carry for this place to be any use**,
    /// or `None` when the place holds a mixture or no devices at all.
    ///
    /// ⚠ **Named so `needs_notes` can be DERIVED rather than restated.** The
    /// rule about which domains need notes lives in exactly one place —
    /// `chain::fits_track_kind` — and this says only which domain a category
    /// holds, which is the browser's own business.
    #[must_use]
    pub fn domain(self) -> Option<wavelyne_project::track::Domain> {
        use wavelyne_project::track::Domain;
        match self {
            // ⚠ **The expansions are instruments**, so they answer exactly what
            // `Instruments` answers — the shelf a sound sits on is a browsing
            // decision and has nothing to do with what a lane can carry.
            Self::Instruments
            | Self::Expansion
            | Self::Expansion2
            | Self::Expansion3
            | Self::Expansion4
            // ⚠ A star and a saved sound are instruments too: only an
            // instrument can be starred or saved (`crate::soundbook`).
            | Self::Starred
            | Self::Sounds => Some(Domain::Instrument),
            Self::MidiEffects => Some(Domain::Note),
            Self::AudioEffects => Some(Domain::Audio),
            // ⚠ **Plugins is a mixture** — it is filtered per row instead, by the
            // same rule. ⚠ **Drum packs are browsed as folders of one-shots**, and
            // a one-shot is audio that lands happily on an audio lane.
            // ⚠ **And the chains are a mixture since TASK-679H**: a guitar's
            // starts with its instrument, a vocal chain is effects only, made
            // for an audio track — so the shelf is never told it needs a MIDI
            // lane, and a chain its lane cannot take is refused as it loads
            // (`chain::replace_chain`, device by device).
            Self::Plugins | Self::DrumPacks | Self::Chains => None,
        }
    }

    /// ⛔ **Whether a lane must carry notes for this place to be any use.**
    ///
    /// ⚠ **Derived, never restated.** It asks `chain::fits_track_kind` — the
    /// same function the device rack refuses a drop with — so a fourth `Domain`
    /// cannot be added to one list and forgotten in the other.
    #[must_use]
    pub fn needs_notes(self) -> bool {
        use wavelyne_project::track::TrackKind;
        self.domain().is_some_and(|domain| {
            !wavelyne_project::chain::fits_track_kind(TrackKind::Audio, domain)
        })
    }

    /// ⛔ **In the order the browser draws them**, which is the order Ableton
    /// draws its own: what you play, then what you put after it, then what you
    /// put before it, then somebody else's.
    pub const ALL: &'static [Self] = &[
        Self::Instruments,
        // ⚠ **Directly after `Instruments`**, because that is what they are —
        // and the browser re-sorts these alphabetically by their *translated*
        // label anyway, so this order is the roster's, not the screen's.
        Self::Expansion,
        Self::Expansion2,
        Self::Expansion3,
        Self::Expansion4,
        // ⚠ The producer's own two, beside the shelves they are made from.
        Self::Starred,
        Self::Sounds,
        // ⚠ Whole racks, beside the sounds a single instrument makes.
        Self::Chains,
        Self::DrumPacks,
        Self::AudioEffects,
        Self::MidiEffects,
        Self::Plugins,
    ];

    /// The locale key for its name. ⚠ A key rather than a word: this is drawn
    /// in eighteen languages.
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Instruments => "places.instruments",
            Self::Expansion => "places.expansion",
            Self::Expansion2 => "places.expansion2",
            Self::Expansion3 => "places.expansion3",
            Self::Expansion4 => "places.expansion4",
            Self::Starred => "places.starred",
            Self::Sounds => "places.sounds",
            Self::Chains => "places.chains",
            Self::AudioEffects => "places.audioEffects",
            Self::MidiEffects => "places.midiEffects",
            Self::Plugins => "places.plugins",
            Self::DrumPacks => "places.drumPacks",
        }
    }

    /// ⛔⛔ **WHICH TAXONOMY SHELF THIS PLACE DRAWS**, or `None` for a place
    /// that is not made of factory instruments at all.
    ///
    /// ⚠ **The one mapping between a screen and the catalogue.** `devices_in`
    /// asks this and narrows `secretarium::catalogue` by the answer, so a place
    /// cannot list a pack's instruments without also being the place that says
    /// it does — and adding a sixth shelf is one arm here rather than a fifth
    /// copy of the same filter.
    #[must_use]
    pub const fn shelf(self) -> Option<wavelyne_dsp::secretarium::Collection> {
        use wavelyne_dsp::secretarium::Collection;
        match self {
            Self::Instruments => Some(Collection::Factory),
            Self::Expansion => Some(Collection::Expansion),
            Self::Expansion2 => Some(Collection::Expansion2),
            Self::Expansion3 => Some(Collection::Expansion3),
            Self::Expansion4 => Some(Collection::Expansion4),
            Self::AudioEffects
            | Self::MidiEffects
            | Self::Plugins
            | Self::DrumPacks
            | Self::Starred
            | Self::Sounds
            | Self::Chains => None,
        }
    }

    /// Whether a device belongs in it.
    #[must_use]
    fn holds(self, category: wavelyne_dsp::device::Category) -> bool {
        use wavelyne_dsp::device::Category;
        match self {
            Self::Instruments => category == Category::Instrument,
            // ⚠ **Answered by the taxonomy's shelf, not by the registry.** An
            // expansion instrument is not a `DeviceSpec` at all — it is a row
            // out of `secretarium::catalogue`, the same as every other factory
            // instrument. See `devices_in`.
            Self::Expansion | Self::Expansion2 | Self::Expansion3 | Self::Expansion4 => false,
            // ⚠ Two of Wavelyne's four categories, deliberately. A producer
            // looking for a compressor does not know or care that `Wavelyne Compressor` is
            // "core" and `Wavelyne Stutter` is "signature".
            Self::AudioEffects => {
                matches!(category, Category::CoreEffect | Category::Signature)
            }
            Self::MidiEffects => category == Category::NoteEffect,
            // ⚠ Answered by the scanner, not by the registry.
            Self::Plugins => false,
            // ⚠ Answered by the kit library on disk, not by the registry — a
            // pack is a folder of samples, not a device.
            Self::DrumPacks => false,
            // ⚠ Answered by the producer's own book (`crate::soundbook`).
            Self::Starred | Self::Sounds => false,
            // ⚠ Answered by the factory chains (`crate::chains`).
            Self::Chains => false,
        }
    }
}

/// ⛔ **A folder the producer has added**, drawn by NAME.
///
/// ▶ *"it adds just the name of the folder below that button with the name of
/// the folder only"*. ⚠ `C:\Users\mike\Documents\Splice\Packs\Soundlab — Orchid`
/// is not a label; it is a string that pushes every row off a 280-pixel rail.
/// The path rides along for the case where two folders share a name, and for
/// the tooltip.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Root {
    /// The last component — what is drawn.
    pub name: String,
    /// The whole thing — what is opened, and what disambiguates two `Samples`.
    pub path: String,
    /// ⛔⛔ **WHETHER THE FOLDER IS THERE RIGHT NOW.**
    ///
    /// ▶ `docs/build-explorer-prompts.md` § 3: *"A folder whose drive is
    /// unplugged keeps its place and is marked, never removed."*
    ///
    /// ⚠ **Marked, not dropped, and the distinction is the whole point.** A
    /// producer who unplugged their sample disk has not left the library — a
    /// browser that quietly removed the row would make them add the folder again
    /// every time, and would look identical to having lost it.
    ///
    /// ⚠ **Answered when the home screen is read, not cached.** The drive can
    /// come back between two reads, and a stale `false` is a folder a producer
    /// is told they no longer have while it sits mounted.
    pub available: bool,
}

/// ⛔ **What the browser's home screen holds.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Home {
    /// The places, in order, with their locale keys.
    pub places: Vec<PlaceRow>,
    /// The folders added, by name.
    pub roots: Vec<Root>,
    /// ⛔ **The drum packs Wavelyne ships**, in name order.
    ///
    /// ⚠ **Answered here rather than by `browser_place`**, because a pack is a
    /// *folder* and that command answers devices. Clicking one navigates into
    /// it with the same listing, preview and drag every other folder uses — so
    /// all 407 one-shots are auditionable without a second mechanism.
    pub kits: Vec<KitRow>,
}

/// ⛔ **One drum pack on the home screen.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct KitRow {
    /// Stable id — `trap-default`.
    pub id: String,
    /// What a producer sees — `Trap Default`.
    pub name: String,
    /// ⛔ The folder, to navigate into. ⚠ Checked again on the way back in:
    /// this string came *out* of here, which proves nothing about the one that
    /// comes back — see [`Roots::knows`].
    pub path: String,
    /// How many pads it has, so an empty pack is visibly empty.
    pub pads: u32,
}

/// One row on the home screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PlaceRow {
    /// Which place it is, for the click.
    pub place: Place,
    /// The locale key for its name.
    pub label_key: String,
    /// How many things are in it, so a producer can see an empty one is empty.
    pub count: u32,
    /// ⛔⛔ **WHETHER WHAT IS IN HERE NEEDS A MIDI LANE.**
    ///
    /// ▶ Owner, 2026-09-04: *"if you click on MIDI Effects when you have an
    /// Audio track selected, then it should say so somewhere"*. ⚠ **Carried on
    /// the row rather than worked out by the page**, so the mapping from a place
    /// to what it holds stays in one language — the browser already fetches
    /// these rows, so it costs no extra call.
    pub needs_notes: bool,
}

/// ⛔ **One device inside a place.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct DeviceRow {
    /// What `DeviceKind::Stock` carries, and what a preview is asked for.
    pub type_id: String,
    /// What it is called.
    pub name: String,
    /// The line of plain English the browser indexes.
    pub what_it_is: String,
    /// Whether it can demonstrate itself right now.
    pub can_hear: bool,
    /// Whether it is an instrument that needs a file loaded first.
    pub needs_sample: bool,
    /// ⛔⛔ **WHAT IT CONSUMES AND PRODUCES** — `note`, `instrument` or
    /// `audio`, TASK-103D.
    ///
    /// ⚠ **On the row because a DRAG needs it.** Which gaps in the rack will
    /// take a device is § 2.4a's rule, answered in Rust and carried on the
    /// rack's `drops` — and a drag from the browser has to name the domain to
    /// ask that question at all. ⛔ Without it the page would have to guess
    /// from the category it happens to be looking at, which is a second answer
    /// to a question `chain::fits_track_kind` already answers.
    pub domain: String,
    /// ⛔⛔ **WHETHER ITS PITCH CAN BE MODULATED.**
    ///
    /// ▶ Owner instruction, 2026-09-02: *"i also want to ensure that this app
    /// actually 'filters' the 'pitch modulateable' instruments by a pill just
    /// like 'Freally MIDI Master' does, so that way you know exactly which
    /// instruments you can modulate the pitch within"*.
    ///
    /// ⚠ **Narrowed server-side AND marked on the row.** A filter only helps
    /// somebody who already knows to look for one; the mark is what tells a
    /// producer who is just browsing. TASK-195 § 3 asks for both, and this one
    /// field carries both.
    ///
    /// ⚠ `false` for every device that is not a factory instrument — an EQ has
    /// no pitch to modulate, and the pill simply does not apply to it.
    pub pitch_mod: bool,
    /// ⛔ **The family axis** — what the instrument *is*. Empty for a device
    /// that is not a factory instrument.
    ///
    /// ⚠ **On the row rather than fetched per keystroke.** TASK-091B's whole
    /// scaling argument is that the filter reads an index; sending the tags with
    /// the rows is what lets the page narrow 975 of them without a round trip.
    pub family: String,
    /// ⛔ **The role axis** — what a *part* needs. Empty for a non-instrument.
    ///
    /// ⚠ **A set, because the relation is many-to-many.** A pluck serves Melody
    /// *or* Chords; treating it as one value is the trap TASK-091B names, and
    /// the reason the two axes are not the same information.
    pub roles: Vec<crate::tags::Role>,
}

/// ⛔ **The home screen**, given the folders already added.
#[must_use]
pub fn home(roots: &[std::path::PathBuf], kits: &std::path::Path) -> Home {
    let kits: Vec<KitRow> = wavelyne_dsp::kits::read_all(kits)
        .into_iter()
        .map(|kit| KitRow {
            pads: u32::try_from(kit.pads.len()).unwrap_or(u32::MAX),
            path: kit.folder.to_string_lossy().into_owned(),
            id: kit.id,
            name: kit.name,
        })
        .collect();
    let places = Place::ALL
        .iter()
        .map(|place| PlaceRow {
            place: *place,
            label_key: place.label_key().to_owned(),
            // ⚠ **The packs count themselves.** `devices_in` answers zero for
            // this place because a pack is not a device, and a place that said
            // "0" beside eleven kits would read as an empty library. ⚠ So do
            // the factory chains (TASK-374A), for the same reason — the shelf's
            // own rows, the vocal chains (TASK-679H) with the guitars'.
            count: u32::try_from(match place {
                Place::DrumPacks => kits.len(),
                Place::Chains => crate::chains::rows().len(),
                _ => device_count(*place),
            })
            .unwrap_or(u32::MAX),
            needs_notes: place.needs_notes(),
        })
        .collect();
    Home {
        places,
        kits,
        roots: roots
            .iter()
            .map(|path| Root {
                // ⚠ The last component, or the whole thing when there is none —
                // a drive root has no file name and would otherwise draw blank.
                name: path.file_name().map_or_else(
                    || path.to_string_lossy().into_owned(),
                    |name| name.to_string_lossy().into_owned(),
                ),
                // ⚠ `is_dir` rather than `exists`: an unplugged drive letter can
                // be taken by something that is not a folder, and "the path
                // resolves" is not the same question as "I can browse it".
                available: path.is_dir(),
                path: path.to_string_lossy().into_owned(),
            })
            .collect(),
    }
}

/// ⛔⛔ **THE SCANNED PLUGINS, AS BROWSER ROWS — TASK-099.**
///
/// ⚠ **The browser said `Plugins 0` while the scanner held 59.** [`Place::holds`]
/// answers `false` for this place and [`devices_in`] has no scanner to ask, so
/// the count could only ever be zero — `browser_home` special-cased `DrumPacks`
/// to count kits and never did the same here. ▶ Owner, 2026-09-04: *"it shows i
/// have 0 Plugins, but i have plenty of them that have been scanned"*.
///
/// ⛔ **Stock devices are filtered OUT, deliberately.** The scan index carries
/// Wavelyne's own 323 devices too, and they are already listed under Instruments,
/// Audio Effects and MIDI Effects. ⚠ Showing them again here would put the same
/// device in two places and make the roster look twice its size.
///
/// ⚠ **`can_hear` is false for every one of them.** A stock instrument has a
/// baked one-shot beside the application; a hosted plugin has nothing to play
/// until it is loaded into a track, and a preview button that did nothing would
/// be worse than no button.
#[must_use]
pub fn plugin_rows(
    scanned: &[wavelyne_host::scan::ScannedPlugin],
    lane: Option<wavelyne_project::track::TrackKind>,
) -> Vec<DeviceRow> {
    let mut rows: Vec<DeviceRow> = scanned
        .iter()
        .map(|s| &s.descriptor)
        .filter(|d| d.format != wavelyne_host::device::PluginFormat::Stock)
        // ⛔⛔ **A LANE ONLY LISTS WHAT IT CAN ACTUALLY TAKE.**
        //
        // ▶ Owner, 2026-09-04: *"if a lane cannot use certain VST's because it's
        // a MIDI plugin, then that should not be in the list"*, then *"i just
        // wanted that for VST's/CLAP plugins"* — which is why this filter is
        // here, on the hosted rows, and **not** in `devices_in`: Wavelyne's own
        // stock effects stay listed whatever is selected, and a mismatched
        // category says so instead of emptying.
        //
        // ⚠ `None` means nothing is selected, and then everything is listed —
        // the browser is still a catalogue when no lane has focus.
        .filter(|d| {
            lane.is_none_or(|kind| wavelyne_project::chain::fits_track_kind(kind, d.domain))
        })
        .map(|d| DeviceRow {
            // ⚠ The plugin's own answer, which the scan already asked it for.
            domain: crate::plugins::domain_name(d.domain).to_owned(),
            type_id: d.identity.uid.clone(),
            // ⚠ The collapsed name, so the browser row matches the window that
            // opens from it — see `PluginIdentity::display_name`.
            name: d.identity.display_name(),
            // ⚠ **A hosted plugin tells a host its name and little else**, so
            // the searchable line is built from what there IS — the vendor and
            // the format — rather than left blank. `what_it_is` is empty for
            // every hosted plugin by design; see `DeviceDescriptor`.
            what_it_is: if d.what_it_is.is_empty() {
                format!("{} · {}", d.identity.vendor, format_word(d.format))
            } else {
                d.what_it_is.clone()
            },
            // ⛔ Nothing to audition until it is on a track.
            can_hear: false,
            needs_sample: false,
            pitch_mod: false,
            family: String::new(),
            roles: Vec::new(),
        })
        .collect();
    // ⚠ By name, because the scan order is directory order — which is neither
    // stable nor meaningful to a producer.
    // ⚠ **Cached**, because `sort_by_key` calls the key function on every
    // comparison — a fresh `String` per comparison, `O(n log n)` allocations
    // over a list that can be six hundred long. `sort_by_cached_key` computes
    // it once per element.
    rows.sort_by_cached_key(|row| row.name.to_lowercase());
    rows
}

/// The format, as a producer would say it.
const fn format_word(format: wavelyne_host::device::PluginFormat) -> &'static str {
    match format {
        wavelyne_host::device::PluginFormat::Clap => "CLAP",
        wavelyne_host::device::PluginFormat::Vst3 => "VST 3",
        wavelyne_host::device::PluginFormat::Stock => "Wavelyne",
    }
}

/// ⛔ **How many rows [`devices_in`] answers for a place — counted, not built.**
///
/// ⚠ The home screen wants the number beside each place and nothing else, and
/// building the rows to count them allocated every one of the 1,648 instruments
/// on the shelves each time the browser opened.
fn device_count(place: Place) -> usize {
    if let Some(shelf) = place.shelf() {
        return wavelyne_dsp::secretarium::on_shelf(shelf).count();
    }
    wavelyne_dsp::registry::ALL
        .iter()
        .filter(|spec| lists(place, spec))
        .count()
}

/// Whether a registry device is listed in a place that is not a shelf: it is
/// built, and it is the place's kind of device.
fn lists(place: Place, spec: &wavelyne_dsp::device::DeviceSpec) -> bool {
    spec.status == wavelyne_dsp::device::Status::Built && place.holds(spec.category)
}

/// ⛔ **What is in one place**, alphabetically.
///
/// ⚠ `Plugins` answers empty *here*, and is filled by [`plugin_rows`] from the
/// scanner instead — the registry has no opinion about what is installed on
/// this machine, and a second opinion is how a browser comes to disagree with
/// itself.
#[must_use]
pub fn devices_in(place: Place) -> Vec<DeviceRow> {
    // ⛔⛔ **INSTRUMENTS ARE SECRETARIUM'S, NOT THE INVENTED ROSTER.**
    //
    // ▶ Owner instruction, said four times: *"i was supposed to have all the
    // same instruments as Freally MIDI Master"*, *"and Freally Secretarium"*,
    // *"those instruments, not made up ones"*.
    //
    // ⛔ **All one hundred and ninety-seven were already compiled in and nothing
    // listed them.** MIDI Master's shared `synth` (pinned at `shared-v25`)
    // began as Secretarium's `havoc_dsp`; the browser showed eleven devices with invented names (`Wavelyne Instrument Rack`,
    // `Wavelyne Section Player`, `Wavelyne Modelled Synth`) and not one Violin, Tuba or Rhodes. ⚠ The sixth
    // instance in this project of a mechanism that is correct with nothing
    // calling it — see `wavelyne_dsp::secretarium`.
    //
    // ⚠ **Every one can be heard**, because each has a baked one-shot beside the
    // application rather than a synthesis engine to construct — so `can_hear` is
    // true without asking anything expensive, and no instrument here is ever a
    // sampler waiting on a file.
    // ⛔⛔ **FIVE SHELVES, ONE ROSTER.** `Instruments` and the four Factory
    // Expansions are all `secretarium::catalogue` narrowed by the taxonomy's own
    // `Collection` — never five lists, and never a list this file decides the
    // membership of. ▶ See `Place::Expansion` and `Place::shelf`.
    if let Some(shelf) = place.shelf() {
        // ⛔ **Narrowed at the source, not retained afterwards.** This used to be
        // `secretarium::all()` — a clone of every one of the 1,648 rows, each
        // allocating a `String` id — followed by a `.filter` that dropped four
        // fifths of them, on every listing. See `secretarium::on_shelf`, and the
        // upstream note it quotes: this is the same defect the `collection`
        // parameter on `presets_for` was added to fix, on this side of the fork.
        // ⚠ Through `factory_row`, the one function a starred row is made by
        // too (TASK-382), so the two cannot come to disagree.
        let mut rows: Vec<DeviceRow> = wavelyne_dsp::secretarium::on_shelf(shelf)
            .map(factory_row)
            .collect();
        // ⚠ **Cached**, because `sort_by_key` calls the key function on every
        // comparison — a fresh `String` per comparison, `O(n log n)` allocations
        // over a list that can be six hundred long. `sort_by_cached_key` computes
        // it once per element.
        rows.sort_by_cached_key(|row| row.name.to_lowercase());
        return rows;
    }

    let mut rows: Vec<DeviceRow> = wavelyne_dsp::registry::ALL
        .iter()
        .filter(|spec| lists(place, spec))
        .map(|spec| {
            // ⚠ Asked of the spec itself rather than looked up in
            // `auditionable()`'s lists: every row here is a built spec, and
            // type ids are unique, so the answer is the same.
            let (can_hear, needs_sample) = audition_of(spec);
            DeviceRow {
                // ⚠ The device's own declaration, from its spec.
                // ⚠ **The PROJECT's domain, not the DSP crate's.** They are two
                // enums with the same three names, and the chain rule is
                // written in the project's.
                domain: crate::plugins::domain_name(crate::plugins::domain_of(spec.domain))
                    .to_owned(),
                type_id: spec.type_id.to_owned(),
                name: spec.name.to_owned(),
                what_it_is: spec.what_it_is.to_owned(),
                can_hear,
                needs_sample,
                // ⚠ **Empty rather than invented.** A compressor has no family
                // and serves no part; giving it one so the field is never blank
                // would put an EQ in front of somebody filtering for a bassline.
                family: String::new(),
                roles: Vec::new(),
                // ⚠ A stock effect has no pitch to modulate. Not "unknown" —
                // false, because the pill's question genuinely does not apply.
                pitch_mod: false,
            }
        })
        .collect();
    // ⚠ By name, case-insensitively: a list sorted by byte value puts `Wavelyne Compressor`
    // before `multisampler`, which is not a list anybody can scan.
    // ⚠ **Cached**, because `sort_by_key` calls the key function on every
    // comparison — a fresh `String` per comparison, `O(n log n)` allocations
    // over a list that can be six hundred long. `sort_by_cached_key` computes
    // it once per element.
    rows.sort_by_cached_key(|row| row.name.to_lowercase());
    rows
}

/// ⛔ **One row in the folder browser.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct BrowseEntry {
    /// What to show.
    pub name: String,
    /// The full path, handed back to open or to play it.
    ///
    /// ⚠ **Checked again on the way back in.** A page can send any string, so
    /// the fact that this one came *out* of a listing proves nothing about the
    /// one that comes back — see [`Roots::knows`].
    pub path: String,
    /// ⛔⛔ **WHAT THIS ROW IS, AND IT IS THE FIX FOR A NAMED BUG.**
    ///
    /// ▶ TASK-091 records it from the other project: *"a `.mid` sounding the
    /// previously selected `.wav`"*. The cause was that **the kind never
    /// travelled with the row** — the preview source was swapped without the
    /// player being told what it now was, so it played the buffer it still had.
    ///
    /// ⛔ **An enum rather than the `is_folder` bool this replaces.** A third
    /// kind arriving as a second bool beside the first is two fields that can
    /// both be true; as a variant it is a compile error at every match.
    pub kind: EntryKind,
}

/// ⛔ **The three things a row in a folder listing can be.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    /// Opens rather than plays.
    ///
    /// ⚠ **The default, and deliberately the silent one.** A defaulted entry
    /// that claimed to be `Audio` would be a row promising a sound it has no
    /// file for; one that navigates is the harmless mistake.
    #[default]
    Folder,
    /// A sound file the decoder handles.
    Audio,
    /// ⛔ A `.mid` — **notes, and no sound of its own.** It is played through
    /// [`MIDI_DEFAULT_INSTRUMENT`], which is why the kind has to be known
    /// before anything is loaded rather than guessed from the buffer that is
    /// already there.
    Midi,
}

impl EntryKind {
    /// Whether this row navigates instead of sounding.
    #[must_use]
    pub fn is_folder(self) -> bool {
        matches!(self, Self::Folder)
    }
}

/// ⛔ **What one folder holds**, folders first and then audio files.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct BrowseListing {
    /// Where this is a listing of. Empty when nothing has been chosen.
    pub path: String,
    /// The folder above, offered only while it is still inside a chosen root.
    pub parent: Option<String>,
    /// The rows.
    pub entries: Vec<BrowseEntry>,
    /// ⚠ Whether any root has been chosen at all, so the panel can say "choose
    /// a folder" rather than draw an empty list that looks like a failure.
    pub has_root: bool,
}

/// ⛔ **What the preview player is doing**, polled by the panel while it runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PreviewState {
    /// Whether it is sounding.
    pub playing: bool,
    /// Whether it repeats at the end.
    pub looping: bool,
    /// Whether it is running backwards.
    pub reverse: bool,
    /// ⛔ **How far through, in frames.** The playhead, the coloured fill behind
    /// the waveform and the elapsed seconds are all this number.
    #[ts(type = "number")]
    pub position: u64,
    /// How long the whole thing is, in frames.
    #[ts(type = "number")]
    pub frames: u64,
    /// What it was rendered or decoded at, so frames become seconds.
    pub sample_rate: u32,
    /// ⚠ **Bumped on every load.** Without it a panel polling the position
    /// cannot tell a new sound that happens to be at frame 0 from the one it
    /// was already drawing, and the waveform would not be re-fetched.
    pub generation: u32,
}

impl PreviewState {
    /// How far through, `0.0 ..= 1.0`. ⚠ Zero when nothing is loaded, rather
    /// than a division by zero.
    #[must_use]
    pub fn progress(&self) -> f64 {
        if self.frames == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            (self.position as f64 / self.frames as f64).clamp(0.0, 1.0)
        }
    }

    /// How long it has been playing, in seconds.
    #[must_use]
    pub fn elapsed_seconds(&self) -> f64 {
        self.seconds(self.position)
    }

    /// How long the whole thing is, in seconds.
    #[must_use]
    pub fn total_seconds(&self) -> f64 {
        self.seconds(self.frames)
    }

    #[allow(clippy::cast_precision_loss)]
    fn seconds(&self, frames: u64) -> f64 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        frames as f64 / f64::from(self.sample_rate)
    }
}

/// ⛔ **The drawn shape of whatever is loaded**, one pair per column.
///
/// ▶ **Min and max per column, not every Nth sample.** A waveform drawn by
/// sampling loses every transient between the samples it took — which is
/// exactly the part of a drum hit a producer is looking at, and exactly the
/// part that makes two similar-looking one-shots different.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PreviewShape {
    /// The quietest sample in each column, −1.0…1.0.
    pub low: Vec<f32>,
    /// The loudest sample in each column.
    pub high: Vec<f32>,
    /// ⛔ **Each column's loudness**, its RMS, 0.0…1.0 (TASK-679I; the owner, 2026-11-16: *"the
    /// waveforms need to look ultra-realistic too though not just filled in lines"*): the bright
    /// body the fleet's pen draws inside the band, as `Peaks.rms` is for a clip. Always within
    /// the column's own extremes.
    pub rms: Vec<f32>,
    /// How long the whole thing is, in seconds.
    pub seconds: f64,
}

impl PreviewShape {
    /// ⛔ **Reduce interleaved stereo to `columns` min/max pairs.**
    ///
    /// ⚠ **The mix of the two lanes.** A waveform strip in a browser panel has
    /// no room to draw two, and every DAW draws the sum.
    ///
    /// ⚠ Empty in, empty out — a shape with no columns is how the panel knows
    /// to draw its "nothing loaded" state rather than a flat line, which would
    /// look like a silent file.
    #[must_use]
    pub fn of(samples: &[f32], channels: usize, sample_rate: f64, columns: usize) -> Self {
        let channels = channels.max(1);
        let columns = columns.clamp(1, 4_096);
        let frames = samples.len() / channels;
        if frames == 0 || sample_rate <= 0.0 {
            return Self::default();
        }

        let mut low = Vec::with_capacity(columns);
        let mut high = Vec::with_capacity(columns);
        let mut rms = Vec::with_capacity(columns);
        for column in 0..columns {
            let from = frames * column / columns;
            let to = (frames * (column + 1) / columns).max(from + 1).min(frames);
            let mut lowest = 0.0_f32;
            let mut highest = 0.0_f32;
            let mut power = 0.0_f64;
            for frame in from..to {
                let base = frame * channels;
                let mut sum = 0.0_f32;
                for lane in 0..channels {
                    sum += samples.get(base + lane).copied().unwrap_or(0.0);
                }
                #[allow(clippy::cast_precision_loss)]
                let mixed = sum / channels as f32;
                lowest = lowest.min(mixed);
                highest = highest.max(mixed);
                power += f64::from(mixed) * f64::from(mixed);
            }
            low.push(lowest);
            high.push(highest);
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let loud = (power / (to - from).max(1) as f64).sqrt() as f32;
            // ⚠ Never past the column's own extremes (a float's rounding could put it a hair over).
            rms.push(loud.min(highest.max(-lowest)).clamp(0.0, 1.0));
        }

        Self {
            low,
            high,
            rms,
            #[allow(clippy::cast_precision_loss)]
            seconds: frames as f64 / sample_rate,
        }
    }
}

#[cfg(test)]
mod tests {

    /// ⛔⛔ **THE BROWSER'S `Plugins` PLACE IS ANSWERED BY THE SCANNER — TASK-099.**
    ///
    /// ▶ **It said `0` over a machine with fifty-nine plugins on it.**
    /// `Place::holds` answers `false` for this place — correctly, because the
    /// registry has no opinion about what is installed — and nothing joined the
    /// scanner in. `browser_home` special-cased `DrumPacks` for exactly that
    /// reason and never did the same here, so the count was structurally
    /// incapable of being anything but zero.
    ///
    /// ⚠ Owner, 2026-09-04: *"it shows i have 0 Plugins, but i have plenty of
    /// them that have been scanned"*.
    /// ⛔⛔ **AN AUDIO LANE DOES NOT LIST PLUGINS IT CANNOT TAKE.**
    ///
    /// ▶ Owner, 2026-09-04: *"if a lane cannot use certain VST's because it's a
    /// MIDI plugin, then that should not be in the list, or the same if it cannot
    /// be added to an Audio lane because it's a MIDI plugin"*, and *"it just
    /// depends on which lane is selected"*.
    ///
    /// ⚠ **And a MIDI lane lists everything**, deliberately — *"you do not have
    /// to have the audio effects not show up if you have a MIDI track
    /// selected"*. A MIDI lane is an instrument and then its effects.
    #[test]
    fn a_lane_lists_only_the_plugins_it_can_take() {
        use wavelyne_host::device::{DeviceDescriptor, PluginFormat};
        use wavelyne_host::scan::{CacheKey, ScannedPlugin};
        use wavelyne_project::track::{Domain, PluginIdentity, TrackKind};

        let one = |name: &str, domain| ScannedPlugin {
            descriptor: DeviceDescriptor {
                identity: PluginIdentity {
                    uid: name.to_owned(),
                    name: name.to_owned(),
                    vendor: "Soundlab".to_owned(),
                    version: "1.0".to_owned(),
                },
                format: PluginFormat::Vst3,
                path: String::new(),
                domain,
                has_editor: true,
                what_it_is: String::new(),
            },
            key: CacheKey {
                path: String::new(),
                modified: 0,
                size: 0,
            },
        };
        let scanned = vec![
            one("Compressor", Domain::Audio),
            one("Synth", Domain::Instrument),
            one("Arpeggiator", Domain::Note),
        ];

        let names = |lane| {
            plugin_rows(&scanned, lane)
                .into_iter()
                .map(|row| row.name)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            names(Some(TrackKind::Audio)),
            vec!["Compressor".to_owned()],
            "an audio lane has no notes to give an instrument or an arpeggiator"
        );
        assert_eq!(
            names(Some(TrackKind::Midi)),
            vec![
                "Arpeggiator".to_owned(),
                "Compressor".to_owned(),
                "Synth".to_owned()
            ],
            "a MIDI lane takes all three"
        );
        assert_eq!(
            names(None).len(),
            3,
            "with nothing selected the browser is still a catalogue"
        );
    }

    #[test]
    fn the_plugins_place_lists_what_the_scanner_found() {
        use wavelyne_host::device::{DeviceDescriptor, PluginFormat};
        use wavelyne_host::scan::{CacheKey, ScannedPlugin};
        use wavelyne_project::track::{Domain, PluginIdentity};

        let one = |uid: &str, name: &str, format| ScannedPlugin {
            descriptor: DeviceDescriptor {
                identity: PluginIdentity {
                    uid: uid.to_owned(),
                    name: name.to_owned(),
                    vendor: "Soundlab".to_owned(),
                    version: "1.0".to_owned(),
                },
                format,
                path: String::new(),
                domain: Domain::Audio,
                has_editor: true,
                what_it_is: String::new(),
            },
            key: CacheKey {
                path: String::new(),
                modified: 0,
                size: 0,
            },
        };

        let scanned = vec![
            one("b", "Zebra", PluginFormat::Vst3),
            // ⛔ **Wavelyne's own devices are in this index too**, and they are
            // already listed under Instruments and Audio Effects. Showing them
            // here as well would put one device in two places.
            one("stock", "Wavelyne EQ", PluginFormat::Stock),
            one("a", "Aurora", PluginFormat::Clap),
        ];

        let rows = plugin_rows(&scanned, None);
        assert_eq!(
            rows.len(),
            2,
            "the stock device was not filtered out: {rows:?}"
        );
        // ⚠ By name, because the scan order is directory order.
        assert_eq!(rows[0].name, "Aurora");
        assert_eq!(rows[1].name, "Zebra");
        assert_eq!(
            rows[0].type_id, "a",
            "the row must carry the uid the host loads by"
        );

        // ⛔ **A hosted plugin tells a host its name and little else**, so the
        // searchable line is built rather than left blank — an empty column is
        // an unsearchable one.
        assert!(
            rows[0].what_it_is.contains("Soundlab") && rows[0].what_it_is.contains("CLAP"),
            "the line a producer searches is empty: {:?}",
            rows[0].what_it_is
        );

        // ⚠ Nothing to audition until it is loaded onto a track — a preview
        // button that did nothing would be worse than no button.
        assert!(!rows[0].can_hear);

        // ⛔⛔ **AND THE REGISTRY STILL ANSWERS NOTHING**, which is what makes
        // the join necessary rather than optional. This is the assertion that
        // fails if somebody ever “fixes” this by teaching `holds` about plugins.
        assert!(
            devices_in(Place::Plugins).is_empty(),
            "the registry started answering for Plugins; there are now two sources"
        );
    }

    use super::*;

    /// A temporary tree, cleaned up when the test ends.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("wavelyne-roots-{name}"));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(path.join("samples").join("kicks")).expect("made");
            fs::write(path.join("samples").join("kicks").join("a.wav"), b"x").expect("wrote");
            fs::create_dir_all(path.join("private")).expect("made");
            fs::write(path.join("private").join("secret.txt"), b"x").expect("wrote");
            Self(path)
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_inside_a_chosen_root_is_known() {
        let tree = Tree::new("inside");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert!(
            roots
                .knows(tree.0.join("samples").join("kicks").join("a.wav"))
                .is_some(),
            "a file the producer browsed to was refused"
        );
    }

    #[test]
    fn nothing_is_known_before_a_root_is_chosen() {
        // ⛔ The default must be **refuse**, not allow. A browser that answered
        // any path until a root was picked would be the whole vulnerability.
        let tree = Tree::new("empty");
        let roots = Roots::new();
        assert!(roots
            .knows(tree.0.join("private").join("secret.txt"))
            .is_none());
    }

    #[test]
    fn climbing_out_of_a_root_with_dot_dot_is_refused() {
        // ⛔⛔ **THE ATTACK THIS EXISTS FOR.** A page can send any string; this
        // one resolves to a real file that the producer never chose.
        let tree = Tree::new("climb");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        let climbed = tree
            .0
            .join("samples")
            .join("..")
            .join("private")
            .join("secret.txt");
        assert!(
            roots.knows(&climbed).is_none(),
            "a path climbed out of the chosen root and was accepted: {}",
            climbed.display()
        );
    }

    #[test]
    fn a_sibling_folder_with_the_same_prefix_is_refused() {
        // ⛔ **The reason this is `Path::starts_with` and not a string prefix.**
        // `…/samples-private` starts with `…/samples` as text and is a
        // different folder.
        let tree = Tree::new("prefix");
        fs::create_dir_all(tree.0.join("samples-private")).expect("made");
        fs::write(tree.0.join("samples-private").join("b.wav"), b"x").expect("wrote");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert!(
            roots
                .knows(tree.0.join("samples-private").join("b.wav"))
                .is_none(),
            "a sibling folder sharing a name prefix was treated as inside the root"
        );
    }

    /// ⛔⛔ **CRAPP17 — THE LOCAL CHECK COMES BEFORE `canonicalize`.**
    ///
    /// ▶ `knows` canonicalised whatever string the page sent and only then asked
    /// whether it was inside a root — and on Windows canonicalising
    /// `\\attacker\share\x` IS the SMB request that hands over the producer's
    /// NetNTLMv2 exchange, answer or no answer.
    ///
    /// ⚠ **Proved with the device namespace, which reaches a REAL local file.**
    /// `\\.\C:\…` is not a local file by `peaks::local_file`'s rule, exactly as a
    /// UNC path is not, but unlike an attacker's share it resolves — so a `Some`
    /// can only mean `canonicalize` ran on it, and `None` that the guard ran
    /// first.
    #[cfg(windows)]
    #[test]
    fn a_path_that_is_not_local_is_refused_before_it_is_resolved() {
        let tree = Tree::new("device-namespace");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        let file = tree.0.join("samples").join("kicks").join("a.wav");
        let device = PathBuf::from(format!(r"\\.\{}", file.display()));
        assert!(
            fs::canonicalize(&device).is_ok(),
            "precondition: {} must resolve, or this proves nothing",
            device.display()
        );
        assert!(
            roots.knows(&device).is_none(),
            "⛔ {} was canonicalised — a UNC path would have been too",
            device.display()
        );
        // ⚠ And an attacker's share, and forgetting one, never resolve.
        assert!(roots.knows(r"\\attacker.example.com\share\a.wav").is_none());
        assert!(!roots.forget(r"\\attacker.example.com\share"));
    }

    #[test]
    fn a_path_that_does_not_exist_is_refused_rather_than_guessed_at() {
        let tree = Tree::new("missing");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert!(roots
            .knows(tree.0.join("samples").join("nope.wav"))
            .is_none());
    }

    #[test]
    fn remembering_a_file_rather_than_a_folder_is_refused() {
        let tree = Tree::new("file");
        let mut roots = Roots::new();
        assert!(roots
            .remember(tree.0.join("private").join("secret.txt"))
            .is_none());
        assert!(roots.all().is_empty());
    }

    #[test]
    fn the_same_root_chosen_twice_is_recorded_once() {
        let tree = Tree::new("twice");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert_eq!(roots.all().len(), 1);
    }

    #[test]
    fn nothing_loaded_draws_nothing_rather_than_a_flat_line() {
        // ⛔ A flat line is what a silent file looks like. "Nothing here" and
        // "this file is silent" must not draw the same.
        let shape = PreviewShape::of(&[], 2, 48_000.0, 100);
        assert!(shape.low.is_empty());
        assert!(shape.high.is_empty());
        assert_eq!(shape.seconds, 0.0);
    }

    // -------------------------------------------------------------------
    // EXP-06 - section 9 gate 16, and the `.mid` path it exists beside
    // -------------------------------------------------------------------

    /// GATE 16 - AN AUDIO FILE DRAWS A WAVEFORM WITH SOMETHING IN IT.
    ///
    /// The gate suite's own warning, and the whole point of this one: *"an
    /// absence-shaped gate wearing a presence's clothes - assert the peaks are
    /// NOT all zero, or a strip that renders silence passes it."* A gate that
    /// only counted COLUMNS would go green over a waveform of nothing.
    #[test]
    fn an_audio_file_draws_peaks_that_are_not_all_zero() {
        // A quiet but real signal, not a full-scale square: the failure this
        // catches is "drew silence", and a loud fixture makes the gate pass for
        // the wrong reason if the drawing scales to its own maximum.
        let mut samples = vec![0.0_f32; 4_000 * 2];
        for frame in 0..4_000 {
            #[allow(clippy::cast_precision_loss)]
            let phase = frame as f32 / 40.0;
            samples[frame * 2] = 0.05 * phase.sin();
            samples[frame * 2 + 1] = 0.05 * phase.sin();
        }

        let shape = PreviewShape::of(&samples, 2, 48_000.0, 120);

        assert!(!shape.low.is_empty(), "a real file drew no columns at all");
        assert!(
            shape.high.iter().any(|value| value.abs() > 1e-6)
                || shape.low.iter().any(|value| value.abs() > 1e-6),
            "every peak is zero - the strip drew silence for a file with sound in it"
        );
    }

    /// ⛔ TASK-679I: each column carries its loudness beside its extremes, the bright body the
    /// fleet's pen draws inside the band: a sine's RMS (its peak over √2) where it sounds, nothing
    /// where it has stopped, and never past the column's own extremes.
    #[test]
    fn each_column_carries_its_loudness_within_its_extremes() {
        let mut samples = vec![0.0_f32; 8_000];
        for (frame, sample) in samples.iter_mut().enumerate().take(4_000) {
            #[allow(clippy::cast_precision_loss)]
            let phase = frame as f32 / 40.0 * std::f32::consts::TAU;
            *sample = 0.5 * phase.sin();
        }

        let shape = PreviewShape::of(&samples, 1, 48_000.0, 8);

        assert_eq!(shape.rms.len(), shape.low.len(), "one loudness a column");
        for column in 0..4 {
            let loud = shape.rms[column];
            assert!(
                (loud - 0.5 / 2.0_f32.sqrt()).abs() < 0.01,
                "column {column}: {loud}"
            );
        }
        assert!(
            shape.rms[4..].iter().all(|loud| *loud == 0.0),
            "{:?}",
            shape.rms
        );
        for (column, loud) in shape.rms.iter().enumerate() {
            assert!(*loud <= shape.high[column].max(-shape.low[column]) + 1e-6);
        }
    }

    /// The other half of gate 16, and what makes the first half mean something:
    /// silence draws flat, so "not all zero" is a claim about the FILE rather
    /// than about the drawing always producing numbers.
    #[test]
    fn a_silent_file_draws_flat_and_is_told_apart_from_nothing_loaded() {
        let silence = vec![0.0_f32; 4_000 * 2];

        let shape = PreviewShape::of(&silence, 2, 48_000.0, 120);

        assert!(!shape.low.is_empty(), "a silent file is still a file");
        assert!(shape.high.iter().all(|value| value.abs() < 1e-9));
    }

    // -------------------------------------------------------------------
    // Section 4A - a `.mid` plays through the named default
    // -------------------------------------------------------------------

    /// Builds a one-note `.mid` in memory.
    fn one_note_midi(key: u8, ticks: u32) -> Vec<u8> {
        let mut track: Vec<u8> = vec![0x00, 0x90, key, 100];
        let mut delta = vec![u8::try_from(ticks & 0x7F).expect("7 bits")];
        let mut rest = ticks >> 7;
        while rest > 0 {
            delta.insert(0, u8::try_from((rest & 0x7F) | 0x80).expect("7 bits"));
            rest >>= 7;
        }
        track.extend_from_slice(&delta);
        track.extend_from_slice(&[0x80, key, 0]);
        track.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&6_u32.to_be_bytes());
        bytes.extend_from_slice(&0_u16.to_be_bytes());
        bytes.extend_from_slice(&1_u16.to_be_bytes());
        bytes.extend_from_slice(&480_u16.to_be_bytes());
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&u32::try_from(track.len()).expect("fits").to_be_bytes());
        bytes.extend_from_slice(&track);
        bytes
    }

    /// THE `.mid` PATH MAKES A SOUND, AND THE GATE HEARS IT.
    ///
    /// [[ronin-declared-number-is-not-a-measurement]] - this project's own
    /// scar. Asserting that `MIDI_DEFAULT_INSTRUMENT` names something in the
    /// registry would be a table lookup; RENDERING it and checking the samples
    /// is the claim a producer cares about.
    #[test]
    fn a_midi_file_renders_audible_sound_through_the_named_default() {
        let bytes = one_note_midi(60, 480);

        let (samples, rate, seconds, _) =
            render_midi(&bytes, 48_000.0).expect("the default rendered");

        assert!((rate - 48_000.0).abs() < 1e-9);
        // Half a second of music at 120 BPM, 480 ticks per quarter.
        assert!((seconds - 0.5).abs() < 1e-6, "the music is {seconds} long");
        let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!(
            peak > 0.01,
            "the default instrument rendered silence - peak {peak}"
        );
    }

    /// THE BUFFER IS LONGER THAN THE MUSIC, AND THE CALLER IS TOLD.
    ///
    /// TASK-093 records that Freally MIDI Master got the preview playhead wrong
    /// twice, once by RENDERING A LONGER BUFFER THAN THE CLIP. Wavelyne renders
    /// the release tail on purpose - a piano's last chord rings - so the two
    /// lengths are genuinely different, and the gate is that the MUSIC's length
    /// is what comes back.
    #[test]
    fn the_music_is_shorter_than_the_rendered_buffer_by_the_tail() {
        let bytes = one_note_midi(60, 480);

        let (samples, rate, seconds, _) = render_midi(&bytes, 48_000.0).expect("rendered");

        #[allow(clippy::cast_precision_loss)]
        let buffer_seconds = (samples.len() / 2) as f64 / rate;
        assert!(
            buffer_seconds > seconds,
            "the buffer is {buffer_seconds} and the music {seconds}: no tail was rendered, so a ringing note is cut off"
        );
        assert!(
            (buffer_seconds - seconds - MIDI_TAIL_SECONDS).abs() < 0.01,
            "the tail is {} rather than {MIDI_TAIL_SECONDS}",
            buffer_seconds - seconds
        );
    }

    /// A file with no notes is not a sound, and saying so is the honest answer -
    /// not an empty buffer the player would draw as a flat line.
    #[test]
    fn a_midi_file_with_no_notes_answers_nothing() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&6_u32.to_be_bytes());
        bytes.extend_from_slice(&0_u16.to_be_bytes());
        bytes.extend_from_slice(&1_u16.to_be_bytes());
        bytes.extend_from_slice(&480_u16.to_be_bytes());
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&4_u32.to_be_bytes());
        bytes.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

        assert!(render_midi(&bytes, 48_000.0).is_none());
    }

    /// Something that is not MIDI is refused, not rendered as noise.
    #[test]
    fn a_wav_handed_to_the_midi_path_is_refused() {
        assert!(render_midi(b"RIFF....WAVEfmt ", 48_000.0).is_none());
    }

    /// The default is a real device in this build. NOT a substitute for the
    /// rendering gate above - it is the cheap check that says WHICH thing broke
    /// when that one goes red.
    #[test]
    fn the_named_default_instrument_exists_in_the_roster() {
        assert!(
            wavelyne_dsp::registry::build(MIDI_DEFAULT_INSTRUMENT, 48_000.0, 512).is_some(),
            "{MIDI_DEFAULT_INSTRUMENT} is named as the MIDI default and this build cannot make one"
        );
    }

    #[test]
    fn a_midi_preview_is_bounded_like_an_audio_one() {
        // A producer clicking an eight-minute arrangement hears the start of
        // it. The same bound `preview_file` puts on a `.wav`, so nobody has to
        // learn two numbers.
        let bytes = one_note_midi(60, 480 * 400);

        let (_, _, seconds, _) = render_midi(&bytes, 48_000.0).expect("rendered");

        assert!(
            (seconds - MIDI_MAX_SECONDS).abs() < 1e-6,
            "a {seconds}-second preview was rendered against a bound of {MIDI_MAX_SECONDS}"
        );
    }

    /// ⛔⛔ **CRAPP10 — THE CLIP IS DRAWN OVER THE SAME THIRTY SECONDS THAT
    /// PLAY.** The audio was capped and the shape was not: a sixty-second file
    /// drew all sixty across the strip while the playhead divided by thirty, so
    /// it crossed the drawing at twice the speed of the music under it.
    #[test]
    fn a_long_midi_preview_draws_only_the_window_it_plays() {
        // One note held for 100 s — 200 quarters at 120 BPM.
        let bytes = one_note_midi(60, 480 * 200);
        let (_, _, seconds, shape) = render_midi(&bytes, 48_000.0).expect("rendered");
        assert!(
            (shape.seconds - seconds).abs() < 1e-9,
            "⛔ the strip is {} s long and the playhead divides by {seconds} s",
            shape.seconds
        );
        assert!(shape
            .notes
            .iter()
            .all(|note| note.at < 1.0 && note.at + note.width <= 1.0 + 1e-9));
    }

    /// Builds a `.mid` of several notes, each `(key, start, length)` in ticks
    /// at 480 per quarter — 960 to the second at the file's default 120 BPM.
    fn notes_midi(notes: &[(u8, u32, u32)]) -> Vec<u8> {
        let mut events: Vec<(u32, [u8; 3])> = Vec::new();
        for &(key, start, length) in notes {
            events.push((start, [0x90, key, 100]));
            events.push((start + length, [0x80, key, 0]));
        }
        // ⚠ Offs before ons at one tick, as `smf`'s own writer orders them.
        events.sort_by_key(|(at, event)| (*at, event[0]));
        let mut track: Vec<u8> = Vec::new();
        let mut now = 0;
        for (at, event) in events {
            let mut delta = vec![u8::try_from((at - now) & 0x7F).expect("7 bits")];
            let mut rest = (at - now) >> 7;
            while rest > 0 {
                delta.insert(0, u8::try_from((rest & 0x7F) | 0x80).expect("7 bits"));
                rest >>= 7;
            }
            track.extend_from_slice(&delta);
            track.extend_from_slice(&event);
            now = at;
        }
        track.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&6_u32.to_be_bytes());
        bytes.extend_from_slice(&0_u16.to_be_bytes());
        bytes.extend_from_slice(&1_u16.to_be_bytes());
        bytes.extend_from_slice(&480_u16.to_be_bytes());
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&u32::try_from(track.len()).expect("fits").to_be_bytes());
        bytes.extend_from_slice(&track);
        bytes
    }

    /// ⛔ Review of 2026-09-25: the CRAPP10 gate above holds ONE note at 0 s,
    /// which cannot tell a strip scaled to the window from one scaled to the
    /// file. ⚠ Notes inside, across and past the thirty seconds that play.
    #[test]
    fn a_long_midi_preview_places_each_note_on_the_window_that_plays() {
        const SECOND: u32 = 960;
        let bytes = notes_midi(&[
            (60, 0, SECOND),
            (62, 10 * SECOND, SECOND),
            // Starts inside the window and is held past its end.
            (64, 25 * SECOND, 20 * SECOND),
            // Starts after the window: it does not play, so it is not drawn.
            (67, 40 * SECOND, SECOND),
        ]);
        let (_, _, seconds, shape) = render_midi(&bytes, 48_000.0).expect("rendered");
        assert!(
            (seconds - MIDI_MAX_SECONDS).abs() < 1e-9,
            "the window is {seconds} s"
        );
        assert!((shape.seconds - seconds).abs() < 1e-9);
        assert_eq!(
            shape.notes.len(),
            3,
            "⛔ a note that starts after the window was drawn: {:?}",
            shape.notes
        );
        let mut starts: Vec<f64> = shape.notes.iter().map(|note| note.at).collect();
        starts.sort_by(f64::total_cmp);
        for (drawn, wanted) in starts.iter().zip([0.0, 10.0, 25.0]) {
            assert!(
                (drawn - wanted / MIDI_MAX_SECONDS).abs() < 1e-3,
                "⛔ a note at {wanted} s is drawn at {drawn} of the strip, not {}",
                wanted / MIDI_MAX_SECONDS
            );
        }
        // ⚠ The held note is cut at the window's end, like the audio.
        let held = shape
            .notes
            .iter()
            .find(|note| (note.at - 25.0 / MIDI_MAX_SECONDS).abs() < 1e-3)
            .expect("the held note");
        assert!(
            (held.at + held.width - 1.0).abs() < 1e-9,
            "held to {}",
            held.at + held.width
        );
    }

    /// ⛔ **SP9 — ONE `needs_sample`.** The browser's answer is the render
    /// seam's, narrowed only by "it already plays".
    #[test]
    fn the_browser_and_the_render_agree_about_which_devices_need_a_sample() {
        // ⚠ Review of 2026-09-25: this used to restate `audition_of`'s own
        // expression, so it could not fail. ⛔ It now asks the ROSTER which
        // built instruments carry a sample slot — what the render seam refuses
        // — and holds the browser's two lists to that, from the outside.
        let listed = auditionable();
        let samplers: Vec<&str> = wavelyne_dsp::registry::ALL
            .iter()
            .filter(|spec| {
                spec.status == wavelyne_dsp::device::Status::Built
                    && spec.category == wavelyne_dsp::device::Category::Instrument
                    && !spec.samples.is_empty()
                    // ⚠ The drum machine takes files and sounds without one
                    // (TASK-380): a spec that demonstrates itself needs none.
                    && spec.audition.is_none()
            })
            .map(|spec| spec.type_id)
            .collect();
        assert!(
            !samplers.is_empty(),
            "no built sampler in the roster — this gate would pass over nothing"
        );
        for type_id in &samplers {
            assert!(
                crate::clipconvert::needs_sample(type_id),
                "{type_id} carries a sample slot and the render seam would play it"
            );
            assert!(
                listed.needs_sample.iter().any(|each| each == type_id)
                    || listed.plays.iter().any(|each| each == type_id),
                "⛔ {type_id} needs a sample and the browser offers it as neither"
            );
        }
        for type_id in &listed.needs_sample {
            assert!(
                samplers.contains(&type_id.as_str()),
                "⛔ the browser says {type_id} needs a sample and the render seam plays it"
            );
            assert!(
                !listed.plays.contains(type_id),
                "{type_id} is listed as playing AND as needing a sample"
            );
        }
    }

    #[test]
    fn a_transient_between_columns_survives() {
        // ⛔⛔ **THE REASON THIS IS MIN AND MAX RATHER THAN A SAMPLE.**
        //
        // One spike, in a buffer that is otherwise silent, at a frame no
        // every-Nth-sample scheme would land on. It has to show up.
        let mut samples = vec![0.0_f32; 1_000 * 2];
        samples[777 * 2] = 0.9;
        samples[777 * 2 + 1] = 0.9;
        let shape = PreviewShape::of(&samples, 2, 48_000.0, 10);
        let loudest = shape.high.iter().fold(0.0_f32, |peak, v| peak.max(*v));
        assert!(
            loudest > 0.8,
            "the spike was drawn away: loudest column {loudest}"
        );
    }

    #[test]
    fn both_halves_of_the_wave_are_kept() {
        // ⚠ A waveform drawn only from the positive half is a rectified one,
        // and looks nothing like the sound.
        let samples: Vec<f32> = (0..2_000)
            .map(|n| if n % 4 < 2 { 0.5 } else { -0.5 })
            .collect();
        let shape = PreviewShape::of(&samples, 2, 48_000.0, 8);
        assert!(shape.low.iter().any(|v| *v < -0.4), "no negative half");
        assert!(shape.high.iter().any(|v| *v > 0.4), "no positive half");
    }

    #[test]
    fn the_seconds_are_the_frames_over_the_rate() {
        let shape = PreviewShape::of(&vec![0.1_f32; 48_000 * 2], 2, 48_000.0, 16);
        assert!((shape.seconds - 1.0).abs() < 1e-9, "{}", shape.seconds);
    }

    #[test]
    fn a_mono_source_is_reduced_the_same_way() {
        let shape = PreviewShape::of(&vec![0.5_f32; 1_000], 1, 48_000.0, 4);
        assert_eq!(shape.high.len(), 4);
        assert!(shape.high.iter().all(|v| (*v - 0.5).abs() < 1e-6));
    }

    #[test]
    fn the_progress_and_the_seconds_a_panel_shows() {
        let state = PreviewState {
            position: 24_000,
            frames: 96_000,
            sample_rate: 48_000,
            ..PreviewState::default()
        };
        assert!((state.progress() - 0.25).abs() < 1e-9);
        assert!((state.elapsed_seconds() - 0.5).abs() < 1e-9);
        assert!((state.total_seconds() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn an_empty_preview_does_not_divide_by_zero() {
        let state = PreviewState::default();
        assert_eq!(state.progress(), 0.0);
        assert_eq!(state.elapsed_seconds(), 0.0);
        assert_eq!(state.total_seconds(), 0.0);
    }

    // ─────────────────────────────────────────────────────────────────────
    // § 6 — the two bounds, and they move together
    // ─────────────────────────────────────────────────────────────────────

    /// ⛔⛔ **THE DATA-LOSS GATE.** § 9 gate 6.
    ///
    /// ⚠ **One line, and the most valuable assertion in this file.** Raising
    /// what a producer may *add* without raising what a stored file may
    /// *carry* silently deletes the difference on the next save. It is
    /// asserted rather than left to a comment because a comment has never once
    /// failed a build.
    // ⛔ **The `allow` is deliberate and it is the one place this lint is
    // wrong.** `assertions_on_constants` exists because asserting a constant is
    // usually dead weight the optimiser removes — but here the *relationship
    // between two constants* is precisely the thing under test, and it is the
    // assertion § 9 calls the most valuable one in the file.
    #[allow(clippy::assertions_on_constants)]
    #[test]
    fn the_two_bounds_move_together() {
        assert!(
            MAX_ROOTS_CARRIED > MAX_ROOTS_ADDED,
            "a stored library may carry {MAX_ROOTS_CARRIED} and a producer may add {MAX_ROOTS_ADDED}: the stored bound must be STRICTLY the larger, or the difference is deleted on the next save"
        );
    }

    /// ⛔ § 9 gate 7 — truncated on read, and the file is left alone.
    ///
    /// ⚠ **The second half is the half that matters.** Clamping a long list is
    /// ordinary defensive reading; *writing the clamped list back* is what
    /// turns one corrupt-looking file into a permanently shortened library.
    #[test]
    fn a_stored_list_is_truncated_on_read_and_not_written_back() {
        let stored: Vec<PathBuf> = (0..MAX_ROOTS_CARRIED + 40)
            .map(|n| PathBuf::from(format!("/library/{n}")))
            .collect();
        let carried = stored.len();

        let roots = Roots::from_stored(stored.clone());

        assert_eq!(
            roots.all().len(),
            MAX_ROOTS_CARRIED,
            "a stored list of {carried} was not clamped to {MAX_ROOTS_CARRIED}"
        );
        // ⛔ The list handed in is untouched — `from_stored` took it by value
        // and nothing wrote anywhere. The document on disk is never opened by
        // this path at all, which is the property the gate is really about.
        assert_eq!(stored.len(), carried, "reading a stored list mutated it");
        assert_eq!(
            roots.all()[0],
            PathBuf::from("/library/0"),
            "truncation dropped from the wrong end"
        );
    }

    /// ⛔ § 6 — a producer is refused at [`MAX_ROOTS_ADDED`], and told.
    ///
    /// ⚠ **Deliberately NOT a test that 128 folders can be added**, which would
    /// be 128 real directories on a real disk to prove a constant. It drives
    /// the boundary directly: a full library refuses a new folder and says it
    /// is full, and it still accepts one it already has.
    #[test]
    fn a_full_library_refuses_a_new_folder_and_says_so() {
        let tree = Tree::new("bounds");
        let inside = tree.0.join("samples");

        let mut roots = Roots::from_stored(
            (0..MAX_ROOTS_ADDED)
                .map(|n| PathBuf::from(format!("/library/{n}")))
                .collect(),
        );

        assert!(
            roots.is_full(),
            "{MAX_ROOTS_ADDED} folders is not reported as full"
        );
        assert!(
            roots.remember(&inside).is_none(),
            "a full library accepted a {MAX_ROOTS_ADDED}-and-first folder"
        );

        // ⚠ **And re-picking one already listed still works at the ceiling.**
        // It adds nothing, so there is nothing to refuse — and refusing it
        // would read as "that folder is broken" rather than "the list is full".
        let mut listed = Roots::default();
        listed
            .remember(&inside)
            .expect("a first folder is accepted");
        let filler: Vec<PathBuf> = (0..MAX_ROOTS_ADDED - 1)
            .map(|n| PathBuf::from(format!("/library/{n}")))
            .collect();
        for path in filler {
            listed.roots.push(path);
        }
        assert!(listed.is_full(), "the filled library is not full");
        assert!(
            listed.remember(&inside).is_some(),
            "a folder already in the library was refused because the library was full"
        );
    }

    /// ⚠ **`remember` is bounded and `from_stored` is bounded by a LARGER
    /// number** — this is the pair actually behaving as gate 6 describes,
    /// rather than the constants merely being ordered.
    #[test]
    fn what_may_be_carried_exceeds_what_the_interface_will_add() {
        let stored: Vec<PathBuf> = (0..MAX_ROOTS_CARRIED)
            .map(|n| PathBuf::from(format!("/library/{n}")))
            .collect();
        let roots = Roots::from_stored(stored);
        assert_eq!(roots.all().len(), MAX_ROOTS_CARRIED);
        assert!(
            roots.all().len() > MAX_ROOTS_ADDED,
            "a library read from disk cannot hold more than the interface adds, so a producer who reaches the ceiling loses folders on the next save"
        );
    }

    // -------------------------------------------------------------------
    // EXP-05 - section 9 gate 13, the browser and the roster cannot drift
    // -------------------------------------------------------------------

    /// GATE 13 - A CATEGORY'S COUNT IS WHAT THE ROSTER REPORTS.
    ///
    /// `PlaceRow.count` is `devices_in(place).len()`, so it holds by
    /// construction - and that is exactly why it is asserted rather than
    /// assumed. The value of this gate is the day somebody makes the count
    /// cheap by caching it, or types a number into the row because the list is
    /// slow to build.
    #[test]
    fn every_places_count_is_the_length_of_what_it_lists() {
        for row in home(&[], std::path::Path::new("")).places {
            // ⚠ The factory chains are listed by `chains::rows`, not by
            // `devices_in` (TASK-374A): a chain is several devices, so its
            // count is held to the shelf the page draws — the same rule, asked
            // of the list that place really serves.
            let listed = if row.place == Place::Chains {
                crate::chains::rows().len()
            } else {
                devices_in(row.place).len()
            };
            assert_eq!(
                usize::try_from(row.count).unwrap_or(usize::MAX),
                listed,
                "{:?} says it holds {} devices and lists {listed}",
                row.place,
                row.count
            );
        }
    }

    /// The categories that are not empty are not empty.
    ///
    /// A drift gate over counts passes perfectly when every count is zero,
    /// which is what a browser showing nothing looks like. This is the presence
    /// half, and it names the numbers the explorer spec states.
    #[test]
    fn the_device_categories_are_not_empty() {
        let instruments = devices_in(Place::Instruments).len();
        let audio = devices_in(Place::AudioEffects).len();
        let notes = devices_in(Place::MidiEffects).len();

        assert!(
            instruments > 200,
            "Instruments lists {instruments} - the factory library is not reaching the browser"
        );
        assert!(audio > 0, "Audio Effects lists nothing");
        assert!(notes > 0, "MIDI Effects lists nothing");
    }

    /// AUDIO EFFECTS IS TWO REGISTRY CATEGORIES UNDER ONE PRODUCER-FACING NAME.
    ///
    /// Section 1: it holds `Category::CoreEffect` AND `Category::Signature`,
    /// because *"signature is a claim this project makes about a device, not a
    /// place a producer looks for a compressor"*.
    ///
    /// Asserted by NAMING a signature device, not by filtering with the same
    /// `Place::holds` the screen uses. A gate that asks the product's own
    /// predicate on both sides is an identity, and it goes green the day
    /// `holds` stops returning true for `Signature` - which is the only thing
    /// it was written to catch.
    #[test]
    fn audio_effects_carries_the_signature_devices_too() {
        let listed: Vec<String> = devices_in(Place::AudioEffects)
            .into_iter()
            .map(|row| row.type_id)
            .collect();

        // Signature devices that are BUILT, by their own ids. If a rename moves
        // one, this fails loudly and is corrected - which is cheaper than a
        // predicate that quietly agrees with itself.
        for signature in ["section_compressor", "smart_gate"] {
            assert!(
                listed.iter().any(|id| id == signature),
                "{signature} is a signature device and Audio Effects does not list it, so a producer looking for it has nowhere to look"
            );
        }

        // A DECLARED DEVICE IS DELIBERATELY ABSENT, AND THAT IS ALSO THE GATE.
        //
        // `frequency_carve` and `reverse_reverb` are signature devices this build cannot make.
        // Listing them would be a row whose Add button refuses - which is
        // exactly the shape of section 9 gate 14, arriving from the other
        // direction. Written down because it looks like the bug above.
        for declared in ["frequency_carve", "reverse_reverb"] {
            assert!(
                !listed.iter().any(|id| id == declared),
                "{declared} is declared rather than built, and the browser is offering it"
            );
        }

        // And the core effects are still there beside them - the two categories
        // share the name rather than one replacing the other.
        assert!(
            listed.iter().any(|id| id == "compressor"),
            "Audio Effects lost the core effects while gaining the signature ones"
        );
    }

    // ── TASK-382: the instrument browser ─────────────────────────────────────

    #[test]
    fn the_starred_place_lists_each_star_as_its_instrument_s_own_row() {
        // ⛔ A starred row is the row its shelf draws — the same id, name and
        // tags — so Add, the drag and the audition behave there exactly as
        // they do on the shelf. By name; a star nothing resolves is not drawn.
        let stars = [
            "factory.flute".to_owned(),
            "factory.nothing-at-all".to_owned(),
            "factory.cello".to_owned(),
        ];
        let rows = starred_rows(&stars);
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Cello", "Flute"], "⛔ {names:?}");
        let shelf = devices_in(Place::Instruments);
        let on_shelf = shelf
            .iter()
            .find(|row| row.type_id == "factory.cello")
            .expect("the Cello is on its shelf");
        assert_eq!(
            &rows[0], on_shelf,
            "⛔ a starred row is not its shelf's row"
        );
    }

    #[test]
    fn the_producer_s_two_places_hold_instruments_and_say_so() {
        // ⚠ A star and a saved sound are instruments, so an audio lane is told
        // it cannot take them, as it is told for every shelf.
        for (place, key) in [
            (Place::Starred, "places.starred"),
            (Place::Sounds, "places.sounds"),
        ] {
            assert!(
                Place::ALL.contains(&place),
                "⛔ {place:?} is not on the home screen"
            );
            assert_eq!(place.label_key(), key);
            assert_eq!(place.needs_notes(), Place::Instruments.needs_notes());
            assert!(
                place.shelf().is_none(),
                "⛔ {place:?} is not a taxonomy shelf"
            );
            assert!(
                devices_in(place).is_empty(),
                "⚠ answered by the book, not the registry"
            );
        }
    }

    #[test]
    fn the_factory_chains_are_a_place_that_counts_its_chains() {
        // ⛔ TASK-374A: the home screen's number is the chains', never the
        // registry's zero. ⛔ TASK-679H: the vocal chains are effects for an
        // audio track, so the shelf never tells an audio lane it needs notes.
        let place = Place::Chains;
        assert!(
            Place::ALL.contains(&place),
            "⛔ the chains are not on the home screen"
        );
        assert_eq!(place.label_key(), "places.chains");
        assert!(
            !place.needs_notes(),
            "⛔ an audio lane is told the vocal chains need a MIDI lane"
        );
        assert!(place.shelf().is_none());
        assert!(
            devices_in(place).is_empty(),
            "⚠ answered by `chains`, not the registry"
        );
        let home = home(&[], std::path::Path::new("no-such-kits"));
        let row = home
            .places
            .iter()
            .find(|row| row.place == place)
            .expect("⛔ no Chains row on the home screen");
        // ⚠ The shelf's rows: the guitars' chains and the vocal chains (TASK-679H).
        assert_eq!(row.count as usize, crate::chains::rows().len());
        assert!(
            row.count as usize > crate::chains::FACTORY.len(),
            "⛔ the vocal chains are not counted"
        );
    }

    /// A project with one MIDI track holding `notes` (tick, length, pitch) in
    /// one clip at `at`, and an audio track — and the two tracks' ids.
    fn song(
        at: u64,
        notes: &[(u64, u64, u8)],
        muted: bool,
    ) -> (
        wavelyne_project::project::Project,
        wavelyne_project::id::TrackId,
        wavelyne_project::id::TrackId,
    ) {
        use wavelyne_project::ops;
        use wavelyne_project::source::{MidiSource, Note, FULL_CHANCE};
        use wavelyne_project::track::{Track, TrackKind};
        use wavelyne_project::{AuthorId, NoteId};

        let mut project = wavelyne_project::project::Project::new(AuthorId::new(), "Phrase", 0);
        let keys = Track::new(TrackKind::Midi, "Keys");
        let keys_id = keys.id;
        project.commit(ops::add_track(keys), 0).expect("addable");
        let audio = Track::new(TrackKind::Audio, "Vox");
        let audio_id = audio.id;
        project.commit(ops::add_track(audio), 0).expect("addable");

        let mut source = MidiSource::empty("Keys", 960);
        for &(start_tick, length_ticks, pitch) in notes {
            let id = NoteId::new();
            source.notes.insert(
                id,
                Note {
                    id,
                    start_tick,
                    length_ticks,
                    pitch,
                    velocity: 100,
                    release_velocity: 64,
                    channel: 0,
                    chance: FULL_CHANCE,
                    velocity_deviation: 0,
                    pan: 0,
                    fine: 0,
                    expression: Default::default(),
                    group: 0,
                    author: project.author(),
                },
            );
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 0)
            .expect("addable");
        let gesture = ops::place_pattern(keys_id, source_id, at, 960 * 64, "Keys");
        project.commit(gesture, 0).expect("it applies");
        if muted {
            let clip = project.clips_on(keys_id)[0].id;
            project
                .commit(ops::set_clip_muted(clip, true), 0)
                .expect("a clip mutes");
        }
        (project, keys_id, audio_id)
    }

    #[test]
    fn a_track_phrase_is_its_own_notes_from_the_playhead() {
        // ⛔ Four quarter notes, a beat apart, in a clip that starts at bar 2.
        // At 120 BPM (the project's default) a 960-tick beat is half a second.
        let notes = [
            (0, 480, 60),
            (960, 480, 62),
            (1_920, 480, 64),
            (2_880, 480, 65),
        ];
        let (project, keys, _) = song(3_840, &notes, false);
        let beat = project.seconds_at(960) - project.seconds_at(0);

        // From the clip's start: all four, the first at zero, a beat apart.
        let phrase = track_phrase(&project, keys, 3_840).expect("⛔ no phrase from the clip");
        let pitches: Vec<u8> = phrase.notes.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, [60, 62, 64, 65], "⛔ not the track's own notes");
        assert!(phrase.notes[0].at.abs() < 1e-9);
        assert!(
            (phrase.notes[1].at - beat).abs() < 1e-6,
            "⛔ the notes moved in time"
        );
        assert!(
            (phrase.notes[0].hold - beat / 2.0).abs() < 1e-6,
            "⛔ a note's length changed"
        );
        assert!(
            (phrase.seconds - (3.0 * beat + beat / 2.0)).abs() < 1e-6,
            "the music's length"
        );

        // ⛔ From a playhead mid-clip: what starts there, and not the note
        // already sounding behind it.
        let later = track_phrase(&project, keys, 3_840 + 1_000).expect("a phrase from mid-clip");
        let pitches: Vec<u8> = later.notes.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, [64, 65]);
        assert!(
            later.notes[0].at.abs() < 1e-9,
            "⚠ it starts on its first note"
        );

        // ⛔ From a playhead past every note: the track's first note again,
        // rather than silence.
        let wrapped = track_phrase(&project, keys, 960 * 400).expect("⛔ past the end is silence");
        assert_eq!(wrapped.notes.len(), 4);
    }

    #[test]
    fn a_phrase_is_only_what_the_track_would_play() {
        let notes = [(0, 480, 60)];
        // ⛔ An audio track has no MIDI to play, and a muted clip plays nothing.
        let (project, _, audio) = song(0, &notes, false);
        assert!(
            track_phrase(&project, audio, 0).is_none(),
            "⛔ an audio track's phrase"
        );
        let (muted, keys, _) = song(0, &notes, true);
        assert!(
            track_phrase(&muted, keys, 0).is_none(),
            "⛔ a muted clip was auditioned"
        );

        // ⚠ Bounded in time: a note past the phrase's length is not in it.
        let spread = [(0, 480, 60), (960 * 40, 480, 72)];
        let (long, keys, _) = song(0, &spread, false);
        let phrase = track_phrase(&long, keys, 0).expect("a phrase");
        assert_eq!(
            phrase.notes.len(),
            1,
            "⛔ the phrase ran past {PHRASE_SECONDS} s"
        );
        assert!(phrase.seconds <= PHRASE_SECONDS);
    }

    /// ⛔ **R4-9 — AN AUDITION HEARS A KIT'S LANES ONLY WHILE THE TRACK IS A
    /// KIT**, as playback does: a solo left in a drum view that is off
    /// silences nothing.
    #[test]
    fn a_phrase_hears_a_lane_solo_only_while_the_track_is_a_kit() {
        use wavelyne_project::ops;
        let (mut project, keys, _) = song(0, &[(0, 480, 36), (0, 480, 38)], false);
        let solo = wavelyne_project::track::DrumLane {
            pitch: 38,
            name: String::new(),
            muted: false,
            choke_group: None,
            soloed: true,
        };
        project
            .commit(ops::set_drum_lane(keys, solo), 0)
            .expect("a lane");
        let pitches = |project: &wavelyne_project::project::Project| {
            let mut heard: Vec<u8> = track_phrase(project, keys, 0)
                .expect("a phrase")
                .notes
                .iter()
                .map(|note| note.pitch)
                .collect();
            heard.sort_unstable();
            heard
        };
        assert_eq!(
            pitches(&project),
            [36, 38],
            "⛔ a solo in a drum view that is off silenced the kick"
        );
        project
            .commit(ops::set_drum_kit(keys, true), 0)
            .expect("a kit");
        assert_eq!(pitches(&project), [38], "the solo, while it is a kit");
    }

    #[test]
    fn a_phrase_sounds_through_a_row_and_through_a_saved_sound() {
        let notes = [(0, 480, 48), (960, 480, 55)];
        let (project, keys, _) = song(0, &notes, false);
        let phrase = track_phrase(&project, keys, 0).expect("a phrase");
        let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |top, s| top.max(s.abs()));

        // ⛔ A browser row: the library's own renderer.
        let row = hear_phrase("factory.acousticpiano", None, &phrase, 48_000.0)
            .expect("⛔ the row played nothing");
        assert!(row.iter().all(|s| s.is_finite()));
        assert!(
            (peak(&row) - wavelyne_dsp::audition::AUDITION_PEAK).abs() < 1e-3,
            "⛔ not levelled with every other audition"
        );
        // ⚠ The music and its tail, stereo.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let least = ((phrase.seconds + 0.5) * 48_000.0) as usize * 2;
        assert!(row.len() >= least, "⛔ the phrase was cut short");

        // ⛔ A saved sound: built with its settings, and it sounds.
        let settings = crate::panel::defaults_of("factory.acousticpiano");
        let sound = hear_phrase("factory.acousticpiano", Some(&settings), &phrase, 48_000.0)
            .expect("⛔ the saved sound played nothing");
        assert!(sound.iter().all(|s| s.is_finite()));
        assert!(peak(&sound) > 0.1);

        let alone = hear_alone("factory.acousticpiano", &settings, 48_000.0)
            .expect("⛔ a saved sound on its own played nothing");
        assert!(peak(&alone) > 0.1);
        assert!(
            hear_alone("compressor", &[], 48_000.0).is_none(),
            "an effect has no note to play"
        );
    }
}
