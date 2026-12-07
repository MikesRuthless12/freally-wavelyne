//! Tracks, and the device chain on each of them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{AudioSourceId, DeviceId, TrackId};

/// What a track carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum TrackKind {
    /// Samples in, samples out.
    Audio,
    /// Notes in, an instrument turns them into samples.
    Midi,
    /// A bus other tracks feed. ⚠ A real bus with its own chain — FR-016.
    Group,
    /// The one every other track eventually reaches.
    Master,
}

/// What a device consumes and produces — ⛔ `prd.md` § 2.4a.
///
/// ⛔ **This is the one that EXPORTS the binding.** `wavelyne_dsp::device::Domain`
/// is the same three variants and deliberately not shared; it derives `TS`
/// without `export` so the two do not race to write the same file. See its
/// note, and `tests/domains_agree.rs`, which holds them to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Domain {
    /// Notes in, notes out — an arpeggiator, a chord device.
    Note,
    /// Notes in, audio out.
    Instrument,
    /// Audio in, audio out.
    Audio,
}

/// ⛔⛔ **A stock device's id as it is read: today's id, whatever it was saved
/// under** — the 2026-11-12 rename's migration, at the one place every reader
/// of a [`DeviceKind`] passes through.
///
/// ▶ A `.wavelyne` file, its journal, a template, a chain preset and a room
/// peer's operation all reach a device through this type's `Deserialize`, so
/// one door here is every one of those doors: an old id becomes the id
/// [`crate::renamed`] says it has now, and anything else (today's ids, a factory
/// instrument's `factory.cello`, an id this build never had) passes untouched —
/// the last still becomes the missing-device placeholder, as it always did.
fn current_type_id<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let id = String::deserialize(deserializer)?;
    Ok(match crate::renamed::renamed_type_id(&id) {
        Some(now) => now.to_owned(),
        None => id,
    })
}

/// What kind of thing a device is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
// ⛔ `rename_all_fields` as well as `rename_all` — see `clip::ClipContent`.
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum DeviceKind {
    /// One of Wavelyne's own.
    Stock {
        /// Which one. ⛔ **Read through the rename table** (`crate::renamed`,
        /// by `current_type_id`): a file, a template, a chain preset or a
        /// peer's operation written before 2026-11-12 names `whetstone`, and it
        /// is read as `eq` — so it is saved back as `eq` too.
        #[serde(deserialize_with = "current_type_id")]
        type_id: String,
    },
    /// A hosted VST3.
    Vst3 {
        /// Enough to find it again, and to name it when it is missing.
        identity: PluginIdentity,
    },
    /// A hosted CLAP.
    Clap {
        /// Enough to find it again, and to name it when it is missing.
        identity: PluginIdentity,
    },
}

impl DeviceKind {
    /// ⛔ **One of Wavelyne's own** — whose `Device::state` is a block this
    /// build wrote and reads back whole, not somebody else's opaque blob.
    ///
    /// ⚠ The question a room and the device's own doors turn on (R3-1, R3-2):
    /// `Target::DeviceState` and `Target::DeviceSamples` open on a stock device
    /// only, and only a stock device's state crosses a room.
    #[must_use]
    pub const fn is_stock(&self) -> bool {
        matches!(self, Self::Stock { .. })
    }

    /// ⛔⛔ **WHETHER A STATE WRITTEN FOR `held` IS ONE THIS KIND READS** —
    /// F2-1, the M3 review's second round (2026-10-31).
    ///
    /// ▶ The question `keep_local_states` never asked: it copied a held
    /// device's state into any incoming device of the same id, whatever the
    /// kinds — so a stock device's block a peer planted (it crosses a room,
    /// R3-2) reached a hosted plugin when the peer sent the id back as one,
    /// and this machine's vendor blob became a stock device's data, which
    /// `Device::shared` SENDS. ⛔ A stock device's block is read by the same
    /// stock device (`type_id`); a plugin's blob by the same plugin (`uid`,
    /// within one format). ⚠ The uid without regard to ASCII case, because
    /// that is how *Locate…* matches a plugin it rebinds
    /// (`wavelyne_host::identity::locate`), and a relocated plugin is the same
    /// plugin with the same state. The version is not asked: it moves with an
    /// update, and the state goes with it.
    ///
    /// ⛔⛔ **AND THE NAME AND THE VENDOR** — S-2, the M3 closeout's security
    /// review (387.2, 2026-10-31). ▶ `identity::resolve` falls back to the name
    /// and vendor when no plugin here has the uid, so a peer who sent my Alpha
    /// back as Charlie under Alpha's uid kept Alpha's state on this machine,
    /// `resolve` found the Charlie installed here, and Charlie's sandbox was
    /// handed Alpha's blob. ⚠ Each without regard to ASCII case, as the uid
    /// is. ⚠ The accepted cost: a peer's *Locate…* onto a build that names
    /// itself differently leaves every other machine's stored state for that
    /// device behind, and the plugin starts there at its defaults — the
    /// locating machine's own gesture carries its state with it
    /// (`device_locate`).
    #[must_use]
    pub fn reads_the_state_of(&self, held: &Self) -> bool {
        match (self, held) {
            (Self::Stock { type_id: mine }, Self::Stock { type_id: theirs }) => mine == theirs,
            (Self::Vst3 { identity: mine }, Self::Vst3 { identity: theirs })
            | (Self::Clap { identity: mine }, Self::Clap { identity: theirs }) => {
                mine.uid.eq_ignore_ascii_case(&theirs.uid)
                    && mine.name.eq_ignore_ascii_case(&theirs.name)
                    && mine.vendor.eq_ignore_ascii_case(&theirs.vendor)
            }
            _ => false,
        }
    }
}

/// Enough about a plugin to find it again, or to name it when it is gone.
///
/// ⛔ Stored so a missing plugin becomes a **named placeholder that keeps its
/// state** rather than a hole — `prd.md` § 2.6 and § 12.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PluginIdentity {
    /// The format's own identifier.
    pub uid: String,
    /// What it calls itself.
    pub name: String,
    /// Who made it.
    pub vendor: String,
    /// Which version was in use when the project was saved.
    pub version: String,
}

impl DeviceChain {
    /// ⛔ **Where the instrument is, if there is one.**
    ///
    /// ⚠ The same question was asked three ways — `refusal_at` with `any`,
    /// `drop_refusal_at` with `any`, and `add_device` with `position` because it
    /// needs the index to swap at. One predicate, and the swap-versus-insert
    /// asymmetry reads off it instead of off three copies.
    #[must_use]
    pub fn instrument_index(&self) -> Option<usize> {
        self.devices
            .iter()
            .position(|device| device.domain == Domain::Instrument)
    }
}

