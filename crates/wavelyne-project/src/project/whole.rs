//! ⛔⛔ **A PROJECT THAT ARRIVES WHOLE IS HELD TO THE RULES AN OPERATION IS** —
//! CRPA14 and IPA5, RC review of 2026-09-24.
//!
//! ▶ `Project::apply` checks every edit. ⚠ A project that arrives in ONE piece —
//! an opened `.wavelyne`, a peer's snapshot, a journal's snapshot — was
//! deserialised and handed straight to the session, and nothing in
//! `Staged::check` ran: a fader at +1000 dB, an automation point at 1000 (+60 dB
//! on the audio thread), a `NaN` device control, a tempo map of a million
//! unsorted marks all went past every check the operation path has.
//!
//! ⛔ [`Project::validate`] is the whole-state twin of `Staged::check`, built
//! from the SAME check functions so the two doors cannot disagree, and
//! [`Project::repaired`] is what the manifest reader (and so every file open and
//! every adopted snapshot) and the journal's snapshot reader run.
//!
//! # ⛔ The rule, stated once
//!
//! - **Refused** — structural damage with no repair that does not guess: an
//!   entity filed under an id it does not carry, a clip on a track that is not
//!   there, a count past its bound, a chain that is not `Note* Instrument?
//!   Audio*`, overlapping comp regions, two lanes for one parameter or one
//!   pitch, a name past its length, a zero PPQ or sample rate.
//! - **Clamped, and reported** — a number outside its documented range, or not
//!   a number at all, where the field has one obvious safe value: a fader, a
//!   pan, a send, a clip gain, an automation or envelope point, a Kata stamp, a
//!   DC offset, a tempo, a device control, a note's MIDI bytes, a take lane, a
//!   comp crossfade, a pitch move (one over no frames, which moves nothing, is
//!   dropped — the 425.2 review, F1R9). ⚠ Refusing would lose a producer's
//!   whole project over one value an older build let through.
//! - **Sorted, and reported** — a list whose only defect is its order: a tempo
//!   map and a metre map (two marks on one tick keep the LATER one, which is
//!   what `ops::set_tempo_map` does), a lane's points, an envelope, a controller
//!   lane, a kit's lanes, a comp.
//! - **Repaired, and reported, because THIS product wrote it** — a clip whose
//!   source is gone (CRPA12: `ops::delete_take` removed audio a
//!   copy still played — the clip becomes blank, which is what it already
//!   sounded like), a track order that is not the tracks once each (CRPA2), and
//!   a battle that could not run (CRB5). ⚠ Refusing those would punish a
//!   producer for damage an earlier build did to their file.
//!
//! ⚠ **Not checked here, deliberately:** a pattern row naming a track or a clip
//! that is gone — S1, review of 2026-09-25: it is a legal, inert state (a
//! removal crossing a peer's rack edit makes one, and an undo of the removal
//! brings it back to life), so it is neither refused nor stripped — and the
//! two-hour ceiling (a slower tempo
//! moves a clip past it with no edit to the clip — see `Staged::check_clip`),
//! and a lyric sheet's link to its track (`ops::remove_track` never removed
//! sheets, so an honest file can hold one; the lane simply does not draw it).

use std::collections::BTreeSet;

use super::{
    check_balance, check_chain, check_gain, check_identity, check_name, check_pan,
    check_strip_knob, check_tempo_map, check_time_sig_map, check_track, normalised_order, slots_of,
    ApplyError, Project, Staged, MAX_TEMPO, MIN_TEMPO,
};
use crate::clip::{ClipContent, PitchMove, MAX_PITCH_CENTS, MAX_PITCH_SEMITONES};
use crate::id::TrackId;
use crate::op::{MAX_GAIN_DB, MIN_GAIN_DB};
use crate::track::StripFxField;

/// ⚠ The tempo a mark that is not a number becomes — the one `Project::new`
/// opens with.
const SAFE_TEMPO: f64 = 120.0;

