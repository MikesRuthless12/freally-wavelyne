//! ⛔⛔ **A WHOLE SONG, DROPPED ONTO THE ARRANGEMENT** — TASK-361C — **AND THE
//! SOUND KEPT ACROSS THE DRAG** — TASK-361D, its receiving half.
//!
//! ▶ Owner, 2026-10-28: Freally MIDI Master's Song Mode builds a whole song, and
//! that song is *dragged onto Wavelyne's arrangement* as tracks and sections.
//! Owner, 2026-10-29: *"Yes, each part's sound"* — each part lands on Wavelyne Modelled Synth
//! with MIDI Master's preset for it. ⚠ **The mix (volume, pan) does not come**,
//! so nothing here reads a CC 7 or a CC 10 as a fader: they land as the
//! controllers they are, on the part's pattern.
//!
//! # ⛔ Where the line falls between a clip and a song
//!
//! - **Type 0, or type 1 with one part** (one track that has notes) → a
//!   **clip**, exactly as before: `drop::plan`'s seconds path, onto the track
//!   under the pointer or onto a new one named after the file.
//! - **Type 1 with two parts or more** → a **song**, when it lands on empty
//!   ground: a track per part, one clip per track as long as the song, the
//!   file's tempo map and metres over the span it lands on, and a marker per
//!   section.
//! - ⚠ **A song dropped ON a MIDI track is a clip there**, every part merged,
//!   as before. Empty ground is the one place a drop may add tracks (TASK-049's
//!   rule), and a song aimed at a lane is a producer who wanted it in that lane.
//!
//! ⚠ The conductor track is not a part: it has no notes. That is the whole
//! test, so a type-1 file of one part and a conductor — which is what most
//! DAWs write for a single clip — stays a clip.
//!
//! # ⛔ What a song brings, and where it goes
//!
//! - **Ticks are the truth.** Every note, controller, tempo event and marker
//!   lands on the tick the file put it on — rescaled to the project's PPQ only
//!   when the file's division differs, rounded to the nearest tick then.
//! - **The tempo map: every tempo event a mark**, an instant change, as MIDI
//!   plays it. ⚠ A ramp is written in MIDI as a run of consecutive tempo
//!   events, and the run lands as written rather than being guessed back into
//!   one `Linear` mark: a staircase of four bars and a sampled sweep look the
//!   same in a file, and only the steps are what the file's own timing — and
//!   MIDI Master's render of it — actually is.
//! - **Over the span the song covers.** The project's marks before the drop
//!   tick are kept; the song's hold from there; and if the project changes its
//!   tempo or metre later on, the project's own map resumes where the song
//!   ends, so the music after it plays as it did.
//! - **Sections are markers** — the model has no other entity for them. Two on
//!   one tick are one marker, their names joined, because the arrangement
//!   draws one marker per tick (`addMarker` in `src/state/arrangement.ts`).
//!
//! # ⚠ Why this is planned here and committed by `drop::plan`
//!
//! ⛔ **One gesture, one undo press.** A song is tracks, patterns, clips, a
//! tempo map, a metre map and markers, and every one of them is an [`Edit`] in
//! the ONE operation `drop::plan_landed` returns. `Ctrl+Z` after a song drop
//! means *"not that song"*, not *"take away its last marker"*.

use std::collections::BTreeMap;

use wavelyne_explorer::smf;
use wavelyne_project::id::AuthorId;
use wavelyne_project::op::{Edit, MAX_NAME_LEN};
use wavelyne_project::ops;
use wavelyne_project::project::{
    Marker, TempoCurve, TempoMark, TimeSigMark, MAX_CC_POINTS, MAX_TEMPO, MIN_TEMPO,
};
use wavelyne_project::source::{CcLane, CcPoint, MidiSource};
use wavelyne_project::track::{Device, Track, TrackKind};
use wavelyne_project::Project;

/// ⛔⛔ **THE FACTORY LIBRARY'S TAG, AS THIS BUILD HAS IT.**
///
/// ⚠ A preset carried across a drag names the tag it was made with — the same
/// id at two tags may be two sounds. ⛔ Since the genre fold (2026-12-04/05,
/// TASK-1340.4 B) the workspace builds `freally-library` from its own copy,
/// `crates/midi-master/library`, taken from MIDI Master's repository at this
/// tag; `the_library_tag_is_the_workspace_s` holds the manifest to that. ⚠ A
/// change to the library's sounds that a carried preset would hear gives it a
/// tag of Wavelyne's own (TASK-1340.10, the drag).
pub const LIBRARY_TAG: &str = "shared-v35";

/// ⚠ **The colour a section's marker is drawn in** — the one the page gives
/// a marker it adds (`addMarker`, `src/state/arrangement.ts`), so a section and
/// a hand-placed marker look like the same kind of thing.
pub const SECTION_COLOR: u32 = 0x00FB_BF24;

/// ⛔ **The most tracks one drop may make** — a bound against a hostile file,
/// not a product limit, and `drop::plan_landed` refuses a drop past it by
/// name.
///
/// ⚠ Every part of a song is a track with an instrument BUILT for it (its
/// controls and latency are read off a real device), so a `.mid` claiming ten
/// thousand parts is ten thousand of those on one drop. ▶ The same number as
/// `MAX_DROPPED_FILES` in the seam: a song lands no more tracks than a drag of
/// loops could. Song Mode writes five. ⚠ Counted only where tracks are made —
/// the same file dropped on a lane is one clip there, and is not refused.
pub const MAX_TRACKS_PER_DROP: usize = 64;

/// ⛔ **The most section markers one drop may place** — a bound against a
/// hostile file, not a product limit, and `drop::plan_landed` refuses a drop
/// past it by name, as it refuses one past [`MAX_TRACKS_PER_DROP`].
///
/// ▶ A1-1, review of 2026-10-30: every `FF 06` became a project marker, and a
/// marker rides every seam state the page is sent — a file of a million was a
/// million of them, and the next drop's merge was markers times sections under
/// the session's lock. ⚠ A section every four bars for two hours at 120 BPM is
/// nine hundred; Song Mode writes a handful. ⚠ The model has no marker limit
/// of its own to reuse.
pub const MAX_SECTIONS_PER_DROP: usize = 1_024;

/// ⛔ **What a part sounds like when it lands.**
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    /// ⛔ **MIDI Master's preset, exactly** — any factory preset this build
    /// renders as MIDI Master does (TASK-361I).
    Preset {
        /// The stock device's id: `factory.<instrument>` for its signature,
        /// `factory.<instrument>@<genre>.<variation>.<articulation>.<tone>`
        /// for any other (`wavelyne_dsp::secretarium::id_of`).
        type_id: String,
    },
    /// ⚠ **The right instrument, its signature sound** — the preset was made
    /// with another library tag, where the same id may be another sound, or it
    /// names a genre, variation, articulation or tone this build's library
    /// does not have. Said in the drop's result.
    Signature {
        /// The stock device's id, `factory.<instrument>`.
        type_id: String,
    },
    /// ⚠ **The default sound** — the part carried no preset, or named one this
    /// build does not have. Said in the drop's result; never a failed drop.
    Default,
}