/// ⛔ **Does `rest` say `name` again, as a whole name rather than a prefix?**
///
/// ⚠ `Bassline` contains `Bass` and is not `Bass` said twice. The occurrence has
/// to sit on a boundary at both ends — start/end of the string, or a character
/// that is not alphanumeric.
fn says_it_again(rest: &str, name: &str) -> bool {
    rest.match_indices(name).any(|(at, _)| {
        let before_ok = at == 0
            || !rest[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        let after = at + name.len();
        let after_ok = after == rest.len()
            || !rest[after..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
        before_ok && after_ok
    })
}

impl PluginIdentity {
    /// ⛔⛔ **THE NAME TO SHOW, WITH A REPEATED ONE COLLAPSED.**
    ///
    /// ▶ Owner, 2026-09-04: *"for any plugin that looks like this for the name
    /// of the plugin window, could you replace it with just the main name:
    /// `Soundlab 8BIT/1 - Soundlab 8BIT` replaces with `Soundlab 8BIT`"*, then
    /// the limit that makes it safe: *"don't just take the name before the
    /// slash, but if it repeats the main name anywhere twice then take out
    /// everything from the `/` forward because some VST's might have a `/` in
    /// their name"*.
    ///
    /// ⛔ **So the slash is not the rule — the REPEAT is.** `Soundlab 8BIT/1 -
    /// Soundlab 8BIT` says its name twice and collapses; a plugin genuinely
    /// called `Filter/Delay` says two different things and is left exactly as it
    /// is.
    ///
    /// ⛔⛔ **HERE, NOT IN THE WIN32 WINDOW.** It was written in
    /// `wavelyne-host::hostwindow`, a module behind `#![cfg(all(windows, feature =
    /// "hosting"))]` — so the *caption* collapsed while the browser row, the
    /// rack card and the mixer strip, all reading this same `name`, still showed
    /// the doubled one. A producer could not match the window to the row it came
    /// from, and macOS and Linux would each have needed it written again.
    ///
    /// ⚠ **The stored `name` is untouched.** It is what the plugin calls itself
    /// and what a `.wavelyne` file carries; this is a presentation rule.
    #[must_use]
    pub fn display_name(&self) -> String {
        Self::collapse_repeat(&self.name)
    }

    /// ⚠ The rule itself, over a bare string, so it can be tested without
    /// building an identity and so the sandbox can apply it to a caption.
    #[must_use]
    pub fn collapse_repeat(name: &str) -> String {
        // ⛔⛔ **FROM THE RIGHTMOST SLASH, AND THE REPEAT MUST BE A WHOLE NAME.**
        //
        // ⛔ The first draft did `split_once('/')` — the LEFTMOST slash — and then
        // asked only whether the tail `contains` the head. It was wrong twice,
        // and both are exactly the case the owner warned about:
        //
        // - `Mid/Side EQ/1 - Mid/Side EQ` → head `Mid`, and `Side EQ/1 - Mid/Side
        //   EQ` does contain `Mid`, so it answered **`Mid`**. Taking the rightmost
        //   slash gives the longest candidate, which is the real name.
        // - `Bass/Bassline` → head `Bass`, and `Bassline` contains `Bass`, so it
        //   answered **`Bass`** and truncated a genuine two-part name. A repeat
        //   has to be the whole name again, not the start of a longer word.
        for (index, _) in name.rmatch_indices('/') {
            let head = name[..index].trim();
            if head.is_empty() {
                continue;
            }
            if says_it_again(&name[index + 1..], head) {
                return head.to_owned();
            }
        }
        name.to_owned()
    }
}

/// ⛔⛔ **A PRODUCER-DEFINED GROUP OF DEVICES** — TASK-102.
///
/// ▶ **Owner, 2026-09-04:** *"you need to be able to group them together, save
/// the groups, delete them, add an effect to a group, etc., collapse them by
/// their groups, etc., just like Ableton"*, and — on the dot — *"when you group
/// the effects/plugins together that it's just one dot that fills and is hollow
/// when it is on and off for the entire group."*
///
/// # ⛔ Why membership and not nesting
///
/// Ableton's rack is a device that CONTAINS devices, and modelling it that way
/// here would nest [`DeviceChain`] inside itself. ⚠ That breaks four things at
/// once: the chain is `#[serde(transparent)]` over its `Vec`, the render order
/// becomes a tree walk four pieces of code have to agree about, `Note*
/// Instrument? Audio*` has to be re-derived across levels, and **a `.wavelyne`
/// written by this build would not open on one that does not know groups** —
/// which the roadmap names as a format break.
///
/// ▶ **So a group is a NAME over a contiguous run of the flat chain.** Every
/// device carries [`Device::group`]; the run is what the rack draws a header
/// over. An older build reads the devices in the same order, in the same chain,
/// and simply does not draw the header — the music is identical.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DeviceGroup {
    /// Its identity, unique within the track.
    pub id: DeviceGroupId,
    /// What the producer called it.
    pub name: String,
    /// ⛔⛔ **ONE SWITCH FOR THE WHOLE GROUP** — the owner's dot.
    ///
    /// ⚠ **It does not touch the members' own switches.** A producer who
    /// switches a group off and on again gets back exactly what they had,
    /// including the one device inside it they had bypassed on purpose — which
    /// a bulk write over the members would have destroyed.
    pub enabled: bool,
    /// Whether the rack draws it folded. ⚠ A view state that lives in the
    /// project because *"collapse them by their groups"* is a property of the
    /// arrangement a producer built, not of the window they built it in.
    pub collapsed: bool,
}

/// A group's identity within one track's chain.
///
/// ⚠ **A plain number rather than a `Ulid`.** It is unique within one chain and
/// meaningless outside it, it is written into every member device, and a group
/// is created by a producer pressing a button rather than by two machines
/// agreeing — see `crate::id` for where the opposite argument applies.
pub type DeviceGroupId = u32;

/// One device in a chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Device {
    /// Its identity.
    pub id: DeviceId,
    /// What it is.
    pub kind: DeviceKind,
    /// What it consumes and produces. See [`DeviceChain::is_valid`].
    pub domain: Domain,
    /// Whether it is switched on.
    pub enabled: bool,
    /// The plugin's own opaque state.
    ///
    /// ⛔ **Untrusted on the way back in.** It is a length-prefixed blob written
    /// by somebody else's code, and § 2.7 says every one of those is
    /// bounds-checked before it reaches an allocator.
    #[ts(type = "number[]")]
    pub state: Vec<u8>,
    /// ⛔ **A stock device's controls**, in its `DeviceSpec::params` order.
    ///
    /// ▶ **Two representations because they are two different things.** A
    /// stock device's state is a handful of numbers — which is what lets
    /// TASK-084 put it in a line somebody pastes into Discord. A hosted
    /// plugin's is [`Self::state`]: an opaque vendor blob, routinely megabytes,
    /// which no serialiser could make pasteable without truncating it.
    ///
    /// ⚠ **`serde(default)`, so every project written before Phase 7 loads.**
    /// An empty list means "the defaults", which is what a device a producer
    /// added and did not touch actually is.
    #[serde(default)]
    pub params: Vec<f64>,
    /// ⛔ **The samples this device is playing**, by
    /// `wavelyne_dsp::device::DeviceSpec::samples` slot index.
    ///
    /// ▶ **An [`AudioSourceId`], not a path, and that choice carries a lot.**
    /// The project already knows how to hold audio somebody points at: a source
    /// carries its content hash, its channel count, its rate, its waveform
    /// peaks, whether it is embedded in the `.wavelyne` file — and, ⛔ crucially,
    /// what to do when the file has MOVED, which is to keep the reference and
    /// draw it as missing rather than refuse to open the project. A raw path
    /// here would be a second way to own audio, with none of that, and the
    /// second one would be the one that loses a producer's kit.
    ///
    /// ⚠ **`serde(default)` and short lists are ordinary.** A slot nobody has
    /// filled is `None` or simply past the end, which is what a sampler a
    /// producer has just added actually is.
    #[serde(default)]
    pub samples: Vec<Option<AudioSourceId>>,
    /// ⛔⛔ **WHICH PRODUCER-DEFINED GROUP THIS DEVICE IS IN** — TASK-102.
    ///
    /// ⚠ **`serde(default)`, so every project written before this loads** — and
    /// so every project written after it opens on a build that has never heard
    /// of a group. `None` is a device that is in none, which is what every
    /// device in every existing `.wavelyne` is. See [`DeviceGroup`].
    #[serde(default)]
    pub group: Option<DeviceGroupId>,
    /// Which preset it is showing, when it knows.
    pub preset_name: Option<String>,
    /// How much delay it introduces, for graph-wide compensation.
    pub latency_samples: u32,
}

/// ⛔ **One ordered list, well-typed by [`Domain`]** — `prd.md` § 2.4a.
///
/// The chain is valid only if it reads `Note* Instrument? Audio*`, which makes
/// "you cannot put an arpeggiator after a reverb" a property of the type rather
/// than a rule somebody remembers to check.
///
/// ⚠ **Three separate lists was the obvious alternative and it is worse.**
/// With three lists, "where does this device go" is answered by whichever list
/// the drop landed in, reordering across a boundary is a special case, and the
/// render order becomes a concatenation four pieces of code have to agree about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
// ⚠ Transparent over its `Vec`, and `ts-rs` needs telling — see `log::Lamport`.
#[serde(transparent)]
// ⚠ `as`, not `type`. `type` writes the TypeScript text verbatim and generates
// no import, so the binding referred to a `Device` the file had never heard of
// and `tsc` rejected it. `as` tells ts-rs the shape, which keeps the dependency
// tracking that writes the import line.
#[ts(export, export_to = "../../../src/bindings/", as = "Vec<Device>")]
pub struct DeviceChain {
    /// The devices, in render order.
    pub devices: Vec<Device>,
}

impl Track {
    /// ⛔ This track as it is allowed to leave the machine — TASK-106B.
    ///
    /// ⚠ Only the chain carries anything that must not travel; a track's own
    /// fields are its name, colour, gain and routing — the producer's own work.
    #[must_use]
    pub fn shared(&self) -> Self {
        Self {
            chain: self.chain.shared(),
            ..self.clone()
        }
    }