/// ⛔ **The most tracks a project holds** (Gemini's review, S-22): the bound the track
/// order's own write already keeps, so no project this app can make is refused.
pub const MAX_TRACKS: usize = super::MAX_TRACK_ORDER;
/// ⛔ **The most clips a project holds**: one arrangement's bound (S-22).
pub const MAX_CLIPS: usize = crate::arrangements::MAX_ARRANGEMENT_CLIPS;
/// ⛔ **The most MIDI sources, and the most sets of samples**: one per clip (S-22).
pub const MAX_SOURCES: usize = MAX_CLIPS;
/// ⛔ **The most markers on the project's own timeline**: one arrangement's bound (S-22).
pub const MAX_MARKERS: usize = crate::arrangements::MAX_ARRANGEMENT_MARKERS;

impl Project {
    /// ⛔⛔ **IS THIS WHOLE PROJECT ONE `apply` WOULD HAVE BUILT?** — CRPA14.
    ///
    /// Every rule in the module note's *refused* list, and every range the
    /// *clamped* list names, checked over the whole state rather than one edit.
    /// ⚠ Strict: a project [`Self::repaired`] has not seen may fail it on a value
    /// that would have been clamped.
    ///
    /// # Errors
    /// The first rule the project breaks, as the same [`ApplyError`] the
    /// operation path would have given for it.
    pub fn validate(&self) -> Result<(), ApplyError> {
        if self.ppq == 0 || self.sample_rate == 0 {
            return Err(ApplyError::OutOfRange {
                what: "the project's clock".to_owned(),
                detail: format!(
                    "{} ticks per quarter note at {} Hz, and neither may be zero",
                    self.ppq, self.sample_rate
                ),
            });
        }
        check_name(&self.name)?;
        // ⛔⛔ **COUNTED BEFORE ANYTHING IS WALKED** (Gemini's review, S-22): each list was
        // checked item by item and never counted, so a crafted file could carry millions of
        // markers, tracks, clips or sources into memory and every view that lists them.
        check_count(self.markers.len(), MAX_MARKERS, "the markers")?;
        check_count(self.tracks.len(), MAX_TRACKS, "the tracks")?;
        check_count(self.clips.len(), MAX_CLIPS, "the clips")?;
        check_count(self.midi_sources.len(), MAX_SOURCES, "the MIDI sources")?;
        check_count(self.audio_sources.len(), MAX_SOURCES, "the sets of samples")?;
        check_tempo_map(&self.tempo_map)?;
        check_time_sig_map(&self.time_sig_map)?;
        for marker in &self.markers {
            check_name(&marker.name)?;
        }
        check_gain(self.master_gain_db)?;
        check_pan(self.master_pan)?;
        check_balance(self.audio_midi_balance)?;
        // ⛔ TASK-423 (the 425.2 review, F1R1): the master's Granular, against
        // the strips' own travel — the check `ProjectField::MasterGranular`
        // gets as an edit, which this door never asked.
        check_strip_knob(StripFxField::Granular, f64::from(self.master_granular))?;
        check_chain(&self.master_chain, TrackId::nil())?;

        // ⛔ Exactly the tracks, once each — `tracks()` walks this list.
        let listed: BTreeSet<TrackId> = self.track_order.iter().copied().collect();
        if listed.len() != self.track_order.len()
            || listed.len() != self.tracks.len()
            || !self.tracks.keys().all(|id| listed.contains(id))
        {
            return Err(ApplyError::OutOfRange {
                what: "the track order".to_owned(),
                detail: "it does not name every track exactly once".to_owned(),
            });
        }
        for (id, track) in &self.tracks {
            check_identity(*id, track.id, "track")?;
            check_track(track)?;
        }
        // ⛔⛔ **ONE DEVICE ID IS ONE DEVICE** — H1, review item 15. ▶ A hostile
        // file carrying one id on two tracks (or twice in one chain) made two plan
        // nodes share one plugin's voice. The same rule `Staged::check` keeps for
        // an operation, over the whole project.
        let mut devices = BTreeSet::new();
        for device in self
            .master_chain
            .devices
            .iter()
            .chain(self.tracks.values().flat_map(|track| &track.chain.devices))
        {
            if !devices.insert(device.id) {
                return Err(ApplyError::OutOfRange {
                    what: "a device".to_owned(),
                    detail: format!(
                        "{} is in two places in this project, and one device cannot be",
                        device.id
                    ),
                });
            }
        }

        let view = Staged::new(self);
        // ⛔⛔ R3-6: every slot names a source in the file — the rule an
        // operation keeps (`Staged::check_sources`). `Self::repaired` clears a
        // dangling one first: until R3-5, removing a source a pad played left
        // exactly that behind.
        for chain in std::iter::once(&self.master_chain)
            .chain(self.tracks.values().map(|track| &track.chain))
        {
            view.check_sources(slots_of(chain))?;
        }
        for (id, clip) in &self.clips {
            view.check_clip(*id, clip, false)?;
        }
        for (id, source) in &self.midi_sources {
            view.check_midi_source(*id, source)?;
        }
        for (id, source) in &self.audio_sources {
            check_identity(*id, source.id, "set of samples")?;
            check_name(&source.name)?;
        }

        check_list(
            self.branches.iter().map(|branch| branch.id),
            crate::rewind::MAX_BRANCHES,
            "the branches",
        )?;
        for branch in &self.branches {
            check_name(&branch.name)?;
        }
        check_list(
            self.patterns.iter().map(|pattern| pattern.id),
            crate::pattern::MAX_PATTERNS,
            "the patterns",
        )?;
        for pattern in &self.patterns {
            check_name(&pattern.name)?;
            if !crate::pattern::is_valid(pattern) {
                return Err(ApplyError::OutOfRange {
                    what: "a pattern".to_owned(),
                    detail: "it has too many rows, or two rows for one track".to_owned(),
                });
            }
            // ⚠ S1: a row naming a track or clip that is gone is inert, not
            // damage — see the module note.
        }
        check_list(
            self.katas.iter().map(|kata| kata.id),
            crate::kata::MAX_KATAS,
            "the automation shapes",
        )?;
        for kata in &self.katas {
            check_name(&kata.name)?;
            if !crate::kata::is_valid(kata) {
                return Err(ApplyError::OutOfRange {
                    what: "an automation shape".to_owned(),
                    detail: "its points are out of order, out of range, or too many".to_owned(),
                });
            }
        }
        check_list(
            self.lyrics.iter().map(|lyrics| lyrics.id),
            crate::lyrics::MAX_LYRIC_TRACKS,
            "the lyric tracks",
        )?;
        for lyrics in &self.lyrics {
            check_name(&lyrics.name)?;
            if !crate::lyrics::is_valid(lyrics) {
                return Err(ApplyError::OutOfRange {
                    what: "a lyric track".to_owned(),
                    detail: "its lines are out of order, overlapping, or too many".to_owned(),
                });
            }
        }
        if self.battle.as_ref().is_some_and(|arena| !arena.is_valid()) {
            return Err(ApplyError::OutOfRange {
                what: "a battle".to_owned(),
                detail: "its order is empty or names somebody twice, or it cannot run".to_owned(),
            });
        }
        // ⛔ TASK-437S: every arrangement as its edit is checked, at most one on
        // the timeline; and the launcher's scenes inside their bounds.
        self.validate_arrangements()?;
        self.validate_scenes()?;
        Ok(())
    }