/// ⛔ **What a dropped `.mid` is**, once read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// One clip, as before. `sound` is the part's carried preset, when it
    /// carries one — taken by a track the drop makes, never forced onto a
    /// track the producer already chose a sound for.
    Clip {
        /// The carried sound, if any.
        sound: Option<Sound>,
    },
    /// A song: a track per part.
    Song(Box<Song>),
}

/// ⛔ **A song, as read, with each part's name and sound decided.**
///
/// ⚠ **The file's ticks, not the project's.** What a tick is worth is a
/// question about the project the song lands in, so the rescale happens in
/// [`land`], against that project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// The file, read as a song.
    pub midi: smf::Song,
    /// Its parts, in file order.
    pub parts: Vec<Part>,
}

/// One part of a song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Which of `midi.tracks` it is.
    pub track: usize,
    /// What its track is called.
    pub name: String,
    /// What it sounds like.
    pub sound: Sound,
}

/// ⛔ **Decides what a read `.mid` is** — see the module note for the line.
///
/// `stem` is the file's name without its extension, for a part whose track
/// carries no name of its own.
#[must_use]
pub fn shape(midi: smf::Song, stem: &str) -> Shape {
    // ⚠ The reader's own rule for what a part is: a track with notes.
    let parts: Vec<usize> = midi.parts().map(|(index, _)| index).collect();

    if midi.format == 0 || parts.len() <= 1 {
        let sound = parts
            .first()
            .and_then(|&index| midi.tracks.get(index))
            .and_then(carried)
            .map(|found| carrier::resolve(&found));
        return Shape::Clip { sound };
    }

    let parts = parts
        .iter()
        .enumerate()
        .filter_map(|(n, &index)| {
            let track = midi.tracks.get(index)?;
            Some(Part {
                track: index,
                name: part_name(track, stem, n + 1),
                // ⛔ **A song's every part gets an instrument** — the one it
                // carries, or the default — because a song from Song Mode is
                // meant to play the moment it lands.
                sound: carried(track).map_or(Sound::Default, |found| carrier::resolve(&found)),
            })
        })
        .collect();
    Shape::Song(Box::new(Song { midi, parts }))
}

/// ⛔ **How many section markers a song would place** — counted before
/// anything is built, from the file's own markers: one per tick that carries a
/// name, which is [`song_sections`]' rule.
///
/// ⚠ In the file's ticks, so a division finer than the project's — where two
/// of its ticks can land on one of the project's — can only count high, never
/// low. ⚠ No name is cleaned to count it: a marker counts when it holds
/// anything but control characters and spaces, which is exactly when
/// [`clean`] leaves it something.
#[must_use]
pub fn sections_in(song: &Song) -> usize {
    let mut count = 0;
    let mut last = None;
    for marker in &song.midi.markers {
        let named = marker
            .text
            .chars()
            .any(|c| !c.is_control() && !c.is_whitespace());
        if named && last != Some(marker.tick) {
            count += 1;
            last = Some(marker.tick);
        }
    }
    count
}

/// ⛔⛔ **THE FIRST BAR LINE AT OR AFTER `tick`, AS THE RULER DRAWS THEM** —
/// where a whole song lands (A1-4, review of 2026-10-30).
///
/// ▶ The page starts a metre mark that falls mid-bar from the NEXT bar line
/// (`barsBetween`, `src/lib/bars.ts`: the bar in progress finishes first), and
/// a song brings its own opening metre mark. Landed where the drop tick was
/// snapped — beat three of a bar — the song's mark fell mid-bar, the ruler
/// started its bars half a bar later, and every section sat off them.
///
/// ⛔ **The next bar line, never the one before**: the page's own rule for a
/// mark mid-bar, and a song never lands earlier than where it was let go,
/// over whatever is already before it. ⚠ The walk is the page's, mark by
/// mark: within a metre's span its bars from where it started, and a mark
/// that falls mid-bar taking over at the next of them.
#[must_use]
pub fn bar_line_at_or_after(tick: u64, ppq: u32, metres: &[TimeSigMark]) -> u64 {
    const FOUR_FOUR: TimeSigMark = TimeSigMark {
        tick: 0,
        numerator: 4,
        denominator: 4,
    };
    let mut line = 0_u64;
    let mut at = 0_usize;
    loop {
        let signature = metres.get(at).copied().unwrap_or(FOUR_FOUR);
        let per_bar = wavelyne_project::timeline::ticks_per_bar(signature, ppq);
        let bars_to = |to: u64, line: u64| {
            line.saturating_add(
                to.saturating_sub(line)
                    .div_ceil(per_bar)
                    .saturating_mul(per_bar),
            )
        };
        match metres.get(at + 1) {
            // ⚠ The next metre starts at this one's first bar line at or after
            // its mark — the bar in progress finishes.
            Some(next) if next.tick < tick => {
                line = bars_to(next.tick, line);
                at += 1;
            }
            _ => return bars_to(tick, line),
        }
    }
}

/// ⚠ **The carrier a track opens with** — the first readable one at tick 0,
/// where the proposal puts it. One later in the track would be a sound
/// changing mid-part, which a track with one instrument cannot play.
fn carried(track: &smf::SongTrack) -> Option<carrier::Carried> {
    track
        .sequencer_specific
        .iter()
        .filter(|event| event.tick == 0)
        .find_map(|event| carrier::decode(&event.payload))
}

/// ⛔ **What a part's track is called**: its own Track Name, or the file's
/// name and its place in the song.
///
/// ⚠ **A name from a file is untrusted text that becomes a project string**,
/// so control characters go and it is cut to [`MAX_NAME_LEN`] bytes — at a
/// character boundary, because the cap is in bytes and a name in any script
/// must not be split inside a character.
fn part_name(track: &smf::SongTrack, stem: &str, place: usize) -> String {
    let own = track.name.as_deref().map(clean).unwrap_or_default();
    let name = if own.is_empty() {
        format!("{} {place}", clean(stem))
    } else {
        own
    };
    capped(name)
}

/// Text with its control characters gone and its edges trimmed — a name from
/// a file or the page, before it becomes a project string.
pub(crate) fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

