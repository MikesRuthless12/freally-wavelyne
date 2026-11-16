//! ⛔ **A track is a project entity. The audio mixer is a *projection* of it.**
//!
//! TASK-045B, and it is the relationship the arrangement view needs anyway.
//!
//! # The bug this module exists to fix
//!
//! ⛔ **Nothing in the interface committed a project operation.** The mixer's
//! *Add track* built a [`wavelyne_audio::mixer::Channel`]; `wavelyne_project::Track`
//! was a thing only the tests had ever created. So Undo and Redo were
//! permanently greyed out, the unsaved marker never appeared, the crash-recovery
//! offer never appeared — the journal was always empty — and **Phase 3's own
//! demoable outcome was unreachable from the application**, with a full set of
//! green tests proving the model could do all of it.
//!
//! Found by building the installer for the owner *after* Phase Gate 3 had been
//! ticked. See [`wavelyne_project::project`] and the memory note it produced: drive
//! the phase's demoable outcome through the shipped UI **before** ticking a
//! gate.
//!
//! # ⛔ One direction, and only one
//!
//! Build Philosophy § 5, and `src/state/mixer.ts` already says the same thing
//! about its own projection:
//!
//! ```text
//!   a gesture  →  Session::commit  →  the project  →  Projection::apply
//!                                                          ↓
//!                                                     the Mixer
//!                                                          ↓
//!                                                     the RenderPlan
//! ```
//!
//! ⚠ **Nothing writes back.** A fader move does not touch the mixer and then
//! tell the project about it: it commits an operation, and the engine re-reads.
//! That is what makes undo, the journal, Session Rewind and the Split Sheet all
//! see the same fader move — and it is why there is no path by which the two can
//! disagree about what the gain is.
//!
//! ⚠ **The master is the exception, and it is a project field rather than a
//! `Track`.** See [`wavelyne_project::op::ProjectField::MasterGainDb`]: the master
//! is the one channel nobody adds, removes, arms or folds into a group, so it
//! has no id to address and lives in the project header.

use std::collections::BTreeMap;

use wavelyne_audio::arrangement::{ArrangementIndex, TrackAhead, MAX_POSITIONS};
use wavelyne_audio::mixer::{
    ChainSlot, Channel, ChannelId, ChannelKind, HostedSlot, Mixer, StockSlot,
};
use wavelyne_dsp::device::PitchSet;
use wavelyne_project::groups;
use wavelyne_project::id::TrackId;
use wavelyne_project::op::{OpKind, TrackField};
use wavelyne_project::ops;
use wavelyne_project::track::{DeviceKind, Domain, TrackKind};
use wavelyne_project::Project;

use crate::playback::Playback;
use crate::{ChannelStrip, MixerState};

/// ⛔ **Which mixer channel draws which project track.**
///
/// ⚠ **Stable across rebuilds, and that is the whole reason this is a type
/// rather than a function.** A fresh `Mixer` built from the project on every
/// edit would mint new [`ChannelId`]s, and a channel's id is what decides its
/// meter slot and which strip the engine's single record tap belongs to — so
/// every fader move would make every meter jump and disarm the armed track.
#[derive(Debug, Default, Clone)]
pub struct Projection {
    channels: BTreeMap<TrackId, ChannelId>,
    /// ⛔ Controls a hand is holding — played over the project's own, never recorded (TASK-654,
    /// [`crate::echoreverbview::Held`]).
    held: crate::echoreverbview::Held,
}

impl Projection {
    /// A projection that has not been applied to anything yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The channel drawing a track, if the track has one.
    #[must_use]
    pub fn channel_of(&self, track: TrackId) -> Option<ChannelId> {
        self.channels.get(&track).copied()
    }

    /// ⛔ **The controls a hand is holding** (TASK-654) — written over the project's own at the
    /// end of every [`Self::apply`], so an edit made while a hand is down does not let go of
    /// them. Never in the project: no operation, no undo step.
    pub fn held_mut(&mut self) -> &mut crate::echoreverbview::Held {
        &mut self.held
    }

    /// ⛔ **Makes the engine's mixer say what the project says.**
    ///
    /// Called after every committed operation, after an undo, and after a
    /// project is opened or recovered. It adds channels for tracks that are new,
    /// removes channels for tracks that are gone, and writes every strip's
    /// values from the track behind it.
    ///
    /// ⚠ **It is idempotent**, so calling it after an operation that changed
    /// nothing about the mixer costs a walk and no allocation of consequence.
    pub fn apply(&mut self, project: &Project, mixer: &mut Mixer) {
        // ── Tracks that went away ──────────────────────────────────────────
        //
        // ⚠ Collected first rather than removed inside the walk, because
        // removing re-parents children and the map is being read.
        let gone: Vec<TrackId> = self
            .channels
            .keys()
            .copied()
            .filter(|track| project.track(*track).is_none())
            .collect();
        for track in gone {
            if let Some(channel) = self.channels.remove(&track) {
                mixer.remove(channel);
            }
        }

        // ── Every track has a channel ──────────────────────────────────────
        for track in project.tracks() {
            let kind = channel_kind(track.kind);
            let id = match self.channels.get(&track.id) {
                Some(id) if mixer.get(*id).is_some() => *id,
                // ⚠ Also the repair path: a mapping whose channel is not in the
                // mixer any more (a project opened over a running session) gets
                // a fresh channel rather than being silently skipped.
                _ => {
                    let id = mixer.add(kind, track.name.clone());
                    self.channels.insert(track.id, id);
                    id
                }
            };
            if let Some(strip) = mixer.get_mut(id) {
                write_strip(strip, project, track, kind);
            }
        }

        // ── Routing, once every channel exists ─────────────────────────────
        //
        // ⛔ A second pass, because a track can name a group that comes after it
        // in the draw order — and a route to a channel that does not exist yet
        // is refused, which would leave the track feeding the master and sound
        // like the group's fader had stopped working.
        let mut routed = false;
        for track in project.tracks() {
            let Some(child) = self.channels.get(&track.id).copied() else {
                continue;
            };
            let parent = track
                .parent_id
                .and_then(|parent| self.channels.get(&parent).copied())
                .unwrap_or_else(|| mixer.master());
            // ⚠ A refusal is a cycle in the file, and the honest answer is the
            // master: audible, in the wrong group, and obvious. Silence would
            // be neither.
            if mixer.route(child, parent).is_err() {
                let _ = mixer.route(child, mixer.master());
            }

            // ⛔⛔ **AND WHERE ITS NOTES COME FROM** — TASK-088C, Live's
            // "MIDI From → track → Plug-in Output".
            //
            // ⛔ **In THIS pass, for the same reason the parent is**: a track
            // can name a source that comes after it in the draw order, and
            // resolving in the first pass would silently drop every route that
            // pointed forwards — a producer's arpeggiator working or not
            // depending on which track they happened to make first.
            //
            // ⚠ **`None` for a source that is gone**, which is silence rather
            // than a channel id meaning nothing. ⛔ A CYCLE is found by the
            // engine's own order, below the loop — never by a second walk of
            // the project here, which is how the two would one day disagree
            // about the same session.
            let source = track
                .input
                .notes_from
                .and_then(|source| self.channels.get(&source).copied());
            // ⛔ **And the sidechain key a hosted plugin hears** — TASK-361H,
            // resolved here for the note route's reasons: forwards, and a key
            // to a track that is gone is nothing. `Mixer::to_graph_hosting`
            // orders it, and a loop is dropped below.
            let key = track
                .input
                .key_from
                .and_then(|source| self.channels.get(&source).copied());
            routed |= source.is_some() || key.is_some();
            // ⛔ **Whether the track plays notes of its own** — the review of
            // B-1: the engine cannot see clips, and a hosted instrument's note
            // bus is declared late only when nothing but the instrument puts
            // notes on it (MIDI Master alone on an empty MIDI track).
            let plays_own_notes = project
                .clips_on(track.id)
                .iter()
                .any(|clip| matches!(clip.content, wavelyne_project::ClipContent::Midi { .. }));
            if let Some(strip) = mixer.get_mut(child) {
                strip.notes_from = source;
                strip.key_from = key;
                strip.plays_own_notes = plays_own_notes;
            }
        }

        // ⛔⛔ **AND NO NOTE ROUTE OR KEY THAT CLOSES A LOOP** — TASK-361H and
        // `/code-review`, Phase M2 (A2-3).
        //
        // ▶ A note route or a key is an ordering edge, and only the gestures
        // that point one (`mixer_set_notes_from`, `mixer_set_key_from`) asked
        // the engine's order first. A `.wavelyne` file or a room peer's
        // `replace_track` with a track keyed from itself, two tracks keying
        // each other, or a track keyed from the group it is folded into, left
        // `build_order` with no order: `to_graph` failed for the WHOLE mixer,
        // the engine kept its last plan and every export failed — the session
        // gone quiet over one sidechain. ⚠ The groups are the audio path, so
        // they stay; what goes is the route that closes the loop, in the
        // project's order (see [`Self::keep_routes_that_order`]).
        //
        // ⚠ One extra `orders` when any track is routed at all, and none when
        // none is: the fallback runs only for a mixer that cannot order.
        if routed && !mixer.orders() {
            self.keep_routes_that_order(project, mixer);
        }

        // ── The master ─────────────────────────────────────────────────────
        let master = mixer.master();
        if let Some(strip) = mixer.get_mut(master) {
            strip.gain_db = project.master_gain_db();
            strip.pan = project.master_pan();
            // ⛔⛔ **EVERY EFFECT ON THE MASTER, HELD OFF AT ONCE** — TASK-869 (the
            // owner: *"all effects on off for master"*). ▶ The project's one
            // switch is READ here, beside the Granular knob and each device's own
            // switch, and written over neither: back on, the master is exactly
            // what it was, the device bypassed on purpose still bypassed.
            let held = project.settings().master_effects_off;
            // ⛔ TASK-423: the master's one knob, Handscore's Granular after the
            // sum. Every other knob of its strip stays where it is: at rest.
            strip.fx.granular = if held {
                0.0
            } else {
                f64::from(project.master_granular())
            };
            // ⛔⛔ **THE MASTER'S CHAIN, HEARD** — TASK-420. ▶ The project has
            // carried a master chain (`ProjectField::MasterChain`) since Phase 0,
            // and nothing projected it: a field no render read. *Mix it for me*
            // sets the master to land on a destination — an Wavelyne Limiter at
            // the end of this chain — so it is the master's inserts now, between
            // its sum and its strip, exactly as a track's chain is between its
            // sum and its knobs. ⚠ Only its enabled audio effects; a placeholder
            // keeps its latency like a track's.
            let chain = project.master_chain();
            strip.chain = chain
                .devices
                .iter()
                .filter(|device| !held && device.enabled && device.domain == Domain::Audio)
                .map(|device| chain_slot(project, device))
                .collect();
            // ⛔ **Held off, every device keeps its place in the delay** — the
            // bypass rule (`chain.rs`): a switch that moved the master's latency
            // would shift the song under the playhead each time it was pressed.
            // ⚠ A device that is not rendered reports nothing of its own, so its
            // latency is held here; held off, that is every device.
            strip.device_latency = latency_of(
                chain
                    .devices
                    .iter()
                    .filter(|device| held || !is_rendered(device)),
            );
        }

        // ── What a hand is holding, over the project's own (TASK-654) ──────
        self.held.over(mixer);
    }

    /// ⛔ **Every note route and key the mixer can still order, and none it
    /// cannot** — [`Self::apply`]'s fallback, for a mixer whose routes close
    /// a loop (A2-3).
    ///
    /// ⚠ **All taken off, then put back one at a time in the project's order**,
    /// each kept only if the mixer still orders with it — so the first of two
    /// tracks keying each other keeps its key and the one that closes the loop
    /// loses it, the same answer however many loops a file carries. ⚠ The
    /// engine's own [`Mixer::orders`] decides, never a walk of the project: the
    /// two would one day disagree. An `orders` per route of a file that needs
    /// this is what such a file is owed.
    fn keep_routes_that_order(&self, project: &Project, mixer: &mut Mixer) {
        let resolve =
            |source: Option<TrackId>| source.and_then(|id| self.channels.get(&id).copied());
        let mut routes = Vec::new();
        for track in project.tracks() {
            let Some(channel) = self.channels.get(&track.id).copied() else {
                continue;
            };
            if let Some(strip) = mixer.get_mut(channel) {
                strip.notes_from = None;
                strip.key_from = None;
            }
            routes.push((
                channel,
                resolve(track.input.notes_from),
                resolve(track.input.key_from),
            ));
        }
        for (channel, notes, key) in routes {
            route_if_it_orders(mixer, channel, notes, |strip| &mut strip.notes_from);
            route_if_it_orders(mixer, channel, key, |strip| &mut strip.key_from);
        }
    }

    /// ⛔⛔ **TELL EACH CHANNEL WHICH STREAM SLOT DRAWS IT.**
    ///
    /// ▶ **Without this the graph has no player node and a placed clip is
    /// silent** — which is exactly what shipped through Phase 4.
    ///
    /// ⛔ **It lives here, beside [`apply`](Self::apply), because it is the
    /// other half of the same recipe.** It was written inside `main.rs`'s
    /// `reproject` and nowhere else, so anything that built a mixer from a
    /// project *without going through that command* got channels with no
    /// streams — and rendered silence. `bounce` is the first such caller, and it
    /// found this by rendering a song that measured zero.
    ///
    /// ⚠ That is the shape `publish_plan` already exists to prevent: a recipe
    /// written twice, where the second copy is missing a step. One function, two
    /// callers.
    pub fn wire_streams(&self, project: &Project, mixer: &mut Mixer, playback: &Playback) {
        for track in project.tracks() {
            let slot = playback.slot_of(track.id);
            if let Some(channel) = self
                .channel_of(track.id)
                .and_then(|channel| mixer.get_mut(channel))
            {
                channel.player = slot;
                // ⛔ **The same slot carries the notes** — TASK-053A's other
                // half. ⚠ One stream index per track, for both, so a track
                // cannot have its audio on one slot and its notes on another.
                channel.notes = slot;
            }
        }
    }