    /// ⛔⛔ **THIS PROJECT, CLAMPED, SORTED AND REPAIRED WHERE THE MODULE NOTE
    /// SAYS SO — AND THEN VALIDATED.**
    ///
    /// Answers the project and one line per thing it changed, for the caller to
    /// tell the producer. ⚠ An honest file changes nothing and says nothing.
    ///
    /// ⚠ **By value, not `&mut self`**: this is the last step of CONSTRUCTING a
    /// project from bytes — a file, a snapshot — never an edit to one a session
    /// holds. An edit is an `Operation`, and `tests/every_mutation_is_an_op.rs`
    /// holds the line.
    ///
    /// # Errors
    /// The structural damage [`Self::validate`] refuses.
    pub fn repaired(mut self) -> Result<(Self, Vec<String>), ApplyError> {
        let mut said = Repairs::default();
        self.repair_header(&mut said);
        self.repair_tracks(&mut said);
        let clips_changed = self.repair_clips(&mut said);
        self.repair_slots(&mut said);
        self.repair_sources(&mut said);
        if self.battle.as_ref().is_some_and(|arena| !arena.is_valid()) {
            self.battle = None;
            said.note("a battle that could not run was closed".to_owned());
        }
        if clips_changed {
            // ⚠ A clip's source moved, so the per-source counts did.
            self.reindex();
        }
        self.validate()?;
        Ok((self, said.0))
    }