    /// ⛔⛔ **THIS TRACK AS PATTERN MODE PLAYS IT** — TASK-387C, for
    /// [`crate::Project::listening_copy`].
    ///
    /// - ⚠ **Without its automation lanes.** FL Studio's own rule: automation
    ///   belongs to the song's timeline, and a pattern looping on its own is at
    ///   no place on it — so the faders and the strip's knobs stand where the
    ///   mixer holds them, as the owner asked (*"the mixer's faders, mutes and
    ///   solos as in the song"*).
    /// - ⚠ **Its chain without any device's own data**
    ///   ([`DeviceChain::to_listen`]) — a hosted plugin's blob, and a stock
    ///   device's too (R5A-5, the M3 closeout's fifth review round,
    ///   2026-10-31: `DeviceChain::shared` kept a stock device's, up to 64 KiB
    ///   each, copied on every edit). The copy is rebuilt after every edit
    ///   while pattern mode is on, and nothing that reads it — the playback
    ///   worker (clips, notes, drum maps), the transport's loop, the automation
    ///   pass — reads one: the devices that sound are built from the SONG
    ///   (`Projection::apply` is handed the song, never the copy).
    /// - ⛔ **Without its comp** — R5B-4, the same round. A comp names which
    ///   take lane plays over the SONG's bars; a pattern loops at no place on
    ///   the song's timeline, as its automation does not apply, and an audio
    ///   row's copy sits on the main lane at the pattern's bar 1 — so a comp
    ///   over the song's first bars choosing another lane silenced it, with
    ///   nothing to say why.
    ///
    /// ⚠ Every field named rather than `..self.clone()`, so the chain is not
    /// cloned whole to be dropped, and a field added to `Track` is a decision
    /// here about whether pattern mode hears it.
    #[must_use]
    pub fn to_listen(&self) -> Self {
        Self {
            id: self.id,
            kind: self.kind,
            name: self.name.clone(),
            color: self.color,
            height: self.height,
            parent_id: self.parent_id,
            chain: self.chain.to_listen(),
            device_groups: self.device_groups.clone(),
            input: self.input,
            output: self.output,
            sends: self.sends.clone(),
            gain_db: self.gain_db,
            pan: self.pan,
            fx: self.fx,
            muted: self.muted,
            soloed: self.soloed,
            armed: self.armed,
            monitor: self.monitor,
            frozen: self.frozen,
            // ⚠ Pattern mode plays the song's tracks; a lock is the track's.
            locked: self.locked,
            // ⚠ And so is a classic's mark: nothing of it leaves either way.
            classic: self.classic.clone(),
            drum_kit: self.drum_kit,
            drum_lanes: self.drum_lanes.clone(),
            drum_map: self.drum_map.clone(),
            automation: Vec::new(),
            automation_mode: self.automation_mode,
            comp: Vec::new(),
            comp_crossfade_ticks: self.comp_crossfade_ticks,
        }
    }
}

impl Device {
    /// ⛔⛔ **THIS DEVICE AS IT IS ALLOWED TO LEAVE THE MACHINE** — TASK-106B.
    ///
    /// ⛔⛔ **[`Self::state`] DOES NOT CROSS A ROOM**, and this is the same rule
    /// samples get, applied to the one other place somebody else's bytes live.
    /// ▶ Found by review: `Value::shared` swept `Chain` and `Track` into the
    /// catch-all arm with `Bool` and `Int`, and `Project::shared` never looked at
    /// a track's chain at all — so the mechanism built to force a decision gave
    /// the default to the one variant that most needed one.
    ///
    /// ⚠ **Why an opaque blob is exactly the thing to refuse.** This field's own
    /// documentation calls it *"a length-prefixed blob written by somebody else's
    /// code"*, *"routinely megabytes"*. Wavelyne has never inspected it and cannot:
    /// a hosted sampler's state routinely carries **absolute paths to samples**,
    /// and some vendors embed the samples themselves. Sending it would move
    /// exactly what TASK-106B exists to keep still, through a door marked
    /// *"plugin settings"*.
    ///
    /// ⚠ **The cost is real and is the owner's to reverse.** A collaborator's
    /// hosted plugin arrives identified but at its defaults, so plugin *settings*
    /// are not shared even though stock-device settings are ([`Self::params`] is
    /// a handful of numbers this build wrote and can account for). If the owner
    /// decides vendor state should travel, this method is the one place to change.
    ///
    /// ⛔⛔ **A STOCK DEVICE'S STATE IS NOT A BLOB, AND IT TRAVELS** — R3-2, the
    /// M3 review of 2026-10-31. ▶ This cleared `state` for EVERY kind, so once
    /// TASK-378 gave Wavelyne Modelled Synth drawn envelopes and TASK-380 the drum machine its
    /// shaped pads, a joining peer heard factory envelopes and unshaped pads,
    /// and a device a peer restored with its whole track or chain lost its
    /// data — while `Target::DeviceState` sent the same block live. ⚠ A stock
    /// device's block is this build's own: numbers, shapes and kit names, read
    /// back whole by the device (`StockDevice::load_state`), with nowhere to
    /// put a path — its files are [`Self::samples`], by id. Bounded at
    /// `chain::MAX_DEVICE_STATE`, the limit every door checks on the way in;
    /// one past it (which no door lets in) is left behind rather than sent to
    /// be refused.
    #[must_use]
    pub fn shared(&self) -> Self {
        let keeps = self.kind.is_stock() && self.state.len() <= crate::chain::MAX_DEVICE_STATE;
        Self {
            state: if keeps {
                self.state.clone()
            } else {
                Vec::new()
            },
            // ⚠ Every field named rather than `..self.clone()`, so a field added
            // to `Device` is a decision here about whether it travels — and the
            // state is not cloned twice to be dropped once.
            id: self.id,
            kind: self.kind.clone(),
            domain: self.domain,
            enabled: self.enabled,
            params: self.params.clone(),
            samples: self.samples.clone(),
            group: self.group,
            preset_name: self.preset_name.clone(),
            latency_samples: self.latency_samples,
        }
    }
}

impl DeviceChain {
    /// ⛔ Every device in this chain, as they are allowed to leave the machine.
    #[must_use]
    pub fn shared(&self) -> Self {
        Self {
            devices: self.devices.iter().map(Device::shared).collect(),
        }
    }

    /// ⛔ **This chain as pattern mode's copy holds it** — every device without
    /// its own data. See [`Track::to_listen`] for why nothing misses it (R5A-5).
    #[must_use]
    pub fn to_listen(&self) -> Self {
        Self {
            devices: self
                .devices
                .iter()
                .map(|device| Device {
                    // ⚠ Every field named, as `Device::shared` does: the state
                    // is not cloned to be dropped.
                    id: device.id,
                    kind: device.kind.clone(),
                    domain: device.domain,
                    enabled: device.enabled,
                    state: Vec::new(),
                    params: device.params.clone(),
                    samples: device.samples.clone(),
                    group: device.group,
                    preset_name: device.preset_name.clone(),
                    latency_samples: device.latency_samples,
                })
                .collect(),
        }
    }
}

/// ⛔ **The most devices one chain may hold.**
///
/// ⛔ **A bound against untrusted input, NOT a product limit** — the same
/// distinction `wavelyne_audio::graph::MAX_NODES` draws at length. A `.wavelyne` file
/// is untrusted (§ 2.7), and every device in a chain is a node in the render
/// plan and, for a hosted one, a process. A file claiming ten thousand devices
/// on a track is a scan of ten thousand plugin loads.
///
/// ⚠ Sixty-four is more than any real strip: Ableton's own racks are nested
/// rather than long, and a producer with more than a handful on one track is
/// looking at a rack they cannot read.
pub const MAX_CHAIN_LENGTH: usize = 64;

/// ⛔⛔ **THE LARGEST PLUGIN STATE THAT MAY COME BACK OUT OF A FILE.**
///
/// ⚠ **This constant did not exist, and [`Device::state`]'s own doc promised it
/// did** — *"⛔ Untrusted on the way back in … bounds-checked before it reaches
/// an allocator."* ▶ Found by the TASK-141 parser audit: a grep for it over
/// `wavelyne-project`, `wavelyne-app` and `src-tauri` returned **nothing**.
/// The first enforcement was in `wavelyne-host`'s sandbox, long after a
/// `.wavelyne` or `.wavelynerack` had already materialised the blob.
///
/// ⛔ **The same number as `wavelyne_host::device::MAX_STATE_BYTES`, and there
/// are two of them because there must be**: this crate is the file format and
/// must not depend on the host. ⚠ `the_state_bounds_agree` in
/// `tests/a_preset_cannot_be_a_bomb.rs` holds them equal, so the pair cannot
/// drift the way `MAX_MESSAGE_BYTES` and `relay::MAX_BODY_BYTES` once did.
pub const MAX_STATE_BYTES: usize = 64 * 1024 * 1024;