    /// ⛔ **Fills every channel's automation curve for the span ahead** —
    /// TASK-058, FR-021.
    ///
    /// ⛔ **Off the audio thread, always.** The curve is a fixed-size `Copy`
    /// value that crosses with the plan; this is where its breakpoints are
    /// worked out, from the project's own `automation::value_at` — so the
    /// drawing and the engine read one answer and cannot disagree (§ 5).
    ///
    /// ⚠ **The fader, and the strip's seven knobs** (see `automate_strip`) —
    /// and nothing else yet: pan, mute, sends and device parameters have lanes
    /// in the model and no node in the graph to move. Each is one more arm here
    /// when its node exists — and the model, the editor and the file already
    /// carry them, so nothing has to be redesigned for it.
    ///
    /// `from` and `to` are subticks, and `to` should be far enough ahead to
    /// cover until the next call.
    ///
    /// ⛔⛔ **Answers whether any strip's curve CHANGED** — ST1 / SP24. ▶ The
    /// playback worker rebuilt and republished the whole plan after every call,
    /// fifty times a second while the transport rolled, whether or not a single
    /// track had a lane — and every rebuild reset every device in the session.
    /// ⚠ "Changed" is judged by [`wavelyne_audio::automation::Curve::sounds_like`]:
    /// a flat lane re-anchored at a new playhead renders the same plan.
    /// ⚠ Not `#[must_use]`: a caller that only wants the curves filled may
    /// ignore it, and two tests do.
    pub fn automate(&self, project: &Project, mixer: &mut Mixer, from: u64, to: u64) -> bool {
        use wavelyne_audio::automation::{Curve, MAX_BREAKPOINTS};
        use wavelyne_audio::transport::SUBTICKS_PER_TICK;
        use wavelyne_project::automation::{value_at_with, AutomationTarget};

        let mut changed = false;
        for track in project.tracks() {
            let Some(channel) = self.channels.get(&track.id).copied() else {
                continue;
            };
            let Some(strip) = mixer.get_mut(channel) else {
                continue;
            };

            // ⛔⛔ **THE STRIP'S SEVEN KNOBS, WHERE THEIR LANES HOLD THEM** —
            // the owner's *"each … automatable"*. ⚠ Before the fader's lane,
            // whose `continue` below would otherwise skip them.
            changed |= automate_strip(track, project, strip, from);

            // ⚠ **`Off` means the curve is ignored** — the control stays where
            // the producer left it, which is what the mode is for.
            let lane =
                if track.automation_mode == wavelyne_project::automation::AutomationMode::Off {
                    None
                } else {
                    track
                        .automation
                        .iter()
                        .find(|lane| lane.target == AutomationTarget::Volume)
                };
            let Some(lane) = lane else {
                // ⚠ Cleared, not left: a lane a producer deleted must stop
                // moving the fader on the very next pass.
                changed |= strip.automation.is_some();
                strip.automation = None;
                continue;
            };

            // ⛔ **Built from scratch each pass, anchored AT `from`.** The
            // span always has a first point even when no automation point falls
            // inside it — and that point is at the span's own start, never at
            // subtick zero. ⚠ `Curve::flat` was used here and seeds at zero,
            // so the first segment ran from the beginning of the session to the
            // first real breakpoint and every sample of the block read a value
            // from almost the end of it. See `Curve::starting_at`.
            let curve = {
                // ⛔ **`value_at_with`, because a STAMP is automation too.** A
                // Kata a producer stamped is saved in the lane, drawn in the
                // panel and counted by the seam — and until this line it moved
                // no fader at all. `value_at` walks the lane's own points and
                // nothing else; `value_at_with` is *"the one function that
                // resolves the two"* and had no caller outside its tests. Trap
                // 10, found by the Phase Gate 5 review.
                let mut fresh = Curve::starting_at(
                    from,
                    value_at_with(lane, project.katas(), from / SUBTICKS_PER_TICK).unwrap_or(1.0),
                );
                // ⛔ **Every point inside the span becomes a breakpoint**, so a
                // step written as two points at one tick is still a step when it
                // is heard. Points are already in tick order — `check` refuses
                // any other kind — so they arrive in order here.
                for point in &lane.points {
                    let at = point.tick.saturating_mul(SUBTICKS_PER_TICK);
                    if at <= from || at > to {
                        continue;
                    }
                    // ⚠ Read through the stamps as well: a point under a
                    // stamp is overridden, and pushing its own value would make
                    // the curve jump back to the lane for one breakpoint.
                    let value =
                        value_at_with(lane, project.katas(), point.tick).unwrap_or(point.value);
                    if !fresh.push(at, value) {
                        break;
                    }
                }
                // ⛔ **A stamp needs breakpoints of its own.** A shape between
                // two of the lane's points has nothing to sample it, so the
                // curve would be a straight line through it. ⚠ Sampled at a
                // fixed number of steps across the span rather than at the
                // shape's own resolution: the span is one worker pass and the
                // curve holds `MAX_BREAKPOINTS`.
                if !lane.stamps.is_empty() {
                    let steps = MAX_BREAKPOINTS / 2;
                    for step in 1..steps {
                        let at = from + (to - from) * step as u64 / steps as u64;
                        let value = value_at_with(lane, project.katas(), at / SUBTICKS_PER_TICK)
                            .unwrap_or(1.0);
                        if !fresh.push(at, value) {
                            break;
                        }
                    }
                }
                // ⚠ And the value at the END, so the last segment is a ramp
                // rather than a hold followed by a jump in the next pass.
                if fresh.len() < MAX_BREAKPOINTS {
                    fresh.push(
                        to,
                        value_at_with(lane, project.katas(), to / SUBTICKS_PER_TICK).unwrap_or(1.0),
                    );
                }
                fresh
            };
            // ⛔ ST1: only a curve that would render differently asks for a plan.
            changed |= !strip
                .automation
                .as_ref()
                .is_some_and(|held| held.sounds_like(&curve));
            strip.automation = Some(curve);
        }
        changed
    }

    /// ⛔⛔ **ONLY THE STRIP'S SEVEN KNOBS, WHERE THEIR LANES HOLD THEM AT
    /// `at`** (subticks) — and whether any of them moved. CRR-2.
    ///
    /// ▶ [`Self::automate`] reads a knob's lane once per call — the fader gets
    /// a curve across the span, a knob gets one value — and a bounce called it
    /// once a beat: an echo throw a sixteenth long between two beats was not in
    /// the export at all. ⚠ So `bounce::render` calls this in between, at the
    /// live worker's cadence, on a song that has a lane on a strip knob (see
    /// [`has_strip_lanes`]). The same `automate_strip` the full sweep runs, so
    /// the two cannot read a lane differently.
    pub fn automate_strips(&self, project: &Project, mixer: &mut Mixer, at: u64) -> bool {
        let mut changed = false;
        for track in project.tracks() {
            let Some(channel) = self.channels.get(&track.id).copied() else {
                continue;
            };
            let Some(strip) = mixer.get_mut(channel) else {
                continue;
            };
            changed |= automate_strip(track, project, strip, at);
        }
        changed
    }

    /// ⛔ **The rack, as the front end draws it.**
    ///
    /// ⚠ **Values from the project, `audible` and the meter slot from the
    /// engine.** The solo rule — a soloed track inside a group, a muted
    /// ancestor beating a solo — is subtle enough that a second implementation
    /// would get it wrong, and the failure is silence when you press solo. The
    /// engine works it out; the project says what the buttons are.
    ///
    /// ⚠ **In the project's track order, master last.** One answer to "what
    /// order are the tracks in", shared by the rack, the arrangement's track
    /// headers and the file.
    #[must_use]
    pub fn state(&self, project: &Project, mixer: &Mixer, meter_channels: usize) -> MixerState {
        let mut strips: Vec<ChannelStrip> = project
            .tracks()
            .iter()
            .filter_map(|track| {
                let id = self.channels.get(&track.id).copied()?;
                Some(ChannelStrip {
                    id: id.0,
                    track_id: Some(track.id.to_string()),
                    parent_id: track.parent_id.map(|parent| parent.to_string()),
                    name: track.name.clone(),
                    kind: kind_name(track.kind).to_owned(),
                    gain_db: track.gain_db,
                    pan: track.pan,
                    // ⛔ Every track strip carries its knobs, groups included.
                    fx: Some(track.fx),
                    mute: track.muted,
                    solo: track.soloed,
                    audible: mixer.audible(id),
                    meter: meter_slot(mixer, id, meter_channels),
                    input: track.input.device_input,
                    monitor: track.monitor,
                    armed: track.armed,
                    // ⛔ What the engine was given, never only what the project
                    // names — A2-3's follow-up; see [`wired`].
                    notes_from: wired(
                        track.input.notes_from,
                        mixer.get(id).and_then(|strip| strip.notes_from),
                        |source| self.channels.get(&source).copied(),
                    )
                    .map(|source| source.to_string()),
                })
            })
            .collect();

        let master = mixer.master();
        strips.push(ChannelStrip {
            id: master.0,
            // ⛔ `None`: the master has no `Track` behind it. The front end reads
            // this to know which strip cannot be deleted or dragged.
            track_id: None,
            parent_id: None,
            name: mixer
                .get(master)
                .map_or_else(|| "Master".to_owned(), |channel| channel.name.clone()),
            kind: "master".to_owned(),
            gain_db: project.master_gain_db(),
            pan: project.master_pan(),
            // ⛔ TASK-423: the master's one knob is Granular (Handscore's master
            // had it); every other field is its resting default and the page
            // draws only Granular for the master.
            fx: Some(wavelyne_project::track::StripFx {
                granular: project.master_granular(),
                ..wavelyne_project::track::StripFx::default()
            }),
            mute: false,
            solo: false,
            audible: true,
            meter: meter_slot(mixer, master, meter_channels),
            input: None,
            monitor: false,
            armed: false,
            // ⛔ The master has no `Track` behind it and takes nobody's notes.
            notes_from: None,
        });
        MixerState { strips }
    }
}

/// Which meter slot draws a channel, if the bank reaches that far.
///
/// ⚠ **`None` past the end of the bank, not a slot that cannot move.** The bank
/// is fixed and the mixer is deliberately unbounded (FR-013), so a session with
/// more channels than slots has strips with nowhere to write. A strip that
/// renders no meter is honest; one frozen at −∞ is the Phase Gate 2 defect
/// reappearing at a higher number.
fn meter_slot(mixer: &Mixer, id: ChannelId, meter_channels: usize) -> Option<u32> {
    mixer
        .index_of(id)
        .filter(|index| *index < meter_channels)
        .and_then(|index| u32::try_from(index).ok())
}

/// ⛔⛔ **WHERE EACH OF THE STRIP'S KNOBS IS HELD BY ITS LANE, AT `at`** (in
/// subticks) — and whether that moved anything.
///
/// ⚠ **One value per sweep, not a curve.** The fader's lane becomes a curve
/// the `Gain` node reads per sample; a knob is a control on a running device,
/// moved by the swap and glided over 30 ms by the strip itself. So a knob
/// follows its lane at the sweep's rate — every pass of the playback worker
/// live, and every ~20 ms of song in a bounce (CRR-2, see
/// [`Projection::automate_strips`]) — which is what a hosted plugin's
/// automated control does too.
///
/// ⚠ A lane with nothing in it, a knob with no lane and a track in `Off` all
/// leave the knob where the producer put it — and a lane a producer deletes
/// lets go of its knob on the very next pass.
fn automate_strip(
    track: &wavelyne_project::Track,
    project: &Project,
    strip: &mut Channel,
    at: u64,
) -> bool {
    use wavelyne_audio::transport::SUBTICKS_PER_TICK;
    use wavelyne_project::automation::{value_at_with, AutomationMode, AutomationTarget};
    use wavelyne_project::track::StripFxField;

    let mut held = [None; wavelyne_dsp::strip::KNOBS];
    if track.automation_mode != AutomationMode::Off {
        for (slot, knob) in held.iter_mut().zip(StripFxField::ALL) {
            let target = AutomationTarget::for_strip(knob);
            if let Some(lane) = track.automation.iter().find(|lane| lane.target == target) {
                *slot = value_at_with(lane, project.katas(), at / SUBTICKS_PER_TICK)
                    .map(|value| f64::from(knob.at_lane(value)));
            }
        }
    }
    let moved = held != strip.fx_automation;
    strip.fx_automation = held;
    moved
}

/// ⛔ **Does any track carry a lane on one of the strip's knobs?** — whether a
/// bounce must read the knobs' lanes at the live cadence (CRR-2; see
/// [`Projection::automate_strips`]).
///
/// ⛔ **Only a lane that can move a knob.** A track whose automation is `Off`
/// moves nothing, and a bounce in shorter blocks is not bit-neutral across the
/// engine — so a song whose only strip lanes sit on `Off` tracks keeps the old
/// path, bit for bit (fix review, 2026-10-09).
#[must_use]
pub fn has_strip_lanes(project: &Project) -> bool {
    project.tracks().iter().any(|track| {
        track.automation_mode != wavelyne_project::automation::AutomationMode::Off
            && track
                .automation
                .iter()
                .any(|lane| lane.target.strip_fx().is_some())
    })
}

/// ⛔ **The project's seven knobs as the engine's** — the one conversion, in
/// `wavelyne_dsp::strip::PARAMS` order. ⚠ `f32` to `f64` is exact.
#[must_use]
pub fn strip_knobs(fx: &wavelyne_project::track::StripFx) -> wavelyne_dsp::strip::StripKnobs {
    let mut params = [0.0_f64; wavelyne_dsp::strip::KNOBS];
    for (value, knob) in params
        .iter_mut()
        .zip(wavelyne_project::track::StripFxField::ALL)
    {
        *value = f64::from(knob.get(fx));
    }
    wavelyne_dsp::strip::StripKnobs::from_params(params)
}

