//! ⛔⛔ **A SUGGESTION ON EVERY CARD, AND *MIX IT FOR ME*** — Phase M6, TASK-420 (PRD FR-128;
//! Freally Handscore's planned TASK-408 and TASK-409, its FR-183 and FR-184).
//!
//! ▶ *"Each card measures what it is given and suggests, with Apply; one key sets the whole mix
//! and master for the ticked destinations, as one undoable `Operation`."*
//!
//! - [`for_device`] — **a card's suggestion**: what arrives at the device rendered offline
//!   ([`listen`]), measured (`wavelyne_studio::suggest`), read by the card's rule ([`rules`]):
//!   a setting, the reasons it was suggested, each control's move. ⛔ Nothing changes until
//!   *Apply* ([`device_gesture`]: every control it moves, one [`OpKind::ApplySuggestion`]).
//! - [`for_strip`] — **the strip's knobs where they carry the same job**: its Low and High
//!   shelves for boom, dullness or harshness, its compressor for the reduction its crest asks
//!   ([`rules::strip`]; [`strip_gesture`]).
//! - [`mixit`] — ***Mix it for me***: every unlocked part's cards, and the master landed on the
//!   first ticked destination, as ONE [`OpKind::MixItForMe`]; each part's level stays the
//!   producer's.
//! - [`role`] — which tracks are parts: the ones that play.
//!
//! ⛔⛔ **Never what a part is, only how it sounds** (2026-12-05): nothing here reads a track's
//! name or kind to choose a setting. The role table that did (a name read as a kick, a vocal or
//! a pad, each with its stored level, reduction, floor, echo and room) is what Landr's
//! US 9,304,988 B2 claims, in force to 2034-08-30: production settings assigned from stored
//! records picked by what the audio is. It was taken out (`docs/legal-review.md`, *Patents*).
//!
//! ⛔ **By rule and measurement, no model** (the charter, rule 2): written rules, a spectrum,
//! levels and sums, a device tried on the part. **The same mix gives the same suggestion every
//! time** — every render is at [`listen::RATE`] from the same project, nothing reads a clock or a
//! random number, every search runs in the same steps. No network.

pub mod listen;
pub mod mixit;
pub mod role;
pub mod rules;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::device::DeviceSpec;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::{Edit, OpKind, Target, Value};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, DeviceKind, Domain, StripFxField, Track};
use wavelyne_project::TrackId;

use crate::bounce::{BounceError, Plugins};
use listen::{Heard, Point, RATE_F32};

/// ⛔ **Why a suggestion says what it says** — each a sentence on the page, in the producer's
/// language, its numbers filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum WhyKind {
    /// Nothing arrived at the card.
    Silent,
    /// What the device does is taste, not measurement.
    Taste,
    /// It measures right already.
    Fine,
    /// A resonance rings (`hz`, `db` over its octave).
    Resonance,
    /// Rumble under the part's floor (`hz`, `db` of the whole).
    Rumble,
    /// Mud (`hz`, `db` over its neighbours).
    Mud,
    /// The loud moments come down `value` dB; `db` suits the part.
    Reduction,
    /// Sibilance at `hz`, `value` % of the part; `db` taken off.
    Sibilance,
    /// No sibilance found.
    NoSibilance,
    /// A gate between floor and body (`db` the threshold, `value` the gap).
    Gate,
    /// The part never falls to a floor (`db` the gap).
    NoGap,
    /// It peaks at `db` dBTP.
    Limit,
    /// Its loudest transients reach `db` dBFS.
    Clip,
    /// Little crest (`value` dB): more attack.
    Punch,
    /// A lot of crest (`value` dB): less attack.
    Tame,
    /// It comes out `db` dB louder (or quieter) than it went in.
    LevelMatch,
    /// Echoes on the grid at `value` BPM.
    Echo,
    /// A room in time at `value` BPM.
    Space,
    /// One sweep a bar at `value` BPM.
    Rate,
    /// The channels are near opposite (`value` correlation).
    Polarity,
    /// The channels fight (`value` correlation): narrower.
    Width,
    /// The low end is wide (`value` correlation under 120 Hz).
    LowEnd,
    /// The part arrives mono (`value` correlation): spread the doubles.
    DoubleWide,
    /// The part arrives wide (`value` correlation): spread them less.
    DoubleNarrow,
    /// A ducker under its key (`db` the threshold, `value` the depth).
    Duck,
    /// A ducker with no key.
    NoKey,
    /// Noise under the part (`value` dB of gap).
    Noise,
    /// The strip: boom under 120 Hz (`db` of the whole).
    Boom,
    /// The strip: nothing above 6 kHz (`db` of the whole).
    Dull,
    /// The strip: a loud top (`db` of the whole).
    Harsh,
}