impl DeviceChain {
    /// Whether the chain reads `Note* Instrument? Audio*` **and is a length
    /// this host will build**.
    ///
    /// ⛔ The one rule in § 2.4a, checked in exactly one place. `apply` refuses
    /// any operation that would leave a chain failing this, so an invalid chain
    /// cannot reach the scheduler — or the file.
    ///
    /// ⛔ **The length is checked HERE rather than only where a device is
    /// added**, because a chain also arrives by being *read*: `chain::inserted`
    /// guarded the gesture and nothing guarded the file.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        if self.devices.len() > MAX_CHAIN_LENGTH {
            return false;
        }
        let mut seen_instrument = false;
        let mut seen_audio = false;
        for device in &self.devices {
            match device.domain {
                Domain::Note => {
                    if seen_instrument || seen_audio {
                        return false;
                    }
                }
                Domain::Instrument => {
                    if seen_instrument || seen_audio {
                        return false;
                    }
                    seen_instrument = true;
                }
                Domain::Audio => seen_audio = true,
            }
        }
        true
    }

    /// The sum of every enabled device's latency.
    #[must_use]
    pub fn latency_samples(&self) -> u64 {
        self.devices
            .iter()
            .filter(|device| device.enabled)
            .map(|device| u64::from(device.latency_samples))
            .sum()
    }
}

/// Where a track takes its input from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct InputRouting {
    /// Which device input, when one is chosen.
    pub device_input: Option<u16>,
    //
    // ⛔⛔ **`midi_channel: Option<u8>` WAS HERE, AND IT WAS NEVER SET AND NEVER
    // READ.**
    //
    // ▶ Wiring review, 2026-09-17: a repository-wide grep found exactly two
    // hits — this declaration and its generated TypeScript. Nothing wrote it
    // (`main.rs` sets `device_input` alone) and nothing read it: every MIDI
    // event reaching a track goes through `wavelyne_audio::live` and
    // `NoteBank`, neither of which filters by channel.
    //
    // ⛔ **A field in the FILE FORMAT implies a feature exists.** *"This track
    // listens to channel 10"* is a real thing a producer with two controllers on
    // one interface wants, and carrying the field without the filter or the
    // picker is the product claiming to have it. ⚠ Deleted rather than kept as
    // a to-do: nothing ever wrote a value, so no `.wavelyne` loses anything, and
    // `serde` ignores the key if an older file somehow carries one. When the
    // feature is built it arrives with its filter in `live.rs` and its picker in
    // `ChannelStrip`, together.
    /// ⛔⛔ **TAKE THIS TRACK'S NOTES FROM ANOTHER TRACK'S PLUGIN OUTPUT** —
    /// TASK-088C. Live spells it **"MIDI From → track → Plug-in Output"**.
    ///
    /// ▶ **The field Live has and this model did not.** A plugin that generates
    /// notes — an arpeggiator, a chord device, Freally MIDI Master — writes them
    /// to its event output port during `process`, and every commercial DAW lets
    /// a producer point another track at that stream. Wavelyne drained those notes
    /// from the plugin, encoded them, sent them across the pipe and decoded
    /// them, and then **had nowhere to put them**: a four-stage pipeline with no
    /// consumer.
    ///
    /// ⚠ **A whole track, not a device.** Live routes from the track's plugin
    /// output rather than from one plugin in the chain, and so does this: what
    /// arrives is what leaves that track's note chain and instrument together,
    /// which is what a producer means by "that track's output".
    ///
    /// ⛔ **A cycle is refused**, by the same topological sort that refuses an
    /// audio routing cycle — see `wavelyne_audio::mixer::Mixer::to_graph`. Two
    /// tracks each taking the other's notes has no order to render in.
    ///
    /// ⚠ **Additive, not exclusive.** The track still plays its own clips. A
    /// producer layering an arpeggio over a written part is the ordinary case,
    /// and making this replace the clips would be a routing choice silently
    /// muting a part.
    pub notes_from: Option<TrackId>,
    /// ⛔⛔ **WHOSE AUDIO THIS TRACK'S PLUGINS HEAR ON THEIR SIDECHAIN** —
    /// TASK-361H.
    ///
    /// ▶ Freally Takelight, the stock vocal chain, hears the key for its *Auto
    /// Key* from the beat on its side-chain bus, and the model had no way to
    /// say which track that is. ⚠ **A track's, not a device's** — Reaper's
    /// channels 3/4: every hosted device on the track that has a side-chain
    /// input hears it; one without is untouched. The picker sits on the
    /// device's card all the same, because that is where a producer looks.
    ///
    /// ⚠ The key is the source taken after its devices and before its fader
    /// (Live's *Post FX*), so muting the beat keeps the key listening.
    ///
    /// ⛔ **A cycle is refused** at the gesture and again by the engine's sort,
    /// exactly as [`Self::notes_from`]'s is. ⚠ `serde(default)`: every file
    /// written before this opens with no key.
    #[serde(default)]
    pub key_from: Option<TrackId>,
}

/// Where a track sends its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct OutputRouting {
    /// The bus it feeds. `None` means the master.
    pub to_track: Option<TrackId>,
}

/// One send from a track to a bus.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Send {
    /// Where it goes.
    pub to_track: TrackId,
    /// How much, in decibels.
    pub gain_db: f32,
    /// Whether it is taken before the fader.
    pub pre_fader: bool,
}

/// ⛔ **How far the strip's EQ travels either side of flat**, in decibels —
/// Freally Flipcopy's ±18.
///
/// ⚠ Mirrored by `wavelyne_dsp::strip::EQ_RANGE_DB`, and the duplication is
/// safe by construction rather than by discipline: the engine clamps every
/// knob it is given, so a drift here would change what this model refuses and
/// could never change what the audio does.
pub const STRIP_EQ_RANGE_DB: f32 = 18.0;

/// ⛔⛔ **THE STRIP'S OWN SEVEN EFFECTS** — Freally Flipcopy's knob grid on
/// every mixer strip.
///
/// ▶ **Owner's decision, 2026-10-06:** *"Add Flipcopy's seven per-strip effects
/// to Wavelyne's mixer engine: 3-band EQ, Room, Echo, Heat and Pitch Mod, each
/// saved, undoable, synced in rooms and automatable."*
///
/// ⛔ **Every default is zero, and zero is EXACT bypass** — the engine does not
/// even put a strip whose seven knobs are all zero into the render graph (see
/// `wavelyne_audio::mixer`). ⚠ `serde(default)` on the struct AND on the
/// track's field, so a `.wavelyne` written before this existed opens with
/// every knob at zero and sounds exactly as it did; a file missing one knob is
/// that knob at zero, never a refused project.
///
/// ⚠ **Scalars a producer drags**, so each knob is its own
/// [`crate::op::TrackField`] — one undo step per gesture and one target per
/// knob for last-writer-wins, exactly as the fader and the pan are.
///
/// ⛔⛔ **AND SINCE TASK-423 (FR-130), HANDSCORE'S TWO: GRANULAR AND THE STRIP
/// COMPRESSOR** — the owner's answer (2026-11-04): *"all of them"*. Granular
/// is a knob like the seven (0 is not there). The compressor is a switch and
/// five settings: off by default, and while it is off its settings change
/// nothing, so they keep Handscore's starting point (−18 dB, 4:1, 10 ms,
/// 150 ms, 0 dB) rather than zero. ⚠ A `.wavelyne` written before them opens
/// with Granular at zero and the compressor off at those settings — exactly
/// what it sounded like.
///
/// ⛔⛔ **AND SINCE TASK-864, WHAT HEAT IS MADE OF** — the owner's *"tape, tube,
/// soft, clip for built-in"* (2026-11-14). [`Self::heat_character`] chooses the
/// engine the Heat knob drives: the strip's own drive (0, the default, so a
/// file written before it sounds as it did), `Wavelyne Tape`'s machine (1),
/// `Wavelyne Tube Saturator`'s stage (2), the shared shaper's soft knee (3) or
/// `Wavelyne Clipper`'s curve (4) — `wavelyne_dsp::strip::Character`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct StripFx {
    /// The low shelf (120 Hz), −18 to +18 dB. 0 is flat.
    pub eq_low_db: f32,
    /// The mid bell (1 kHz), −18 to +18 dB. 0 is flat.
    pub eq_mid_db: f32,
    /// The high shelf (6 kHz), −18 to +18 dB. 0 is flat.
    pub eq_high_db: f32,
    /// The reverb send, 0 to 1. 0 is none.
    pub room: f32,
    /// The tempo-synced delay send, 0 to 1. 0 is none.
    pub echo: f32,
    /// The drive, 0 to 1. 0 is clean.
    pub heat: f32,
    /// The Pitch Mod macro — Lift, Grain and Air — 0 to 1. 0 is untouched.
    pub pitch_mod: f32,
    /// ⛔ **Granular** (TASK-423, Handscore's FR-089): a grain cloud read from
    /// the strip's own last seconds, feedback echoes, a diffusing wash and
    /// width, raised together — 0 to 1. 0 is not there.
    pub granular: f32,
    /// ⛔ **The strip compressor, on (1) or off (0)** — TASK-423. Off by
    /// default; off, the settings below change nothing.
    pub compressor_on: f32,
    /// Its threshold, −60 to 0 dB (−18).
    pub compressor_threshold_db: f32,
    /// Its ratio, 1 to 20 (4).
    pub compressor_ratio: f32,
    /// Its attack, 0.05 to 300 ms (10).
    pub compressor_attack_ms: f32,
    /// Its release, 5 to 3000 ms (150).
    pub compressor_release_ms: f32,
    /// Its makeup, −12 to +24 dB (0).
    pub compressor_makeup_db: f32,
    /// ⛔ **Heat's character** (TASK-864): 0 Heat, 1 Tape, 2 Tube, 3 Soft,
    /// 4 Clip. ⚠ A choice kept as a number, as the compressor's switch is, so
    /// it is saved, undone, shared and automated by the one path every knob
    /// takes; the engine rounds it and holds it to the list.
    pub heat_character: f32,
    /// ⛔ **What the strip compressor is compressing** (TASK-867, the owner's
    /// *"comp has general, vocal, guitar, bass, synthesizer, drums"*): 0 General
    /// (the strip compressor as it always was, and the default, so a file
    /// written before it sounds the same), 1 Levelling, 2 Optical, 3 Slow optical,
    /// 4 Clean, 5 Fast — `wavelyne_dsp::strip::Source` (named by how it behaves since
    /// 2026-12-05; a file keeps its choice by its place). ⚠ A choice kept as a number,
    /// as Heat's character is.
    pub compressor_source: f32,
    /// ⛔ **Tame** (TASK-867, the owner's *"tame - resonator for harsh
    /// frequencies"*), 0 to 1: how much of a ringing resonance is taken off, by
    /// `Wavelyne Resonance`'s own engine on the strip. Zero is off, and the
    /// default.
    pub tame: f32,
}