    fn repair_header(&mut self, said: &mut Repairs) {
        if sort_marks(&mut self.tempo_map, |mark| mark.tick) {
            said.note("the tempo map was out of order, or held two marks on one tick".to_owned());
        }
        for mark in &mut self.tempo_map {
            let bpm = clamp_f64(mark.bpm, MIN_TEMPO, MAX_TEMPO, SAFE_TEMPO);
            if bpm.to_bits() != mark.bpm.to_bits() {
                said.note(format!("a tempo of {} BPM became {bpm}", mark.bpm));
                mark.bpm = bpm;
            }
        }
        if sort_marks(&mut self.time_sig_map, |mark| mark.tick) {
            said.note(
                "the time-signature map was out of order, or held two marks on one tick".to_owned(),
            );
        }
        said.gain("the master fader", &mut self.master_gain_db);
        said.pan("the master pan", &mut self.master_pan);
        // ⚠ TASK-393B: the balance runs −1 to +1 as a pan does, and a value
        // that is not a number is both kinds at full.
        said.pan("the Audio ↔ MIDI balance", &mut self.audio_midi_balance);
        // ⛔ TASK-423 (F1R1): the master's one strip knob, as a track's are.
        said.knob(
            "the master",
            StripFxField::Granular,
            &mut self.master_granular,
        );
        said.controls("the master chain", &mut self.master_chain);
        let order = normalised_order(&self.track_order, &[], &self.tracks);
        if order != self.track_order {
            self.track_order = order;
            said.note("the track order did not name every track once".to_owned());
        }
        // ⛔ TASK-437S: a scene's follow action waits 1 to 64 bars.
        if super::timelines::clamp_follow_bars(&mut self.scenes) {
            said.note("a scene's follow action waited outside 1 to 64 bars".to_owned());
        }
    }