/// ⛔ **One reason**: its kind and the numbers its sentence names.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Why {
    /// Which sentence.
    pub kind: WhyKind,
    /// A frequency it names, Hz.
    pub hz: Option<f64>,
    /// A level or an amount it names, dB.
    pub db: Option<f64>,
    /// Another number it names: a correlation, a crest, a share, a tempo, a depth.
    pub value: Option<f64>,
}

impl Why {
    /// A reason of `kind` with no numbers yet.
    #[must_use]
    pub const fn of(kind: WhyKind) -> Self {
        Self {
            kind,
            hz: None,
            db: None,
            value: None,
        }
    }

    /// With a frequency.
    #[must_use]
    pub const fn hz(mut self, hz: f64) -> Self {
        self.hz = Some(hz);
        self
    }

    /// With a level.
    #[must_use]
    pub const fn db(mut self, db: f64) -> Self {
        self.db = Some(db);
        self
    }

    /// With another number.
    #[must_use]
    pub const fn value(mut self, value: f64) -> Self {
        self.value = Some(value);
        self
    }
}

/// ⛔ **One control a suggestion moves**, from where it is to where it suggests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// The control: a device's control id, or the strip's field (`eqLowDb` …).
    pub id: String,
    /// ⛔ For a device, the locale key's leaf of its label (`controlLabels.<this>`); for the
    /// strip, its field again.
    pub label_key: String,
    /// Its name in English: the fallback.
    pub name: String,
    /// Where it is.
    pub from: f64,
    /// Where it would go.
    pub to: f64,
    /// ⛔ The device's own readout of `from` (empty for the strip, whose page formats it).
    pub from_text: String,
    /// The device's own readout of `to`.
    pub to_text: String,
}

/// ⛔⛔ **A SUGGESTION** — for one device, or for one strip's knobs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// The track.
    pub track: TrackId,
    /// The device; `None` for the strip's knobs.
    pub device: Option<DeviceId>,
    /// Why, the first reason the one the card leads with.
    pub reasons: Vec<Why>,
    /// ⛔ What *Apply* moves; empty when there is nothing to change.
    pub changes: Vec<Change>,
}

/// ⛔ **What *Apply* sends back**: a control and the value it goes to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// The control: [`Change::id`].
    pub id: String,
    /// Its value.
    pub value: f64,
}