impl Default for StripFx {
    /// Every knob at zero and the compressor off at Handscore's starting point.
    fn default() -> Self {
        Self {
            eq_low_db: 0.0,
            eq_mid_db: 0.0,
            eq_high_db: 0.0,
            room: 0.0,
            echo: 0.0,
            heat: 0.0,
            pitch_mod: 0.0,
            granular: 0.0,
            compressor_on: 0.0,
            compressor_threshold_db: StripFxField::CompressorThresholdDb.default_value(),
            compressor_ratio: StripFxField::CompressorRatio.default_value(),
            compressor_attack_ms: StripFxField::CompressorAttackMs.default_value(),
            compressor_release_ms: StripFxField::CompressorReleaseMs.default_value(),
            compressor_makeup_db: StripFxField::CompressorMakeupDb.default_value(),
            heat_character: 0.0,
            compressor_source: 0.0,
            tame: 0.0,
        }
    }
}

impl StripFx {
    /// ⛔ **Is every knob at its default?** ⚠ Exact equality — a knob nudged to
    /// 0.001 is a knob a producer touched, and it is heard.
    #[must_use]
    pub fn is_default(&self) -> bool {
        StripFxField::ALL
            .iter()
            .all(|field| field.get(self) == field.default_value())
    }
}

/// ⛔ **One of the strip's seven knobs, by name** — what the page sends to say
/// which one it turned.
///
/// ⚠ The wire names are the [`StripFx`] field names (`eqLowDb` … `pitchMod`),
/// so the page names a knob the same way whether it reads one or turns one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum StripFxField {
    /// [`StripFx::eq_low_db`].
    EqLowDb,
    /// [`StripFx::eq_mid_db`].
    EqMidDb,
    /// [`StripFx::eq_high_db`].
    EqHighDb,
    /// [`StripFx::room`].
    Room,
    /// [`StripFx::echo`].
    Echo,
    /// [`StripFx::heat`].
    Heat,
    /// [`StripFx::pitch_mod`].
    PitchMod,
    /// [`StripFx::granular`] — TASK-423.
    Granular,
    /// [`StripFx::compressor_on`] — TASK-423.
    CompressorOn,
    /// [`StripFx::compressor_threshold_db`].
    CompressorThresholdDb,
    /// [`StripFx::compressor_ratio`].
    CompressorRatio,
    /// [`StripFx::compressor_attack_ms`].
    CompressorAttackMs,
    /// [`StripFx::compressor_release_ms`].
    CompressorReleaseMs,
    /// [`StripFx::compressor_makeup_db`].
    CompressorMakeupDb,
    /// [`StripFx::heat_character`] — TASK-864.
    HeatCharacter,
    /// [`StripFx::compressor_source`] — TASK-867.
    CompressorSource,
    /// [`StripFx::tame`] — TASK-867.
    Tame,
}

impl StripFxField {
    /// All of them, in the order the engine lists them: the seven, Granular,
    /// the compressor's switch and five settings (TASK-423), then Heat's
    /// character (TASK-864, appended).
    pub const ALL: [Self; 17] = [
        Self::EqLowDb,
        Self::EqMidDb,
        Self::EqHighDb,
        Self::Room,
        Self::Echo,
        Self::Heat,
        Self::PitchMod,
        Self::Granular,
        Self::CompressorOn,
        Self::CompressorThresholdDb,
        Self::CompressorRatio,
        Self::CompressorAttackMs,
        Self::CompressorReleaseMs,
        Self::CompressorMakeupDb,
        Self::HeatCharacter,
        Self::CompressorSource,
        Self::Tame,
    ];

    /// ⛔ **The knob's travel**, as `(lowest, highest)`.
    #[must_use]
    pub const fn range(self) -> (f32, f32) {
        match self {
            Self::EqLowDb | Self::EqMidDb | Self::EqHighDb => {
                (-STRIP_EQ_RANGE_DB, STRIP_EQ_RANGE_DB)
            }
            Self::Room
            | Self::Echo
            | Self::Heat
            | Self::PitchMod
            | Self::Granular
            | Self::CompressorOn
            | Self::Tame => (0.0, 1.0),
            Self::CompressorThresholdDb => (-60.0, 0.0),
            Self::CompressorRatio => (1.0, 20.0),
            Self::CompressorAttackMs => (0.05, 300.0),
            Self::CompressorReleaseMs => (5.0, 3_000.0),
            Self::CompressorMakeupDb => (-12.0, 24.0),
            // ⚠ The last of the five characters — `wavelyne_dsp::strip::Character::ALL`.
            Self::HeatCharacter => (0.0, 4.0),
            // ⚠ The last of the six sources — `wavelyne_dsp::strip::Source::ALL`.
            Self::CompressorSource => (0.0, 5.0),
        }
    }

    /// ⛔ **Where it sits by default.** Zero for every knob, and zero is that
    /// stage out of the path; the compressor's settings start at Handscore's
    /// (TASK-423) and sound only once its switch is on.
    #[must_use]
    pub const fn default_value(self) -> f32 {
        match self {
            Self::CompressorThresholdDb => -18.0,
            Self::CompressorRatio => 4.0,
            Self::CompressorAttackMs => 10.0,
            Self::CompressorReleaseMs => 150.0,
            Self::EqLowDb
            | Self::EqMidDb
            | Self::EqHighDb
            | Self::Room
            | Self::Echo
            | Self::Heat
            | Self::PitchMod
            | Self::Granular
            | Self::CompressorOn
            | Self::CompressorMakeupDb
            | Self::HeatCharacter
            | Self::CompressorSource
            | Self::Tame => 0.0,
        }
    }