    fn repair_tracks(&mut self, said: &mut Repairs) {
        for track in self.tracks.values_mut() {
            let name = track.name.clone();
            said.gain(&format!("{name}'s fader"), &mut track.gain_db);
            said.pan(&format!("{name}'s pan"), &mut track.pan);
            said.strip(&name, &mut track.fx);
            for send in &mut track.sends {
                said.gain(&format!("a send on {name}"), &mut send.gain_db);
            }
            said.controls(&name, &mut track.chain);
            for lane in &mut track.automation {
                if sort_points(&mut lane.points, |point| point.tick) {
                    said.note(format!("an automation lane on {name} was out of order"));
                }
                let mut clamped = false;
                for point in &mut lane.points {
                    clamped |= clamp_in_place(&mut point.value, 0.0, 1.0, 0.0);
                    clamped |= clamp_in_place(
                        &mut point.curve,
                        -crate::automation::MAX_CURVE,
                        crate::automation::MAX_CURVE,
                        0.0,
                    );
                }
                for stamp in &mut lane.stamps {
                    clamped |= clamp_in_place(&mut stamp.amount, 0.0, 1.0, 0.0);
                    clamped |= clamp_in_place(&mut stamp.offset, 0.0, 1.0, 0.0);
                    clamped |= clamp_in_place(&mut stamp.variance, 0.0, 1.0, 0.0);
                    // ⚠ A reach that is no range inside the travel is the whole travel.
                    if stamp.reach.is_some() && stamp.reach() == (0.0, 1.0) {
                        clamped |= stamp.reach != Some((0.0, 1.0));
                        stamp.reach = None;
                    }
                }
                if clamped {
                    said.note(format!(
                        "an automation lane on {name} held values outside 0 to 1"
                    ));
                }
            }
            if sort_points(&mut track.comp, |region| region.from_tick) {
                said.note(format!("the comp on {name} was out of order"));
            }
            if track.comp_crossfade_ticks > crate::takes::MAX_COMP_CROSSFADE {
                track.comp_crossfade_ticks = crate::takes::MAX_COMP_CROSSFADE;
                said.note(format!("the comp crossfade on {name} was too long"));
            }
            if sort_points(&mut track.drum_lanes, |lane| lane.pitch) {
                said.note(format!("the kit lanes on {name} were out of order"));
            }
        }
    }

    /// ⚠ Answers whether any clip's SOURCE changed, so the index is rebuilt.
    fn repair_clips(&mut self, said: &mut Repairs) -> bool {
        let mut sources_changed = false;
        for clip in self.clips.values_mut() {
            let name = clip.name.clone();
            said.gain(&format!("the clip {name}'s gain"), &mut clip.gain_db);
            if clamp_in_place(&mut clip.dc_offset, -1.0, 1.0, 0.0) {
                said.note(format!("the clip {name}'s DC offset was out of range"));
            }
            if sort_points(&mut clip.gain_points, |point| point.tick) {
                said.note(format!("the clip {name}'s envelope was out of order"));
            }
            let mut clamped = false;
            for point in &mut clip.gain_points {
                clamped |= clamp_in_place(&mut point.gain, 0.0, 1.0, 1.0);
            }
            if clamped {
                said.note(format!(
                    "the clip {name}'s envelope held values outside 0 to 1"
                ));
            }
            let last_lane = crate::takes::MAX_TAKE_LANES.saturating_sub(1);
            if clip.take_lane > last_lane {
                clip.take_lane = last_lane;
                said.note(format!("the clip {name} sat on a take lane past the last"));
            }
            if let ClipContent::Audio {
                transpose_semis, ..
            }
            | ClipContent::Midi {
                transpose_semis, ..
            } = &mut clip.content
            {
                if *transpose_semis < -127 {
                    *transpose_semis = -127;
                    said.note(format!("the clip {name} was transposed past -127"));
                }
            }
            // ⛔ F1R9 (the 425.2 review): one move past the travel, or over no
            // frames, refused the WHOLE file at `Staged::check_clip`. ⚠ The
            // count is not touched here: past the bound is structural, and
            // refused.
            if let ClipContent::Audio { pitch_moves, .. } = &mut clip.content {
                let (dropped, clamped) = repair_pitch_moves(pitch_moves);
                if dropped {
                    said.note(format!(
                        "the clip {name} held a pitch move over no frames; it was dropped"
                    ));
                }
                if clamped {
                    said.note(format!(
                        "a pitch move on the clip {name} went past {MAX_PITCH_SEMITONES} \
                         semitones or {MAX_PITCH_CENTS} cents; it was held there"
                    ));
                }
            }
            // ⛔ CRPA12's legacy: a clip whose source is not in the file.
            let present = match &clip.content {
                ClipContent::Audio { source_id, .. } => self.audio_sources.contains_key(source_id),
                ClipContent::Midi { source_id, .. } => self.midi_sources.contains_key(source_id),
                ClipContent::Blank => true,
            };
            if !present {
                clip.content = ClipContent::Blank;
                sources_changed = true;
                said.note(format!(
                    "the clip {name} played audio that is not in the file; it is now blank"
                ));
            }
        }
        sources_changed
    }