/// `text`, cut to [`MAX_NAME_LEN`] bytes at a character boundary.
fn capped(mut text: String) -> String {
    if text.len() > MAX_NAME_LEN {
        let mut end = MAX_NAME_LEN;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

/// ⛔ **The project's grid as a drop builds it** — its tempo map, its metres
/// and its markers, with every song in the drop spliced in.
///
/// ⚠ **One running copy for the whole drop**, so a loop dropped after a song
/// in the same gesture is measured against the tempo the song brought, and
/// so the drop writes each map once, as one edit, whatever it held.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// The tempo map.
    pub tempo: Vec<TempoMark>,
    /// The time-signature map.
    pub metres: Vec<TimeSigMark>,
    /// Every marker.
    pub markers: Vec<Marker>,
}

impl Grid {
    /// The grid a project has now.
    #[must_use]
    pub fn of(project: &Project) -> Self {
        Self {
            tempo: project.tempo_map().to_vec(),
            metres: project.time_sig_map().to_vec(),
            markers: project.markers().to_vec(),
        }
    }

    /// ⛔ **The edits that write the grid back — only what changed.**
    ///
    /// ⚠ **In two halves**: the maps FIRST, before anything they time, and the
    /// markers LAST.
    ///
    /// ⛔⛔ **The order does not make the commit measure against the new map**
    /// — A1-3, review of 2026-10-30. `Project::apply` works the two-hour
    /// ceiling out once per operation, from the map the project held BEFORE
    /// it, so a song at 5 BPM fitted the 120 BPM ceiling it replaced and every
    /// marker edit after it was refused. ▶ `drop::plan_landed` measures the
    /// drop against the map it brings, and refuses it by name.
    #[must_use]
    pub fn edits(&self, project: &Project) -> (Vec<Edit>, Vec<Edit>) {
        let mut maps = Vec::new();
        if self.tempo.as_slice() != project.tempo_map() {
            maps.extend(ops::set_tempo_map(self.tempo.clone()).1);
        }
        if self.metres.as_slice() != project.time_sig_map() {
            maps.extend(ops::set_time_sig_map(self.metres.clone()).1);
        }
        let mut markers = Vec::new();
        if self.markers.as_slice() != project.markers() {
            markers.extend(ops::set_markers(self.markers.clone()).1);
        }
        (maps, markers)
    }
}

/// ⛔ **The device a sound lands on, and what it turned out to be** — a
/// factory instrument, found through the browser's own door.
///
/// ⚠ **`plugins::device_from` over the roster the browser lists**
/// (`plugins::stock_descriptor`), never a `Device` assembled here: a factory
/// instrument is added with the values its device really holds and with its
/// latency known (IA5, CRAPP5), and a second way to build one is a second set
/// of defaults. ⚠ A preset whose device cannot be found falls back to the
/// default and says so — the drop still lands.
#[must_use]
pub fn device_for(sound: &Sound) -> (Option<Device>, Sound) {
    if let Sound::Preset { type_id } | Sound::Signature { type_id } = sound {
        if let Some(device) = factory_device(type_id) {
            return (Some(device), sound.clone());
        }
    }
    // ⛔ **The default is the one `.mid` default the product has** —
    // `preview::MIDI_DEFAULT_INSTRUMENT`, a factory instrument on Wavelyne Modelled Synth,
    // named in exactly one place so the browser's preview of a file and the
    // part it lands as cannot disagree about what "default" sounds like.
    (
        factory_device(crate::preview::MIDI_DEFAULT_INSTRUMENT),
        Sound::Default,
    )
}

/// A stock device by its id, built through `plugins::device_from`.
///
/// ⛔⛔ **A variant through its instrument's entry** — TASK-361I. The browser
/// lists each instrument once, at its signature, so `factory.cello@3.5.0.0` is
/// not in the roster: its device is the Cello's entry with the variant's id on
/// it, still through `device_from`, so its controls are what the variant's own
/// device holds — the Engine selector on the engine its patch plays, which a
/// Pizzicato moves — and its latency is known.
///
/// ⚠ `pub(crate)` for the browser's factory chains (`crate::chains`,
/// TASK-374A), whose every device — the amp and the effects too — is made
/// this way. ⛔ The body is `plugins::stock_device`, the one road the
/// browser's add takes too (R4-6, M3's closeout).
pub(crate) fn factory_device(type_id: &str) -> Option<Device> {
    crate::plugins::stock_device(type_id)
}

/// ⛔ **What one song put into the drop's operation.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Landed {
    /// The tracks, patterns and clips — ⚠ not the grid, which
    /// [`Grid::edits`] writes once for the whole drop.
    pub edits: Vec<Edit>,
    /// How long the song is, in the project's ticks.
    pub length_ticks: u64,
    /// How many tracks it made.
    pub tracks: u32,
    /// How many section markers it placed.
    pub sections: u32,
    /// Each part's name, with what it ended up sounding like.
    pub sounds: Vec<(String, Sound)>,
}

/// ⛔⛔ **ONE SONG, LANDED AT `at` ON EMPTY GROUND.**
///
/// ⚠ Splices the song's tempo, metres and sections into `grid`, and answers
/// the edits for everything else.
pub fn land(project: &Project, grid: &mut Grid, song: &Song, at: u64) -> Landed {
    let division = u32::from(song.midi.ticks_per_quarter);
    let ppq = project.ppq();
    let scale = |tick: u64| rescale(tick, division, ppq);

    // ── The parts: a pattern each, every note on its tick ──────────────────
    let mut patterns: Vec<(&Part, MidiSource)> = Vec::with_capacity(song.parts.len());
    let mut length = scale(song.midi.end_tick).max(1);
    for part in &song.parts {
        let Some(track) = song.midi.tracks.get(part.track) else {
            continue;
        };
        let mut source = MidiSource::empty(part.name.clone(), 1);
        for note in &track.notes {
            let ends = write_note(
                &mut source,
                project.author(),
                scale(note.start_tick),
                // ⚠ The END, rescaled — see `write_note`.
                scale(note.start_tick.saturating_add(note.length_ticks)),
                note.key,
                note.velocity,
            );
            length = length.max(ends);
        }
        source.cc_lanes = lanes(&track.controllers, &scale);
        patterns.push((part, source));
    }

    // ── The grid: the song's tempo, metres and sections over its span ──────
    let to = at.saturating_add(length);
    grid.tempo = splice_tempo(&grid.tempo, &song_tempo(&song.midi, at, &scale), at, to);
    // ⚠ A song that brings no metre of its own leaves the project's alone.
    let metres = song_metres(&song.midi, at, &scale, &grid.metres);
    if !metres.is_empty() {
        grid.metres = splice_metres(&grid.metres, &metres, at, to);
    }
    let sections = song_sections(&song.midi, at, &scale);
    grid.markers
        .retain(|marker| !sections.iter().any(|section| section.tick == marker.tick));
    grid.markers.extend(sections.iter().cloned());
    grid.markers.sort_by_key(|marker| marker.tick);

    // ── The tracks, each on its sound, each with one clip the song's length ─
    let mut landed = Landed {
        length_ticks: length,
        sections: u32::try_from(sections.len()).unwrap_or(u32::MAX),
        ..Landed::default()
    };
    for (part, mut source) in patterns {
        // ⚠ Every pattern as long as the song, so the parts read as one block
        // on the arrangement and none loops early.
        source.length_ticks = length;
        let (device, became) = device_for(&part.sound);
        landed.edits.extend(part_track(
            &part.name, device, source, at, length, &part.name,
        ));
        landed.tracks = landed.tracks.saturating_add(1);
        landed.sounds.push((part.name.clone(), became));
    }
    landed
}