    /// What a refusal calls it.
    #[must_use]
    pub const fn what(self) -> &'static str {
        match self {
            Self::EqLowDb => "the strip's low EQ",
            Self::EqMidDb => "the strip's mid EQ",
            Self::EqHighDb => "the strip's high EQ",
            Self::Room => "the strip's room",
            Self::Echo => "the strip's echo",
            Self::Heat => "the strip's heat",
            Self::PitchMod => "the strip's pitch mod",
            Self::Granular => "the strip's granular",
            Self::CompressorOn => "the strip compressor's switch",
            Self::CompressorThresholdDb => "the strip compressor's threshold",
            Self::CompressorRatio => "the strip compressor's ratio",
            Self::CompressorAttackMs => "the strip compressor's attack",
            Self::CompressorReleaseMs => "the strip compressor's release",
            Self::CompressorMakeupDb => "the strip compressor's makeup",
            Self::HeatCharacter => "the strip's heat character",
            Self::CompressorSource => "the strip compressor's source",
            Self::Tame => "the strip's tame",
        }
    }

    /// The knob's value.
    #[must_use]
    pub const fn get(self, fx: &StripFx) -> f32 {
        match self {
            Self::EqLowDb => fx.eq_low_db,
            Self::EqMidDb => fx.eq_mid_db,
            Self::EqHighDb => fx.eq_high_db,
            Self::Room => fx.room,
            Self::Echo => fx.echo,
            Self::Heat => fx.heat,
            Self::PitchMod => fx.pitch_mod,
            Self::Granular => fx.granular,
            Self::CompressorOn => fx.compressor_on,
            Self::CompressorThresholdDb => fx.compressor_threshold_db,
            Self::CompressorRatio => fx.compressor_ratio,
            Self::CompressorAttackMs => fx.compressor_attack_ms,
            Self::CompressorReleaseMs => fx.compressor_release_ms,
            Self::CompressorMakeupDb => fx.compressor_makeup_db,
            Self::HeatCharacter => fx.heat_character,
            Self::CompressorSource => fx.compressor_source,
            Self::Tame => fx.tame,
        }
    }

    /// Where the knob's value is kept.
    pub fn slot(self, fx: &mut StripFx) -> &mut f32 {
        match self {
            Self::EqLowDb => &mut fx.eq_low_db,
            Self::EqMidDb => &mut fx.eq_mid_db,
            Self::EqHighDb => &mut fx.eq_high_db,
            Self::Room => &mut fx.room,
            Self::Echo => &mut fx.echo,
            Self::Heat => &mut fx.heat,
            Self::PitchMod => &mut fx.pitch_mod,
            Self::Granular => &mut fx.granular,
            Self::CompressorOn => &mut fx.compressor_on,
            Self::CompressorThresholdDb => &mut fx.compressor_threshold_db,
            Self::CompressorRatio => &mut fx.compressor_ratio,
            Self::CompressorAttackMs => &mut fx.compressor_attack_ms,
            Self::CompressorReleaseMs => &mut fx.compressor_release_ms,
            Self::CompressorMakeupDb => &mut fx.compressor_makeup_db,
            Self::HeatCharacter => &mut fx.heat_character,
            Self::CompressorSource => &mut fx.compressor_source,
            Self::Tame => &mut fx.tame,
        }
    }

    /// ⛔ **The automation lane value (0..1) as this knob's position** — and
    /// [`Self::to_lane`] is the inverse. ⚠ A lane is a fraction of the knob's
    /// travel, as every lane is (see `crate::automation`), so the EQ's centre —
    /// flat — is a lane at 0.5.
    #[must_use]
    pub fn at_lane(self, lane: f32) -> f32 {
        let (low, high) = self.range();
        let lane = if lane.is_finite() {
            lane.clamp(0.0, 1.0)
        } else {
            0.0
        };
        lane.mul_add(high - low, low)
    }

    /// A knob position as a lane value, 0..1.
    #[must_use]
    pub fn to_lane(self, value: f32) -> f32 {
        let (low, high) = self.range();
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    }
}

/// A track.
///
/// ⚠ **No `clips` field**, and that is deliberate — clips live in one flat map
/// on [`crate::Project`]. See [`crate::Project::clips`] for the reason.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Track {
    /// Its identity.
    pub id: TrackId,
    /// What it carries.
    pub kind: TrackKind,
    /// What the producer calls it.
    pub name: String,
    /// Its colour, as `0x00RRGGBB`.
    pub color: u32,
    /// How tall it draws, in pixels.
    pub height: u32,
    /// The group it is folded into, if any.
    pub parent_id: Option<TrackId>,
    /// Its devices, in render order.
    pub chain: DeviceChain,
    /// ⛔⛔ **THE GROUPS OVER THAT CHAIN** — TASK-102.
    ///
    /// ⚠ **Beside the chain rather than inside it**, because `DeviceChain` is
    /// `#[serde(transparent)]` over its `Vec` and a second field there would
    /// change the shape of every `.wavelyne` ever written. ⚠ `serde(default)`, so
    /// an older build opens a project with groups in it and a newer build opens
    /// one without.
    #[serde(default)]
    pub device_groups: Vec<DeviceGroup>,
    /// Where it takes input from.
    pub input: InputRouting,
    /// Where it sends output.
    pub output: OutputRouting,
    /// Its sends.
    pub sends: Vec<Send>,
    /// Fader position, in decibels.
    pub gain_db: f32,
    /// Pan, −1.0 hard left to 1.0 hard right.
    pub pan: f32,
    /// ⛔ **The strip's own seven effects** — Low, Mid, High, Room, Echo, Heat
    /// and Pitch Mod. See [`StripFx`].
    ///
    /// ⚠ `serde(default)`, so a `.wavelyne` written before it opens with every
    /// knob at zero — which is exact bypass, so it sounds as it always did.
    #[serde(default)]
    pub fx: StripFx,
    /// Whether it is muted.
    pub muted: bool,
    /// Whether it is soloed.
    pub soloed: bool,
    /// Whether it is armed for recording.
    pub armed: bool,
    /// Whether its input is monitored.
    ///
    /// ⛔ **False by default, and it stays that way.** A microphone in front of
    /// the monitors feeds back the moment an input is selected — the Phase 2
    /// gate names this exactly.
    pub monitor: bool,
    /// Whether it has been rendered to audio to save CPU.
    pub frozen: bool,
    /// ⛔⛔ **LOCKED: ITS NOTES AND CLIPS CANNOT BE CHANGED** — TASK-393A (owner,
    /// 2026-11-02, TASK-390: the sheet tray chip's *Lock* "locks the track").
    ///
    /// ▶ While it is on, every edit that would change what this track plays —
    /// a note in the piano roll or the drum grid, a step in the rack, a clip
    /// placed, moved, trimmed, split, pasted, converted or deleted, a take
    /// recorded into it, a file dropped on it — is refused where it starts:
    /// this machine's own gestures, undos and redos (`Project::commit`,
    /// `History`), naming the track ([`crate::project::ApplyError::Locked`]).
    /// ⛔⛔ A peer's operation is admitted (R1, the M4 code review): it was
    /// asked on the peer's machine, whose own UI refuses it once the lock
    /// arrives, so every machine converges. ⚠ And a take that started while
    /// the track was unlocked lands at Stop (R2).
    /// ⚠ The lock itself, the name, the colour, the fader, the pan, mute and
    /// solo, the devices and the routing stay free: it guards the music, not
    /// the mix.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens unlocked —
    /// and a track field ([`crate::op::TrackField::Locked`]), so it is saved,
    /// undone and carried to a room's peers like the mute is.
    #[serde(default)]
    pub locked: bool,
    /// ⛔⛔ **A CLASSIC'S PART, WHICH STAYS IN WAVELYNE** — FR-118, TASK-408
    /// (Freally Handscore's *only a classic's chords may be dragged*): the
    /// title of the public-domain classic whose melody, counter or bass this
    /// track carries; `None` for every other track.
    ///
    /// ▶ Handscore's melody check locks every part of a classic but its
    /// chords. A classic opened as a project or as lesson material marks the
    /// tracks it lands, and every door that drags a track out of Wavelyne
    /// (`wavelyne_app::dragout`: the arrangement's handles, the Sheets tray's
    /// grip and *Drag all*) refuses a marked one, saying why. ⚠ The track's
    /// own, so it is saved and opened, undone and redone, copied with the track
    /// and carried to a room's peers with it — and no edit takes it off: it is
    /// not a [`crate::op::TrackField`].
    ///
    /// ⚠ `serde(default)` and left out when `None`, so every `.wavelyne`
    /// written before it — and every track that is not a classic's — reads and
    /// writes exactly as it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub classic: Option<String>,
    /// ⛔ **This track's notes are a DRUM KIT** — TASK-057, FR-021.
    ///
    /// ⛔ **It is a property of the TRACK, not of a pattern.** A choke group
    /// says "the open hat silences the closed hat", which is a fact about the
    /// KIT — and two patterns on one track that disagreed about the kit would
    /// be two answers to the same question. It is also how a producer thinks:
    /// *this is my drum track*.
    ///
    /// ⚠ It decides which editor a clip on this track opens — see
    /// `components/editors/routing.ts`. Until Phase 7's instruments land it is
    /// the only thing that says a track is a kit; when a drum instrument exists,
    /// this is what it will set.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    pub drum_kit: bool,
    /// ⛔ **The kit's lanes**, by pitch — TASK-057.
    ///
    /// ⚠ **Only the lanes a producer has TOUCHED.** A kit is 128 possible
    /// pitches and a drum grid draws the ones with notes in them; storing 128
    /// rows of defaults in every project would be 128 rows nobody reads. A
    /// pitch with no entry here is an unnamed, unmuted, unchoked lane.
    ///
    /// ⚠ In pitch order, and one entry per pitch — checked on apply.
    #[serde(default)]
    pub drum_lanes: Vec<DrumLane>,
    /// ⛔⛔ **The Drum Map** — TASK-380B (Freally Handscore's FR-152): which
    /// kit piece each row of an imported drum part plays, **non-destructively**.
    ///
    /// ⛔ The notes stay as they came; `clipwindow::placed_notes` — the one
    /// placement rule — sounds each through this map, so playback, the export
    /// and the stage hear and see the same piece. `None` is no map: every note
    /// plays its own pitch, as it always has.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    pub drum_map: Option<DrumMap>,
    /// ⛔ **Its automation** — TASK-058, FR-021.
    ///
    /// ⚠ **In target order, one lane per parameter.** Two lanes for one
    /// parameter would be two answers to where the fader is, and whichever a
    /// reader found first would win. Checked on apply.
    ///
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    pub automation: Vec<crate::automation::AutomationLane>,
    /// ⛔ **How this track follows its automation while a control is touched.**
    ///
    /// ⚠ A track setting rather than a global one, because a producer writes
    /// one part at a time — and a global mode would arm every track at once.
    #[serde(default)]
    pub automation_mode: crate::automation::AutomationMode,
    /// ⛔ **The comp** — which take lane plays over which span — TASK-059.
    ///
    /// ⛔ **A list of CHOICES, not a copy.** See `crate::takes`. ⚠ Sorted,
    /// non-overlapping and never empty-spanned; checked on apply, and
    /// `takes::swipe` is the only thing that should ever build one.
    #[serde(default)]
    pub comp: Vec<crate::takes::CompRegion>,
    /// ⛔ How long a crossfade sits at each comp seam, in ticks.
    ///
    /// ⚠ Not zero by default: a hard cut between two takes of one line
    /// clicks. See `takes::DEFAULT_COMP_CROSSFADE`.
    #[serde(default = "default_comp_crossfade")]
    #[ts(type = "number")]
    pub comp_crossfade_ticks: u64,
}