/// ⛔ **The track a route names, if the engine was given it** — A2-3's
/// follow-up.
///
/// ▶ The projection drops a note route or a key that closes a loop, and the
/// strip's *MIDI from* and the card's *Sidechain from* went on reading the
/// project's: a source named over an input that heard nothing. ⚠ So what is
/// drawn is what is wired: `given` is the strip's own route, and a route the
/// projection dropped, or one to a track that is gone, reads as none — and the
/// producer can choose again.
fn wired(
    named: Option<TrackId>,
    given: Option<ChannelId>,
    channel_of: impl Fn(TrackId) -> Option<ChannelId>,
) -> Option<TrackId> {
    named.filter(|&source| given.is_some() && channel_of(source) == given)
}

/// ⛔⛔ **THE KEY `track`'S PLUGINS ARE GIVEN, AS THE ENGINE IS GIVEN IT** —
/// A2-3's follow-up, for the rack card's *Sidechain from* ([`wired`]).
///
/// ⚠ Projected on a mixer of its own by the same [`Projection::apply`] the
/// session's mixer is, so the two cannot disagree about which key a loop
/// drops — and only for a track that names a key at all, so the ordinary
/// rack costs nothing more.
#[must_use]
pub fn wired_key(project: &Project, track: TrackId) -> Option<TrackId> {
    let named = project.track(track)?.input.key_from?;
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let given = projection
        .channel_of(track)
        .and_then(|channel| mixer.get(channel))
        .and_then(|strip| strip.key_from);
    wired(Some(named), given, |source| projection.channel_of(source))
}

/// Points one of `channel`'s routes at `source` — a note route or a key, as
/// `field` picks — and takes it off again if the mixer would then have no order.
fn route_if_it_orders(
    mixer: &mut Mixer,
    channel: ChannelId,
    source: Option<ChannelId>,
    field: fn(&mut Channel) -> &mut Option<ChannelId>,
) {
    if source.is_none() {
        return;
    }
    if let Some(strip) = mixer.get_mut(channel) {
        *field(strip) = source;
    }
    if !mixer.orders() {
        if let Some(strip) = mixer.get_mut(channel) {
            *field(strip) = None;
        }
    }
}

/// ⛔⛔ **WOULD FOLDING `track` INTO THE GROUP `parent` CLOSE A LOOP?** —
/// `/code-review`, Phase M2 (A2-3): the fold's half of `main.rs`'s
/// `route_closes_loop`.
///
/// ▶ Only the gestures that point a key or a note route asked the engine's
/// order. An 808 keyed from the group *Drums* and then folded into it: the
/// group waits on the 808 (its child) and the 808 on the group (its key), so
/// the mixer had no order, `to_graph` failed for the whole session, and every
/// export with it. ⛔ So the fold asks first, and is refused with a sentence.
///
/// ⚠ **Asked of the ENGINE'S OWN ORDER**, [`Mixer::orders`] — never of a second
/// walk over the project, which would one day disagree with it. ⚠ On a mixer
/// of its own, projected from `project`: [`Projection::apply`] has already
/// dropped any route of a file's that closes a loop, so only a loop THIS fold
/// closes is seen, and a file that arrived with one does not refuse every fold
/// after it. A loop of groups alone is `ops::set_track_parent`'s refusal.
#[must_use]
pub fn fold_closes_loop(project: &Project, track: TrackId, parent: TrackId) -> bool {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let (Some(child), Some(group)) = (projection.channel_of(track), projection.channel_of(parent))
    else {
        return false;
    };
    mixer.route(child, group).is_ok() && !mixer.orders()
}

/// ⛔⛔ **EVERY SAMPLER ON `mixer` HANDED ITS FILES, DECODED BEFORE THIS
/// ANSWERS** — R4-1's second round, M3's closeout (2026-10-31).
///
/// ▶ The projection reads a sampler's file from the cache alone (R4-1), and a
/// file it finds cold plays nothing until the `wavelyne-samples` worker has
/// decoded it and the app has planned again — a few seconds after a project
/// opens, an undo brings a file back or a peer's snapshot lands. ⛔ Every
/// offline render starts from a copy of the session's mixer (`main.rs`'s
/// `mixer_snapshot`), so an export or an audio drag made in those seconds
/// wrote the sampler as silence, and nothing said so. So the render warms
/// first — every file `project`'s devices name, decoded HERE — and each
/// sampler on its copy is handed what the cache now holds.
///
/// ⛔ **Never under the session's lock, on the window's thread or on the
/// audio thread**: it reads files. `bounce::render_hosted` is its caller, and
/// every road into that is a copy taken with the lock given back, on a thread
/// of the export's or the drag's own (`nothing_slow_holds_the_session.rs`).
///
/// ⚠ **The files and nothing else**: each stock slot keyed by one of
/// `project`'s devices gets that device's `decoded_slots`, and the copy's
/// solos, mutes and automation stay the caller's.
pub fn hear_every_file(project: &Project, projection: &Projection, mixer: &mut Mixer) {
    let cache = crate::samples::shared();
    let _ = cache.warm(&cache.wanted(project));
    for track in project.tracks() {
        let Some(strip) = projection
            .channel_of(track.id)
            .and_then(|channel| mixer.get_mut(channel))
        else {
            continue;
        };
        for device in track
            .chain
            .devices
            .iter()
            .filter(|device| device.samples.iter().any(Option::is_some))
        {
            let key = Some(device.id.to_bytes());
            for slot in strip
                .instrument
                .iter_mut()
                .chain(&mut strip.notes_chain)
                .chain(&mut strip.chain)
            {
                if let ChainSlot::Stock(stock) = slot {
                    if stock.key == key {
                        stock.samples = cache.decoded_slots(project, device);
                    }
                }
            }
        }
    }
}

/// Writes one project track onto the channel that draws it.
fn write_strip(
    strip: &mut Channel,
    project: &Project,
    track: &wavelyne_project::Track,
    kind: ChannelKind,
) {
    strip.kind = kind;
    strip.name.clone_from(&track.name);
    strip.gain_db = track.gain_db;
    strip.pan = track.pan;
    // ⛔⛔ TASK-393B: **which side of the Audio ↔ MIDI balance the track is
    // on** — an audio track or a MIDI track; a group and the master on neither.
    // ⚠ The side alone: how far the slider is never reaches the mixer, only
    // the live plan (`wavelyne_audio::balance`), so an export built from this
    // mixer plays every track at its own fader.
    strip.balance = balance_side(track.kind);
    // ⛔⛔ **THE STRIP'S OWN SEVEN EFFECTS** — Flipcopy's knob grid, from the
    // project to the engine. ⚠ A group strip carries them too: a bus is a real
    // strip. The master never does — it has no `Track` behind it to carry any.
    strip.fx = strip_knobs(&track.fx);
    strip.mute = track.muted;
    strip.solo = track.soloed;
    strip.input = track.input.device_input;
    // ⚠ **`notes_from` is NOT written here** — TASK-088C. It names another
    // track, and a track can name one that comes after it in the draw order, so
    // it belongs in `apply`'s second pass beside the parent routing. Writing it
    // in this pass would silently drop every route that pointed forwards.
    strip.monitor = track.monitor;
    // ⛔ **So the engine can meter what an armed track is capturing.** See
    // `wavelyne_audio::mixer::Channel::armed`: it changes the meter and nothing
    // else, and it is projected here because arming is the project's answer.
    strip.armed = track.armed;
    // ⛔ **This is where plugin-delay compensation gets its numbers** —
    // TASK-072. The chain's declared latency becomes the channel's, and
    // `Mixer::to_graph` levels every summing point against it.
    //
    // ⛔ **The whole chain, not the enabled part.** Bypass keeps a device
    // loaded and keeps its delay in the graph, because a bypass that changed
    // the track's delay would move every other track relative to it —
    // `wavelyne_project::chain` says the same thing from the other side.
    //
    // ⚠ Saturating rather than wrapping — see [`latency_of`].
    //
    // ⛔ **Only the devices the GRAPH DOES NOT RUN** — Phase 7. A stock device
    // is rendered by `Mixer::to_graph`, which asks the device it built what its
    // latency is; counting the project's figure for the same device here as
    // well would compensate it twice, and a track would drift late by its own
    // chain. `wavelyne_audio::mixer::Channel::device_latency` says the same thing
    // from the other side.
    strip.device_latency = latency_of(
        track
            .chain
            .devices
            .iter()
            // ⚠ **A group's switch does not change the track's DELAY**, for the
            // reason bypass does not: a compensation that moved when somebody
            // switched a group off would move every other track relative to
            // this one. So a silenced device is still counted here — it is the
            // devices the GRAPH DOES NOT RUN that this sum is about, and a
            // silenced one has just joined them.
            .filter(|device| !is_rendered(device) || groups::silenced_by_group(track, device)),
    );

    // ⛔⛔ **THE STOCK DEVICES, HANDED TO THE ENGINE** — Phase 7, and this is
    // the line that makes `wavelyne-dsp` audible in the shipped application.
    //
    // ⚠ **Enabled only.** `chain::set_enabled` keeps a bypassed device loaded
    // and keeps its latency in the compensation — that is deliberate, because a
    // bypass that changed the track's delay would move every other track
    // relative to it — so the latency above counts the whole chain and this
    // list carries only what should cost CPU.
    // ⛔ **The chain is SPLIT the way § 2.4a splits it.** `Note* Instrument?
    // Audio*` — so the instrument goes on the node that drains the notes, where
    // the sound starts, and only the audio effects are inserts after the sum.
    // Putting the instrument in the insert list would have made it an effect
    // fed by silence.
    //
    // ⛔⛔ **AND THE HOSTED ONES, WHICH THIS LOOP USED TO `continue` PAST.**
    //
    // ▶ **That one `continue` is why no VST 3 or CLAP had ever processed a
    // block of audio in this product.** The plugin loaded, activated, reported
    // its latency and opened its editor; then the strip was projected, its
    // hosted devices were skipped here, and what the producer heard was the
    // track without their plugin on it. The mechanism was complete and nothing
    // called it — the eighth time this project has found that exact shape.
    let mut instrument = None;
    let mut notes = Vec::new();
    let mut audio = Vec::new();
    // ⛔⛔ **A DEVICE IN A SWITCHED-OFF GROUP IS SILENT** — TASK-102, and it is
    // the owner's one dot: *"just one dot that fills and is hollow when it is on
    // and off for the entire group."*
    //
    // ⚠ **The group's switch and the device's own are two different things**,
    // and both are READ here rather than one being written over the other — so a
    // producer who switches a group off and on again gets back the one device
    // inside it they had bypassed on purpose. ▶ `groups::silenced_by_group` is
    // the only place that question is answered.
    for device in track
        .chain
        .devices
        .iter()
        .filter(|device| device.enabled && !groups::silenced_by_group(track, device))
    {
        let slot = chain_slot(project, device);
        match device.domain {
            Domain::Instrument => instrument = Some(slot),
            Domain::Audio => audio.push(slot),
            // ⛔ **Note devices go on the NOTE chain** — Phase 7, and until it
            // existed they were dropped here with a comment saying so. They run
            // inside `NodeKind::Instrument`, between the arrangement's notes and
            // the instrument that voices them; putting one in the audio chain
            // would make an arpeggiator an effect on the sound it was supposed
            // to produce.
            Domain::Note => notes.push(slot),
        }
    }
    strip.instrument = instrument;
    strip.notes_chain = notes;
    strip.chain = audio;
}

/// ⛔ **One device as the engine's chain slot** — a stock device with its controls, its own data
/// and its files, or a hosted plugin by its device's id. ⚠ Shared by every track's chain and,
/// since TASK-420, the master's.
fn chain_slot(project: &Project, device: &wavelyne_project::track::Device) -> ChainSlot {
    match &device.kind {
        DeviceKind::Stock { type_id } => StockSlot {
            type_id: type_id.clone(),
            params: device.params.clone(),
            // ⛔ TASK-378: its own data — an `Wavelyne Modelled Synth`'s drawn envelopes.
            state: device.state.clone(),
            // ⛔⛔ TASK-380D: the files a sampler plays, decoded once by the
            // app (`samples::decoded_slots`, the planning thread, never the
            // audio thread) and handed to the device as it is built. ⚠ An
            // `Arc` each, so a projection fifty times a second copies none.
            samples: crate::samples::decoded_slots(project, device),
            // ⛔ ST1: the device's own id, so the engine carries the running
            // device (its tail, its voices) across a plan rebuild.
            key: Some(device.id.to_bytes()),
        }
        .into(),
        // ⚠ **Keyed by the DEVICE's id, not the plugin's.** The same reverb
        // twice on one track is two instances with two states, and
        // `Plugins::hosted` in `src-tauri` is keyed the same way for the
        // same reason. ⛔ The name is carried so a plan printed into a crash
        // report says "Pro-Q 3" rather than a UUID.
        DeviceKind::Vst3 { identity } | DeviceKind::Clap { identity } => HostedSlot {
            key: device.id.to_bytes(),
            name: identity.name.clone(),
            // ⛔ **What the FILE remembers**, which is what a machine
            // without this plugin has to compensate by. A loaded one is
            // asked directly — see `HostedSlot::latency`.
            latency: device.latency_samples,
        }
        .into(),
    }
}

/// ⚠ **The project's recorded latency of `devices`, summed** — a track's chain
/// and, since TASK-420, the master's. Saturating rather than wrapping: the
/// project's `u64` is bounded at the file's end, and a corrupt one must not
/// become a small delay.
fn latency_of<'a>(devices: impl Iterator<Item = &'a wavelyne_project::track::Device>) -> u32 {
    u32::try_from(
        devices
            .map(|device| u64::from(device.latency_samples))
            .sum::<u64>(),
    )
    .unwrap_or(u32::MAX)
}