/// ⛔ **A tick of a file's grid, on the project's** — `from` ticks a quarter
/// to `to`. The one rescale a song drop and Handscore's intake both land by.
///
/// ⚠ Exact whenever one divides the other — 480 and 960 do, and so does every
/// division a DAW writes at 960 — and rounded to the nearest tick otherwise.
/// In 128 bits, so no tick a file can hold overflows.
pub(crate) fn rescale(tick: u64, from: u32, to: u32) -> u64 {
    if from == 0 || from == to {
        return tick;
    }
    let scaled = (u128::from(tick) * u128::from(to) + u128::from(from) / 2) / u128::from(from);
    u64::try_from(scaled).unwrap_or(u64::MAX)
}

/// ⛔ **One note read from a file, written into `source`** — `start` and `end`
/// already on the project's grid. Answers the tick it ends on.
///
/// ⚠ **The END is rescaled by the caller, not the length**, so two notes that
/// touch in the file still touch on the project's grid. ⛔ **An imported note
/// plays every time, at the velocity it was played at** — `ops::note`'s
/// defaults, as `drop::pattern_from` says — and is never shorter than a tick.
pub(crate) fn write_note(
    source: &mut MidiSource,
    author: AuthorId,
    start: u64,
    end: u64,
    pitch: u8,
    velocity: u8,
) -> u64 {
    let note = ops::note(
        author,
        start,
        end.saturating_sub(start).max(1),
        pitch.min(127),
        velocity.clamp(1, 127),
    );
    let ends = note.start_tick.saturating_add(note.length_ticks);
    source.notes.insert(note.id, note);
    ends
}

/// ⛔ **A part landed as a MIDI track of its own**: the track on `device`, its
/// pattern, and one clip of it from `at`, `length` long — the edits a song drop
/// and Handscore's intake both make for each part.
///
/// ⚠ **The pattern before the clip that names it** — see `drop::plan`: edits
/// apply in order, and a clip naming a pattern not there yet is refused.
pub(crate) fn part_track(
    name: &str,
    device: Option<Device>,
    source: MidiSource,
    at: u64,
    length: u64,
    clip_name: &str,
) -> Vec<Edit> {
    let mut track = Track::new(TrackKind::Midi, name);
    track.chain.devices.extend(device);
    let (track_id, source_id) = (track.id, source.id);
    let mut edits = ops::add_track(track).1;
    edits.push(ops::edit(
        wavelyne_project::op::Target::MidiSource { id: source_id },
        wavelyne_project::op::Value::MidiSource(Box::new(source)),
    ));
    edits.extend(ops::place_pattern(track_id, source_id, at, length, clip_name).1);
    edits
}

/// ⛔ **A tempo from the file, as the project holds one** — the reader's own
/// conversion (`TempoChange::bpm`), then:
///
/// ⚠ **Rounded to a thousandth of a BPM**, which is the file's own resolution
/// — a microsecond a quarter is 0.0005 BPM at 174 — and is what makes MIDI
/// Master's 174 land as 174 rather than as the 173.99997 its rounded
/// microseconds spell. ⚠ Then held inside the project's range; a tempo outside
/// it would refuse the whole drop at `Project::apply`.
fn bpm_of(change: smf::TempoChange) -> f64 {
    ((change.bpm() * 1_000.0).round() / 1_000.0).clamp(MIN_TEMPO, MAX_TEMPO)
}

/// ⛔ **The song's tempo marks, from `at`** — one at `at` with the tempo the
/// file opens on (120, the format's own default, when it states none), then
/// one per tempo event that changes it.
fn song_tempo(midi: &smf::Song, at: u64, scale: &impl Fn(u64) -> u64) -> Vec<TempoMark> {
    // ⚠ Of several events on tick 0 the LAST is the one in force.
    let opening = midi
        .tempo
        .iter()
        .take_while(|change| change.tick == 0)
        .last()
        .copied()
        .unwrap_or(smf::TempoChange {
            tick: 0,
            micros_per_quarter: smf::DEFAULT_MICROS_PER_QUARTER,
        });
    let mut marks = vec![TempoMark {
        tick: at,
        bpm: bpm_of(opening),
        curve: TempoCurve::Instant,
    }];
    for change in midi.tempo.iter().filter(|change| change.tick > 0) {
        let bpm = bpm_of(*change);
        // ⚠ An event that changes nothing is not a mark.
        if marks.last().is_some_and(|last| last.bpm == bpm) {
            continue;
        }
        marks.push(TempoMark {
            tick: at.saturating_add(scale(change.tick)),
            bpm,
            curve: TempoCurve::Instant,
        });
    }
    one_per_tick(marks, |mark| mark.tick)
}

/// ⛔⛔ **THE PROJECT'S TEMPO MAP WITH A SONG'S SPLICED OVER `[from, to)`.**
///
/// - Before `from`, the project's own marks, untouched — and ⚠ when a `Linear`
///   ramp of the project's runs across `from`, a mark one tick before it keeps
///   the ramp's shape there, so the music before the song plays as it did.
/// - From `from`, the song's.
/// - ⚠ **From `to`, the project's again — only if it changes tempo later.** A
///   project with nothing after the song keeps the song's tempo, which is what
///   a producer who drops a song into an empty session means; one that slows
///   at bar 65 still slows there.
fn splice_tempo(map: &[TempoMark], song: &[TempoMark], from: u64, to: u64) -> Vec<TempoMark> {
    let mut out: Vec<TempoMark> = map
        .iter()
        .copied()
        .filter(|mark| mark.tick < from)
        .collect();
    let next = map.iter().find(|mark| mark.tick >= from);
    if let (Some(previous), Some(next)) = (out.last().copied(), next) {
        if next.curve == TempoCurve::Linear && from > previous.tick.saturating_add(1) {
            out.push(TempoMark {
                tick: from - 1,
                bpm: wavelyne_project::timeline::tempo_at(from - 1, map),
                curve: TempoCurve::Linear,
            });
        }
    }
    out.extend(song.iter().copied().filter(|mark| mark.tick < to));
    if map.iter().any(|mark| mark.tick >= to) {
        // ⚠ The tempo the project had at `to`, as an instant mark: a ramp of
        // the project's that crossed `to` then carries on from the value it
        // had reached, because a linear ramp is linear in ticks.
        out.push(TempoMark {
            tick: to,
            bpm: wavelyne_project::timeline::tempo_at(to, map),
            curve: TempoCurve::Instant,
        });
        out.extend(map.iter().copied().filter(|mark| mark.tick > to));
    }
    one_per_tick(out, |mark| mark.tick)
}