/// ⛔ **Why a suggestion could not be made or applied**, in words.
#[derive(Debug, thiserror::Error)]
pub enum SuggestError {
    /// The track has gone.
    #[error("that track is not in the project")]
    NoTrack,
    /// The device has gone.
    #[error("that device is not on this track")]
    NoDevice,
    /// A hosted plugin, or a device this build does not have.
    #[error("only Wavelyne's own effects can be measured and set this way")]
    NotOurs,
    /// A control the device does not have.
    #[error("that device has no control called {0}")]
    NoControl(String),
    /// The master has no strip knobs of a track.
    #[error("the master's strip has no knobs to suggest for")]
    NotAPart,
    /// The render refused.
    #[error(transparent)]
    Render(#[from] BounceError),
}

impl From<SuggestError> for String {
    fn from(error: SuggestError) -> Self {
        error.to_string()
    }
}

/// ⛔ **The song a rule hears around a part**: its first tempo, its first metre, its seed.
fn song(project: &Project) -> (f64, f64, u64) {
    let beats = project
        .time_sig_map()
        .first()
        .map_or(4.0, |mark| f64::from(mark.numerator.max(1)));
    (project.tempo(), beats, project.settings().seed)
}

/// ⛔ **A stock effect's spec and its controls, completed**: a list saved short (a device from
/// before its controls were written) is completed with what a fresh one holds, never zeros.
fn stock_of(device: &Device) -> Result<(&str, &'static DeviceSpec, Vec<f64>), SuggestError> {
    let DeviceKind::Stock { type_id } = &device.kind else {
        return Err(SuggestError::NotOurs);
    };
    if device.domain != Domain::Audio {
        return Err(SuggestError::NotOurs);
    }
    let spec = wavelyne_dsp::registry::find(type_id)
        .filter(|_| wavelyne_dsp::registry::is_buildable(type_id))
        .ok_or(SuggestError::NotOurs)?;
    let mut values = crate::panel::defaults_of(type_id);
    values.resize(spec.params.len(), 0.0);
    for (slot, &saved) in values.iter_mut().zip(&device.params) {
        *slot = saved;
    }
    Ok((type_id, spec, values))
}

/// A device's readout of `value` for control `at`.
fn readout(spec: &DeviceSpec, at: usize, value: f64) -> String {
    let mut text = String::new();
    let _ = spec.params[at].format_into(value, false, &mut text);
    text
}

/// ⛔ **A rule's outcome as the page's suggestion.**
fn suggestion_of(
    track: TrackId,
    device: DeviceId,
    spec: &DeviceSpec,
    values: &[f64],
    outcome: rules::Outcome,
) -> Suggestion {
    let changes = outcome
        .to
        .iter()
        .map(|&(at, to)| {
            let param = &spec.params[at];
            let from = values.get(at).copied().unwrap_or(param.default);
            Change {
                id: param.id.to_owned(),
                label_key: param.label_key(),
                name: param.name.to_owned(),
                from,
                to,
                from_text: readout(spec, at, from),
                to_text: readout(spec, at, to),
            }
        })
        .collect();
    Suggestion {
        track,
        device: Some(device),
        reasons: outcome.reasons,
        changes,
    }
}

/// ⛔ **What a rule is given, for a device on `track`** — the key's measurement too, for a
/// device with a side-chain input whose track names a key. Heard by `hear`.
fn rule_for(
    project: &Project,
    track: &Track,
    type_id: &str,
    spec: &'static DeviceSpec,
    values: &[f64],
    heard: &Heard,
    plugins: &mut dyn Plugins,
) -> Result<rules::Outcome, SuggestError> {
    let measured = wavelyne_studio::suggest::measure(&heard.left, &heard.right, RATE_F32);
    let key = match track.input.key_from {
        Some(source) if wavelyne_dsp::registry::takes_key(type_id) => listen::listen(
            project,
            source,
            Point::Part,
            plugins,
            crate::exporting::silent(),
        )?
        .map(|key| wavelyne_studio::suggest::measure(&key.left, &key.right, RATE_F32)),
        _ => None,
    };
    let (bpm, beats_per_bar, seed) = song(project);
    let given = rules::Given {
        heard,
        measured: &measured,
        bpm,
        beats_per_bar,
        seed,
        key: key.as_ref(),
    };
    Ok(rules::suggest(type_id, spec, values, &given))
}

/// ⛔⛔ **A CARD'S SUGGESTION** — what arrives at `device` on `track`, rendered offline and
/// measured, read by its rule. Nothing in `project` changes.
///
/// # Errors
/// [`SuggestError`] — the track or the device gone, a hosted plugin, the render refused.
pub fn for_device(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
) -> Result<Suggestion, SuggestError> {
    let held_track = project.track(track).ok_or(SuggestError::NoTrack)?;
    let held = held_track
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .ok_or(SuggestError::NoDevice)?;
    let (type_id, spec, values) = stock_of(held)?;
    let heard = listen::listen(project, track, Point::Before(device), plugins, report)?
        .ok_or(SuggestError::NoDevice)?;
    let outcome = rule_for(project, held_track, type_id, spec, &values, &heard, plugins)?;
    Ok(suggestion_of(track, device, spec, &values, outcome))
}

/// ⛔ **The edit that puts `moves` into `device`'s controls** — `values` its whole list (as
/// [`stock_of`] completes it), each move a control's index and its value, clamped by that control
/// (the device's grain, as a pasted recipe's).
fn params_edit(
    track: TrackId,
    device: DeviceId,
    spec: &DeviceSpec,
    mut values: Vec<f64>,
    moves: impl IntoIterator<Item = (usize, f64)>,
) -> Edit {
    for (at, value) in moves {
        values[at] = spec.params[at].clamp(value);
    }
    ops::edit(
        Target::DeviceParams { track, device },
        Value::Params(values),
    )
}

/// ⛔ **The edit that puts `applied` into `device`'s controls** — its whole list, completed and
/// each value clamped by its own control (the device's grain, as a pasted recipe's).
///
/// # Errors
/// [`SuggestError`] — the device gone or not ours, a control it does not have.
pub fn device_edit(
    track: &Track,
    device: DeviceId,
    applied: &[Applied],
) -> Result<Edit, SuggestError> {
    let held = track
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .ok_or(SuggestError::NoDevice)?;
    let (_, spec, values) = stock_of(held)?;
    let moves = applied
        .iter()
        .map(|each| {
            spec.params
                .iter()
                .position(|param| param.id == each.id)
                .map(|at| (at, each.value))
                .ok_or_else(|| SuggestError::NoControl(each.id.clone()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(params_edit(track.id, device, spec, values, moves))
}

/// ⛔⛔ **APPLY A CARD'S SUGGESTION** — one [`OpKind::ApplySuggestion`], so one press of undo.
///
/// # Errors
/// See [`device_edit`].
pub fn device_gesture(
    track: &Track,
    device: DeviceId,
    applied: &[Applied],
) -> Result<Gesture, SuggestError> {
    Ok((
        OpKind::ApplySuggestion,
        vec![device_edit(track, device, applied)?],
    ))
}

/// A strip field's wire name (`eqLowDb` …).
fn field_name(field: StripFxField) -> String {
    serde_json::to_value(field)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The strip field a wire name names.
fn field_named(name: &str) -> Option<StripFxField> {
    serde_json::from_value(serde_json::Value::from(name)).ok()
}

/// ⛔⛔ **THE STRIP'S KNOBS, SUGGESTED** — what arrives at the knobs (the whole chain, the
/// knobs at rest) measured and read by [`rules::strip`]: the Low shelf for boom under 120 Hz on a
/// part that does not live there, the High shelf for a dull or a harsh top, the compressor for
/// the reduction its own crest asks.
///
/// # Errors
/// [`SuggestError`] — the track gone or the master, the render refused.
pub fn for_strip(
    project: &Project,
    track: TrackId,
    plugins: &mut dyn Plugins,
    report: crate::exporting::Permille<'_>,
) -> Result<Suggestion, SuggestError> {
    let held = project.track(track).ok_or(SuggestError::NoTrack)?;
    if held.kind == wavelyne_project::track::TrackKind::Master {
        return Err(SuggestError::NotAPart);
    }
    let heard = listen::listen(project, track, Point::Strip, plugins, report)?
        .ok_or(SuggestError::NoTrack)?;
    let measured = wavelyne_studio::suggest::measure(&heard.left, &heard.right, RATE_F32);
    let (bpm, beats_per_bar, seed) = song(project);
    let fx = &held.fx;
    let (to, mut reasons) = rules::strip(
        fx,
        &rules::Given {
            heard: &heard,
            measured: &measured,
            bpm,
            beats_per_bar,
            seed,
            key: None,
        },
    );
    let changes: Vec<Change> = to
        .into_iter()
        .map(|(field, value)| {
            let (lo, hi) = field.range();
            let value = value.clamp(f64::from(lo), f64::from(hi));
            Change {
                id: field_name(field),
                label_key: field_name(field),
                name: field.what().to_owned(),
                from: f64::from(field.get(fx)),
                to: value,
                from_text: String::new(),
                to_text: String::new(),
            }
        })
        .filter(|change| (change.to - change.from).abs() > 1e-6)
        .collect();
    if changes.is_empty() && reasons.is_empty() {
        reasons.push(Why::of(WhyKind::Fine));
    }
    Ok(Suggestion {
        track,
        device: None,
        reasons,
        changes,
    })
}

/// ⛔ **The edits that put `applied` into `track`'s strip knobs** — each a field of its own,
/// clamped to its range.
///
/// # Errors
/// [`SuggestError::NoControl`] — a field the strip does not have.
pub fn strip_edits(track: &Track, applied: &[Applied]) -> Result<Vec<Edit>, SuggestError> {
    applied
        .iter()
        .map(|each| {
            let field =
                field_named(&each.id).ok_or_else(|| SuggestError::NoControl(each.id.clone()))?;
            let (lo, hi) = field.range();
            Ok(ops::edit(
                Target::TrackField {
                    id: track.id,
                    field: field.track_field(),
                },
                Value::Real(each.value.clamp(f64::from(lo), f64::from(hi))),
            ))
        })
        .collect()
}

/// ⛔⛔ **APPLY THE STRIP'S SUGGESTION** — one [`OpKind::ApplySuggestion`].
///
/// # Errors
/// See [`strip_edits`].
pub fn strip_gesture(track: &Track, applied: &[Applied]) -> Result<Gesture, SuggestError> {
    if track.kind == wavelyne_project::track::TrackKind::Master {
        return Err(SuggestError::NotAPart);
    }
    Ok((OpKind::ApplySuggestion, strip_edits(track, applied)?))
}

/// ⛔ **A suggestion's changes as *Apply* sends them.**
#[must_use]
pub fn applied(suggestion: &Suggestion) -> Vec<Applied> {
    suggestion
        .changes
        .iter()
        .map(|change| Applied {
            id: change.id.clone(),
            value: change.to,
        })
        .collect()
}

/// ⛔⛔ **WHAT A SUGGESTION'S RENDERS READ — THE CARD CHECKED BEFORE ANYTHING STARTS** —
/// G-R11, 425.2's review (2026-11-04). `device` is the card's; `None` asks for the strip's knobs.
///
/// ▶ The seam started an offline sandbox for every hosted plugin in the whole project for each
/// *Suggest* — each a round trip to its live instance for its state, then a process of its own —
/// before it had checked the card was one of Wavelyne's own or still there, for renders that
/// solo one part. ⛔ So this refuses first, as [`for_device`] and [`for_strip`] would (the track
/// or the device gone, a hosted card, the master's strip), and answers the devices the renders
/// can read, so the seam asks and starts those alone.
///
/// ⚠ **Every track that feeds the part, by the project's own routing**, not by asking the mixer
/// what a solo leaves audible: a group's members, a track routed or sending into it, a track it
/// takes its notes or its key from — each followed to the end, the part's own chain cut where
/// the card is (the render hears nothing after it), and for a card with a side-chain the key's
/// part whole, as [`listen`] renders them. A superset of what a soloed render reads, so a change
/// to how a part is isolated can never leave a plugin it needs unstarted.
///
/// # Errors
/// [`SuggestError`] — the track or the device gone, a hosted card, the master's strip.
pub fn devices_heard(
    project: &Project,
    track: TrackId,
    device: Option<DeviceId>,
) -> Result<std::collections::BTreeSet<DeviceId>, SuggestError> {
    let held = project.track(track).ok_or(SuggestError::NoTrack)?;
    let mut heard = std::collections::BTreeSet::new();
    if let Some(device) = device {
        let at = held
            .chain
            .devices
            .iter()
            .position(|each| each.id == device)
            .ok_or(SuggestError::NoDevice)?;
        let (type_id, _, _) = stock_of(&held.chain.devices[at])?;
        feeding(project, track, Some(at), &mut heard);
        // ⚠ The key's own render ([`rule_for`]): its part whole — this part's whole chain too,
        // when this part feeds its own key.
        if let Some(source) = held
            .input
            .key_from
            .filter(|_| wavelyne_dsp::registry::takes_key(type_id))
        {
            feeding(project, source, None, &mut heard);
        }
    } else {
        if held.kind == wavelyne_project::track::TrackKind::Master {
            return Err(SuggestError::NotAPart);
        }
        feeding(project, track, None, &mut heard);
    }
    Ok(heard)
}

/// ⛔ **Every device on `part` and on every track that feeds it**, into `heard` — `part`'s own
/// chain only up to `cut` (the card's place) when there is one. Feeding is the project's routing,
/// followed to the end: a group's members, a track routed or sending into it, the track it takes
/// its notes or its key from. See [`devices_heard`].
fn feeding(
    project: &Project,
    part: TrackId,
    cut: Option<usize>,
    heard: &mut std::collections::BTreeSet<DeviceId>,
) {
    let tracks = project.tracks();
    let mut reached = std::collections::BTreeSet::from([part]);
    let mut walking = vec![part];
    while let Some(at) = walking.pop() {
        let Some(held) = project.track(at) else {
            continue;
        };
        let chain = &held.chain.devices;
        let chain = match cut {
            Some(end) if at == part => &chain[..end.min(chain.len())],
            _ => &chain[..],
        };
        heard.extend(chain.iter().map(|device| device.id));
        let feeds = tracks
            .iter()
            .filter(|other| {
                other.parent_id == Some(at)
                    || other.output.to_track == Some(at)
                    || other.sends.iter().any(|send| send.to_track == at)
            })
            .map(|other| other.id);
        let sources = [held.input.notes_from, held.input.key_from]
            .into_iter()
            .flatten();
        for next in feeds.chain(sources) {
            if reached.insert(next) {
                walking.push(next);
            }
        }
    }
}

/// ⛔⛔ **WHERE THE PROJECT STOOD WHEN *MIX IT FOR ME* WAS PRESSED** — G-R7, 425.2's review
/// (2026-11-04).
///
/// ▶ *Mix it for me* plans on a copy taken at the press and renders for as long as the song
/// takes, the window live all the while; then it commits whole device-parameter lists and the
/// whole master chain. An edit made meanwhile — a knob turned, a device added, an undo, a room's
/// peer — was overwritten by values worked out from a project that no longer existed. ⛔ So where
/// the project stood is taken with the copy, under the same lock, and the commit lands only if it
/// still stands there ([`commit_unmoved`]).
///
/// ⚠ **The operation log's mark, not the seam's serial**: the mark moves on every edit recorded
/// — an append, a drag's frame merged into the last operation, an undo, a redo, a peer's
/// operation — and on nothing else, so a save made while it listened refuses nothing. ⚠ And the
/// project's identity and the session's generation: a project replaced meanwhile (New, Open, a
/// room's snapshot, a lesson begun) is never the one planned from, whatever its log says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    /// How many times the session's project has been replaced.
    generation: u64,
    /// Which project.
    project: wavelyne_project::id::ProjectId,
    /// Where its log stood.
    log: wavelyne_project::log::LogMark,
}

impl Pressed {
    /// ⛔ Where `session`'s project stands now — taken under the same lock as the copy planned on.
    #[must_use]
    pub fn at(session: &crate::session::Session) -> Self {
        Self {
            generation: session.generation(),
            project: session.project().id(),
            log: session.project().log().mark(),
        }
    }
}

/// ⛔ **The catalogue key the refusal is said by** — *"The project changed while it was listening —
/// press Mix it for me again."*
pub const MOVED_KEY: &str = "finalcheck.mixIt.moved";

/// ⛔⛔ **A MIX PLANNED ON A COPY, COMMITTED ONLY ONTO THE PROJECT IT WAS PLANNED FROM** — G-R7.
///
/// Under the session's lock, as one step: if the project still stands where it stood at the press
/// ([`Pressed`]), `gesture` is made from it and committed (one [`OpKind::MixItForMe`], one
/// undo); if it has moved, **nothing is written** and the refusal says so, as the score bridge's
/// `{ key, args }` the page says in the producer's language ([`MOVED_KEY`]).
///
/// # Errors
/// The project moved since the press; or the session refused the gesture, in its words.
pub fn commit_unmoved(
    session: &mut crate::session::Session,
    pressed: Pressed,
    gesture: impl FnOnce(&Project) -> Gesture,
    now: i64,
) -> Result<(), String> {
    if Pressed::at(session) != pressed {
        return Err(format!(r#"{{"key":"{MOVED_KEY}","args":{{}}}}"#));
    }
    let planned = gesture(session.project());
    session
        .commit(planned, now)
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use wavelyne_project::template::Template;
    use wavelyne_project::AuthorId;

    fn session() -> Session {
        Session::new(AuthorId::new(), &Template::factory(), 0, None)
    }

    /// ⛔⛔ G-R7 (425.2): a mix worked out on a copy lands on the project it was worked out from,
    /// and only there. An edit made while it listened — a fader moved, an undo — refuses it, and
    /// nothing of it is written; the refusal is the page's key, said in the producer's language.
    #[test]
    fn a_mix_planned_on_a_copy_lands_only_on_the_project_it_was_planned_from() {
        let mut session = session();

        // ⛔ Unmoved: it lands, as before.
        let pressed = Pressed::at(&session);
        commit_unmoved(&mut session, pressed, |_| ops::set_master_gain(-3.0), 1)
            .expect("an unmoved project takes the mix");
        assert!((session.project().master_gain_db() + 3.0).abs() < f32::EPSILON);

        // ⛔ Moved: the producer pans the master while the mix listens.
        let pressed = Pressed::at(&session);
        session
            .commit(ops::set_master_pan(0.25), 2)
            .expect("the pan moves");
        let refused = commit_unmoved(&mut session, pressed, |_| ops::set_master_gain(-9.0), 3)
            .expect_err("a project edited while it listened must refuse the mix");
        let said: serde_json::Value = serde_json::from_str(&refused).expect("the refusal is keyed");
        assert_eq!(said["key"], MOVED_KEY);
        assert!(
            said["args"].is_object(),
            "the page says a keyed refusal only with its args"
        );
        assert!(
            (session.project().master_gain_db() + 3.0).abs() < f32::EPSILON,
            "the refused mix wrote its master fader"
        );
        assert!((session.project().master_pan() - 0.25).abs() < f32::EPSILON);

        // ⛔ An undo while it listens is a move too.
        let pressed = Pressed::at(&session);
        session
            .undo(4)
            .expect("undo")
            .expect("there is a step to undo");
        assert!(
            commit_unmoved(&mut session, pressed, |_| ops::set_master_gain(-9.0), 5).is_err(),
            "an undo made while it listened did not refuse the mix"
        );
        assert!((session.project().master_gain_db() + 3.0).abs() < f32::EPSILON);
    }

    fn stock(type_id: &str) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            params: Vec::new(),
            group: None,
            preset_name: None,
            state: Vec::new(),
            latency_samples: 0,
            samples: Vec::new(),
        }
    }

    fn hosted(name: &str) -> Device {
        Device {
            kind: DeviceKind::Clap {
                identity: wavelyne_project::track::PluginIdentity {
                    uid: format!("com.example.{name}"),
                    name: name.to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1.0.0".to_owned(),
                },
            },
            ..stock("channel_strip")
        }
    }

    fn add(project: &mut Project, track: Track) -> TrackId {
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("the track is added");
        id
    }

    /// The ids of `devices`.
    fn ids(devices: &[&Device]) -> std::collections::BTreeSet<DeviceId> {
        devices.iter().map(|device| device.id).collect()
    }

    /// ⛔⛔ G-R11 (425.2): a suggestion starts only the plugins its renders read — the part's own
    /// devices ahead of the card, a group's members, the key's part for a keyed card — never a
    /// plugin after the card or on a track that does not feed it. The seam started every hosted
    /// plugin in the project.
    #[test]
    fn a_suggestion_starts_only_the_plugins_its_renders_read() {
        use wavelyne_project::track::TrackKind;
        let mut project = Project::new(AuthorId::nil(), "Heard", 0);

        // A beat that keys the vocal's ducker, through a plugin of its own.
        let beat_plugin = hosted("BeatBox");
        let mut beat = Track::new(TrackKind::Audio, "Beat");
        beat.chain.devices = vec![beat_plugin.clone()];
        let beat = add(&mut project, beat);

        // The vocal: a plugin ahead of the cards, an EQ card, a ducker card, a plugin after them.
        let (ahead, card, ducker, after) = (
            hosted("Tuner"),
            stock("channel_strip"),
            stock("ducker"),
            hosted("Shimmer"),
        );
        let mut vox = Track::new(TrackKind::Audio, "Vox");
        vox.chain.devices = vec![ahead.clone(), card.clone(), ducker.clone(), after.clone()];
        vox.input.key_from = Some(beat);
        let vox = add(&mut project, vox);

        // A guitar that feeds nothing the vocal hears.
        let elsewhere = hosted("Amp");
        let mut guitar = Track::new(TrackKind::Audio, "Guitar");
        guitar.chain.devices = vec![elsewhere.clone()];
        add(&mut project, guitar);

        // A group with a plugin on its own chain, and a member playing through a plugin.
        let (bus_plugin, member_plugin) = (hosted("Glue"), hosted("Keys"));
        let mut bus = Track::new(TrackKind::Group, "Bus");
        bus.chain.devices = vec![bus_plugin.clone()];
        let bus = add(&mut project, bus);
        let mut member = Track::new(TrackKind::Audio, "Keys");
        member.chain.devices = vec![member_plugin.clone()];
        member.parent_id = Some(bus);
        add(&mut project, member);

        // ⚠ The part's key source is read by every render of the part (`bounce::tracks_to_read`
        // follows `key_from`), so it is started for every card on it.
        assert_eq!(
            devices_heard(&project, vox, Some(card.id)).expect("the card is ours"),
            ids(&[&ahead, &beat_plugin]),
            "the EQ card hears the plugin ahead of it and its key's part, and nothing after it \
             or elsewhere"
        );
        assert_eq!(
            devices_heard(&project, vox, Some(ducker.id)).expect("the ducker is ours"),
            ids(&[&ahead, &card, &beat_plugin]),
            "the ducker hears what is ahead of it, and its key's part"
        );
        assert_eq!(
            devices_heard(&project, vox, None).expect("a part's strip"),
            ids(&[&ahead, &card, &ducker, &after, &beat_plugin]),
            "the strip hears the part's whole chain"
        );
        assert_eq!(
            devices_heard(&project, bus, None).expect("a group's strip"),
            ids(&[&bus_plugin, &member_plugin]),
            "a group's strip hears its members"
        );

        // ⚠ A ducker on a member keyed by its own group: the key's render is the group whole, so
        // the member's chain past the card plays in it.
        let (lead, ducks, tail) = (hosted("Lead"), stock("ducker"), hosted("Tail"));
        let mut keyed = Track::new(TrackKind::Audio, "Pad");
        keyed.chain.devices = vec![lead.clone(), ducks.clone(), tail.clone()];
        keyed.parent_id = Some(bus);
        keyed.input.key_from = Some(bus);
        let keyed = add(&mut project, keyed);
        assert_eq!(
            devices_heard(&project, keyed, Some(ducks.id)).expect("the ducker is ours"),
            ids(&[&lead, &ducks, &tail, &bus_plugin, &member_plugin]),
            "the key's render hears the whole group, the keyed member's whole chain within it"
        );
        assert!(!devices_heard(&project, vox, None)
            .expect("a part's strip")
            .contains(&elsewhere.id));
    }

    /// ⛔⛔ G-R11 (425.2): the card is refused before anything starts — gone, hosted, or the
    /// master's strip — with the refusal [`for_device`] and [`for_strip`] would have made after
    /// every plugin in the project had started.
    #[test]
    fn a_card_that_cannot_be_suggested_is_refused_before_anything_starts() {
        use wavelyne_project::track::TrackKind;
        let mut project = Project::new(AuthorId::nil(), "Refused", 0);
        let plugin = hosted("Tuner");
        let mut vox = Track::new(TrackKind::Audio, "Vox");
        vox.chain.devices = vec![plugin.clone(), stock("channel_strip")];
        let vox = add(&mut project, vox);
        assert!(matches!(
            devices_heard(&project, vox, Some(DeviceId::new())),
            Err(SuggestError::NoDevice)
        ));
        assert!(matches!(
            devices_heard(&project, vox, Some(plugin.id)),
            Err(SuggestError::NotOurs)
        ));
        assert!(matches!(
            devices_heard(&project, TrackId::new(), None),
            Err(SuggestError::NoTrack)
        ));
        let master = add(&mut project, Track::new(TrackKind::Master, "Master"));
        assert!(matches!(
            devices_heard(&project, master, None),
            Err(SuggestError::NotAPart)
        ));
    }
}