/// Whether this device is one the render graph builds and runs itself.
///
/// ⚠ A stock device this build does not have — one of the sixty that are
/// declared, or a name from a later version — is NOT rendered, so its recorded
/// latency still counts. That is the missing-device placeholder keeping its
/// place in the compensation, exactly as a missing plugin does.
///
/// ⛔⛔ **A HOSTED PLUGIN IS ACCOUNTED FOR BY THE GRAPH NOW, EITHER WAY.**
/// `Mixer::to_graph_hosting` asks a loaded plugin what its latency really is,
/// and falls back to `HostedSlot::latency` — the figure this file remembers —
/// when the plugin is not on this machine. So a hosted device counts as
/// *rendered* here whether or not it loaded, and adding the project's figure to
/// `device_latency` as well would compensate the same plugin twice and drag the
/// track late by its own chain.
///
/// ⚠ **One function decides, rather than two that have to agree.** Whether a
/// sandbox is loaded is known only to `src-tauri`, and threading that answer
/// into the projection would mean this function and `to_graph_hosting` could
/// disagree about one plugin — which is a mix that drifts for a reason nothing
/// on screen can show.
fn is_rendered(device: &wavelyne_project::track::Device) -> bool {
    if !device.enabled {
        return false;
    }
    match &device.kind {
        // ⛔⛔ **A LOOKUP, NOT A CONSTRUCTION.**
        //
        // ⛔ This line read `registry::build(type_id, 48_000.0, 512).is_some()`
        // — it built the entire instrument, primed all 32 of its voices, asked
        // whether the `Option` was `Some`, and threw it away. ⚠ **1,143 ms**,
        // measured in the shipped build, inside `Projection::apply`, which runs
        // on every reprojection — so every edit and every poll paid for it. It
        // is the whole of the freeze the owner reported.
        DeviceKind::Stock { type_id } => wavelyne_dsp::registry::is_buildable(type_id),
        DeviceKind::Vst3 { .. } | DeviceKind::Clap { .. } => true,
    }
}

/// ⛔ **Which side of the Audio ↔ MIDI balance a track of this kind is on** —
/// TASK-393B (owner, 2026-11-02: *the project's audio tracks against its MIDI
/// tracks*). ⚠ A bus and the master are on neither: the slider blends tracks,
/// and a group already hears its children's.
#[must_use]
pub const fn balance_side(kind: TrackKind) -> Option<wavelyne_audio::balance::Side> {
    match kind {
        TrackKind::Audio => Some(wavelyne_audio::balance::Side::Audio),
        TrackKind::Midi => Some(wavelyne_audio::balance::Side::Midi),
        TrackKind::Group | TrackKind::Master => None,
    }
}

/// What a project track becomes in the engine's rack.
///
/// ⚠ A project **can** carry a `Master`-kind track — nothing in the interface
/// creates one, but a file is untrusted input and a template could name one.
/// It is projected as a group rather than skipped: a track with no strip is
/// invisible and inaudible for a reason nothing on screen can show, and the
/// engine already has exactly one master of its own.
const fn channel_kind(kind: TrackKind) -> ChannelKind {
    match kind {
        TrackKind::Audio | TrackKind::Midi => ChannelKind::Track,
        TrackKind::Group | TrackKind::Master => ChannelKind::Group,
    }
}

/// What the front end switches on. ⚠ Named rather than numbered — a UI
/// switching on `2` is a UI whose meaning lives in two files.
///
/// ⚠ **The one copy of the four words.** `arrangement::view` and the pattern
/// rack put the same words on the wire, so a strip, a timeline and a rack never
/// disagree about what a track is.
pub(crate) const fn kind_name(kind: TrackKind) -> &'static str {
    match kind {
        TrackKind::Audio => "audio",
        TrackKind::Midi => "midi",
        TrackKind::Group => "group",
        TrackKind::Master => "master",
    }
}

/// ⛔ **A solo press, as one operation.**
///
/// A plain click makes this the only soloed track; `Ctrl`/`Cmd`-click adds it to
/// or removes it from the set. ⚠ **Both are one operation with as many edits as
/// there are tracks whose flag moved**, because pressing solo is one gesture —
/// and one undo press has to put the whole rack back, not un-solo the tracks one
/// at a time in the order they happened to be in.
#[must_use]
pub fn solo_gesture(
    project: &Project,
    track: TrackId,
    additive: bool,
) -> (OpKind, Vec<wavelyne_project::Edit>) {
    let wanted = !project.track(track).is_some_and(|found| found.soloed);
    let mut edits = Vec::new();
    for other in project.tracks() {
        let should = if other.id == track {
            wanted
        } else if additive {
            other.soloed
        } else {
            // ⛔ Exclusive: everything else goes out.
            false
        };
        if should != other.soloed {
            edits.extend(ops::set_track_flag(other.id, TrackField::Soloed, should).1);
        }
    }
    (OpKind::Mix, edits)
}

/// ⛔ **`track` soloed alone, as one operation** — every other solo out, this
/// one in, whatever was soloed (S1-1, the M3 review: the stage's *Backing*
/// turned off, `src/stage/backing.ts`).
///
/// ⚠ **Not a press.** A press on a track soloed beside others lets it go and
/// clears every solo ([`solo_gesture`]), so soloing it alone from there took
/// two presses: two undo steps, and a refused second press left nothing
/// soloed. This sets the set. Alone already, it changes nothing.
///
/// # Errors
/// ⛔ A track the project no longer has (F2-9, M3's closeout round two): it
/// cleared every solo and soloed nothing, in silence — a stage still following
/// a track a peer had just removed took every other solo out with it.
pub fn solo_alone_gesture(
    project: &Project,
    track: TrackId,
) -> Result<(OpKind, Vec<wavelyne_project::Edit>), String> {
    if project.track(track).is_none() {
        return Err("that track is not in the project any more".to_owned());
    }
    let mut edits = Vec::new();
    for other in project.tracks() {
        let should = other.id == track;
        if should != other.soloed {
            edits.extend(ops::set_track_flag(other.id, TrackField::Soloed, should).1);
        }
    }
    Ok((OpKind::Mix, edits))
}

/// ⛔ **Arming a track, as one operation.**
///
/// ⚠ **One armed track at Phase 2**, and that is a property of the engine: `Arm`
/// is a single tap, so arming a second track has to disarm the first. Doing it
/// in one operation is what makes one undo press restore the rack exactly as it
/// was — including the track that got disarmed on the way.
#[must_use]
pub fn arm_gesture(
    project: &Project,
    track: TrackId,
    armed: bool,
) -> (OpKind, Vec<wavelyne_project::Edit>) {
    let mut edits = Vec::new();
    for other in project.tracks() {
        let should = other.id == track && armed;
        if should != other.armed {
            edits.extend(ops::set_track_flag(other.id, TrackField::Armed, should).1);
        }
    }
    (OpKind::Mix, edits)
}

/// The track that is armed, if one is.
#[must_use]
pub fn armed_track(project: &Project) -> Option<TrackId> {
    project
        .tracks()
        .iter()
        .find(|track| track.armed)
        .map(|track| track.id)
}

/// ⛔⛔ **WHY RECORD MAY NOT START, IF IT MAY NOT** — TASK-393A: the armed
/// track is locked.
///
/// ▶ A take — audio or notes — becomes a clip on the armed track when Stop is
/// pressed, and a commit refuses a clip on a locked track. ⚠ Asked BEFORE the
/// take is opened, so a performance is never recorded only to be refused at
/// the end: the producer is told at the press, in the model's own refusal (its
/// catalog key and the track's name, R6), and nothing rolls. ⛔⛔ And a lock
/// that arrives mid-take does not refuse it at Stop: the take lands on the
/// track Record was pressed on (R2, `Session::commit_take`).
#[must_use]
pub fn record_refusal(project: &Project) -> Option<String> {
    project
        .track(armed_track(project)?)?
        .lock_refusal()
        .map(|refusal| refusal.to_string())
}

/// ⛔⛔ **THE SPAN A RECORDING IS ALLOWED TO WRITE INTO**, in subticks, or
/// `None` for a track with nothing drawn on it.
///
/// ▶ **Owner instruction, 2026-08-29:** *"draw in a blank audio clip that i can
/// use to fill with a recording in a loop so that you don't go over that loop
/// point or the end of the audio clip when recording."*
///
/// ⛔ **`wavelyne_audio::record::Punch` has existed since Phase 2 and NOTHING HAS
/// EVER SET ONE.** `should_write` reads it on the audio thread, refuses every
/// frame outside it, and has its own tests; `Arm::set_punch` had no callers
/// anywhere in the product. ⚠ **Sixth instance of this project's signature
/// defect** — a whole mechanism, correct, with nothing calling it — and the
/// gate that finds it is the same one every time: *what would a producer
/// actually press?*
///
/// ## ⚠ The earliest blank clip, and only one
///
/// A track may carry several drawn spans. The punch is a single range in the
/// engine, so this answers **the first one at or after `from`** — the one a
/// producer is about to record into, rather than the union of all of them,
/// which would arm a punch across a gap they deliberately left.
///
/// ⛔ **A blank clip that is already behind the playhead is not offered**, or
/// arming a track would silently punch into a span recorded past an hour ago.
#[must_use]
pub fn punch_span(project: &Project, track: TrackId, from_tick: u64) -> Option<(u64, u64)> {
    project
        .clips_on(track)
        .into_iter()
        .filter(|clip| clip.content.is_blank())
        // ⚠ Its END, so a span the playhead is already inside still counts —
        // punching in halfway through a drawn bar is ordinary.
        .filter(|clip| clip.start_tick + clip.length_ticks > from_tick)
        .min_by_key(|clip| clip.start_tick)
        .map(|clip| (clip.start_tick, clip.start_tick + clip.length_ticks))
}