/// The song's time signatures from `at`: the one it opens on (4/4 when it
/// states none), then each change — the marks a song landing at `at` over
/// `held` (the metre map as the drop is building it) has to write.
///
/// ⛔⛔ **No opening mark that only repeats the metre already in force at
/// `at`** — A1-4's follow-up, review of 2026-10-30. ▶ It was written whatever
/// it said, so every multi-part file wrote a mark where it was let go: a 4/4
/// loop dropped on beat three of a 4/4 project put a 4/4 mark mid-bar, which
/// is no change of metre at all. ⚠ Kept when nothing is held before `at` — a
/// map with no mark before its first is read in that first mark's metre, so
/// the opening one is what says the song's.
fn song_metres(
    midi: &smf::Song,
    at: u64,
    scale: &impl Fn(u64) -> u64,
    held: &[TimeSigMark],
) -> Vec<TimeSigMark> {
    let opening = midi
        .metres
        .iter()
        .take_while(|metre| metre.tick == 0)
        .last()
        .map_or((4, 4), |metre| (metre.numerator, metre.denominator));
    let mut marks = vec![TimeSigMark {
        tick: at,
        numerator: opening.0,
        denominator: opening.1,
    }];
    for metre in midi.metres.iter().filter(|metre| metre.tick > 0) {
        if marks.last().is_some_and(|last| {
            (last.numerator, last.denominator) == (metre.numerator, metre.denominator)
        }) {
            continue;
        }
        marks.push(TimeSigMark {
            tick: at.saturating_add(scale(metre.tick)),
            numerator: metre.numerator,
            denominator: metre.denominator,
        });
    }
    let mut marks = one_per_tick(marks, |mark| mark.tick);
    let before: Vec<TimeSigMark> = held.iter().copied().filter(|mark| mark.tick < at).collect();
    let in_force = wavelyne_project::timeline::signature_at(at, &before);
    let repeats = !before.is_empty()
        && marks.first().is_some_and(|first| {
            first.tick == at
                && (first.numerator, first.denominator)
                    == (in_force.numerator, in_force.denominator)
        });
    if repeats {
        marks.remove(0);
    }
    marks
}

/// ⛔⛔ **WHERE A SONG DROPPED AT `at` LANDS** — A1-4 and its follow-up
/// (owner's decision via the coordinator, 2026-10-30).
///
/// - **A song with sections** — Song Mode's — lands on the first bar line at
///   or after `at` ([`bar_line_at_or_after`]), so its sections sit on the
///   ruler's bars.
/// - **A multi-part file with no sections** — a two-part loop — lands where it
///   was let go, as its ghost was drawn.
/// - ⛔ **But a song that brings a metre of its own moves to the bar line
///   whether it has sections or not**: a metre change has to start on one.
///   The page starts a mark that falls mid-bar from the next bar line, so a
///   3/4 song landed on beat three of a 4/4 bar would play its first bar
///   against a ruler still in 4/4. ⚠ "Its own" is [`song_metres`]' answer:
///   any mark it would write — an opening one that differs from the metre in
///   force, or any change after it.
#[must_use]
pub fn lands_at(project: &Project, grid: &Grid, song: &Song, at: u64) -> u64 {
    let ppq = project.ppq();
    let division = u32::from(song.midi.ticks_per_quarter);
    let scale = |tick: u64| rescale(tick, division, ppq);
    let brings_a_metre = !song_metres(&song.midi, at, &scale, &grid.metres).is_empty();
    if sections_in(song) > 0 || brings_a_metre {
        bar_line_at_or_after(at, ppq, &grid.metres)
    } else {
        at
    }
}

/// The project's metres with a song's over `[from, to)` — [`splice_tempo`]'s
/// rule, with no ramps to keep.
fn splice_metres(
    map: &[TimeSigMark],
    song: &[TimeSigMark],
    from: u64,
    to: u64,
) -> Vec<TimeSigMark> {
    let mut out: Vec<TimeSigMark> = map
        .iter()
        .copied()
        .filter(|mark| mark.tick < from)
        .collect();
    out.extend(song.iter().copied().filter(|mark| mark.tick < to));
    if map.iter().any(|mark| mark.tick >= to) {
        let resumed = wavelyne_project::timeline::signature_at(to, map);
        out.push(TimeSigMark {
            tick: to,
            ..resumed
        });
        out.extend(map.iter().copied().filter(|mark| mark.tick > to));
    }
    one_per_tick(out, |mark| mark.tick)
}

/// ⛔ **The song's sections, as markers from `at`.** Two on one tick are one
/// marker with both names, joined — the arrangement draws one per tick — and
/// a marker with no text is not a section anybody named.
fn song_sections(midi: &smf::Song, at: u64, scale: &impl Fn(u64) -> u64) -> Vec<Marker> {
    let mut by_tick: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for marker in &midi.markers {
        let text = clean(&marker.text);
        if text.is_empty() {
            continue;
        }
        by_tick
            .entry(at.saturating_add(scale(marker.tick)))
            .or_default()
            .push(text);
    }
    by_tick
        .into_iter()
        .map(|(tick, names)| Marker {
            tick,
            name: capped(names.join(" · ")),
            color: SECTION_COLOR,
            action: wavelyne_project::project::MarkerAction::None,
        })
        .collect()
}

/// ⛔ **A part's controllers, a lane per controller number.**
///
/// ⚠ The lane has no channel — `CcLane` is per pattern — so a controller sent
/// on two channels is one lane. ⚠ A value repeating the one before it changes
/// nothing and is not a point: a long song's mod wheel held still is not
/// sixteen thousand of them, which is the most a lane may carry.
fn lanes(controllers: &[smf::Controller], scale: &impl Fn(u64) -> u64) -> Vec<CcLane> {
    let mut by_number: BTreeMap<u8, Vec<CcPoint>> = BTreeMap::new();
    for controller in controllers {
        let points = by_number.entry(controller.controller.min(127)).or_default();
        if points
            .last()
            .is_some_and(|last| last.value == controller.value)
        {
            continue;
        }
        points.push(CcPoint {
            tick: scale(controller.tick),
            value: controller.value.min(127),
        });
    }
    by_number
        .into_iter()
        .map(|(controller, mut points)| {
            // ⚠ Stable, and in file order already; the model refuses a lane
            // out of tick order, so it is said rather than assumed.
            points.sort_by_key(|point| point.tick);
            CcLane {
                controller,
                points: thinned(points),
            }
        })
        .collect()
}