/// ⚠ A named function because `serde(default = ...)` takes a path, and the
/// value has to be the one `takes` publishes rather than a second copy of it.
fn default_comp_crossfade() -> u64 {
    crate::takes::DEFAULT_COMP_CROSSFADE
}

/// ⛔ **One voice of a drum kit** — TASK-057, FR-021.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DrumLane {
    /// Which MIDI pitch this voice is.
    pub pitch: u8,
    /// What the producer calls it. ⚠ Empty means "use the pitch's name".
    pub name: String,
    /// ⛔ **Silenced.** ⚠ A lane mute, not a track mute — the rest of the kit
    /// still plays, which is the whole point of muting one voice.
    pub muted: bool,
    /// ⛔ **Which choke group it belongs to**, or `None`.
    ///
    /// ⛔ **A voice in a group silences every other voice in that group.** It is
    /// what makes a closed hat cut off an open one, and it is the one thing a
    /// drum kit needs that a piano roll has no idea about. ⚠ Groups are
    /// numbered rather than named: the number is a producer's own label and
    /// there is nothing for a name to say that "1" does not.
    pub choke_group: Option<u8>,
    /// ⛔ **Soloed** — TASK-380A: while any lane of the kit is soloed, only the
    /// soloed lanes play ([`kit_plays`]).
    ///
    /// ⚠ A LANE solo, inside the track — the drum machine's per-pad solo
    /// (Handscore's FR-144), whose one home is here, beside the lane mute.
    /// ⚠ `serde(default)` so a `.wavelyne` written before it opens.
    #[serde(default)]
    pub soloed: bool,
}

/// ⛔⛔ **A TRACK'S DRUM MAP** — TASK-380B (Handscore's FR-152,
/// `wavelyne_score::drummap::DrumMap`).
///
/// ⚠ **The same JSON as the score crate's map**, field for field, so the app
/// reads it there (`wavelyne_app::drummap`) and every rule — a preset's
/// reading, a piece's General MIDI note, the fold of six toms onto four — has
/// one home. The model holds only its shape and its bounds: this crate does not
/// know what a kit is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DrumMap {
    /// The layout an imported part is read by.
    pub preset: DrumMapPreset,
    /// ⛔ The rows the producer changed — each overrides the preset's reading.
    /// ⚠ In note order, one per note: checked on apply.
    pub rows: Vec<DrumMapRow>,
}

/// ⛔ **The layouts a part can be read by** — `drummap::Preset`, by name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum DrumMapPreset {
    /// General MIDI: the default, and how generated drums are played.
    #[default]
    GeneralMidi,
    /// Ableton's Drum Rack (read as General MIDI).
    AbletonDrumRack,
    /// FL Studio's FPC (read as General MIDI).
    FlStudioFpc,
    /// Logic's Drummer (its General MIDI rows).
    LogicDrummer,
    /// EZdrummer and Superior Drummer.
    Toontrack,
    /// Addictive Drums (its General MIDI rows).
    AddictiveDrums,
}

/// ⛔ **One row the producer changed**: a note of the part, and what it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DrumMapRow {
    /// The note, as the part holds it.
    pub note: u8,
    /// What it plays.
    pub target: DrumMapTarget,
}

/// ⛔ **What a row plays** — `drummap::Target`, the same JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "piece", rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum DrumMapTarget {
    /// A piece of the kit: the drummer plays it.
    Piece(DrumPiece),
    /// Heard, never played by the drummer.
    NotOnKit,
    /// An 808's sub notes: the bassline's, never the kit's.
    Bassline,
}

/// ⛔ **A piece of the kit** — `drummap::KitPiece`, by name. ⚠ The app holds
/// the two lists together (`wavelyne_app::drummap`'s tests), so a piece added
/// to one and not the other fails there, never in a producer's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
#[allow(missing_docs)]
pub enum DrumPiece {
    Kick,
    Snare,
    CrossStick,
    Rimshot,
    HatClosed,
    HatOpen,
    HatPedal,
    Tom1,
    Tom2,
    Tom3,
    Tom4,
    CrashLeft,
    CrashRight,
    Ride,
    RideBell,
    China,
    Splash,
    Cowbell,
}

impl Track {
    /// A new track of the given kind, with Wavelyne's defaults.
    #[must_use]
    pub fn new(kind: TrackKind, name: impl Into<String>) -> Self {
        Self {
            id: TrackId::new(),
            kind,
            name: name.into(),
            color: DEFAULT_TRACK_COLOR,
            height: DEFAULT_TRACK_HEIGHT,
            parent_id: None,
            chain: DeviceChain::default(),
            // ⚠ A new track has no groups, which is what every track in every
            // project written before TASK-102 also has.
            device_groups: Vec::new(),
            input: InputRouting::default(),
            output: OutputRouting::default(),
            sends: Vec::new(),
            gain_db: 0.0,
            pan: 0.0,
            // ⛔ Every knob at zero, which is exact bypass.
            fx: StripFx::default(),
            muted: false,
            soloed: false,
            armed: false,
            // ⛔ See the field. Never true by default.
            monitor: false,
            frozen: false,
            // ⚠ A new track is free to edit — TASK-393A.
            locked: false,
            // ⚠ And the producer's own — FR-118.
            classic: None,
            drum_kit: false,
            drum_lanes: Vec::new(),
            drum_map: None,
            automation: Vec::new(),
            automation_mode: crate::automation::AutomationMode::Read,
            comp: Vec::new(),
            comp_crossfade_ticks: crate::takes::DEFAULT_COMP_CROSSFADE,
        }
    }

    /// ⛔ **Why this track's notes and clips cannot change, if they cannot** —
    /// TASK-393A: its lock, as the model refuses it
    /// ([`crate::project::ApplyError::locked`]). ⚠ For a fail-fast preview
    /// (a drop, record pressed) that asks before any work starts; the model's
    /// own check stays the one that decides.
    #[must_use]
    pub fn lock_refusal(&self) -> Option<crate::project::ApplyError> {
        self.locked
            .then(|| crate::project::ApplyError::locked(self.id, &self.name))
    }
}

/// The colour a track opens at.
pub const DEFAULT_TRACK_COLOR: u32 = 0x0055_8899;
/// How tall a track opens, in pixels.
pub const DEFAULT_TRACK_HEIGHT: u32 = 96;

/// ⛔ **What a drum kit actually sounds** — TASK-057, FR-021.
///
/// ⛔ **ONE function, used by the editor and by whatever plays it.** A grid that
/// drew a lane as silent while the engine played it would be the defect Build
/// Philosophy § 5 is written against, and the only way to stop that is for both
/// to ask the same question here.
///
/// ⚠ A pitch with no lane is an ordinary voice: unnamed, unmuted, unchoked.
///
/// ⛔ **TASK-380A: while any lane is soloed, only the soloed lanes play** — a
/// voice with no lane included, since nobody soloed it. A lane both soloed and
/// muted stays silent, as a mixer's channel does: the mute is the louder word.
#[must_use]
pub fn kit_plays(lanes: &[DrumLane], pitch: u8) -> bool {
    let lane = lane_for(lanes, pitch);
    if lane.is_some_and(|lane| lane.muted) {
        return false;
    }
    !lanes.iter().any(|each| each.soloed) || lane.is_some_and(|lane| lane.soloed)
}