/// ⛔⛔ **THE ARRANGEMENT, AS THE DEVICES THAT READ IT NEED IT.**
///
/// ▶ **This function is what makes Phase 7's headline claim true.**
/// `wavelyne_dsp::device::Lookahead` — *"a plugin is told where the playhead is
/// and never what is ahead of it"* — was never filled in by anything, so
/// `Wavelyne Section Compressor`, `Wavelyne Smart Gate` and `Wavelyne Ducking Delay` read all-`None` every block and were an
/// ordinary compressor, gate and delay with a dead Look Ahead control. ⚠ Every
/// gate stayed green because every gate hand-built its own `Lookahead`; not one
/// asked whether a device ever *received* one.
///
/// ⛔ **In the audio mixer's CHANNEL order**, because that is the index a
/// `NodeKind::Device` carries. ⚠ A track with no channel contributes nothing
/// rather than shifting every later track's future by one — which is the bug a
/// parallel array invites and the reason the channel index is looked up rather
/// than counted.
///
/// ⚠ **Off the audio thread**, and it allocates freely: it runs when the
/// arrangement changes, not per block.
#[must_use]
pub fn arrangement_index(
    project: &Project,
    projection: &Projection,
    mixer: &Mixer,
) -> ArrangementIndex {
    // ⛔ **Sections are the project's markers**, shared by every track — a
    // section boundary is a property of the song rather than of a lane.
    let mut sections: Vec<u64> = project.markers().iter().map(|marker| marker.tick).collect();
    sections.sort_unstable();
    sections.dedup();
    sections.truncate(MAX_POSITIONS);

    let mut tracks = vec![TrackAhead::default(); mixer.channels().len()];
    for track in project.tracks() {
        let Some(index) = projection
            .channel_of(track.id)
            .and_then(|channel| mixer.index_of(channel))
        else {
            continue;
        };
        let Some(slot) = tracks.get_mut(index) else {
            continue;
        };

        // ⛔⛔ **IA10 — A MUTED CLIP IS NOT AHEAD OF ANYTHING.** `Wavelyne Smart Gate`, `Wavelyne Range Avoid`
        // and `Wavelyne MIDI Modulator` read this index, and a muted clip is silent: a gate opened
        // for it reacts to music nobody hears. ⚠ Its notes go too, through
        // `clipwindow::placed_notes` below.
        let clips: Vec<&wavelyne_project::clip::Clip> = project
            .clips_on(track.id)
            .into_iter()
            .filter(|clip| !clip.muted)
            .collect();
        let mut starts: Vec<u64> = clips.iter().map(|clip| clip.start_tick).collect();

        // ⛔ **Note-ONs, in absolute project ticks.** A note lives in a
        // *source*, whose ticks are relative to the pattern; a placement puts it
        // on the timeline. ⚠ Getting that conversion wrong would make `Wavelyne Smart Gate`
        // open at the right offset into the wrong bar.
        let mut note_ons: Vec<u64> = Vec::new();
        // ⛔⛔ **AND THE SPANS, because `Wavelyne Range Avoid` asks what is SOUNDING.**
        //
        // ▶ A note-on says a note began; it does not say the note is still
        // going. § 2 asks `Wavelyne Range Avoid` for *"the pitch set every watched track is
        // sounding"*, which is a question about spans — so both ends of every
        // note are collected here and swept into change points below.
        let mut edges: Vec<(u64, u8, bool)> = Vec::new();
        let mut strikes: Vec<(u64, u8)> = Vec::new();
        for clip in &clips {
            // ⛔⛔ **SP2 / IA10 — THROUGH THE ONE PLACEMENT RULE.** This loop
            // wrote its own, and it left out the transposition: `Wavelyne Range Avoid` was told
            // a clip moved up a fifth was still sounding the pattern's pitch, and
            // ducked against notes nobody played. `clipwindow::placed_notes`
            // applies the trim, the clip's end, the transposition and the mute
            // exactly as the playback worker does.
            for placed in crate::clipwindow::placed_notes(project, clip) {
                let (at, note) = (placed.on_tick, placed.note);
                note_ons.push(at);
                // ⛔ **The velocity beside the tick**, for `Wavelyne MIDI Modulator`. ⚠ Kept in
                // step with `note_ons` below, where the pair is sorted and
                // deduplicated together — sorting one and not the other would
                // give every note somebody else's velocity, which is the kind
                // of wrong that still sounds like music.
                strikes.push((at, note.velocity));
                // ⚠ **Clipped to the clip**, not to the note — `off_tick` is:
                // a note running past the end of a trimmed clip stops when the
                // clip does, which is what a producer hears.
                edges.push((at, placed.pitch, true));
                edges.push((placed.off_tick, placed.pitch, false));
            }
            if note_ons.len() > MAX_POSITIONS {
                break;
            }
        }

        starts.sort_unstable();
        starts.dedup();
        note_ons.sort_unstable();
        note_ons.dedup();
        // ⛔⛔ **THE VELOCITIES, IN THE SAME ORDER AS `note_ons`.**
        //
        // ⚠ `note_ons` is deduplicated — two notes of a chord share a tick —
        // so the velocities have to be reduced the same way. The **hardest**
        // note at a tick is the one that speaks for it: a chord is as loud as
        // its loudest voice, and a mean would make a chord quieter than the
        // single note that ends it.
        strikes.sort_unstable();
        let mut velocities: Vec<u8> = Vec::with_capacity(note_ons.len());
        let mut at = 0;
        for tick in &note_ons {
            let mut hardest = 0;
            while at < strikes.len() && strikes[at].0 < *tick {
                at += 1;
            }
            while at < strikes.len() && strikes[at].0 == *tick {
                hardest = hardest.max(strikes[at].1);
                at += 1;
            }
            velocities.push(hardest);
        }
        // ⛔⛔ **THE OCCUPANCY TIMELINE**, swept from the note edges.
        //
        // ▶ **A running count per pitch, not a set of booleans.** Two notes of
        // the same pitch overlapping is ordinary — a sustained chord with a
        // repeated top note — and a set would have the first note's end switch
        // the pitch off while the second was still sounding. ⚠ The count is
        // what makes overlaps right, and it is why this is not three lines.
        edges.sort_unstable_by_key(|(tick, pitch, on)| (*tick, *pitch, !*on));
        let mut sounding = [0_u16; 128];
        let mut occupancy: Vec<(u64, PitchSet)> = Vec::new();
        let mut at = 0;
        while at < edges.len() {
            let tick = edges[at].0;
            // ⚠ Every edge at this tick, before the set is written: a note
            // ending exactly where another begins must not flicker.
            while at < edges.len() && edges[at].0 == tick {
                let (_, pitch, on) = edges[at];
                let slot = usize::from(pitch).min(127);
                if on {
                    sounding[slot] = sounding[slot].saturating_add(1);
                } else {
                    sounding[slot] = sounding[slot].saturating_sub(1);
                }
                at += 1;
            }
            let mut set = PitchSet::new();
            for (pitch, count) in sounding.iter().enumerate() {
                if *count > 0 {
                    #[allow(clippy::cast_possible_truncation)]
                    set.insert(pitch as u8);
                }
            }
            // ⚠ A change point that changes nothing is dropped: a binary search
            // over duplicates is slower and answers the same thing.
            if occupancy.last().map(|(_, last)| *last) != Some(set) {
                occupancy.push((tick, set));
            }
            if occupancy.len() > MAX_POSITIONS {
                break;
            }
        }

        // ⛔ **Cut short rather than unbounded, and it SAYS it was cut short.**
        // A device that stopped looking ahead two thirds of the way through a
        // long song would work in the verse and not in the outro, which is the
        // kind of failure nobody reports as a bug.
        let exhausted = starts.len() > MAX_POSITIONS
            || note_ons.len() > MAX_POSITIONS
            || occupancy.len() > MAX_POSITIONS;
        starts.truncate(MAX_POSITIONS);
        note_ons.truncate(MAX_POSITIONS);
        // ⛔ **Truncated with it, not after it.** The two are read by index in
        // `fill_pulse`; a velocities list longer than its note-ons is harmless
        // and one shorter is silently wrong, so they are cut together and
        // `the_velocities_line_up_with_the_note_ons` says so.
        velocities.truncate(note_ons.len());
        occupancy.truncate(MAX_POSITIONS);

        slot.clip_starts = starts.into_boxed_slice();
        slot.note_ons = note_ons.into_boxed_slice();
        slot.velocities = velocities.into_boxed_slice();
        slot.occupancy = occupancy.into_boxed_slice();
        slot.exhausted = exhausted;
    }

    // ⛔ **How loud each section is, from the gains a producer SET.** ⚠ Not a
    // measurement — see `wavelyne_audio::arrangement`'s header for why nothing
    // short of rendering the section knows its loudness, and why this is still
    // worth having.
    let section_levels = sections
        .iter()
        .map(|start| section_level_db(project, *start))
        .collect::<Vec<f64>>();

    ArrangementIndex {
        // ⛔ **The project's seed, carried with its arrangement.** Six note
        // devices read `context.seed` and it was always zero — see
        // `wavelyne_audio::arrangement::ArrangementIndex::seed`.
        seed: project.settings().seed,
        sections: sections.into_boxed_slice(),
        section_levels: section_levels.into_boxed_slice(),
        tracks: tracks.into_boxed_slice(),
    }
}