/// ⛔⛔ **A LANE PAST WHAT A LANE HOLDS, THINNED TO IT WITH ITS SHAPE KEPT** —
/// A1-5, review of 2026-10-30.
///
/// ▶ A lane over [`MAX_CC_POINTS`] was refused by `Project::apply`, and a drop
/// is one operation, so one busy mod wheel refused every part of the song with
/// it. ⚠ Thinned rather than refused: a controller is a curve, and a curve
/// drawn with sixteen thousand points is the same curve to the ear.
///
/// ⛔ **Its first and last points kept, and each stretch's lowest and highest**
/// — the points spread over buckets of equal count, each giving up its
/// extremes in tick order, so a swell still reaches its top and a dip its
/// floor. ⚠ The input is in tick order and so is what comes back.
fn thinned(points: Vec<CcPoint>) -> Vec<CcPoint> {
    let count = points.len();
    if count <= MAX_CC_POINTS {
        return points;
    }
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return points;
    };
    let inner = &points[1..count - 1];
    let buckets = (MAX_CC_POINTS - 2) / 2;
    let mut out = Vec::with_capacity(MAX_CC_POINTS);
    out.push(first);
    for bucket in 0..buckets {
        let from = bucket * inner.len() / buckets;
        let to = (bucket + 1) * inner.len() / buckets;
        let Some(stretch) = inner.get(from..to) else {
            continue;
        };
        let low = stretch
            .iter()
            .enumerate()
            .min_by_key(|(_, point)| point.value);
        let high = stretch
            .iter()
            .enumerate()
            .max_by_key(|(_, point)| point.value);
        if let (Some((low, _)), Some((high, _))) = (low, high) {
            out.push(stretch[low.min(high)]);
            if low != high {
                out.push(stretch[low.max(high)]);
            }
        }
    }
    out.push(last);
    out
}

/// ⚠ **Sorted by tick, one mark per tick, the LATER of two kept** — the rule
/// `ops::set_tempo_map` keeps, applied here too because the drop reads the
/// map it is building before it is written.
fn one_per_tick<T>(mut marks: Vec<T>, tick: impl Fn(&T) -> u64) -> Vec<T> {
    marks.sort_by_key(|mark| tick(mark));
    let mut out: Vec<T> = Vec::with_capacity(marks.len());
    for mark in marks {
        if out.last().is_some_and(|last| tick(last) == tick(&mark)) {
            out.pop();
        }
        out.push(mark);
    }
    out
}

pub mod carrier {
    //! ⛔⛔ **THE PRESET CARRIER — MIDI MASTER'S, AS ITS SESSION ANSWERED IT** —
    //! TASK-361D → TASK-387A → TASK-398A, ask 2 of TASK-361E, answered by
    //! MIDI Master's session on 2026-11-02 (its TASK-248, the owner's choice).
    //!
    //! Each part's track of MIDI Master's whole-song drag carries a
    //! Sequencer-Specific meta event (`FF 7F`) at tick 0 naming its factory
    //! preset. ⛔ **Everything about it is in this module and nowhere else.**
    //!
    //! # The payload, version 1
    //!
    //! ```text
    //! 7D 'F' 'M' 'M' 'P'   the tag — 0x7D is the MMA's non-commercial id; MIDI
    //!                      Master's conductor carries its session blob under
    //!                      `7D 'F' 'M' 'M'` and a version byte, so the FIFTH
    //!                      byte tells the two apart: 'P' is a preset
    //! 01                   the version; a reader refuses one it does not know
    //! {"preset":"<address>","library":"shared-vNN"}
    //!                      UTF-8 JSON. `<address>` is
    //!                      `freally_library::library::format_id`; `library` is
    //!                      the shared tag the plugin was built from. ⛔ Keys a
    //!                      reader does not know — the `"recipe"` a rebuilt kit
    //!                      or patch adds (MIDI Master's Phase 6.7) — are read
    //!                      past, as MIDI Master asked
    //! ```
    //!
    //! ▶ Wavelyne had proposed `7D 'F' 'P' 'R'` and a space-separated text
    //! (2026-10-29). Nothing ever wrote it, and it is now refused.
    //!
    //! # The preset's id
    //!
    //! ⚠ **MIDI Master's own stable form**, `freally_library::library::format_id`:
    //! `instrument.genre.variation.articulation.tone`, five indices into the
    //! taxonomy's own lists, which MIDI Master keeps append-only because a
    //! saved session stores them. ⚠ Wavelyne's own `factory.<instrument>` is
    //! still read (a hand-made file may name it).
    //!
    //! ⛔⛔ **What Wavelyne builds exactly: every preset the library has at
    //! this tag** — TASK-361I (owner, 2026-10-29: *"Yes, every variant, in
    //! M2"*). The id is read by MIDI Master's own `parse_id` and held to be
    //! exactly what its `format_id` writes (`secretarium::find_by_format_id`),
    //! and the part lands on `factory.<instrument>` for the signature or
    //! `factory.<instrument>@<genre>.<variation>.<articulation>.<tone>` for any
    //! other — a device that builds `PresetId::build()` of it.
    //!
    //! ⚠ **The instrument's signature sound, named in the drop's result**, is
    //! what is left: a preset from another library tag, where the same id may
    //! be another sound, or a field this build's library does not have. ⚠ The
    //! instrument index is read against `secretarium::catalogue()`, which is
    //! `Instrument::ALL` in its own order (`the_roster_is_the_import…` holds
    //! the two together name by name).
    //!
    //! ⚠ **Why `FF 7F` and not a sidecar.** It rides inside the one file a drag
    //! delivers, so it cannot be separated from the notes by a copy into
    //! another folder; and the format requires every other reader to skip it,
    //! so the file stays an ordinary `.mid` in every other DAW.

    use serde::Deserialize;

    use super::Sound;

    /// The five bytes every preset carrier starts with: `7D 'F' 'M' 'M' 'P'`.
    pub const TAG: [u8; 5] = [0x7D, b'F', b'M', b'M', b'P'];

    /// The carrier's version.
    pub const VERSION: u8 = 1;

    /// ⛔ **The longest carrier text read**, in bytes — a bound against a
    /// hostile file, not a product limit. MIDI Master's session (2026-11-02):
    /// a kit's recipe or a matched patch stays well under 16 KiB, and its
    /// writer is held under this by a test of its own.
    pub const MAX_TEXT: usize = 64 * 1024;