/// The lane for one pitch, if the kit has named it.
#[must_use]
pub fn lane_for(lanes: &[DrumLane], pitch: u8) -> Option<&DrumLane> {
    lanes.iter().find(|lane| lane.pitch == pitch)
}

/// ⛔ **Which notes a choke group silences** — TASK-057, FR-021.
///
/// ⛔ **A voice in a group cuts every OTHER voice in that group that is still
/// sounding.** That is what makes a closed hat stop an open one, and it is the
/// one thing a drum kit needs that a piano roll has no idea about.
///
/// Takes notes in time order and answers each one's end tick, shortened to the
/// next note in the same choke group. ⚠ A note is never LENGTHENED — a choke
/// can only cut something short.
///
/// ⚠ The answer is (id, end tick) rather than mutated notes, because a choke
/// is not an edit: it is how the kit sounds, and rewriting the notes would put
/// the kit's behaviour into the producer's music where undo could take it back.
#[must_use]
pub fn choked_ends(
    lanes: &[DrumLane],
    notes: &[crate::source::Note],
) -> Vec<(crate::id::NoteId, u64)> {
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|at| notes[*at].start_tick);

    let mut out = Vec::with_capacity(notes.len());
    for (place, at) in order.iter().enumerate() {
        let note = &notes[*at];
        let mut end = note.start_tick.saturating_add(note.length_ticks);
        let Some(group) = lane_for(lanes, note.pitch).and_then(|lane| lane.choke_group) else {
            out.push((note.id, end));
            continue;
        };
        // ⚠ Only notes that start LATER can choke this one, and only the
        // first of them matters — anything after it is past the cut already.
        for later in &order[place + 1..] {
            let other = &notes[*later];
            if other.start_tick <= note.start_tick {
                continue;
            }
            if lane_for(lanes, other.pitch).and_then(|lane| lane.choke_group) != Some(group) {
                continue;
            }
            end = end.min(other.start_tick);
            break;
        }
        out.push((note.id, end));
    }
    out
}

#[cfg(test)]
mod tests {

    use super::PluginIdentity;

    /// ⛔⛔ **THE TWO THE OWNER NAMED, AND THE ONE THAT MUST SURVIVE.**
    #[test]
    fn a_name_that_repeats_itself_is_collapsed() {
        assert_eq!(
            PluginIdentity::collapse_repeat("Soundlab 8BIT/1 - Soundlab 8BIT"),
            "Soundlab 8BIT"
        );
        assert_eq!(
            PluginIdentity::collapse_repeat("Freally MIDI Master/1 - Freally MIDI Master"),
            "Freally MIDI Master"
        );
    }

    /// ⛔ **A slash is not the rule; the repeat is.** A plugin whose real name
    /// contains a slash keeps every character of it — which is the whole reason
    /// this is not `split_once('/').0`.
    #[test]
    fn a_slash_in_a_real_name_is_left_alone() {
        for name in [
            "Filter/Delay",
            "Mid/Side Compressor",
            "A/B - Something Else",
            // ⛔⛔ **THE THREE THE FIRST DRAFT GOT WRONG**, all found by review
            // rather than by this test — which had picked exactly the inputs
            // that dodge the defect. A prefix is not a repeat.
            "Bass/Bassline",
            "Comp/Compressor",
            "Filter/FilterBank",
        ] {
            assert_eq!(PluginIdentity::collapse_repeat(name), name, "{name}");
        }
    }

    /// ⛔⛔ **A NAME THAT CONTAINS A SLASH *AND* REPEATS ITSELF.**
    ///
    /// ▶ The owner's constraint was *"some VST's might have a `/` in their
    /// name"*, and this is where the two rules meet: the head has to be taken
    /// from the **rightmost** slash, or `Mid/Side EQ/1 - Mid/Side EQ` collapses
    /// to `Mid`.
    #[test]
    fn a_slashed_name_that_repeats_keeps_all_of_itself() {
        assert_eq!(
            PluginIdentity::collapse_repeat("Mid/Side EQ/1 - Mid/Side EQ"),
            "Mid/Side EQ"
        );
        assert_eq!(PluginIdentity::collapse_repeat("A/B/1 - A/B"), "A/B");
    }

    /// ⚠ An ordinary name passes through untouched.
    #[test]
    fn an_ordinary_name_is_untouched() {
        assert_eq!(
            PluginIdentity::collapse_repeat("Soundlab CL-2A"),
            "Soundlab CL-2A"
        );
        assert_eq!(PluginIdentity::collapse_repeat(""), "");
    }

    /// ⛔ **And the identity answers with the collapsed one**, which is what
    /// every list, card and window caption actually reads.
    #[test]
    fn the_identity_shows_the_collapsed_name() {
        let identity = PluginIdentity {
            uid: "com.soundlab.8bit".to_owned(),
            name: "Soundlab 8BIT/1 - Soundlab 8BIT".to_owned(),
            vendor: "Soundlab".to_owned(),
            version: "1".to_owned(),
        };
        assert_eq!(identity.display_name(), "Soundlab 8BIT");
        assert_eq!(
            identity.name, "Soundlab 8BIT/1 - Soundlab 8BIT",
            "the stored name is what the plugin calls itself and is untouched"
        );
    }
    use super::*;

    fn device(domain: Domain) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "eq".to_owned(),
            },
            domain,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    fn chain(domains: &[Domain]) -> DeviceChain {
        DeviceChain {
            devices: domains.iter().copied().map(device).collect(),
        }
    }

    #[test]
    fn a_chain_longer_than_this_host_will_build_is_not_valid() {
        // ⛔ **§ 2.7: a `.wavelyne` file is untrusted, and a chain arrives by
        // being READ as well as by being edited.** `chain::inserted` guarded
        // the gesture; nothing guarded the file, so a project claiming ten
        // thousand devices on a track was ten thousand nodes in the render plan
        // and — for hosted ones — ten thousand processes.
        let device = |domain| Device {
            id: crate::id::DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "wavelyne.gain".to_owned(),
            },
            domain,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        };
        let mut chain = DeviceChain::default();
        for _ in 0..MAX_CHAIN_LENGTH {
            chain.devices.push(device(Domain::Audio));
        }
        assert!(chain.is_valid(), "the limit itself is allowed");

        chain.devices.push(device(Domain::Audio));
        assert!(
            !chain.is_valid(),
            "one past it is refused — and `Project::apply` is what acts on that"
        );
    }

    #[test]
    fn an_empty_chain_is_valid() {
        // ⚠ An audio track simply has no instrument and no note devices, so it
        // needs no separate model — § 2.4a.
        assert!(chain(&[]).is_valid());
    }

    #[test]
    fn note_then_instrument_then_audio_is_the_valid_shape() {
        assert!(chain(&[
            Domain::Note,
            Domain::Note,
            Domain::Instrument,
            Domain::Audio,
            Domain::Audio
        ])
        .is_valid());
    }

    #[test]
    fn an_arpeggiator_after_a_reverb_is_not_representable() {
        // ⛔ The sentence § 2.4a uses, as a test.
        assert!(!chain(&[Domain::Audio, Domain::Note]).is_valid());
    }

    #[test]
    fn a_note_device_after_the_instrument_is_refused() {
        assert!(!chain(&[Domain::Instrument, Domain::Note]).is_valid());
    }

    #[test]
    fn two_instruments_in_one_chain_are_refused() {
        // ⚠ `Note* Instrument? Audio*` — at most one.
        assert!(!chain(&[Domain::Instrument, Domain::Instrument]).is_valid());
    }

    #[test]
    fn a_chain_of_audio_alone_is_valid() {
        assert!(chain(&[Domain::Audio, Domain::Audio]).is_valid());
    }

    #[test]
    fn latency_counts_only_the_devices_that_are_switched_on() {
        // ⛔ A readout that can lie will. A bypassed plugin contributes no
        // latency, and compensating for it would push the whole track late.
        let mut c = chain(&[Domain::Audio, Domain::Audio]);
        c.devices[0].latency_samples = 512;
        c.devices[1].latency_samples = 128;
        assert_eq!(c.latency_samples(), 640);
        c.devices[0].enabled = false;
        assert_eq!(c.latency_samples(), 128);
    }

    #[test]
    fn a_new_track_never_monitors_its_input() {
        // ⛔ Feedback the moment an input is selected. This default is the only
        // thing preventing it.
        assert!(!Track::new(TrackKind::Audio, "Vocal").monitor);
    }
}