    /// ⛔ **A device's slot naming a source that is not in the file** — R3-6,
    /// repaired and reported because THIS product wrote it: until R3-5 a
    /// source only a pad played could be removed, and the slot kept its id.
    /// It is emptied — which is what it already sounded like.
    ///
    /// ⛔ **And a hosted plugin's slots, whatever they name** — F3-4, the M3
    /// review's third round (2026-10-31). No edit writes one (R3-1) and a whole
    /// track carrying one is refused (`check_chain`), so only somebody else's
    /// bytes hold one: a sample pinned where nothing plays it or can take it
    /// off. Emptied, and said, rather than the file refused.
    fn repair_slots(&mut self, said: &mut Repairs) {
        let sources = &self.audio_sources;
        let mut empty = |chain: &mut crate::track::DeviceChain, whose: &str| {
            for device in &mut chain.devices {
                if !device.kind.is_stock() && !device.samples.is_empty() {
                    device.samples.clear();
                    said.note(format!(
                        "a plugin on {whose} held sample slots, which a plugin never does; they \
                         are now empty"
                    ));
                    continue;
                }
                let mut emptied = false;
                for slot in &mut device.samples {
                    if slot.is_some_and(|id| !sources.contains_key(&id)) {
                        *slot = None;
                        emptied = true;
                    }
                }
                if emptied {
                    said.note(format!(
                        "a device on {whose} played audio that is not in the file; its slot is now empty"
                    ));
                }
            }
        };
        empty(&mut self.master_chain, "the master");
        for track in self.tracks.values_mut() {
            let name = track.name.clone();
            empty(&mut track.chain, &name);
        }
    }

    fn repair_sources(&mut self, said: &mut Repairs) {
        for source in self.midi_sources.values_mut() {
            let name = source.name.clone();
            let mut clamped = false;
            for note in source.notes.values_mut() {
                clamped |= clamp_byte(&mut note.pitch, 0, 127);
                clamped |= clamp_byte(&mut note.velocity, 1, 127);
                clamped |= clamp_byte(&mut note.release_velocity, 0, 127);
                clamped |= clamp_byte(&mut note.channel, 0, 15);
                clamped |= clamp_byte(&mut note.chance, 0, crate::source::FULL_CHANCE);
                clamped |= clamp_byte(&mut note.velocity_deviation, 0, 127);
                // ⛔ TASK-398C: a note's pan and fine tune, inside their ends.
                clamped |= clamp_signed(&mut note.pan, crate::source::MAX_NOTE_PAN);
                clamped |= clamp_signed(&mut note.fine, crate::source::MAX_FINE_CENTS);
            }
            for lane in &mut source.cc_lanes {
                if sort_points(&mut lane.points, |point| point.tick) {
                    said.note(format!("a controller lane in {name} was out of order"));
                }
                for point in &mut lane.points {
                    clamped |= clamp_byte(&mut point.value, 0, 127);
                }
            }
            if clamped {
                said.note(format!("the pattern {name} held MIDI values out of range"));
            }
        }
    }
}

/// ⛔ A list of whole values, one per id, and bounded.
/// ⛔ `count` within `max`, or the list is refused by name (S-22).
fn check_count(count: usize, max: usize, what: &str) -> Result<(), ApplyError> {
    if count > max {
        return Err(ApplyError::OutOfRange {
            what: what.to_owned(),
            detail: format!("{count} of them, and a project holds at most {max}"),
        });
    }
    Ok(())
}