    /// What one carrier says.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Carried {
        /// The library tag the preset was made with.
        pub library: String,
        /// The preset's id.
        pub preset: String,
    }

    /// The JSON's two keys this build reads; ⛔ any other key is read past.
    #[derive(Deserialize)]
    struct Payload {
        preset: String,
        library: String,
    }

    /// **The payload MIDI Master's writer puts in the `FF 7F` event** — the
    /// reference the drop's own tests write. ⚠ `serde_json` escapes what JSON
    /// needs, so any id round-trips.
    #[must_use]
    pub fn encode(library: &str, preset: &str) -> Vec<u8> {
        let mut out = TAG.to_vec();
        out.push(VERSION);
        let json = serde_json::json!({ "preset": preset, "library": library });
        out.extend_from_slice(json.to_string().as_bytes());
        out
    }

    /// **Reads one `FF 7F` payload**, or `None` when it is not a preset
    /// carrier this build understands.
    ///
    /// ⛔ **Strict, because a wrong sound is worse than the default one.** The
    /// tag, the version, nothing over [`MAX_TEXT`], a JSON object with
    /// `preset` and `library` both non-empty strings: anything else is
    /// somebody else's data (the conductor's session blob among them), or a
    /// later version of this one, and is skipped as the format requires.
    #[must_use]
    pub fn decode(payload: &[u8]) -> Option<Carried> {
        let rest = payload.strip_prefix(TAG.as_slice())?;
        let (&version, text) = rest.split_first()?;
        if version != VERSION || text.len() > MAX_TEXT {
            return None;
        }
        // ⛔ An object, never an array: serde reads a struct from a sequence in
        // field order too, so `["12.0.0.0.0","shared-v25"]` would pass for one.
        let value: serde_json::Value = serde_json::from_slice(text).ok()?;
        if !value.is_object() {
            return None;
        }
        let Payload { preset, library } = serde_json::from_value(value).ok()?;
        if library.is_empty() || preset.is_empty() {
            return None;
        }
        Some(Carried { library, preset })
    }

    /// **What a carried preset lands on in this build.**
    ///
    /// - Any preset of an instrument the factory has — its signature or any
    ///   genre, variation, articulation and tone — from this build's library
    ///   tag → [`Sound::Preset`], on that exact preset (TASK-361I).
    /// - The same from another library tag, or naming a field this build's
    ///   library does not have → [`Sound::Signature`] — the right instrument,
    ///   said not to be the exact sound.
    /// - An instrument the factory does not have, or an id that is not one →
    ///   [`Sound::Default`].
    #[must_use]
    pub fn resolve(carried: &Carried) -> Sound {
        use wavelyne_dsp::secretarium;

        let this_library = carried.library == super::LIBRARY_TAG;
        let (row, exact) = if carried.preset.starts_with("factory.") {
            // ⚠ Wavelyne's own id, signature or variant, names its preset
            // exactly; one whose fields this build refuses is still the
            // instrument the part before the mark names.
            match secretarium::find(&carried.preset) {
                Some(row) => (row, true),
                None => {
                    let instrument = carried
                        .preset
                        .split_once(secretarium::VARIANT_MARK)
                        .and_then(|(instrument, _)| secretarium::find(instrument));
                    let Some(row) = instrument else {
                        return Sound::Default;
                    };
                    (row, false)
                }
            }
        } else {
            let Some([instrument, ..]) = fields(&carried.preset) else {
                return Sound::Default;
            };
            let Some(row) = secretarium::catalogue().get(instrument) else {
                return Sound::Default;
            };
            // ⛔ MIDI Master's own parser, range-checking every field — and
            // only MIDI Master's own spelling (`find_by_format_id`).
            secretarium::find_by_format_id(&carried.preset)
                .map_or((row, false), |exact| (exact, true))
        };
        if this_library && exact {
            return Sound::Preset {
                type_id: row.id.clone(),
            };
        }
        // ⚠ The instrument's own entry, never a variant's, under this name.
        let signature = row.signature().unwrap_or(row);
        Sound::Signature {
            type_id: signature.id.clone(),
        }
    }

    /// `format_id`'s five fields, or `None` for anything that is not exactly
    /// five decimal numbers — ⚠ a sixth is a newer id this build does not
    /// understand, which is MIDI Master's own `parse_id` rule.
    fn fields(text: &str) -> Option<[usize; 5]> {
        let mut out = [0_usize; 5];
        let mut parts = text.split('.');
        for slot in &mut out {
            let part = parts.next()?;
            if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            *slot = part.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_tag_is_the_workspace_s() {
        // ⛔⛔ **The library is the workspace's own copy since the fold**
        // (2026-12-04/05), taken at `LIBRARY_TAG`: built from anywhere else, a
        // carried preset's tag would name a library this build does not have.
        let manifest = include_str!("../../../Cargo.toml");
        let line = manifest
            .lines()
            .find(|line| line.starts_with("freally-library = "))
            .expect("the workspace builds freally-library");
        assert!(
            line.contains("path = \"crates/midi-master/library\""),
            "⛔ the workspace builds freally-library from {line:?}, not its own copy taken at {LIBRARY_TAG}"
        );
        assert_eq!(
            LIBRARY_TAG, "shared-v35",
            "the tag the folded copy was taken at"
        );
    }

    #[test]
    fn a_carrier_round_trips() {
        let payload = carrier::encode("shared-v25", "12.0.0.0.0");
        assert_eq!(
            carrier::decode(&payload),
            Some(carrier::Carried {
                library: "shared-v25".to_owned(),
                preset: "12.0.0.0.0".to_owned(),
            })
        );
    }

    /// ⛔⛔ **MIDI Master's own carrier, written byte by byte from its answer**
    /// (its session, 2026-11-02, its TASK-248) — never through [`carrier::encode`],
    /// so this reader is held to what MIDI Master writes, not to itself:
    /// `FF 7F` data `7D 'F' 'M' 'M' 'P'`, version `01`, then UTF-8 JSON.
    fn as_midi_master_writes(json: &str) -> Vec<u8> {
        let mut out = vec![0x7D, b'F', b'M', b'M', b'P', 0x01];
        out.extend_from_slice(json.as_bytes());
        out
    }

    #[test]
    fn reads_the_carrier_midi_master_writes() {
        let payload = as_midi_master_writes(r#"{"preset":"12.0.0.0.0","library":"shared-v25"}"#);
        assert_eq!(
            carrier::decode(&payload),
            Some(carrier::Carried {
                library: "shared-v25".to_owned(),
                preset: "12.0.0.0.0".to_owned(),
            })
        );
        // ⛔ Keys in any order, and keys this build does not know — the
        // `"recipe"` a rebuilt kit or patch will add (its Phase 6.7) — read
        // past, as MIDI Master asked.
        let later = as_midi_master_writes(
            r#"{"library":"shared-v26","recipe":{"layers":[1,2,3],"name":"x"},"preset":"3.1.0.2.0"}"#,
        );
        assert_eq!(
            carrier::decode(&later),
            Some(carrier::Carried {
                library: "shared-v26".to_owned(),
                preset: "3.1.0.2.0".to_owned(),
            })
        );
    }

    #[test]
    fn refuses_what_is_not_a_preset_carrier() {
        // ⛔ The conductor's session blob, `7D 'F' 'M' 'M'` and then its
        // version: told apart from a preset by the fifth byte.
        let mut session = vec![0x7D, b'F', b'M', b'M', 0x01];
        session.extend_from_slice(br#"{"preset":"12.0.0.0.0","library":"shared-v25"}"#);
        assert_eq!(carrier::decode(&session), None);
        // ⚠ Wavelyne's own provisional proposal (`7D 'F' 'P' 'R'`), which
        // nothing writes: refused, not guessed at.
        let mut proposed = vec![0x7D, b'F', b'P', b'R', 0x01];
        proposed.extend_from_slice(b"shared-v25 12.0.0.0.0");
        assert_eq!(carrier::decode(&proposed), None);
        for json in [
            r#"{"library":"shared-v25"}"#,
            r#"{"preset":"12.0.0.0.0"}"#,
            r#"{"preset":"","library":"shared-v25"}"#,
            r#"{"preset":12,"library":"shared-v25"}"#,
            r#"["12.0.0.0.0","shared-v25"]"#,
            "shared-v25 12.0.0.0.0",
            "{",
        ] {
            assert_eq!(
                carrier::decode(&as_midi_master_writes(json)),
                None,
                "{json}"
            );
        }
        // ⚠ Nor a version this build does not know.
        let mut version_two =
            as_midi_master_writes(r#"{"preset":"1.0.0.0.0","library":"shared-v25"}"#);
        version_two[5] = 2;
        assert_eq!(carrier::decode(&version_two), None);
    }

    #[test]
    fn somebody_elses_payload_is_not_a_carrier() {
        // ⛔ The format requires a reader to skip what it does not recognise —
        // MIDI Master's own session blob is the one every song carries.
        let mut session = vec![0x7D, b'F', b'M', b'M', 1];
        session.extend_from_slice(&[0, 0, 0, 2, b'{', b'}']);
        assert_eq!(carrier::decode(&session), None);
        // ⚠ A version this build does not know is refused, not guessed at.
        let mut later = carrier::encode("shared-v25", "12.0.0.0.0");
        later[carrier::TAG.len()] = 2;
        assert_eq!(carrier::decode(&later), None);
        // ⚠ Nor half a carrier, nor an over-long one.
        assert_eq!(carrier::decode(&carrier::TAG), None);
        assert_eq!(carrier::decode(&carrier::encode("shared-v25", "")), None);
        let long = "1".repeat(carrier::MAX_TEXT);
        assert_eq!(carrier::decode(&carrier::encode("shared-v25", &long)), None);
    }

    fn cello() -> usize {
        wavelyne_dsp::secretarium::catalogue()
            .iter()
            .position(|row| row.id == "factory.cello")
            .expect("the factory has a Cello")
    }

    fn carried(library: &str, preset: &str) -> carrier::Carried {
        carrier::Carried {
            library: library.to_owned(),
            preset: preset.to_owned(),
        }
    }

    #[test]
    fn a_signature_preset_from_this_library_is_the_preset() {
        let cello = cello();
        assert_eq!(
            carrier::resolve(&carried(LIBRARY_TAG, &format!("{cello}.0.0.0.0"))),
            Sound::Preset {
                type_id: "factory.cello".to_owned()
            }
        );
        // ⚠ And Wavelyne's own spelling of the same preset.
        assert_eq!(
            carrier::resolve(&carried(LIBRARY_TAG, "factory.cello")),
            Sound::Preset {
                type_id: "factory.cello".to_owned()
            }
        );
    }

    #[test]
    fn any_variant_from_this_library_is_that_exact_preset() {
        // ⛔ TASK-361I: every factory preset, not only each instrument's
        // signature — another genre and variation, an articulation, a tone.
        let cello = cello();
        for (fields, type_id) in [
            ("3.5.0.0", "factory.cello@3.5.0.0"),
            ("0.0.2.0", "factory.cello@0.0.2.0"),
            ("0.0.6.0", "factory.cello@0.0.6.0"),
            ("7.23.13.9", "factory.cello@7.23.13.9"),
        ] {
            assert_eq!(
                carrier::resolve(&carried(LIBRARY_TAG, &format!("{cello}.{fields}"))),
                Sound::Preset {
                    type_id: type_id.to_owned()
                },
                "⛔ {cello}.{fields} did not land on its own preset"
            );
        }
        // ⚠ And Wavelyne's own spelling of a variant.
        assert_eq!(
            carrier::resolve(&carried(LIBRARY_TAG, "factory.cello@3.5.0.0")),
            Sound::Preset {
                type_id: "factory.cello@3.5.0.0".to_owned()
            }
        );
    }

    #[test]
    fn another_library_or_a_field_this_build_lacks_is_the_instruments_signature_sound() {
        let cello = cello();
        let signature = Sound::Signature {
            type_id: "factory.cello".to_owned(),
        };
        for preset in [format!("{cello}.0.0.0.0"), format!("{cello}.3.5.0.0")] {
            assert_eq!(
                carrier::resolve(&carried("shared-v99", &preset)),
                signature,
                "⛔ {preset} from another library tag was taken as this one's"
            );
        }
        assert_eq!(
            carrier::resolve(&carried("shared-v99", "factory.cello@3.5.0.0")),
            signature
        );
        // ⚠ A field past this build's lists, or not MIDI Master's spelling of
        // one, is the instrument — never a guess at which preset was meant.
        for preset in [
            format!("{cello}.999.0.0.0"),
            format!("{cello}.0.24.0.0"),
            format!("{cello}.03.5.0.0"),
            "factory.cello@0.0.0.0".to_owned(),
            "factory.cello@3.99.0.0".to_owned(),
        ] {
            assert_eq!(
                carrier::resolve(&carried(LIBRARY_TAG, &preset)),
                signature,
                "{preset}"
            );
        }
    }

    #[test]
    fn a_preset_this_build_does_not_have_is_the_default() {
        for preset in [
            "999999.0.0.0.0",
            "factory.there-is-no-such-instrument",
            "factory.there-is-no-such-instrument@3.5.0.0",
            "1.2.3",
            "1.2.3.4.5.6",
            "one.0.0.0.0",
        ] {
            assert_eq!(
                carrier::resolve(&carried(LIBRARY_TAG, preset)),
                Sound::Default,
                "{preset} resolved to something"
            );
        }
    }
}