/// ⛔ **The mean clip gain across every track at `tick`**, in decibels.
///
/// ⚠ **A level a producer set, not one anything measured.** It moves in the
/// right direction for the case `Wavelyne Section Compressor` exists for — a chorus whose clips are
/// pushed up — and says nothing at all about a chorus that is louder because it
/// was played harder. Stated here rather than left to be discovered from a
/// compressor that did not move.
fn section_level_db(project: &Project, tick: u64) -> f64 {
    let mut total = 0.0;
    let mut count = 0_u32;
    for track in project.tracks() {
        for clip in project.clips_between(track.id, tick, tick.saturating_add(1)) {
            if clip.muted {
                continue;
            }
            total += f64::from(clip.gain_db);
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        total / f64::from(count)
    }
}

/// ⛔ **The track selection moves to the NEXT one when a track is deleted** —
/// owner's requirement, TASK-045C.
///
/// ⚠ The next one *in the order the rack draws*, which is the project's track
/// order — so the strip that slides into the deleted one's place is the one that
/// ends up selected, which is what the eye expects. Falling back to the previous
/// track when the last one was deleted, and to nothing when the rack is empty.
#[must_use]
pub fn selection_after_removing(project: &Project, removed: TrackId) -> Option<TrackId> {
    let order: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();
    let at = order.iter().position(|id| *id == removed)?;
    order
        .get(at + 1)
        .or_else(|| at.checked_sub(1).and_then(|previous| order.get(previous)))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::track::Track;

    fn project_with(kinds: &[(TrackKind, &str)]) -> (Project, Vec<TrackId>) {
        let mut project = Project::new(AuthorId::new(), "Rack", 0);
        let mut ids = Vec::new();
        for (at, (kind, name)) in kinds.iter().enumerate() {
            let track = Track::new(*kind, *name);
            ids.push(track.id);
            project
                .commit(ops::add_track(track), at as i64)
                .expect("the track is valid")
                .expect("and it changed something");
        }
        (project, ids)
    }

    #[test]
    fn a_midi_track_with_no_notes_of_its_own_is_said_to_play_none() {
        // ⛔ **The review of B-1** (2026-10-30). The engine declares a hosted
        // instrument's note bus late only when nothing but that instrument
        // puts notes on it (`Channel::plays_own_notes`) — MIDI Master alone on
        // an empty MIDI track. The engine cannot see clips, so the projection
        // says it; left at its default, the generator's part played a block
        // late on every track that read it.
        let (mut project, ids) =
            project_with(&[(TrackKind::Midi, "Generator"), (TrackKind::Midi, "Keys")]);
        let source = wavelyne_project::source::MidiSource::empty("Verse", 3_840);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 10)
            .expect("a source")
            .expect("changed");
        project
            .commit(ops::place_pattern(ids[1], source_id, 0, 3_840, "Verse"), 11)
            .expect("a clip")
            .expect("changed");

        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);
        let plays = |name: &str| {
            mixer
                .channels()
                .iter()
                .find(|channel| channel.name == name)
                .map(|channel| channel.plays_own_notes)
        };
        assert_eq!(
            plays("Generator"),
            Some(false),
            "⛔ an empty track was said to play notes"
        );
        assert_eq!(
            plays("Keys"),
            Some(true),
            "a track with a MIDI clip plays its own"
        );
    }

    // ───────────────────────────────────────────────────────────────────
    // ⛔⛔ THE HOSTED DEVICES THIS LOOP USED TO DROP — TASK-088D
    // ───────────────────────────────────────────────────────────────────

    /// One device on a chain, of either kind.
    fn a_device(
        kind: DeviceKind,
        domain: Domain,
        latency: u32,
    ) -> wavelyne_project::track::Device {
        wavelyne_project::track::Device {
            id: wavelyne_project::id::DeviceId::new(),
            kind,
            domain,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: latency,
        }
    }

    /// ⛔ Points `track`'s notes at `source`, through the project's own gesture.
    fn route_notes(project: &mut Project, track: TrackId, source: Option<TrackId>) {
        let mut replacement = project.track(track).expect("the track is there").clone();
        replacement.input.notes_from = source;
        project
            .commit(ops::replace_track(replacement), 99)
            .expect("the gesture is valid")
            .expect("and it changed something");
    }

    /// ⛔ Puts `devices` on `track`, through the project's own gesture — so the
    /// gate exercises the same path a producer's drag does rather than a
    /// hand-built model the real code would never see.
    fn with_chain(
        project: &mut Project,
        track: TrackId,
        devices: Vec<wavelyne_project::track::Device>,
    ) {
        for (at, device) in devices.into_iter().enumerate() {
            let found = project.track(track).expect("the track is there");
            let gesture = wavelyne_project::chain::add_device(found, device, at)
                .expect("the chain accepts it");
            project
                .commit(gesture, at as i64)
                .expect("the gesture is valid")
                .expect("and it changed something");
        }
    }

    /// A VST 3 that calls itself `name`.
    fn a_plugin(name: &str, latency: u32) -> wavelyne_project::track::Device {
        a_device(
            DeviceKind::Vst3 {
                identity: wavelyne_project::track::PluginIdentity {
                    uid: "com.example.nova".to_owned(),
                    name: name.to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1.0".to_owned(),
                },
            },
            Domain::Audio,
            latency,
        )
    }

    /// ⛔⛔ **A HOSTED PLUGIN ON A TRACK REACHES THE ENGINE'S STRIP.**
    ///
    /// ▶ **The single `continue` this gate exists for.** `write_strip` opened
    /// its projection loop with `let DeviceKind::Stock { type_id } =
    /// &device.kind else { continue };`, so every VST 3 and CLAP a producer put
    /// on a track was dropped here without a word — and no hosted plugin had
    /// ever processed one block of audio in this product. Everything upstream
    /// was green: it scanned, loaded, activated, reported its latency and opened
    /// its editor.
    #[test]
    fn a_hosted_plugin_on_a_track_reaches_the_strip() {
        let (mut project, tracks) = project_with(&[(TrackKind::Audio, "Vox")]);
        let track = tracks[0];
        with_chain(&mut project, track, vec![a_plugin("Nova", 512)]);

        let mut mixer = Mixer::new();
        let mut bridge = Projection::default();
        bridge.apply(&project, &mut mixer);

        let strip = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Vox")
            .expect("the track has a strip");
        assert_eq!(
            strip.chain.len(),
            1,
            "the hosted plugin was dropped out of the strip"
        );
        match &strip.chain[0] {
            ChainSlot::Hosted(hosted) => {
                assert_eq!(hosted.name, "Nova", "the plugin lost its name on the way");
                assert_eq!(
                    hosted.latency, 512,
                    "the delay the file remembers did not reach the strip, so a machine                      without this plugin would let the track drift"
                );
            }
            ChainSlot::Stock(stock) => {
                panic!("a VST 3 was projected as one of Wavelyne's own: {stock:?}");
            }
        }
    }

    /// ⛔ **Both kinds, in the order the producer put them in.**
    ///
    /// ⚠ A hosted reverb before a stock EQ is not the same sound as after it.
    /// Two parallel lists would keep every device and lose the only thing that
    /// makes a chain a chain.
    #[test]
    fn the_two_kinds_keep_their_order_on_the_strip() {
        let (mut project, tracks) = project_with(&[(TrackKind::Audio, "Gtr")]);
        with_chain(
            &mut project,
            tracks[0],
            vec![
                a_plugin("First", 0),
                a_device(
                    DeviceKind::Stock {
                        type_id: "channel_strip".to_owned(),
                    },
                    Domain::Audio,
                    0,
                ),
                a_plugin("Last", 0),
            ],
        );

        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);

        let strip = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Gtr")
            .expect("the track has a strip");
        let shape: Vec<String> = strip
            .chain
            .iter()
            .map(|slot| match slot {
                ChainSlot::Hosted(hosted) => hosted.name.clone(),
                ChainSlot::Stock(stock) => stock.type_id.clone(),
            })
            .collect();
        assert_eq!(shape, vec!["First", "channel_strip", "Last"]);
    }

    /// ⛔⛔ **A HOSTED PLUGIN'S DELAY IS NOT COUNTED TWICE.**
    ///
    /// ▶ **The regression this whole change could have caused.**
    /// `device_latency` carries what the graph does **not** run, and now the
    /// graph runs hosted plugins — so leaving them in that sum would compensate
    /// each one twice and drag its track late by its own chain. ⚠ The plan
    /// accounts for it in exactly one place; see
    /// `wavelyne_audio::mixer::HostedSlot::latency`.
    #[test]
    fn a_hosted_plugins_delay_is_not_also_in_the_declared_latency() {
        let (mut project, tracks) = project_with(&[(TrackKind::Audio, "Bus")]);
        with_chain(&mut project, tracks[0], vec![a_plugin("Linear", 1_024)]);

        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);

        let strip = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Bus")
            .expect("the track has a strip");
        // ⚠ The presence half first: a strip with no chain would pass the claim
        // by being empty — HANDOFF trap 15.
        assert_eq!(strip.chain.len(), 1, "the plugin is not on the strip");
        assert_eq!(
            strip.device_latency, 0,
            "the plugin's delay is in `device_latency` AND in the plan, so the track would be              compensated twice and arrive late against every other one"
        );
    }

    /// ⛔⛔ **"MIDI FROM" REACHES THE STRIP** — TASK-088C.
    #[test]
    fn a_note_route_reaches_the_strip() {
        let (mut project, tracks) =
            project_with(&[(TrackKind::Midi, "Arp"), (TrackKind::Midi, "Piano")]);
        let (arp, piano) = (tracks[0], tracks[1]);
        route_notes(&mut project, piano, Some(arp));

        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);

        let of = |name: &str| {
            mixer
                .channels()
                .iter()
                .find(|channel| channel.name == name)
                .map(|channel| (channel.id, channel.notes_from))
                .expect("the track has a strip")
        };
        let (arp_id, arp_source) = of("Arp");
        let (_, piano_source) = of("Piano");
        assert_eq!(
            piano_source,
            Some(arp_id),
            "the note route never reached the engine"
        );
        // ⚠ The negative half, so a projection that routed everything to
        // everything could not pass.
        assert_eq!(arp_source, None, "a track nobody routed gained a source");
    }

    /// ⛔⛔ **A ROUTE THAT POINTS FORWARDS WORKS.**
    ///
    /// ▶ **The bug this caught while it was being written.** `notes_from` was
    /// first resolved in `write_strip`, in the pass that CREATES the channels —
    /// so a track naming a source further down the list looked it up before that
    /// source had a channel, got `None`, and the route silently did not exist.
    /// ⚠ A producer's arpeggiator would have worked or not depending on which
    /// of the two tracks they happened to make first, which is a bug report
    /// nobody could write.
    #[test]
    fn a_note_route_to_a_track_further_down_the_list_still_works() {
        // ⛔ The READER first, so the route points forwards.
        let (mut project, tracks) =
            project_with(&[(TrackKind::Midi, "Piano"), (TrackKind::Midi, "Arp")]);
        let (piano, arp) = (tracks[0], tracks[1]);
        route_notes(&mut project, piano, Some(arp));

        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);

        let arp_id = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Arp")
            .map(|channel| channel.id)
            .expect("the source has a strip");
        let piano_source = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Piano")
            .and_then(|channel| channel.notes_from)
            .expect("the reader has a strip");
        assert_eq!(
            piano_source, arp_id,
            "a route pointing forwards was dropped, so it would work or not depending on which              track the producer made first"
        );
    }

    /// ⛔⛔ **A SIDECHAIN KEY REACHES THE ENGINE** — TASK-361H.
    ///
    /// ▶ A key picked on a hosted plugin's card (`mixer_set_key_from`) is saved
    /// on the track, and the engine plans it from `Channel::key_from`. This pass
    /// is the one door between the two; without it a picked key was saved and
    /// never heard. ⚠ Pointing forwards, like the note route, and a key to a
    /// track that is gone is nothing.
    #[test]
    fn a_sidechain_key_reaches_the_engine_forwards_and_a_gone_one_is_nothing() {
        // ⛔ The vocal first, so the key points forwards.
        let (mut project, tracks) =
            project_with(&[(TrackKind::Audio, "Vocal"), (TrackKind::Audio, "Beat")]);
        let (vocal, beat) = (tracks[0], tracks[1]);
        let key = |project: &mut Project, source: Option<TrackId>| {
            let mut replacement = project.track(vocal).expect("the track is there").clone();
            replacement.input.key_from = source;
            project
                .commit(ops::replace_track(replacement), 99)
                .expect("the gesture is valid")
                .expect("and it changed something");
        };
        key(&mut project, Some(beat));

        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);
        let of = |mixer: &Mixer, name: &str| {
            mixer
                .channels()
                .iter()
                .find(|channel| channel.name == name)
                .map(|channel| (channel.id, channel.key_from))
                .expect("the track has a strip")
        };
        let (beat_id, beat_key) = of(&mixer, "Beat");
        let (_, vocal_key) = of(&mixer, "Vocal");
        assert_eq!(vocal_key, Some(beat_id), "the key never reached the engine");
        assert_eq!(beat_key, None, "a track nobody keyed gained a key");

        // ⚠ A key to a track this project does not have is silence, never an id
        // meaning nothing.
        key(&mut project, Some(wavelyne_project::id::TrackId::new()));
        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);
        assert_eq!(of(&mixer, "Vocal").1, None);
    }

    /// ⛔ **A route to a track that has been deleted becomes nothing.**
    ///
    /// ⚠ A `.wavelyne` file is untrusted input (§ 2.7), and a project edited by a
    /// newer build can name a track this one does not have.
    #[test]
    fn a_note_route_to_a_missing_track_is_dropped() {
        let (mut project, tracks) = project_with(&[(TrackKind::Midi, "Piano")]);
        // ⚠ An id that was never in this project at all.
        route_notes(
            &mut project,
            tracks[0],
            Some(wavelyne_project::id::TrackId::new()),
        );

        let mut mixer = Mixer::new();
        Projection::default().apply(&project, &mut mixer);

        let strip = mixer
            .channels()
            .iter()
            .find(|channel| channel.name == "Piano")
            .expect("the track has a strip");
        assert_eq!(strip.notes_from, None);
    }

    // ───────────────────────────────────────────────────────────────────
    // ⛔⛔ A LOOP OF KEYS OR NOTE ROUTES FROM A FILE — the whole mix used to go
    // ───────────────────────────────────────────────────────────────────

    /// A session of two monitoring audio tracks, Vocal and Beat, and two MIDI
    /// tracks, Arp and Piano — in that order.
    ///
    /// ⚠ The audio tracks hear input 0, so a plan that builds has something
    /// to sound: a render of silence would pass "the mix plays" by being empty.
    fn a_routable_session() -> (Project, [TrackId; 4]) {
        let mut project = Project::new(AuthorId::new(), "Loops", 0);
        let mut ids = Vec::new();
        for (at, (kind, name)) in [
            (TrackKind::Audio, "Vocal"),
            (TrackKind::Audio, "Beat"),
            (TrackKind::Midi, "Arp"),
            (TrackKind::Midi, "Piano"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut track = Track::new(kind, name);
            if kind == TrackKind::Audio {
                track.input.device_input = Some(0);
                track.monitor = true;
            }
            ids.push(track.id);
            project
                .commit(ops::add_track(track), at as i64)
                .expect("the track is valid")
                .expect("and it changed something");
        }
        (project, [ids[0], ids[1], ids[2], ids[3]])
    }

    /// ⛔ **Writes a track's input routing straight into the project** — what a
    /// `.wavelyne` file or a room peer's `replace_track` carries, and what
    /// `mixer_set_key_from`'s check at the gesture never sees.
    fn rerouted(
        project: &mut Project,
        track: TrackId,
        route: impl FnOnce(&mut wavelyne_project::track::InputRouting),
    ) {
        let mut replacement = project.track(track).expect("the track is there").clone();
        route(&mut replacement.input);
        project
            .commit(ops::replace_track(replacement), 99)
            .expect("the gesture is valid")
            .expect("and it changed something");
    }

    /// ⛔ **The plan the engine would build, and the loudest sample it renders**
    /// of a ramp on input 0 — or a panic in the engine's own words when the
    /// plan does not build at all, because a plan that fails is a session that
    /// has gone silent.
    fn plays(project: &Project) -> (Mixer, Projection, f32) {
        use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
        const FRAMES: usize = 128;

        let mut mixer = Mixer::new();
        mixer.set_sample_rate(48_000.0);
        let mut projection = Projection::default();
        projection.apply(project, &mut mixer);
        let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut wavelyne_audio::mixer::NoVoices)
        {
            Ok(plan) => plan,
            Err(error) => {
                panic!("⛔ the whole mix failed to plan, so the session is silent: {error:?}")
            }
        };
        plan.set_rolling(true);
        let meters = wavelyne_audio::meter::Meters::new(8);
        let mut loudest = 0.0_f32;
        for block in 0..8_u16 {
            let input: Vec<f32> = (0..128_u16)
                .map(|frame| f32::from((block * 128 + frame) % 97) / 97.0 - 0.5)
                .collect();
            let mut output = vec![0.0_f32; FRAMES * 2];
            let rendered = plan.process(
                &input,
                1,
                &mut output,
                2,
                FRAMES,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
            );
            assert_eq!(rendered, FRAMES, "the plan rendered a short block");
            loudest = output
                .iter()
                .fold(loudest, |worst, sample| worst.max(sample.abs()));
        }
        (mixer, projection, loudest)
    }

    /// ⛔⛔ **A KEY ON ITSELF, OR TWO TRACKS KEYING EACH OTHER, IS DROPPED —
    /// AND THE MIX STILL PLAYS** — TASK-361H.
    ///
    /// ▶ `/code-review`, Phase M2: a key is an ordering edge, and only the
    /// `mixer_set_key_from` gesture checked it for a loop. A `.wavelyne` file or
    /// a room peer's `replace_track` with a key on itself, or Vocal keying Beat
    /// while Beat keys Vocal, left `build_order` with no order, so `to_graph`
    /// failed with `BuildError::Cycle` for the WHOLE mixer: the session went
    /// silent over one sidechain.
    #[test]
    fn a_key_on_itself_or_a_key_loop_from_a_file_is_ignored_and_the_mix_still_plays() {
        let (project, [vocal, beat, ..]) = a_routable_session();
        let key_of = |mixer: &Mixer, projection: &Projection, track: TrackId| {
            projection
                .channel_of(track)
                .and_then(|channel| mixer.get(channel))
                .expect("the track has a strip")
                .key_from
        };

        // ── A key on itself ──
        let mut own = project.clone();
        rerouted(&mut own, vocal, |input| input.key_from = Some(vocal));
        let (mixer, projection, loudest) = plays(&own);
        assert_eq!(
            key_of(&mixer, &projection, vocal),
            None,
            "a self key reached the engine"
        );
        assert!(
            loudest > 0.1,
            "the mix planned and played silence: {loudest}"
        );

        // ── Two tracks keying each other ──
        let mut both = project.clone();
        rerouted(&mut both, vocal, |input| input.key_from = Some(beat));
        rerouted(&mut both, beat, |input| input.key_from = Some(vocal));
        let (mixer, projection, loudest) = plays(&both);
        // ⚠ The project's order decides which key is kept: the first is let
        // through, and the one that closes the loop is the one dropped.
        assert_eq!(
            key_of(&mixer, &projection, vocal),
            projection.channel_of(beat),
            "the key that closes no loop was dropped with the one that does"
        );
        assert_eq!(
            key_of(&mixer, &projection, beat),
            None,
            "the key that closes the loop reached the engine"
        );
        assert!(
            loudest > 0.1,
            "the mix planned and played silence: {loudest}"
        );
    }

    /// ⛔⛔ **AND THE SAME FOR A NOTE ROUTE** — TASK-088C. `notes_from` is the
    /// same kind of edge and had the same exposure: a track taking its own
    /// notes, or Arp and Piano each taking the other's, failed the whole plan.
    #[test]
    fn a_note_route_on_itself_or_a_note_loop_from_a_file_is_ignored_and_the_mix_still_plays() {
        let (project, [_, _, arp, piano]) = a_routable_session();
        let notes_of = |mixer: &Mixer, projection: &Projection, track: TrackId| {
            projection
                .channel_of(track)
                .and_then(|channel| mixer.get(channel))
                .expect("the track has a strip")
                .notes_from
        };

        let mut own = project.clone();
        route_notes(&mut own, piano, Some(piano));
        let (mixer, projection, loudest) = plays(&own);
        assert_eq!(notes_of(&mixer, &projection, piano), None);
        assert!(
            loudest > 0.1,
            "the mix planned and played silence: {loudest}"
        );

        let mut both = project.clone();
        route_notes(&mut both, arp, Some(piano));
        route_notes(&mut both, piano, Some(arp));
        let (mixer, projection, loudest) = plays(&both);
        assert_eq!(
            notes_of(&mixer, &projection, arp),
            projection.channel_of(piano),
            "the route that closes no loop was dropped with the one that does"
        );
        assert_eq!(notes_of(&mixer, &projection, piano), None);
        assert!(
            loudest > 0.1,
            "the mix planned and played silence: {loudest}"
        );
    }

    /// ⛔⛔ **A KEY CLOSED INTO A LOOP BY A FOLD OR A SEND, FROM A FILE OR A
    /// PEER, IS DROPPED — AND THE MIX STILL PLAYS** — `/code-review`, Phase M2
    /// (A2-3).
    ///
    /// ▶ The Vocal keyed from the group "Drums", then folded into it: the group
    /// waits on the Vocal (its child) and the Vocal on the group (its key), so
    /// `build_order` had no order and `to_graph` failed for the WHOLE mixer —
    /// the engine kept its last plan and every export failed. `fold_closes_loop`
    /// refuses the gesture; a file or a peer's `replace_track` never meets it,
    /// so the projection drops the key: ⚠ the fold is the audio path, the key
    /// only what one plugin listens to.
    ///
    /// ⚠ The send half: a project's sends never reach the engine (see
    /// [`Projection::automate`]'s note), so the Vocal sending into a return it
    /// is keyed from is no edge at all today — held here so that the day sends
    /// are projected, the loop they can close is caught.
    #[test]
    fn a_key_closed_into_a_loop_by_a_fold_or_a_send_from_a_file_is_dropped_and_the_mix_plays() {
        let (mut project, [vocal, beat, ..]) = a_routable_session();
        let drums = Track::new(TrackKind::Group, "Drums");
        let drums_id = drums.id;
        project
            .commit(ops::add_track(drums), 50)
            .expect("the group is valid")
            .expect("and it changed something");
        let strip_of = |mixer: &Mixer, projection: &Projection, track: TrackId| {
            projection
                .channel_of(track)
                .and_then(|channel| mixer.get(channel))
                .expect("the track has a strip")
                .clone()
        };

        // ── Keyed from the group, then folded into it ──
        let mut folded = project.clone();
        rerouted(&mut folded, vocal, |input| input.key_from = Some(drums_id));
        let mut child = folded.track(vocal).expect("there").clone();
        child.parent_id = Some(drums_id);
        folded
            .commit(ops::replace_track(child), 100)
            .expect("valid")
            .expect("changed");
        let (mixer, projection, loudest) = plays(&folded);
        let strip = strip_of(&mixer, &projection, vocal);
        assert_eq!(
            strip.parent,
            projection.channel_of(drums_id),
            "the fold is the audio path, and it was the one dropped"
        );
        assert_eq!(
            strip.key_from, None,
            "the key that closes the loop reached the engine"
        );
        assert!(
            loudest > 0.1,
            "the mix planned and played silence: {loudest}"
        );

        // ── Sending into a return it is keyed from ──
        let mut sent = project.clone();
        rerouted(&mut sent, vocal, |input| input.key_from = Some(drums_id));
        let mut sender = sent.track(vocal).expect("there").clone();
        sender.sends = vec![wavelyne_project::track::Send {
            to_track: drums_id,
            gain_db: -6.0,
            pre_fader: false,
        }];
        sent.commit(ops::replace_track(sender), 101)
            .expect("valid")
            .expect("changed");
        let (_, _, loudest) = plays(&sent);
        assert!(
            loudest > 0.1,
            "the mix planned and played silence: {loudest}"
        );

        // ⚠ The negative half: a key that closes no loop — the Vocal keyed
        // from the Beat, the Beat folded into Drums — is kept.
        let mut kept = project.clone();
        rerouted(&mut kept, vocal, |input| input.key_from = Some(beat));
        let mut drummer = kept.track(beat).expect("there").clone();
        drummer.parent_id = Some(drums_id);
        kept.commit(ops::replace_track(drummer), 102)
            .expect("valid")
            .expect("changed");
        let (mixer, projection, _) = plays(&kept);
        assert_eq!(
            strip_of(&mixer, &projection, vocal).key_from,
            projection.channel_of(beat),
            "a key that closes no loop was dropped"
        );
    }

    /// ⛔⛔ **THE STRIP'S *MIDI FROM* IS WHAT THE ENGINE WAS GIVEN** — A2-3's
    /// follow-up. ▶ The projection drops the note route that closes a loop,
    /// and the strip went on reading the project's: Piano said it played the
    /// Arp's notes while it played nothing. ⚠ The dropped one reads as none;
    /// the one kept is still shown.
    #[test]
    fn a_note_route_the_mixer_dropped_reads_as_none_on_the_strip() {
        let (mut project, [_, _, arp, piano]) = a_routable_session();
        route_notes(&mut project, arp, Some(piano));
        route_notes(&mut project, piano, Some(arp));
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let shown = |track: TrackId| {
            projection
                .state(&project, &mixer, 64)
                .strips
                .into_iter()
                .find(|strip| strip.track_id == Some(track.to_string()))
                .expect("the track has a strip")
                .notes_from
        };
        assert_eq!(
            shown(arp),
            Some(piano.to_string()),
            "the route that closes no loop is not shown"
        );
        assert_eq!(
            shown(piano),
            None,
            "⛔ the strip names a note route the engine dropped for closing a loop"
        );
    }

    /// ⛔⛔ **A FOLD THAT WOULD CLOSE A LOOP THROUGH A KEY OR A NOTE ROUTE IS
    /// SEEN BEFORE IT IS COMMITTED** — A2-3's gesture half, asked of the
    /// engine's own order. One that closes none is let through.
    #[test]
    fn a_fold_that_closes_a_loop_through_a_key_or_a_note_route_is_seen() {
        let (mut project, [vocal, beat, arp, piano]) = a_routable_session();
        let drums = Track::new(TrackKind::Group, "Drums");
        let drums_id = drums.id;
        project
            .commit(ops::add_track(drums), 50)
            .expect("the group is valid")
            .expect("and it changed something");
        rerouted(&mut project, vocal, |input| input.key_from = Some(drums_id));
        route_notes(&mut project, piano, Some(drums_id));

        assert!(
            fold_closes_loop(&project, vocal, drums_id),
            "⛔ the Vocal folded into the group it is keyed from"
        );
        assert!(
            fold_closes_loop(&project, piano, drums_id),
            "⛔ the Piano folded into the group it takes its notes from"
        );
        assert!(
            !fold_closes_loop(&project, beat, drums_id),
            "the Beat keys nothing and was refused"
        );
        assert!(!fold_closes_loop(&project, arp, drums_id));

        // ⚠ And through another track: the Vocal keyed from Drums and the Beat
        // keyed from the Vocal, so folding the Beat into Drums closes Drums →
        // Vocal → Beat → Drums.
        rerouted(&mut project, beat, |input| input.key_from = Some(vocal));
        assert!(
            fold_closes_loop(&project, beat, drums_id),
            "⛔ a loop of two keys and a fold was let through"
        );
    }

    // ───────────────────────────────────────────────────────────────────
    // ⛔ The punch a producer DRAWS — owner instruction, 2026-08-29
    // ───────────────────────────────────────────────────────────────────

    /// A named audio source that points at nothing on disk.
    ///
    /// ⚠ Enough for the model to accept a clip against it; nothing here plays.
    fn source_named(
        id: wavelyne_project::id::AudioSourceId,
        name: &str,
    ) -> wavelyne_project::source::AudioSource {
        wavelyne_project::source::AudioSource {
            id,
            name: name.to_owned(),
            path: None,
            embedded: false,
            channels: 2,
            sample_rate: 48_000,
            frames: 96_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        }
    }

    /// A blank clip on `track`, from `start` for `length` ticks.
    fn draw_blank(project: &mut Project, track: TrackId, start: u64, length: u64, at: i64) {
        project
            .commit(
                ops::add_clip(ops::blank_clip(track, start, length, "Take")),
                at,
            )
            .expect("a drawn span is a valid clip")
            .expect("and it changed something");
    }

    #[test]
    fn a_drawn_blank_clip_is_the_span_the_recorder_may_write_into() {
        // ⛔⛔ **THE WHOLE FEATURE.** *"Draw in a blank audio clip that i can
        // use to fill with a recording … so that you don't go over that loop
        // point or the end of the audio clip when recording."* The span comes
        // from the rectangle, and `record::should_write` refuses every frame
        // outside it.
        let (mut project, ids) = project_with(&[(TrackKind::Audio, "Vocal")]);
        let track = ids[0];
        assert_eq!(punch_span(&project, track, 0), None);

        draw_blank(&mut project, track, 3_840, 7_680, 1);
        assert_eq!(punch_span(&project, track, 0), Some((3_840, 3_840 + 7_680)));
    }

    #[test]
    fn a_track_with_nothing_drawn_on_it_records_without_a_punch() {
        // ⚠ **`None` and not a span covering everything.** A punch that always
        // existed would make "record from here to the end" a special case of
        // itself, and the first bug would be an off-by-one at the end of the
        // timeline that nobody could turn off.
        let (mut project, ids) = project_with(&[(TrackKind::Audio, "Vocal")]);
        let track = ids[0];
        let source = wavelyne_project::id::AudioSourceId::new();
        project
            .commit(ops::add_audio_source(source_named(source, "Kick")), 1)
            .expect("a source is valid")
            .expect("and it changed something");
        project
            .commit(
                ops::add_clip(ops::audio_clip(track, source, 0, 1_920, "Kick")),
                2,
            )
            .expect("an audio clip is valid")
            .expect("and it changed something");

        // ⛔ An ordinary audio clip is NOT a punch range. Only a blank one is.
        assert_eq!(punch_span(&project, track, 0), None);
    }

    #[test]
    fn the_first_span_ahead_wins_and_a_finished_one_is_not_offered() {
        // ⚠ A track may carry several drawn spans and the engine holds ONE
        // punch. Offering the union would arm a punch across a gap the producer
        // deliberately left; offering a span already behind the playhead would
        // punch into a bar recorded an hour ago.
        let (mut project, ids) = project_with(&[(TrackKind::Audio, "Vocal")]);
        let track = ids[0];
        draw_blank(&mut project, track, 0, 1_920, 1);
        draw_blank(&mut project, track, 7_680, 1_920, 2);

        assert_eq!(punch_span(&project, track, 0), Some((0, 1_920)));
        // ⚠ Inside the first span still answers the first span — punching in
        // halfway through a drawn bar is ordinary.
        assert_eq!(punch_span(&project, track, 960), Some((0, 1_920)));
        // ⛔ Past its end, the next one.
        assert_eq!(punch_span(&project, track, 1_920), Some((7_680, 9_600)));
        // ⛔ Past every one of them, nothing.
        assert_eq!(punch_span(&project, track, 9_600), None);
    }

    #[test]
    fn a_span_drawn_on_another_track_does_not_bound_this_one() {
        // ⛔ **ANOTHER track.** The failure this catches is a query that forgot
        // its track filter,
        // which looks completely right in a one-track project.
        let (mut project, ids) =
            project_with(&[(TrackKind::Audio, "Vocal"), (TrackKind::Audio, "Gtr")]);
        draw_blank(&mut project, ids[1], 3_840, 1_920, 1);
        assert_eq!(punch_span(&project, ids[0], 0), None);
        assert_eq!(punch_span(&project, ids[1], 0), Some((3_840, 5_760)));
    }

    #[test]
    fn every_project_track_gets_a_strip_and_the_master_is_last() {
        let (project, ids) =
            project_with(&[(TrackKind::Audio, "Vocal"), (TrackKind::Midi, "Keys")]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        let state = projection.state(&project, &mixer, 64);
        assert_eq!(state.strips.len(), 3);
        assert_eq!(state.strips[0].name, "Vocal");
        assert_eq!(state.strips[0].kind, "audio");
        assert_eq!(state.strips[1].kind, "midi");
        assert_eq!(state.strips[2].kind, "master");
        // ⛔ The master has no track behind it, which is how the front end knows
        // it cannot be deleted.
        assert_eq!(state.strips[2].track_id, None);
        assert_eq!(state.strips[0].track_id, Some(ids[0].to_string()));
    }

    #[test]
    fn a_channels_identity_survives_every_later_edit() {
        // ⛔ The reason this is a type rather than a function. A channel's id
        // decides its meter slot; a projection that re-minted ids on every
        // commit would make every meter in the rack jump on every fader move.
        let (mut project, ids) = project_with(&[(TrackKind::Audio, "Vocal")]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let first = projection.channel_of(ids[0]).expect("a channel");

        for step in 0..8_i16 {
            project
                .commit(
                    ops::set_track_gain(ids[0], -f32::from(step)),
                    100 + i64::from(step),
                )
                .unwrap();
            projection.apply(&project, &mut mixer);
        }
        assert_eq!(projection.channel_of(ids[0]), Some(first));
        assert_eq!(mixer.channels().len(), 2, "and no channel was duplicated");
    }

    #[test]
    fn removing_a_track_removes_its_strip_and_nothing_else() {
        let (mut project, ids) =
            project_with(&[(TrackKind::Audio, "Vocal"), (TrackKind::Audio, "Guitar")]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        let gesture = ops::remove_track(&project, ids[0]);
        project.commit(gesture, 200).unwrap().unwrap();
        projection.apply(&project, &mut mixer);

        assert!(projection.channel_of(ids[0]).is_none());
        assert!(projection.channel_of(ids[1]).is_some());
        assert_eq!(mixer.channels().len(), 2, "the survivor and the master");
    }

    #[test]
    fn the_rack_follows_the_projects_track_order() {
        // ⛔ TASK-045D, owner's requirement. Reordering is a project operation,
        // and the rack reads the project — so there is one answer to "what order
        // are the tracks in", shared with the arrangement and with the file.
        let (mut project, ids) = project_with(&[
            (TrackKind::Audio, "One"),
            (TrackKind::Audio, "Two"),
            (TrackKind::Audio, "Three"),
        ]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        project
            .commit(ops::reorder_tracks(vec![ids[2], ids[0], ids[1]]), 300)
            .unwrap()
            .unwrap();
        projection.apply(&project, &mut mixer);

        let names: Vec<String> = projection
            .state(&project, &mixer, 64)
            .strips
            .iter()
            .map(|strip| strip.name.clone())
            .collect();
        assert_eq!(names, ["Three", "One", "Two", "Master"]);
    }

    #[test]
    fn a_track_in_a_group_is_routed_to_the_groups_channel() {
        let (mut project, ids) =
            project_with(&[(TrackKind::Audio, "Kick"), (TrackKind::Group, "Drums")]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        let gesture = ops::set_track_parent(&project, ids[0], Some(ids[1])).expect("a group");
        project.commit(gesture, 400).unwrap().unwrap();
        projection.apply(&project, &mut mixer);

        let child = projection.channel_of(ids[0]).expect("a channel");
        let group = projection.channel_of(ids[1]).expect("a channel");
        assert_eq!(mixer.get(child).and_then(|c| c.parent), Some(group));
        // ⚠ And muting the group silences the child, which is the whole reason
        // a group is a real bus rather than a drawing convenience.
        project
            .commit(ops::set_track_flag(ids[1], TrackField::Muted, true), 401)
            .unwrap()
            .unwrap();
        projection.apply(&project, &mut mixer);
        assert!(!mixer.audible(child));
    }

    #[test]
    fn a_group_that_comes_before_its_child_in_the_draw_order_still_routes() {
        // ⛔ The reason routing is a second pass. A track can name a group that
        // is drawn after it; a route to a channel that does not exist yet is
        // refused, and the child would feed the master while the interface drew
        // it inside the group.
        let mut project = Project::new(AuthorId::new(), "Order", 0);
        let group = Track::new(TrackKind::Group, "Bus");
        let group_id = group.id;
        let mut child = Track::new(TrackKind::Audio, "Kick");
        child.parent_id = Some(group_id);
        let child_id = child.id;
        // ⚠ The child is added FIRST, so the first pass meets it before the
        // group exists.
        project.commit(ops::add_track(child), 1).unwrap().unwrap();
        project.commit(ops::add_track(group), 2).unwrap().unwrap();

        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        let child_channel = projection.channel_of(child_id).expect("a channel");
        let group_channel = projection.channel_of(group_id).expect("a channel");
        assert_eq!(
            mixer.get(child_channel).and_then(|c| c.parent),
            Some(group_channel)
        );
    }

    #[test]
    fn a_plain_solo_press_is_one_operation_that_clears_the_others() {
        let (mut project, ids) =
            project_with(&[(TrackKind::Audio, "One"), (TrackKind::Audio, "Two")]);
        project
            .commit(solo_gesture(&project.clone(), ids[0], false), 500)
            .unwrap()
            .unwrap();
        assert!(project.track(ids[0]).unwrap().soloed);

        let second = solo_gesture(&project.clone(), ids[1], false);
        // ⛔ One operation: this one on, that one off. Two operations would take
        // two undo presses to reverse one click.
        assert_eq!(second.1.len(), 2);
        project.commit(second, 501).unwrap().unwrap();
        assert!(!project.track(ids[0]).unwrap().soloed);
        assert!(project.track(ids[1]).unwrap().soloed);

        // ⚠ Ctrl-click adds rather than replaces.
        let additive = solo_gesture(&project.clone(), ids[0], true);
        project.commit(additive, 502).unwrap().unwrap();
        assert!(project.track(ids[0]).unwrap().soloed);
        assert!(project.track(ids[1]).unwrap().soloed);
    }

    #[test]
    fn soloing_a_track_alone_is_one_operation_whatever_was_soloed() {
        // ⛔ S1-1 (the M3 review): the stage's Backing turned off where the
        // followed track is soloed beside another. A plain press there clears
        // every solo, so it took two presses — two undo steps, and a failed
        // second one left nothing soloed. One gesture sets the set.
        let (mut project, ids) = project_with(&[
            (TrackKind::Audio, "One"),
            (TrackKind::Audio, "Two"),
            (TrackKind::Audio, "Three"),
        ]);
        let soloed = |project: &Project| -> Vec<bool> {
            ids.iter()
                .map(|&id| project.track(id).is_some_and(|track| track.soloed))
                .collect()
        };
        // From nothing soloed: this one in.
        let first = solo_alone_gesture(&project.clone(), ids[0]).expect("a track");
        assert_eq!(first.1.len(), 1);
        project.commit(first, 800).unwrap().unwrap();
        assert_eq!(soloed(&project), [true, false, false]);
        // Beside another: the other out, this one kept — ONE operation.
        project
            .commit(solo_gesture(&project.clone(), ids[1], true), 801)
            .unwrap()
            .unwrap();
        let beside = solo_alone_gesture(&project.clone(), ids[0]).expect("a track");
        assert_eq!(beside.1.len(), 1, "the other one out, nothing else");
        project.commit(beside, 802).unwrap().unwrap();
        assert_eq!(soloed(&project), [true, false, false]);
        // ⚠ Alone already: nothing to change — never a press that lets it go.
        assert!(solo_alone_gesture(&project.clone(), ids[0])
            .expect("a track")
            .1
            .is_empty());
    }

    /// ⛔ **F2-9 — SOLOING ALONE A TRACK THAT IS GONE CHANGES NOTHING.** ▶ An
    /// id no longer in the project (a stage following a track a peer just
    /// removed) cleared every solo and soloed nothing, silently.
    #[test]
    fn soloing_alone_a_track_that_is_gone_is_refused() {
        let (mut project, ids) =
            project_with(&[(TrackKind::Audio, "One"), (TrackKind::Audio, "Two")]);
        project
            .commit(solo_gesture(&project.clone(), ids[1], false), 810)
            .unwrap()
            .unwrap();
        let gone = TrackId::new();
        let answer = solo_alone_gesture(&project.clone(), gone);
        assert!(
            answer.is_err(),
            "⛔ soloing a track that is gone would change {} solo(s)",
            answer.map_or(0, |(_, edits)| edits.len())
        );
    }

    #[test]
    fn arming_a_second_track_disarms_the_first_in_one_operation() {
        let (mut project, ids) =
            project_with(&[(TrackKind::Audio, "One"), (TrackKind::Audio, "Two")]);
        project
            .commit(arm_gesture(&project.clone(), ids[0], true), 600)
            .unwrap()
            .unwrap();
        assert_eq!(armed_track(&project), Some(ids[0]));

        let second = arm_gesture(&project.clone(), ids[1], true);
        assert_eq!(second.1.len(), 2, "one on, one off, one gesture");
        project.commit(second, 601).unwrap().unwrap();
        assert_eq!(armed_track(&project), Some(ids[1]));
    }

    /// ⛔⛔ TASK-393A: **Record into a locked track is refused at the press**,
    /// naming the track — never a performance refused at Stop.
    #[test]
    fn record_into_a_locked_track_is_refused_at_the_press() {
        let (mut project, ids) =
            project_with(&[(TrackKind::Audio, "Vocal"), (TrackKind::Midi, "Keys")]);
        assert_eq!(
            record_refusal(&project),
            None,
            "nothing armed, nothing to say"
        );
        project
            .commit(arm_gesture(&project.clone(), ids[1], true), 600)
            .unwrap()
            .unwrap();
        assert_eq!(record_refusal(&project), None, "an unlocked track records");
        project
            .commit(ops::set_track_locked(ids[1], true), 601)
            .unwrap()
            .unwrap();
        let said = record_refusal(&project);
        assert_eq!(
            said.as_deref(),
            Some(r#"{"key":"trackLock.refused","args":{"name":"Keys"}}"#),
            "⛔⛔ Record into a locked track was let through, or not said by the key              the page translates (R6)"
        );
        project
            .commit(ops::set_track_locked(ids[1], false), 602)
            .unwrap()
            .unwrap();
        assert_eq!(record_refusal(&project), None);
    }

    /// ⛔⛔ TASK-393B: **an audio track and a MIDI track are on the two sides
    /// of the balance; a group is on neither** — the side the projection hands
    /// the engine.
    #[test]
    fn each_track_is_projected_onto_its_side_of_the_balance() {
        use wavelyne_audio::balance::Side;
        let (project, ids) = project_with(&[
            (TrackKind::Audio, "Vocal"),
            (TrackKind::Midi, "Keys"),
            (TrackKind::Group, "Bus"),
        ]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let side = |id: TrackId| {
            projection
                .channel_of(id)
                .and_then(|channel| mixer.get(channel))
                .map(|strip| strip.balance)
        };
        assert_eq!(side(ids[0]), Some(Some(Side::Audio)));
        assert_eq!(side(ids[1]), Some(Some(Side::Midi)));
        assert_eq!(side(ids[2]), Some(None), "a bus is on neither side");
        assert_eq!(
            mixer.get(mixer.master()).map(|strip| strip.balance),
            Some(None),
            "the master is on neither side"
        );
    }

    #[test]
    fn deleting_a_track_selects_the_next_one_and_the_last_falls_back() {
        // ⛔ Owner's requirement, TASK-045C.
        let (mut project, ids) = project_with(&[
            (TrackKind::Audio, "One"),
            (TrackKind::Audio, "Two"),
            (TrackKind::Audio, "Three"),
        ]);
        assert_eq!(selection_after_removing(&project, ids[0]), Some(ids[1]));
        // ⚠ The last track has no next, so the selection steps backwards rather
        // than vanishing.
        assert_eq!(selection_after_removing(&project, ids[2]), Some(ids[1]));

        let gesture = ops::remove_track(&project, ids[1]);
        project.commit(gesture, 700).unwrap().unwrap();
        // ⚠ And a track that is no longer there selects nothing at all.
        assert_eq!(selection_after_removing(&project, ids[1]), None);
    }

    #[test]
    fn the_master_strip_reads_the_projects_master_fader() {
        let (mut project, _) = project_with(&[(TrackKind::Audio, "Vocal")]);
        project.commit(ops::set_master_gain(-6.0), 800).unwrap();
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);

        let state = projection.state(&project, &mixer, 64);
        let master = state.strips.last().expect("a master strip");
        assert!((master.gain_db + 6.0).abs() < f32::EPSILON);
        // ⚠ And the engine heard it, which is the half that makes a sound.
        assert!((mixer.get(mixer.master()).unwrap().gain_db + 6.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_strip_past_the_end_of_the_meter_bank_draws_no_meter_rather_than_a_dead_one() {
        // ⚠ The Phase Gate 2 defect, guarded at a higher number.
        let (project, _) = project_with(&[(TrackKind::Audio, "Vocal")]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let state = projection.state(&project, &mixer, 1);
        assert_eq!(
            state.strips[0].meter, None,
            "past the end of a one-slot bank"
        );
        assert_eq!(state.strips[1].meter, Some(0), "the master is still in it");
    }

    #[test]
    fn the_velocities_line_up_with_the_note_ons() {
        // ⛔⛔ **TWO PARALLEL LISTS ARE A PAIRING NOTHING CHECKS.**
        //
        // ▶ `fill_pulse` reads `velocities[index]` for `note_ons[index]`, so a
        // list that was sorted differently, deduplicated differently or
        // truncated at a different point gives every note somebody else's
        // velocity — and the result still sounds like music, which is exactly
        // why nobody would find it.
        //
        // ⚠ Walked over every track of a real index rather than a fixture, so
        // a future edit to either list is measured against the other.
        let (project, ids) =
            project_with(&[(TrackKind::Audio, "Vocal"), (TrackKind::Midi, "Keys")]);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let index = arrangement_index(&project, &projection, &mixer);
        assert!(!ids.is_empty());
        let mut walked = 0;
        for track in index.tracks.iter() {
            assert_eq!(
                track.note_ons.len(),
                track.velocities.len(),
                "a track has {} note-ons and {} velocities",
                track.note_ons.len(),
                track.velocities.len()
            );
            walked += 1;
        }
        // ⛔ The presence half: an index with no tracks would pass the loop.
        assert!(walked >= 2, "only {walked} tracks were walked");
    }

    /// A MIDI track with one clip of `notes` (start, length, pitch) at tick 0
    /// for two bars, and the index built over it.
    fn indexed(
        notes: &[(u64, u64, u8)],
        change: impl FnOnce(&mut Project, wavelyne_project::ClipId),
    ) -> wavelyne_audio::arrangement::TrackAhead {
        let (mut project, ids) = project_with(&[(TrackKind::Midi, "Keys")]);
        let mut source = wavelyne_project::source::MidiSource::empty("Riff", 7_680);
        for (at, long, pitch) in notes {
            let note = ops::note(AuthorId::nil(), *at, *long, *pitch, 100);
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 10)
            .expect("commits")
            .expect("applies");
        project
            .commit(ops::place_pattern(ids[0], source_id, 0, 7_680, "Riff"), 11)
            .expect("commits")
            .expect("applies");
        let clip = project.clips_on(ids[0])[0].id;
        change(&mut project, clip);
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        projection.apply(&project, &mut mixer);
        let index = arrangement_index(&project, &projection, &mixer);
        let at = projection
            .channel_of(ids[0])
            .and_then(|channel| mixer.index_of(channel))
            .expect("the track has a channel");
        index.tracks[at].clone()
    }

    /// ⛔⛔ **IA10 — THE LOOKAHEAD HEARS THE TRANSPOSED PITCH.** `Wavelyne Range Avoid` asks what
    /// a track is sounding; the index answered with the pattern's pitch, not the
    /// placement's, so a clip moved up a fifth ducked against notes it no longer
    /// played.
    #[test]
    fn the_lookahead_hears_a_transposed_clip_at_its_placed_pitch() {
        let ahead = indexed(&[(0, 960, 60)], |project, clip| {
            project
                .commit(ops::transpose_clip(clip, 7), 12)
                .expect("commits")
                .expect("applies");
        });
        let Some((_, sounding)) = ahead.occupancy.first() else {
            panic!("nothing is sounding at all");
        };
        assert!(
            sounding.contains(67) && !sounding.contains(60),
            "⛔ the lookahead reports the pattern's pitch, not the placement's"
        );
    }

    /// ⛔⛔ **IA10 — A MUTED CLIP IS NOT AHEAD OF ANYTHING.** `Wavelyne Smart Gate`, `Wavelyne Range Avoid`
    /// and `Wavelyne MIDI Modulator` read the index; a muted clip is silent, and a device that
    /// opened a gate for it would be reacting to music nobody hears.
    #[test]
    fn the_lookahead_does_not_see_a_muted_clip() {
        let ahead = indexed(&[(0, 960, 60), (1_920, 960, 62)], |project, clip| {
            project
                .commit(ops::set_clip_muted(clip, true), 12)
                .expect("commits")
                .expect("applies");
        });
        assert!(
            ahead.note_ons.is_empty(),
            "⛔ the lookahead reports the notes of a muted clip: {:?}",
            ahead.note_ons
        );
        assert!(
            ahead.clip_starts.is_empty(),
            "⛔ the lookahead reports a muted clip starting"
        );
    }
}