fn check_list<K: Ord>(
    ids: impl Iterator<Item = K>,
    max: usize,
    what: &str,
) -> Result<(), ApplyError> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(ApplyError::OutOfRange {
                what: what.to_owned(),
                detail: "two of them share an id".to_owned(),
            });
        }
    }
    if seen.len() > max {
        return Err(ApplyError::OutOfRange {
            what: what.to_owned(),
            detail: format!("{}, and a session holds at most {max}", seen.len()),
        });
    }
    Ok(())
}

/// What a repair changed, one line each, for the producer.
#[derive(Default)]
struct Repairs(Vec<String>);

impl Repairs {
    fn note(&mut self, what: String) {
        self.0.push(what);
    }

    /// A gain in dB, clamped to the fader's range; not a number is unity.
    fn gain(&mut self, what: &str, slot: &mut f32) {
        let was = *slot;
        if clamp_in_place(slot, MIN_GAIN_DB, MAX_GAIN_DB, 0.0) {
            self.note(format!("{what} at {was} dB became {slot} dB"));
        }
    }

    /// A pan, clamped to the edges; not a number is the centre.
    fn pan(&mut self, what: &str, slot: &mut f32) {
        let was = *slot;
        if clamp_in_place(slot, -1.0, 1.0, 0.0) {
            self.note(format!("{what} at {was} became {slot}"));
        }
    }

    /// ⛔ One strip knob, clamped to its own travel; not a number is the knob's
    /// own default — zero for the seven, Granular and the compressor's switch
    /// (that stage out of the path), Handscore's starting point for the
    /// compressor's settings.
    ///
    /// ▶ The 425.2 review (F1R2): not a number was zero for every knob, and
    /// zero is outside the compressor's ratio (1–20), attack and release — so
    /// the repair made a value `validate` then refused, and the WHOLE FILE was
    /// refused over one setting of a compressor that may not even be on.
    fn knob(&mut self, whose: &str, knob: StripFxField, slot: &mut f32) {
        let (low, high) = knob.range();
        let was = *slot;
        if clamp_in_place(slot, low, high, knob.default_value()) {
            self.note(format!("{} on {whose} at {was} became {slot}", knob.what()));
        }
    }

    /// ⛔ Every knob of a strip — see [`Self::knob`].
    fn strip(&mut self, name: &str, fx: &mut crate::track::StripFx) {
        for knob in StripFxField::ALL {
            self.knob(name, knob, knob.slot(fx));
        }
    }

    /// ⛔ A device control that is not a number reaches the DSP as a
    /// coefficient; it becomes zero. A finite control has no range this model
    /// knows, so it is left alone.
    fn controls(&mut self, what: &str, chain: &mut crate::track::DeviceChain) {
        let mut changed = false;
        for device in &mut chain.devices {
            for value in &mut device.params {
                if !value.is_finite() {
                    *value = 0.0;
                    changed = true;
                }
            }
        }
        if changed {
            self.note(format!("a device control on {what} was not a number"));
        }
    }
}

/// Clamps a real into `lo..=hi`, and a non-number to `safe`. Answers whether
/// it moved.
fn clamp_in_place(slot: &mut f32, lo: f32, hi: f32, safe: f32) -> bool {
    let next = if slot.is_finite() {
        slot.clamp(lo, hi)
    } else {
        safe
    };
    let moved = next.to_bits() != slot.to_bits();
    *slot = next;
    moved
}

fn clamp_f64(value: f64, lo: f64, hi: f64, safe: f64) -> f64 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        safe
    }
}

fn clamp_byte(slot: &mut u8, lo: u8, hi: u8) -> bool {
    let next = (*slot).clamp(lo, hi);
    let moved = next != *slot;
    *slot = next;
    moved
}

/// ⚠ [`clamp_byte`] for a signed one, symmetric about zero — TASK-398C.
fn clamp_signed(slot: &mut i8, reach: i8) -> bool {
    let next = (*slot).clamp(-reach, reach);
    let moved = next != *slot;
    *slot = next;
    moved
}

/// ⛔ **A clip's pitch moves, as a file may carry them, held to the travel** —
/// F1R9: a move over no frames (it moves nothing) dropped, the semitones and
/// the cents clamped to their ends, the order — which decides an overlap —
/// kept. Answers whether any was dropped, and whether any was clamped.
fn repair_pitch_moves(moves: &mut Vec<PitchMove>) -> (bool, bool) {
    let before = moves.len();
    moves.retain(|step| step.start_frame < step.end_frame);
    let mut clamped = false;
    for step in moves.iter_mut() {
        clamped |= clamp_signed(&mut step.semitones, MAX_PITCH_SEMITONES);
        clamped |= clamp_signed(&mut step.cents, MAX_PITCH_CENTS);
    }
    (moves.len() != before, clamped)
}

/// ⚠ A stable sort by key, so points on one tick keep the order they had.
/// Answers whether anything moved.
fn sort_points<T, K: Ord + Copy>(list: &mut [T], key: impl Fn(&T) -> K) -> bool {
    if list.windows(2).all(|pair| key(&pair[0]) <= key(&pair[1])) {
        return false;
    }
    list.sort_by_key(key);
    true
}

/// ⛔ **A map in tick order, one mark per tick, the LATER of two kept** — the
/// rule `ops::set_tempo_map` applies to a producer's own edit. Answers whether
/// anything changed.
pub(crate) fn sort_marks<T>(marks: &mut Vec<T>, tick: impl Fn(&T) -> u64) -> bool {
    if marks.windows(2).all(|pair| tick(&pair[0]) < tick(&pair[1])) {
        return false;
    }
    // ⚠ Stable, so of two marks on one tick the one that came later in the
    // list is still later — and is the one kept.
    marks.sort_by_key(|mark| tick(mark));
    let mut kept: Vec<T> = Vec::with_capacity(marks.len());
    for mark in marks.drain(..) {
        if kept.last().is_some_and(|last| tick(last) == tick(&mark)) {
            kept.pop();
        }
        kept.push(mark);
    }
    *marks = kept;
    true
}

#[cfg(test)]
mod counted {
    use super::*;
    use crate::id::AuthorId;
    use crate::project::{Marker, MarkerAction};

    /// ⛔ Gemini's review (2026-12-01), S-22: a file's markers, tracks, clips and sources
    /// were checked one by one and never counted, so a crafted project could carry millions
    /// of each into memory and every view. Each is held to the bound its own editing keeps.
    #[test]
    fn a_project_past_a_count_is_refused() {
        let mut project = Project::new(AuthorId::new(), "Counted", 0);
        let marker = Marker {
            tick: 0,
            name: "M".to_owned(),
            color: 0,
            action: MarkerAction::None,
        };
        project.markers = vec![marker; MAX_MARKERS];
        assert!(project.validate().is_ok(), "the bound itself is allowed");
        project.markers.push(project.markers[0].clone());
        let refused = project
            .validate()
            .expect_err("one marker past the bound was taken");
        assert!(
            matches!(&refused, ApplyError::OutOfRange { what, .. } if what == "the markers"),
            "{refused:?}"
        );
    }

    #[test]
    fn every_count_has_its_bound() {
        assert!(check_count(MAX_CLIPS, MAX_CLIPS, "the clips").is_ok());
        assert!(check_count(MAX_CLIPS + 1, MAX_CLIPS, "the clips").is_err());
        assert_eq!(MAX_TRACKS, super::super::MAX_TRACK_ORDER);
        assert_eq!(MAX_CLIPS, crate::arrangements::MAX_ARRANGEMENT_CLIPS);
        assert_eq!(MAX_SOURCES, MAX_CLIPS);
        assert_eq!(MAX_MARKERS, crate::arrangements::MAX_ARRANGEMENT_MARKERS);
    }
}
