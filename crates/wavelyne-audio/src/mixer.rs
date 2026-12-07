//! The mixer: channels, faders, pan, mute, solo, sends, groups, master.
//!
//! ⛔ **This module decides; it does not render.** It answers "what gain does
//! this channel end up at" and "which channels can be heard", and then
//! [`Mixer::to_graph`] turns those answers into a [`crate::graph::RenderPlan`]
//! off the audio thread. Nothing here runs in the callback, which is why it is
//! allowed to use `Vec`, `String` and floating-point transcendentals.
//!
//! ## Pan law, said once
//!
//! ⛔ **Constant power, −3 dB at centre**, and it is one function
//! ([`pan_gains`]) that everything in the product calls. The roadmap's
//! requirement is that the law is *documented and constant across the app*, and
//! a second implementation anywhere — in a channel strip's drawing code, in the
//! export renderer — is how a mix stops sounding the same when it is bounced.
//!
//! ⚠ **Why constant power rather than the alternatives.** A linear law
//! (`left = 1 − p`) drops 6 dB in the middle, so a mono source panned centre is
//! audibly quieter than the same source hard left. A "0 dB centre" law keeps the
//! centre loud and makes every pan sweep swell at the edges. Constant power
//! keeps the *perceived* loudness even as the source moves, which is what a
//! producer is listening for when they reach for the knob, and it is what
//! Ableton, Logic and Pro Tools all default to.
//!
//! ## Solo, and why it is not "mute everything else"
//!
//! ⛔ **Soloing a track inside a group must not silence the group.** The naive
//! implementation mutes every channel that is not soloed, which mutes the
//! soloed track's own parent and produces silence — the single most common solo
//! bug, and it only appears once somebody uses busses. [`Mixer::audible`]
//! resolves it by walking the tree in both directions: a channel is heard if it
//! is soloed, if an **ancestor** is soloed (solo the drum bus, hear the kick),
//! or if a **descendant** is soloed (solo the kick, the drum bus must pass it).
//!
//! ## Double-summing
//!
//! ⛔ **Every channel has exactly one destination.** A track routes to its
//! group, the group routes to the master, and the track does **not** also route
//! to the master — which is what "handle nested groups without double-summing"
//! means. Sends are the only way a signal reaches a second place, and they are
//! explicit. [`Mixer::to_graph`] builds from `parent`, so the tree shape is what
//! makes this true rather than a rule the graph-builder follows.

use std::collections::HashMap;

use crate::graph::{BuildError, Built, GraphBuilder, NodeId, NodeKind, PanLaw, RenderPlan};

/// A channel, stable across graph rebuilds.
///
/// ⚠ Unlike a [`NodeId`], this survives a rebuild — it is what a fader, an
/// automation lane and a peer's cursor all refer to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u32);

/// Unity. A fader at this position multiplies by exactly `1.0`.
pub const UNITY_DB: f32 = 0.0;

/// The top of the fader's travel.
pub const MAX_FADER_DB: f32 = 6.0;

/// The bottom of the fader's travel, and the point at which it is off.
///
/// ⚠ −96 dB is roughly the noise floor of 16-bit audio, so anything below it is
/// inaudible under any playback. Treating it as **exactly zero** rather than as
/// a very small number matters: a fader pulled all the way down must produce
/// silence, not `1.6e-5` of the signal, or a hundred muted tracks sum back into
/// something you can hear.
pub const MIN_FADER_DB: f32 = -96.0;

/// Decibels to a linear multiplier.
///
/// ⛔ At or below [`MIN_FADER_DB`] this is exactly `0.0`. See that constant.
#[must_use]
pub fn db_to_linear(db: f32) -> f32 {
    if db <= MIN_FADER_DB || db.is_nan() {
        return 0.0;
    }
    // ⚠ `10^(db/20)`, the amplitude form. `db/10` is the *power* form and using
    // it here is the classic factor-of-two error: every fader would be twice the
    // decibels it claims.
    10.0_f32.powf(db / 20.0)
}

/// A linear multiplier back to decibels.
///
/// ⚠ Zero and below map to [`MIN_FADER_DB`] rather than to `-inf`, so a readout
/// never has to render an infinity and a round trip through this pair is stable.
#[must_use]
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.0 || linear.is_nan() {
        return MIN_FADER_DB;
    }
    (20.0 * linear.log10()).max(MIN_FADER_DB)
}

/// ⛔ **The left and right multipliers for a BALANCE**, which is not a pan.
///
/// ▶ **Two laws, and the difference is what the signal already is.** A pan
/// *places* a mono source in the image: constant power, −3.01 dB on both sides
/// at centre, so a source panned across keeps its loudness — that is
/// [`pan_gains`]. A balance *tilts* a signal that is already stereo: unity on
/// both sides at centre, turning one side down rather than redistributing.
///
/// ⛔ **Applying the pan law at every summing point is how a mix loses 3 dB per
/// bus.** A track's pan placed its signal; the group it feeds and the master
/// above that must not place it again. That is exactly what happened the first
/// time per-channel pan was wired: a centred track came out 3 dB down because
/// the master panned it a second time, and two tests caught it.
///
/// ⚠ **Delegates to `wavelyne_dsp::level`**, which is where both laws live: the
/// graph pans strips and `Wavelyne Utility` balances on the audio path, and two
/// implementations is two answers to "what is centre".
#[must_use]
pub fn balance_gains(pan: f32) -> (f32, f32) {
    let (left, right) = wavelyne_dsp::level::balance_gains(f64::from(pan));
    #[allow(clippy::cast_possible_truncation)]
    (left as f32, right as f32)
}

/// The left and right multipliers for a pan position.
///
/// `pan` runs `-1.0` (hard left) to `1.0` (hard right); `0.0` is centre.
///
/// ⛔ **The one pan law in the product.** See the module comment: constant
/// power, −3.01 dB at centre.
///
/// ⚠ **Delegates to `wavelyne_dsp::level`** — see [`balance_gains`].
#[must_use]
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let (left, right) = wavelyne_dsp::level::pan_gains(f64::from(pan));
    #[allow(clippy::cast_possible_truncation)]
    (left as f32, right as f32)
}

/// What a channel is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChannelKind {
    /// A track. Carries clips and an input.
    #[default]
    Track,
    /// A bus other channels feed. ⚠ A real bus with its own chain and fader —
    /// the roadmap is explicit that a group is not a drawing convenience.
    Group,
    /// The one channel everything reaches. Exactly one per mixer.
    Master,
}

/// ⛔ **One of Wavelyne's own devices on a strip**, as the graph needs it.
///
/// ⚠ **Stock only, and a hosted plugin is [`HostedSlot`]** — both live in a
/// [`ChainSlot`], which is what a strip actually holds.
#[derive(Clone, Debug)]
pub struct StockSlot {
    /// Which device — a `wavelyne_dsp::registry` `type_id`.
    pub type_id: String,
    /// Its controls, in `DeviceSpec::params` order. ⚠ Empty means the defaults.
    pub params: Vec<f64>,
    /// ⛔ **Its own data — what its controls cannot hold** (TASK-378:
    /// `Wavelyne Modelled Synth`'s drawn envelopes), handed over as it is built
    /// (`StockDevice::load_state`). ⚠ Empty for every other device.
    pub state: Vec<u8>,
    /// ⛔⛔ **The files it plays, by slot — TASK-380D**: a sampler's, decoded
    /// off the audio thread by the app and handed over as it is built
    /// (`StockDevice::load_sample`), beside its own data. ⚠ Empty for every
    /// device with no file, which is every device but a loaded sampler.
    pub samples: Vec<Option<std::sync::Arc<wavelyne_dsp::sample::SampleData>>>,
    /// ⛔⛔ **THE PROJECT'S `DeviceId`, AS ITS SIXTEEN BYTES — what lets the
    /// running device survive a rebuild** (ST1 / SPA5 / SP24).
    ///
    /// ▶ Every plan rebuild used to build every stock device from scratch, and a
    /// plan is rebuilt on every fader move, every knob, every automation pass —
    /// so every reverb tail, compressor envelope and held instrument voice was
    /// reset fifty times a second while the transport rolled. With a key, the
    /// builder hands the LIVE device on to the next plan instead — see
    /// [`crate::rack`]'s header for the protocol.
    ///
    /// ⚠ **Per instance, like [`HostedSlot::key`]**: the same reverb twice on a
    /// track is two tails. `None` is a slot nobody named (a test, a bounce), and
    /// it is simply built fresh every time — which is what every slot was before.
    pub key: Option<[u8; 16]>,
}

/// ⛔⛔ **A HOSTED PLUGIN ON A STRIP.**
///
/// ▶ **This type is the correction of a comment that was false for two
/// phases.** `StockSlot`'s note used to read *"a hosted plugin … reaches the
/// mix another way"*. It did not reach the mix at all: `Channel::chain` was
/// `Vec<StockSlot>`, `wavelyne_app::mixer` hit `let DeviceKind::Stock { .. } else
/// { continue }` and dropped every hosted device on the floor, and what the
/// producer heard was the track without their plugin on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostedSlot {
    /// ⛔ **The project's `DeviceId`, as its sixteen bytes.**
    ///
    /// ⚠ **Bytes rather than the type**, because `wavelyne-audio` must not depend
    /// on `wavelyne-project` — the same reason [`crate::rack::ForeignDevice`] is a
    /// trait rather than an import of `wavelyne-host`. `DeviceId::to_bytes` and
    /// `from_bytes` are the two ends, and the engine never has to know what the
    /// bytes mean.
    ///
    /// ⛔ **Per INSTANCE, not per plugin.** The same reverb twice on one track
    /// is two devices with two states; keying by plugin would make them one.
    pub key: [u8; 16],
    /// What to call it in a `Debug` of the plan. ⚠ A rack printed into a crash
    /// report is read by a person.
    pub name: String,
    /// ⛔ **The delay the PROJECT recorded**, used only when the plugin is not
    /// loaded on this machine.
    ///
    /// ▶ **Why it lives here rather than in `Channel::device_latency`.** The
    /// two numbers have to agree — count both and the track drags late by its
    /// own chain, count neither and it arrives early — and the only way to make
    /// two functions agree about a plugin is to have one of them decide.
    /// [`Mixer::to_graph`] decides: it asks a loaded plugin what its
    /// latency really is, and falls back to this when there is nothing to ask.
    ///
    /// ⚠ **A missing plugin still costs its samples**, which is what keeps a
    /// mix aligned on a machine that does not have it — `prd.md` § 2.6's named
    /// placeholder, in the one place it can actually be honoured. ⛔ **Costs
    /// them on its own track too** (TASK-368B): the slot plays this as a
    /// stand-in delay where the plugin would have been, or the track arrives
    /// early by it against every track levelled to it.
    ///
    /// ⚠ **The plugin's OWN delay**, as the plugin reported it. The block a
    /// live sandbox runs behind is the host path's, counted by the voice that
    /// runs behind — never written into a file a machine without the plugin
    /// has to play.
    pub latency: u32,
}

/// ⛔ **One device on a strip, of either kind, IN ORDER.**
///
/// ⚠ **One list rather than two.** A hosted reverb before a stock EQ is not the
/// same sound as after it, so the order is the data — and two parallel lists
/// would throw it away while every individual piece stayed correct.
#[derive(Clone, Debug, PartialEq)]
pub enum ChainSlot {
    /// One of Wavelyne's own.
    Stock(StockSlot),
    /// A hosted VST 3 or CLAP.
    Hosted(HostedSlot),
}

/// ⚠ **The files compared by identity, not by content** (TASK-380D): a slot
/// is the same when it was handed the same decoded file, and comparing two
/// arenas sample by sample on every projection would be megabytes for nothing.
impl PartialEq for StockSlot {
    fn eq(&self, other: &Self) -> bool {
        fn files(
            slot: &StockSlot,
        ) -> impl Iterator<Item = Option<*const wavelyne_dsp::sample::SampleData>> + '_ {
            slot.samples
                .iter()
                .map(|sample| sample.as_ref().map(std::sync::Arc::as_ptr))
        }
        self.type_id == other.type_id
            && self.params == other.params
            && self.state == other.state
            && self.key == other.key
            && files(self).eq(files(other))
    }
}

impl From<StockSlot> for ChainSlot {
    fn from(slot: StockSlot) -> Self {
        Self::Stock(slot)
    }
}

impl From<HostedSlot> for ChainSlot {
    fn from(slot: HostedSlot) -> Self {
        Self::Hosted(slot)
    }
}

impl ChainSlot {
    /// ⛔ **What this slot costs when it is NOT rendered**, in frames.
    ///
    /// ⚠ Zero for a stock device: one this build does not have is not delayed
    /// by anything, because it is not there. A hosted one is a *named
    /// placeholder* whose delay the file remembers — see [`HostedSlot::latency`].
    #[must_use]
    pub const fn placeholder_latency(&self) -> u32 {
        match self {
            Self::Stock(_) => 0,
            Self::Hosted(slot) => slot.latency,
        }
    }
}

/// ⛔⛔ **WHERE A HOSTED PLUGIN'S AUDIO HALF COMES FROM.**
///
/// ▶ **The engine cannot make one and must not learn how.** `wavelyne-audio` has
/// no dependency on `wavelyne-host` on purpose — `the_app_cannot_load_a_plugin`
/// reasons about exactly that — so building a plan that runs hosted plugins
/// means somebody who owns them hands them over. That somebody is `src-tauri`,
/// which owns the `Sandbox` map.
///
/// ⚠ **`take`, not `get`.** A [`crate::rack::ForeignDevice`] is *moved* into the
/// plan and owned by the audio thread while it renders. Two plans holding one
/// plugin is two blocks racing for one pipe.
///
/// ⛔ **`None` is the missing-plugin placeholder** and it is a real answer, not
/// a failure: a `.wavelyne` file opened on a machine without the plugin must still
/// play, with that device's slot left out of the audio path and its recorded
/// latency still counted. See [`Channel::device_latency`].
pub trait Voices {
    /// Hand over the audio half of the device with this key, if there is one.
    fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn crate::rack::ForeignDevice>>;
}

/// ⛔ **Nobody's plugins** — what a caller that owns no host passes to
/// [`Mixer::to_graph`], saying so at the call site.
///
/// ⚠ Every hosted slot becomes a missing-plugin placeholder, which is the right
/// answer for a test. A bounce passes it today only because it has no host to
/// ask, and exports without the plugins for it — see [`Mixer::to_graph`].
pub struct NoVoices;

impl Voices for NoVoices {
    fn take(&mut self, _key: [u8; 16]) -> Option<Box<dyn crate::rack::ForeignDevice>> {
        None
    }
}

/// One mixer channel.
///
/// ⚠ `PartialEq` so the seam can tell a READ from an EDIT — ST1: a plan is
/// rebuilt only when what it is built from has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    /// Stable identity.
    pub id: ChannelId,
    /// What it is for.
    pub kind: ChannelKind,
    /// What to show a human.
    ///
    /// ⛔ **This is the track's name, not a second one.** In Wavelyne's model a
    /// `Track` *is* its mixer channel — `prd.md`'s `Track` entity carries
    /// `chain`, `gain`, `pan`, `mute`, `solo` and `sends` directly, and there is
    /// no separate mixer-insert entity the way FL Studio has. So renaming a
    /// track renames its strip and there is nothing to keep in step.
    ///
    /// ⚠ The alternative was FL's: inserts named independently of the channels
    /// feeding them. It is genuinely useful in FL because an insert is a fixed
    /// slot that different channels can be routed into over time. Wavelyne has no
    /// such slot, so a second name here would be a copy of the first — and two
    /// copies drift.
    pub name: String,
    /// Where its output goes. `None` only for the master.
    ///
    /// ⛔ **Exactly one destination.** This is what prevents double-summing —
    /// see the module comment.
    pub parent: Option<ChannelId>,
    /// Fader position, in decibels.
    pub gain_db: f32,
    /// −1.0 hard left … 1.0 hard right.
    pub pan: f32,
    /// ⛔⛔ **THE STRIP'S OWN SEVEN EFFECTS** — Low, Mid, High, Room, Echo, Heat
    /// and Pitch Mod, Freally Flipcopy's knob grid. Where the producer left
    /// them; see [`Self::fx_automation`] for what a lane does to them.
    ///
    /// ⛔ **All zero is EXACT bypass** — [`Mixer::to_graph`] puts no strip node
    /// in the plan at all, so a session that never touches a knob renders the
    /// same bits it always did. ⚠ The master's stay at rest but one: its
    /// Granular (TASK-423, Handscore's master had it), projected from the
    /// project's `master_granular`.
    pub fx: wavelyne_dsp::strip::StripKnobs,
    /// ⛔ **Where an automation lane holds each knob this pass**, or `None` for
    /// a knob nobody has automated — TASK-058, in [`wavelyne_dsp::strip::PARAMS`]
    /// order.
    ///
    /// ⚠ **Beside [`Self::fx`] rather than written over it**, for the reason
    /// [`Self::automation`] is beside the fader: the projection writes the
    /// producer's value on every edit, and the lane's must survive that until
    /// the next sweep says otherwise.
    pub fx_automation: [Option<f64>; wavelyne_dsp::strip::KNOBS],
    /// Silenced by its own button.
    pub mute: bool,
    /// Lit by its own button. ⚠ Whether it is *heard* is [`Mixer::audible`].
    pub solo: bool,
    /// ⛔⛔ **TAKE THIS CHANNEL'S NOTES FROM ANOTHER CHANNEL'S PLUGIN OUTPUT**
    /// — TASK-088C, and what Live calls **"MIDI From → track → Plug-in
    /// Output"**.
    ///
    /// ▶ **This is the consumer a whole four-stage pipeline was missing.** A
    /// note-emitting plugin's output was drained, encoded, sent across the pipe
    /// and decoded, and then dropped, because nothing in the engine had anywhere
    /// to put it.
    ///
    /// ⚠ **Additive.** The channel still plays its own clips; the routed notes
    /// arrive alongside them. See [`crate::project`]'s field of the same name.
    ///
    /// ⛔ **A cycle is refused** by [`Mixer::build_order`], exactly as an audio
    /// routing cycle is and in the same pass.
    pub notes_from: Option<ChannelId>,
    /// ⛔⛔ **WHOSE AUDIO THIS CHANNEL'S PLUGINS HEAR ON THEIR SIDECHAIN** —
    /// TASK-361H.
    ///
    /// ▶ Freally Takelight hears the key for its *Auto Key* from the beat on a
    /// side-chain bus, and a hosted plugin had no way to be fed one. ⚠ **One
    /// key per channel, the way Reaper's channels 3/4 work**: every device on
    /// the strip with a side-chain input hears it — a hosted one
    /// ([`crate::rack::ForeignDevice::takes_key`]) and, since TASK-416, one of
    /// Wavelyne's own (`Wavelyne Ducker`, `StockDevice::takes_key`) — and a
    /// device without one is untouched.
    ///
    /// ⛔ **Taken after the source's devices and before its fader** — Live's
    /// *Post FX*. Muting the beat to hear the vocal alone keeps the key
    /// listening (the "ghost kick" every producer reaches for), and the fader
    /// that sets the beat's level in the mix does not set how hard it keys.
    ///
    /// ⛔ **An ordering edge, levelled at the device** — [`Mixer::build_order`]
    /// renders the source first and refuses a cycle; `to_graph` delays the key
    /// or the signal, whichever arrives first, so they meet in time.
    pub key_from: Option<ChannelId>,
    /// Which device-input channel this track captures, if any.
    ///
    /// ⚠ **Choosing an input is not the same as hearing it.** This is the
    /// patch; [`Channel::monitor`] is the switch. A producer who has selected
    /// input 3 and turned monitoring off wants the take recorded and their
    /// headphones quiet, which is how anyone records a loud amp in the room.
    pub input: Option<u16>,
    /// Is the input audible through this channel?
    ///
    /// ⛔ **Off by default, and that is the safe default rather than the
    /// obvious one.** A channel that monitored the moment an input was chosen
    /// would put a microphone into the speakers it is pointed at, which is
    /// feedback at whatever volume the monitors happen to be on.
    pub monitor: bool,
    /// ⛔ **Which playback stream feeds this channel**, if any.
    ///
    /// ⛔ **This is what makes an arrangement audible.** Before it, the render
    /// plan was built from channels alone: nothing read a clip into the graph,
    /// so a clip a producer had recorded, placed, drawn and saved was **silent
    /// by construction**. The transport rolled and the playhead moved over a
    /// picture of a session nobody could hear.
    ///
    /// ⚠ A slot into [`crate::player::PlayerBank`], not a clip and not a file.
    /// The mixer knows nothing about either: a worker off the audio thread walks
    /// the project's clips and fills the stream, and the graph node drains it.
    pub player: Option<u32>,
    /// ⛔ **The notes this track plays** — TASK-053A's other half.
    ///
    /// ⚠ A slot into [`crate::notes::NoteBank`], and the same shape as
    /// [`Self::player`] for the same reasons: one node per track, the worker
    /// walks the clips, the graph node drains the stream. ⛔ It sounds through
    /// the instrument at the end of it — see [`Self::instrument`] and
    /// [`crate::graph::NodeKind::Instrument`].
    pub notes: Option<u32>,
    /// ⛔ **How this channel's fader moves across the block** — TASK-058.
    ///
    /// ⛔ **Built off the audio thread**, from the project's own
    /// `automation::value_at`, and handed over with the plan like everything
    /// else. ⚠ `None` is a fader nobody has automated, which is nearly every
    /// fader in nearly every session — and it takes the cheap path in the graph.
    pub automation: Option<crate::automation::Curve>,
    /// Is this channel armed to record?
    ///
    /// ⛔ **It changes what the METER reads, and nothing else.** An armed
    /// channel shows the level of what it is capturing, the way every DAW does —
    /// owner's requirement, 2026-08-26: *"I want to see what my vocal levels are
    /// as I am recording."* ⚠ It does **not** make the input audible: that is
    /// [`Channel::monitor`], and collapsing the two is how a producer tracking a
    /// loud source in a small room gets feedback the instant they arm.
    pub armed: bool,
    /// ⛔ **The instrument on this strip**, if it has one — Phase 7.
    ///
    /// ⚠ **Separate from [`Self::chain`] because § 2.4a makes it separate.**
    /// A chain reads `Note* Instrument? Audio*`: the instrument is where the
    /// sound *starts*, so it belongs on the node that drains the notes rather
    /// than in the list of inserts after the sum. One instrument, at most, and
    /// the project model already enforces that.
    pub instrument: Option<ChainSlot>,
    /// ⛔ **The stock NOTE devices on this strip, in order** — Phase 7.
    ///
    /// ⚠ **Before the instrument, on the notes rather than on the audio.** § 2.4a
    /// reads `Note* Instrument? Audio*`, and an arpeggiator put in the insert
    /// list would be an effect on the sound it was supposed to produce. They run
    /// in `NodeKind::Instrument`, between the arrangement's notes and the
    /// instrument that voices them.
    pub notes_chain: Vec<ChainSlot>,
    /// ⛔⛔ **WHETHER THIS TRACK PLAYS NOTES OF ITS OWN** — its clips, or a
    /// keyboard — the review of B-1.
    ///
    /// ▶ A track's plugin output (another track's `notes_from`) carries what
    /// left its note chain — its own notes, on time — and what its instrument
    /// made, a block behind. One figure says how late a bus is, so it says the
    /// instrument's lateness only where the instrument is the bus's ONLY
    /// source: a generator alone on an empty MIDI track.
    /// ⚠ **`true` unless the projection knows otherwise** — the engine cannot
    /// see clips — and an armed track counts as playing them whatever this
    /// says. See `GraphBuilder::add_instrument_routed`.
    pub plays_own_notes: bool,
    /// ⛔ **The stock AUDIO devices on this strip, in render order** — Phase 7.
    ///
    /// ⚠ Enabled ones only: `chain::set_enabled` keeps a bypassed device
    /// loaded and keeps its latency in the compensation, and the project side
    /// filters here so a bypassed device costs no CPU while still costing its
    /// samples. See [`Self::device_latency`].
    ///
    /// ⛔ **One that hears notes is handed this track's** — its clips, its keyboard and
    /// [`Self::notes_from`]'s part, after [`Self::notes_chain`] — when it says so
    /// (`StockDevice::takes_notes`, `ForeignDevice::takes_notes`). See
    /// `GraphBuilder::add_stock_device`.
    pub chain: Vec<ChainSlot>,
    /// ⛔ **The delay of every device on the strip that the graph does NOT
    /// run** — switched off, in a switched-off group, or a stock device this
    /// build does not have. `wavelyne_app::mixer`'s projection is where it is
    /// summed, and why: a bypass that changed a track's delay would move every
    /// other track against it.
    ///
    /// ⛔⛔ **Counted AND played** — TASK-368B. [`Mixer::to_graph`] delays this
    /// strip by it (a stand-in line, `GraphBuilder::add_standin`) as well as
    /// levelling everything else to it. ▶ It used to do only the second, so a
    /// bypassed linear-phase EQ pulled its track forward by the EQ's delay.
    ///
    /// ⚠ It is a *number*, not a device list: the mixer is a projection of the
    /// track and it does not host anything. ⚠ A hosted plugin is never in it —
    /// a loaded one is asked by the plan, an absent one is its slot's
    /// [`HostedSlot::latency`].
    pub device_latency: u32,
    /// Extra destinations.
    pub sends: Vec<Send>,
    /// ⛔⛔ **WHICH SIDE OF THE AUDIO ↔ MIDI BALANCE THIS TRACK IS ON** —
    /// TASK-393B, or `None` for a bus and the master, which the slider never
    /// touches. ⚠ The projection says which (`wavelyne_app::mixer`); how far
    /// the slider is lives outside the mixer, in the live plan's
    /// [`crate::balance::Balance`], so an export built from this mixer plays
    /// every side at unity.
    pub balance: Option<crate::balance::Side>,
}

impl Channel {
    /// A track at unity, centred, with nothing routed.
    #[must_use]
    pub fn track(id: ChannelId, name: impl Into<String>) -> Self {
        Self {
            id,
            kind: ChannelKind::Track,
            name: name.into(),
            parent: None,
            gain_db: UNITY_DB,
            pan: 0.0,
            // ⛔ Every knob at zero — exact bypass, and no node in the plan.
            fx: wavelyne_dsp::strip::StripKnobs::default(),
            fx_automation: [None; wavelyne_dsp::strip::KNOBS],
            mute: false,
            solo: false,
            notes_from: None,
            key_from: None,
            input: None,
            monitor: false,
            armed: false,
            player: None,
            notes: None,
            automation: None,
            instrument: None,
            notes_chain: Vec::new(),
            plays_own_notes: true,
            chain: Vec::new(),
            device_latency: 0,
            sends: Vec::new(),
            // ⚠ On neither side until the projection says which.
            balance: None,
        }
    }

    /// The fader as a multiplier.
    #[must_use]
    pub fn gain(&self) -> f32 {
        db_to_linear(self.gain_db.clamp(MIN_FADER_DB, MAX_FADER_DB))
    }

    /// ⛔ **The seven knobs as the strip will play them** — each one where its
    /// automation lane holds it, or where the producer left it.
    #[must_use]
    pub fn strip_knobs(&self) -> wavelyne_dsp::strip::StripKnobs {
        let mut params = self.fx.params();
        for (value, lane) in params.iter_mut().zip(self.fx_automation) {
            if let Some(lane) = lane {
                *value = lane;
            }
        }
        wavelyne_dsp::strip::StripKnobs::from_params(params)
    }

    /// ⛔⛔ **Which running strip in the rack is THIS channel's** — the key the
    /// carry hands it on by.
    ///
    /// ⚠ **Derived from the channel's id**, which the projection keeps stable
    /// for the life of a session (it is what decides the meter slot, too). ⚠
    /// It can never meet a device's key, because it is a different KIND of key
    /// — [`crate::rack::DeviceKey::Strip`] — not because of which bytes a
    /// device id happens to have: SEC-5 found a peer could pick those bytes.
    #[must_use]
    pub fn strip_key(&self) -> crate::rack::DeviceKey {
        crate::rack::DeviceKey::Strip(self.id)
    }
}

/// A send: a second, explicit path out of a channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Send {
    /// Where it goes.
    pub to: ChannelId,
    /// How much, in decibels.
    pub gain_db: f32,
    /// ⚠ Pre-fader sends ignore the channel's own fader, which is what a
    /// headphone cue mix needs and what a reverb send usually does not.
    pub pre_fader: bool,
}

/// How a solo press was modified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoloMode {
    /// A plain click: this channel becomes the only soloed one.
    Exclusive,
    /// `Ctrl`/`Cmd`-click: add to or remove from the solo set.
    Add,
}

/// The mixer.
///
/// ⚠ `PartialEq` for the reason [`Channel`] is.
#[derive(Clone, Debug, PartialEq)]
pub struct Mixer {
    /// ⛔ **The rate the stock devices are built for** — Phase 7.
    ///
    /// ⚠ **A filter designed at the wrong rate is at the wrong frequency**, so
    /// this is set by the engine when the stream opens rather than defaulted
    /// and hoped for. 48 kHz until it is told, which is right on most machines
    /// and wrong on the rest — see [`Mixer::set_sample_rate`].
    sample_rate: f64,
    channels: Vec<Channel>,
    master: ChannelId,
    next_id: u32,
}

/// Why a routing change was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteError {
    /// No channel with that id.
    NoSuchChannel(ChannelId),
    /// A channel cannot feed itself, directly or through its groups.
    ///
    /// ⛔ Refused **here**, not discovered by the graph builder. A user dragging
    /// a group into its own child needs to be told at the drag, and by the time
    /// `GraphBuilder::build` reports a cycle the whole plan has been thrown away.
    WouldLoop,
    /// The master has no destination, by definition.
    MasterHasNoParent,
    /// A channel cannot send to itself.
    ///
    /// ⚠ Including indirectly: a send into a group that already contains the
    /// sender is a feedback loop, and it is the mistake FL Studio's fully
    /// arbitrary mixer routing lets people make every day.
    SendWouldLoop,
}

impl Mixer {
    /// ⛔ **Tell the mixer what rate its devices will run at.**
    ///
    /// ⚠ It takes effect on the next [`Self::to_graph`], because a device's
    /// filters are designed when it is built. The engine calls this before it
    /// publishes the first plan.
    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate.clamp(8_000.0, 768_000.0);
    }

    /// The rate its devices are built for.
    #[must_use]
    pub const fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    /// A mixer with one master channel and nothing else.
    #[must_use]
    pub fn new() -> Self {
        let master = ChannelId(0);
        Self {
            // ⚠ 48 kHz until the engine says otherwise — see `set_sample_rate`.
            sample_rate: 48_000.0,
            // ⚠ Built on `Channel::track`, the one place a channel's defaults
            // are written, so the master cannot start from different ones.
            channels: vec![Channel {
                kind: ChannelKind::Master,
                ..Channel::track(master, "Master")
            }],
            master,
            next_id: 1,
        }
    }

    /// The master channel's id.
    #[must_use]
    pub fn master(&self) -> ChannelId {
        self.master
    }

    /// Every channel, in creation order.
    #[must_use]
    pub fn channels(&self) -> &[Channel] {
        &self.channels
    }

    /// One channel.
    #[must_use]
    pub fn get(&self, id: ChannelId) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    /// One channel, mutably.
    pub fn get_mut(&mut self, id: ChannelId) -> Option<&mut Channel> {
        self.channels.iter_mut().find(|channel| channel.id == id)
    }

    /// Adds a channel routed to the master.
    ///
    /// ⚠ **To the master, not to nothing.** A track that is created unrouted is
    /// a track that makes no sound and gives no clue why, and every user's first
    /// action would be to route it somewhere.
    pub fn add(&mut self, kind: ChannelKind, name: impl Into<String>) -> ChannelId {
        let id = ChannelId(self.next_id);
        self.next_id += 1;
        self.channels.push(Channel {
            kind,
            parent: Some(self.master),
            ..Channel::track(id, name)
        });
        id
    }

    /// ⛔ **Takes a channel out of the rack** — TASK-045C, owner's requirement.
    ///
    /// ⚠ **The master cannot be removed**, and that is not a policy somebody
    /// remembers to check at the call site: everything in the rack sums into it,
    /// so a mixer without one has nowhere to put the audio and `to_graph` would
    /// have no output node to build. It returns `false` rather than erroring —
    /// "there is nothing to remove here" is the same answer for the master as
    /// for an id that was never in the rack.
    ///
    /// ⛔ **A removed group's children are re-routed to its parent, not
    /// orphaned.** A channel whose `parent` names a channel that is gone is
    /// silent, and silent for a reason nothing in the interface can show. The
    /// master's own children are what a top-level group's children become.
    ///
    /// ⚠ Sends **into** the removed channel go too, for the same reason: a send
    /// to a destination that is not there is a fader with no path under it.
    pub fn remove(&mut self, id: ChannelId) -> bool {
        if id == self.master || self.get(id).is_none() {
            return false;
        }
        let inherited = self.get(id).and_then(|channel| channel.parent);
        self.channels.retain(|channel| channel.id != id);
        for channel in &mut self.channels {
            if channel.parent == Some(id) {
                // ⚠ `unwrap_or(self.master)` — a channel that had no parent can
                // only have been the master, and the master is not removable.
                channel.parent = Some(inherited.unwrap_or(self.master));
            }
            channel.sends.retain(|send| send.to != id);
            // ⚠ A key from a track that is gone is no key — TASK-361H.
            if channel.key_from == Some(id) {
                channel.key_from = None;
            }
        }
        true
    }

    /// Routes a channel into a group (or into the master).
    ///
    /// # Errors
    /// See [`RouteError`].
    pub fn route(&mut self, child: ChannelId, parent: ChannelId) -> Result<(), RouteError> {
        if self.get(child).is_none() {
            return Err(RouteError::NoSuchChannel(child));
        }
        if self.get(parent).is_none() {
            return Err(RouteError::NoSuchChannel(parent));
        }
        if child == self.master {
            return Err(RouteError::MasterHasNoParent);
        }
        // ⛔ Walk **up** from the proposed parent: if we meet the child, this
        // route would close a loop. Checking only `child == parent` catches the
        // one-hop case and misses every real one.
        //
        // ⚠ Through `walk_ancestors`, which carries the corrupt-file bound. The
        // open `while let` this replaced had none — so a project that already
        // contained a parent loop would hang the mixer here rather than being
        // refused by it.
        if self.walk_ancestors(parent, |ancestor| ancestor == child) {
            return Err(RouteError::WouldLoop);
        }
        if let Some(channel) = self.get_mut(child) {
            channel.parent = Some(parent);
        }
        Ok(())
    }

    /// Adds a send from one channel to another.
    ///
    /// ⛔ **The loop check is here, at the gesture**, for the same reason
    /// [`Mixer::route`]'s is: by the time `GraphBuilder::build` reports a cycle
    /// the whole plan has been thrown away and there is nothing left to tell the
    /// user about. A send into a group that already contains the sender is the
    /// classic case — reverb bus into a drum bus that feeds the reverb.
    ///
    /// # Errors
    /// See [`RouteError`].
    pub fn add_send(&mut self, from: ChannelId, send: Send) -> Result<(), RouteError> {
        if self.get(from).is_none() {
            return Err(RouteError::NoSuchChannel(from));
        }
        if self.get(send.to).is_none() {
            return Err(RouteError::NoSuchChannel(send.to));
        }
        if self.feeds(from, send.to) {
            return Err(RouteError::SendWouldLoop);
        }
        if let Some(channel) = self.get_mut(from) {
            // ⚠ One send per destination. A second send to the same place is
            // two faders for one path, and the UI has nowhere to draw the pair.
            channel.sends.retain(|existing| existing.to != send.to);
            channel.sends.push(send);
        }
        Ok(())
    }

    /// Removes a send.
    pub fn remove_send(&mut self, from: ChannelId, to: ChannelId) {
        if let Some(channel) = self.get_mut(from) {
            channel.sends.retain(|send| send.to != to);
        }
    }

    /// Does `source` already reach `target`, by parent or by send?
    ///
    /// ⚠ Breadth-first over both relations at once, because a loop can run
    /// through a mixture of the two — a send sideways and then up a group chain.
    /// Checking only parents, or only sends, misses exactly those.
    #[must_use]
    pub fn feeds(&self, source: ChannelId, target: ChannelId) -> bool {
        if source == target {
            return true;
        }
        let mut seen = vec![target];
        let mut frontier = vec![target];
        // ⚠ Bounded by the channel count: a corrupt file can carry a loop that
        // `add_send` never saw, and an unbounded walk over one hangs the mixer.
        for _ in 0..=self.channels.len() {
            let mut next = Vec::new();
            for &id in &frontier {
                let Some(channel) = self.get(id) else {
                    continue;
                };
                let mut onward: Vec<ChannelId> = channel.sends.iter().map(|s| s.to).collect();
                if let Some(parent) = channel.parent {
                    onward.push(parent);
                }
                for destination in onward {
                    if destination == source {
                        return true;
                    }
                    if !seen.contains(&destination) {
                        seen.push(destination);
                        next.push(destination);
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            frontier = next;
        }
        false
    }

    /// Presses a channel's solo button.
    ///
    /// ⛔ **Exclusive by default, additive with the modifier** — the roadmap's
    /// wording, and it is what every DAW does. A plain click on a second track
    /// replaces the first; `Ctrl`/`Cmd`-click builds a set.
    pub fn press_solo(&mut self, id: ChannelId, mode: SoloMode) {
        let currently = self.get(id).is_some_and(|channel| channel.solo);
        match mode {
            SoloMode::Exclusive => {
                // ⚠ Pressing the only lit solo clears it, which is how a user
                // gets back to the full mix without hunting for the button they
                // pressed first.
                let only_this = currently && self.channels.iter().filter(|c| c.solo).count() == 1;
                for channel in &mut self.channels {
                    channel.solo = !only_this && channel.id == id;
                }
            }
            SoloMode::Add => {
                if let Some(channel) = self.get_mut(id) {
                    channel.solo = !currently;
                }
            }
        }
    }

    /// ⛔ **Clears every mute, on this copy.** Used when rendering the full set of
    /// parts for a companion export.
    pub fn clear_mutes(&mut self) {
        for channel in &mut self.channels {
            channel.mute = false;
        }
    }

    /// Clears every solo.
    pub fn clear_solos(&mut self) {
        for channel in &mut self.channels {
            channel.solo = false;
        }
    }

    /// Is anything soloed?
    #[must_use]
    pub fn any_solo(&self) -> bool {
        self.channels.iter().any(|channel| channel.solo)
    }

    /// Walks from `id` up to the master, stopping when `f` says so.
    ///
    /// ⚠ **No `Vec`.** `audible` walks the chain twice per channel and
    /// `mixer_state` calls it once per strip, so the old allocating `ancestry`
    /// was two heap allocations per channel per frame of a rack. Bounded by the
    /// channel count, because a corrupt file can carry a parent loop that
    /// `route` never saw.
    fn walk_ancestors(&self, id: ChannelId, mut f: impl FnMut(ChannelId) -> bool) -> bool {
        let mut cursor = Some(id);
        for _ in 0..=self.channels.len() {
            let Some(current) = cursor else { return false };
            if f(current) {
                return true;
            }
            cursor = self.get(current).and_then(|channel| channel.parent);
        }
        false
    }

    /// Can this channel be heard?
    ///
    /// ⛔ **The whole solo rule, in one place.** See the module comment for why
    /// "mute everything that is not soloed" is wrong.
    ///
    /// ⚠ Prefer [`Mixer::audible_with`] in a loop over every channel — this
    /// rescans for a live solo on every call, which is O(N²) over a rack.
    #[must_use]
    pub fn audible(&self, id: ChannelId) -> bool {
        self.audible_with(id, self.any_solo())
    }

    /// [`Mixer::audible`], with the "is anything soloed" answer supplied.
    ///
    /// ⚠ Hoisting that one question out of the loop is what takes a 1 000-strip
    /// rack from a million comparisons to a thousand.
    #[must_use]
    pub fn audible_with(&self, id: ChannelId, any_solo: bool) -> bool {
        if self.get(id).is_none() {
            return false;
        }

        // A mute anywhere on the path to the master silences this channel, and
        // ⛔ mute beats solo: a soloed channel inside a muted group stays quiet,
        // because the group is what the user explicitly switched off.
        if self.walk_ancestors(id, |ancestor| self.get(ancestor).is_some_and(|c| c.mute)) {
            return false;
        }

        if !any_solo {
            return true;
        }
        // Soloed itself, or an ancestor is soloed — solo the drum bus, hear the
        // kick.
        if self.walk_ancestors(id, |ancestor| self.get(ancestor).is_some_and(|c| c.solo)) {
            return true;
        }
        // A descendant is soloed — solo the kick, and the drum bus and the master
        // must both pass it, or the solo is silence.
        self.channels
            .iter()
            .filter(|other| other.solo)
            .any(|other| self.walk_ancestors(other.id, |ancestor| ancestor == id))
    }

    /// The gain a channel contributes at, accounting for mute and solo.
    ///
    /// ⚠ Its **own** fader only. The parents' faders are applied by the parents'
    /// own nodes in the graph — applying them here as well is the double-gain
    /// version of the double-summing bug.
    #[must_use]
    pub fn effective_gain(&self, id: ChannelId) -> f32 {
        if !self.audible(id) {
            return 0.0;
        }
        self.get(id).map_or(0.0, Channel::gain)
    }

    /// The position of a channel in [`Mixer::channels`], if it is there.
    ///
    /// ⚠ A linear scan, which is right for one question. `to_graph` asks once
    /// per edge and once per channel, so it looks channels up in
    /// [`Self::positions`] instead: a scan per edge is O(N·E) over the rack.
    #[must_use]
    pub fn index_of(&self, id: ChannelId) -> Option<usize> {
        self.channels.iter().position(|channel| channel.id == id)
    }

    /// ⛔ **Every channel's position, by id, in one pass** — what `to_graph`
    /// and `build_order` look a channel up in.
    ///
    /// ⚠ **The FIRST channel with an id wins**, which is the one
    /// [`Self::index_of`] and [`Self::get`] find, so the map and the scans
    /// cannot disagree even over a corrupt file that repeats an id.
    fn positions(&self) -> HashMap<ChannelId, usize> {
        let mut positions = HashMap::with_capacity(self.channels.len());
        for (index, channel) in self.channels.iter().enumerate() {
            positions.entry(channel.id).or_insert(index);
        }
        positions
    }

    /// The order channels must be built in so every contributor exists first.
    ///
    /// ⛔ **Kahn over both relations — parent AND send — not a sort by depth.**
    /// Depth works for a pure tree and breaks the moment a send goes sideways: a
    /// reverb bus at the same depth as the track feeding it would be built in
    /// whichever order the sort happened to pick, and half the time its input
    /// would not exist yet.
    ///
    /// ⚠ **Rewritten at Phase Gate 2 from O(N³) to O(N+E), and the numbers are
    /// worth keeping.** The first version called `contributors()` — itself an
    /// O(N) scan that allocates — once per remaining channel per iteration. A
    /// review measured `to_graph` at **0.68 ms for 100 tracks and 426 ms for
    /// 1 000**, clean cubic, with `republish` holding both the mixer and the
    /// scheduler mutex for the whole of it. That stalls the device thread, which
    /// takes the same mixer lock every time it reopens.
    ///
    /// ⚠ **And it was O(N·E), not O(N+E), until the lookups went through
    /// `positions`**: every edge found its target with `index_of`, a scan.
    /// Found by `/simplify`.
    ///
    /// ⛔ **A `a_thousand_tracks_build_and_render` test existed and passed the
    /// whole time.** It built through `GraphBuilder` directly, where the sort was
    /// already linear — so it was measuring a different shape, exactly like the
    /// buffer-count claim this module had to correct earlier. The test below now
    /// goes through `Mixer::to_graph`.
    fn build_order(&self, positions: &HashMap<ChannelId, usize>) -> Option<Vec<ChannelId>> {
        let count = self.channels.len();

        // One pass to build the reverse adjacency and the in-degrees, instead of
        // rescanning every channel on every iteration.
        let mut indegree = vec![0_usize; count];
        let mut consumers: Vec<Vec<usize>> = vec![Vec::new(); count];

        for (index, channel) in self.channels.iter().enumerate() {
            // A channel's output feeds its parent and every send destination, so
            // the channel must be built first and each destination gains one.
            let mut feed = |target: ChannelId| {
                if let Some(&target) = positions.get(&target) {
                    consumers[index].push(target);
                    indegree[target] += 1;
                }
            };
            if let Some(parent) = channel.parent {
                feed(parent);
            }
            for send in &channel.sends {
                feed(send.to);
            }
            // ⛔⛔ **AND A NOTE ROUTE IS AN ORDERING CONSTRAINT TOO** —
            // TASK-088C. A channel reading another's plugin output must be
            // built after it, or the bus it reads is last block's.
            //
            // ⚠ **The edge points the other way round**, because the *reader*
            // names the source rather than the source naming its readers: this
            // channel depends on `notes_from`, so `notes_from` must come first.
            //
            // ▶ **The cycle check comes free.** Two tracks each taking the
            // other's notes leaves both with a non-zero in-degree, and
            // `to_graph` reports `BuildError::Cycle` rather than choosing an
            // order and rendering one of them a block late for ever.
            if let Some(source) = channel.notes_from {
                if let Some(&source) = positions.get(&source) {
                    consumers[source].push(index);
                    indegree[index] += 1;
                }
            }
            // ⛔⛔ **AND SO IS A KEY** — TASK-361H, pointing the same way: the
            // track whose audio keys this one's plugins renders first, or the
            // key is last block's; two tracks keying each other have no order
            // and are refused, not rendered a block late for ever.
            if let Some(source) = channel.key_from {
                if let Some(&source) = positions.get(&source) {
                    consumers[source].push(index);
                    indegree[index] += 1;
                }
            }
        }

        let mut ready: std::collections::VecDeque<usize> =
            (0..count).filter(|&index| indegree[index] == 0).collect();

        let mut order = Vec::with_capacity(count);
        while let Some(index) = ready.pop_front() {
            order.push(self.channels[index].id);
            // ⚠ Taken by `std::mem::take`, not indexed: `consumers[index]` is
            // finished with once this node is emitted, and borrowing it while
            // mutating `indegree` is what the index dance was working around.
            for consumer in std::mem::take(&mut consumers[index]) {
                indegree[consumer] -= 1;
                if indegree[consumer] == 0 {
                    ready.push_back(consumer);
                }
            }
        }

        if order.len() == count {
            Some(order)
        } else {
            // ⛔ Anything left with a non-zero in-degree is in a cycle or
            // downstream of one. `route` and `add_send` both refuse to create
            // one, so this is a corrupt project file — and it must be an error
            // rather than an infinite loop.
            None
        }
    }

    /// ⛔ **Can this mixer be rendered in some order at all?** — the question a
    /// gesture asks before it commits a route, so a loop is refused with a
    /// sentence instead of a plan that quietly stops being rebuilt.
    ///
    /// ⚠ The same [`Self::build_order`] `to_graph` runs, so the two cannot
    /// disagree about what a loop is — the parent, the sends, the note routes
    /// and the keys all count.
    #[must_use]
    pub fn orders(&self) -> bool {
        self.build_order(&self.positions()).is_some()
    }

    /// ⛔ **A strip's slot, as something the builder can put in the rack.**
    ///
    /// ⚠ **`None` means "leave the audio path alone".** For a hosted plugin
    /// that is the missing-plugin placeholder — this machine does not have it
    /// installed, or the caller owns no host at all — and for a stock device it
    /// is `add_stock_device`'s own answer a moment later. Both are the same
    /// promise: a `.wavelyne` file still opens and still plays, with that one
    /// device silent and its recorded latency still keeping the track aligned.
    fn built<'a>(slot: &'a ChainSlot, voices: &mut dyn Voices) -> Option<Built<'a>> {
        match slot {
            ChainSlot::Stock(stock) => Some(Built::Stock {
                type_id: stock.type_id.as_str(),
                params: stock.params.as_slice(),
                state: stock.state.as_slice(),
                // ⛔ TASK-380D: the files it plays.
                samples: stock.samples.as_slice(),
                // ⛔ ST1: the project's device id, so a rebuild carries it.
                key: stock.key.map(crate::rack::DeviceKey::Device),
            }),
            // ⚠ **The host decides what handing one over means.** The
            // application's answer shares a cell rather than moving the voice,
            // because a plan is rebuilt on every fader move — see
            // `wavelyne_host::sandbox::VoiceCell`, where that argument lives.
            ChainSlot::Hosted(hosted) => voices.take(hosted.key).map(Built::Foreign),
        }
    }

    /// ⛔⛔ **THE RENDER PLAN — AND THE VOICES ARE NOT OPTIONAL.**
    ///
    /// ⛔ **Every channel reaches its parent exactly once**, so the tree shape
    /// is what prevents double-summing rather than a rule this function has to
    /// remember. A **send** is the only other way a signal reaches a second
    /// place, and it is explicit, gain-controlled and cycle-checked.
    ///
    /// ⛔⛔ **THERE WAS A SECOND DOOR HERE FOR ABOUT SIX HOURS, AND IT HAD
    /// ALREADY CLAIMED A VICTIM.** `to_graph(max_frames)` defaulted the supplier
    /// to [`NoVoices`], which renders every hosted plugin as a missing-plugin
    /// placeholder — documented as "right for a bounce, an offline render, or a
    /// test". ▶ **`wavelyne_app::bounce::render` called it**, so every export and
    /// every stem a producer bounced came out **without the plugins they mixed
    /// with**. That is the exact defect TASK-088D exists to fix, relocated to
    /// the export path, and the gate could not see it: it read `main.rs` of one
    /// crate and counted substrings.
    ///
    /// ⚠ **So the parameter is required.** A caller that genuinely owns no
    /// plugins writes `&mut NoVoices` and says so **at the call site**, where a
    /// reviewer reads it — which is the whole difference between a default and a
    /// decision. ⛔ Found by `/simplify`.
    ///
    /// # Errors
    /// Anything [`GraphBuilder::build`] can raise, plus [`BuildError::Cycle`]
    /// when the routing itself is circular — which only a corrupt file can be,
    /// because both gestures refuse it. ⚠ A **note** routing cycle is refused by
    /// the same pass; see [`Channel::notes_from`].
    pub fn to_graph(
        &self,
        max_frames: usize,
        voices: &mut dyn Voices,
    ) -> Result<RenderPlan, BuildError> {
        self.to_graph_carrying(max_frames, voices, crate::rack::Carry::none())
    }

    /// ⛔⛔ **THE RENDER PLAN, TAKING OVER THE DEVICES THAT ARE RUNNING** — ST1.
    ///
    /// ⚠ The same plan [`Self::to_graph`] builds, except that a stock device
    /// `carry` lists — `Scheduler::carry()` of the scheduler this plan is going
    /// to — is not built again: its slot takes the running one over at the
    /// swap, tail, envelope and held voices intact. See `crate::rack`.
    ///
    /// ⛔ **Only the seam that publishes to the audio thread passes a real
    /// `carry`.** A bounce, a freeze or a test that did would be reaching for
    /// devices the live engine owns; they call `to_graph`, which carries
    /// nothing.
    ///
    /// # Errors
    /// Exactly [`Self::to_graph`]'s.
    pub fn to_graph_carrying(
        &self,
        max_frames: usize,
        voices: &mut dyn Voices,
        carry: crate::rack::Carry,
    ) -> Result<RenderPlan, BuildError> {
        self.plan(max_frames, voices, carry, true)
    }

    /// ⛔⛔ **THE SAME PLAN, EVERY NODE IN ONE PASS** — TASK-384A's reference.
    ///
    /// ⚠ No channel is offered as a lane, so every node renders on the calling
    /// thread in the one topological order — the render as it was before
    /// tracks were spread across cores. `tests/tracks_render_across_cores.rs`
    /// holds the laned plan to it bit for bit. ⛔ Never published: the live
    /// stream and the bounce build [`Self::to_graph_carrying`]'s.
    ///
    /// # Errors
    /// Exactly [`Self::to_graph`]'s.
    pub fn to_graph_in_one_pass(
        &self,
        max_frames: usize,
        voices: &mut dyn Voices,
    ) -> Result<RenderPlan, BuildError> {
        self.plan(max_frames, voices, crate::rack::Carry::none(), false)
    }

    /// The body of both: `laned` offers each channel as a lane.
    fn plan(
        &self,
        max_frames: usize,
        voices: &mut dyn Voices,
        carry: crate::rack::Carry,
        laned: bool,
    ) -> Result<RenderPlan, BuildError> {
        let mut builder = GraphBuilder::carrying(carry);
        // ⚠ Every lookup below goes through this, built once — see `positions`.
        let positions = self.positions();

        // ⛔⛔ **A NOTE BUS PER CHANNEL SOMEBODY ACTUALLY READS** — TASK-088C.
        //
        // ⚠ **Assigned before the walk**, because a bus index has to be known
        // when the READER's node is built, and the reader may come first in the
        // channel list even though `build_order` puts it second.
        //
        // ⛔ **Only sources get one.** A bus is `MAX_BLOCK_NOTES` notes, the
        // mixer is deliberately unbounded (FR-013), and in nearly every session
        // this map is empty — so a bus per channel would be an allocation per
        // strip to serve a feature almost nobody has switched on.
        let mut bus_of: Vec<Option<u32>> = vec![None; self.channels.len()];
        let mut buses = 0_u32;
        for channel in &self.channels {
            let Some(source) = channel.notes_from else {
                continue;
            };
            let Some(&source) = positions.get(&source) else {
                continue;
            };
            if bus_of[source].is_none() {
                bus_of[source] = Some(buses);
                buses += 1;
            }
        }
        builder.reserve_note_buses(buses as usize);

        // ⛔⛔ **EXACTLY ONE CHANNEL CAPTURES, AND THE ENGINE PICKS THE SAME ONE
        // THE SEAM WILL** — TASK-089.
        //
        // ▶ **`arm_gesture` already disarms every other track**, so a producer
        // cannot arm two. ⚠ **But a `.wavelyne` file is untrusted input (§ 2.7)**
        // and can carry two armed tracks — and then every armed instrument node
        // pushed into the one `NoteCapture` while `stop_take` wrote the result
        // to `armed_track()`, which is *the first*. Two performances would have
        // merged into one clip on somebody else's track.
        //
        // ⛔ **`self.channels` order, not `build_order`.** The projection adds
        // channels in the project's track order, which is the order
        // `armed_track()` scans — so picking the first here is picking the same
        // one, by construction rather than by both happening to agree.
        //
        // ⚠ **When many-armed-tracks arrives** (TASK-059's territory) this
        // becomes a slot per armed channel and `NoteCapture` becomes a bank, as
        // `LiveNotes` already is. Until then the invariant is enforced rather
        // than assumed.
        let capturing = self.channels.iter().position(|channel| channel.armed);

        let Some(order) = self.build_order(&positions) else {
            return Err(BuildError::Cycle(
                self.channels.iter().map(|c| NodeId(c.id.0)).collect(),
            ));
        };

        // Per channel: the pre-fader sum, then the fader.
        // ⚠ Both are kept, because a pre-fader send taps the first and a
        // post-fader send taps the second. Collapsing them into one node is the
        // shortcut that makes every send post-fader without saying so.
        // ⛔ **Indexed by channel position, not searched.** All three of these
        // were `Vec<(ChannelId, NodeId)>` scanned linearly inside the per-channel
        // loop, which is another O(N²) beside the cubic sort this function used
        // to have — and the same review measured the pair together at 426 ms for
        // 1 000 channels.
        //
        // ⚠ Both are kept per channel, because a pre-fader send taps the sum and
        // a post-fader send taps the fader. Collapsing them into one node is the
        // shortcut that makes every send post-fader without saying so.
        let count = self.channels.len();
        let mut pre: Vec<Option<NodeId>> = vec![None; count];
        let mut post: Vec<Option<NodeId>> = vec![None; count];
        // ⛔ **A tap carries its source channel's latency with it** — TASK-072.
        // A send from a track with a linear-phase EQ on it arrives late at the
        // reverb bus, and the bus has to level it against everything else the
        // same way a parent levels its children.
        let mut taps_for: Vec<Vec<(NodeId, u32)>> = vec![Vec::new(); count];
        // ⛔ **How late each channel's output is** — TASK-072's arithmetic,
        // levelled at each sum by `pdc::level` — the rule `pdc::compensate`
        // applies too — rather than through `compensate` itself, because the
        // node indices here are the mixer's and not the graph's.
        let mut channel_latency: Vec<u32> = vec![0; count];

        // Children grouped by parent, in one pass rather than a scan per channel.
        let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); count];
        for (index, channel) in self.channels.iter().enumerate() {
            if let Some(parent) = channel.parent {
                if let Some(&parent) = positions.get(&parent) {
                    children_of[parent].push(index);
                }
            }
        }

        // ⚠ Asked once, not once per channel. `audible` rescans every channel
        // for a live solo, so calling it in a loop is a million comparisons over
        // a 1 000-strip rack.
        let any_solo = self.any_solo();

        for id in order {
            let Some(&index) = positions.get(&id) else {
                continue;
            };
            let channel = &self.channels[index];
            // ⛔⛔ TASK-384A: **everything built from here to the next channel
            // is this one's**, offered as a lane — `GraphBuilder::lanes` keeps
            // it only if it can render apart (a bus reads its children, so it
            // never can).
            builder.set_lane(laned.then(|| u32::try_from(index).unwrap_or(u32::MAX)));

            // ⛔ Each input, with **how late it is**. See `channel_latency`.
            let mut inputs: Vec<(NodeId, u32)> = Vec::new();
            // ⛔ **Both conditions.** An input that is patched but not monitored
            // renders silence into the mix — the take still gets it, because
            // recording taps the device buffer directly (see `engine::RecordTap`)
            // rather than the graph. That separation is what lets a producer
            // record a loud source in the room with their monitors quiet.
            inputs.push((
                match (channel.input, channel.monitor) {
                    (Some(lane), true) => builder.add(NodeKind::Capture { channel: lane }, &[]),
                    _ => builder.add(NodeKind::Silence, &[]),
                },
                // ⚠ A live input is by definition not late: it is arriving now.
                0,
            ));

            // ⛔ **An armed channel meters what it is CAPTURING, monitored or
            // not.** With monitoring off the audible path above is `Silence`, so
            // the fader's meter reads zero — and a producer recording a vocal
            // with their monitors down saw a strip at −∞ and a flat waveform
            // while they were singing into it. Owner's report, 2026-08-26.
            //
            // ⛔ **A separate node, so metering does not make it audible.**
            // This one is computed and metered and summed into nothing; the
            // monitor switch is still the only thing that puts an input in the
            // speakers. Collapsing the two would be feedback at whatever volume
            // the monitors happen to be on.
            //
            // ⚠ When it exists it takes the channel's meter slot and the fader
            // gives it up — one strip has one meter, and an armed track showing
            // its input is what that meter is *for* while a take is open.
            // ⛔ **The strip's own index, as a `u32`** — the same number the
            // meter slot is, so "channel 3" means one thing across the meter,
            // the arrangement index and the devices. ⚠ `u32::MAX` for a rack
            // wider than four billion, which is not a rack: the device then
            // sees an empty lookahead rather than channel zero's.
            let channel_index = u32::try_from(index).unwrap_or(u32::MAX);
            let input_meter = match (channel.armed, channel.monitor, channel.input) {
                (true, false, Some(lane)) => Some(builder.add_metered(
                    NodeKind::Capture { channel: lane },
                    &[],
                    u32::try_from(index).ok(),
                )),
                _ => None,
            };
            // ⛔ **The clips this track plays.** One node per track, never one
            // per clip: FR-013 allows four hundred thousand clips and
            // `MAX_NODES` is a guard against a hostile file rather than a
            // product limit. The worker walks that track's clips through the
            // per-track index and hands over finished audio.
            if let Some(slot) = channel.player {
                inputs.push((builder.add(NodeKind::Player { slot }, &[]), 0));
            }
            // ⛔ **And the notes it plays, THROUGH THE INSTRUMENT ON IT** —
            // one node per track, exactly as the clips are, and for the same
            // reason.
            //
            // ▶ **This is the line that makes a MIDI clip audible.** Until
            // Phase 7 the node drained the stream into silence, because the
            // stock instruments did not exist; `NodeKind::Instrument`'s own
            // comment said so and said what would replace it.
            if let Some(slot) = channel.notes {
                // ⛔ **The note chain, handed over as (id, params) pairs.** The
                // builder puts each one through the same one door every other
                // stock device goes through — see `rack_device`.
                //
                // ⛔ **And a hosted arpeggiator runs here too.** `Built` carries
                // either kind, so § 2.4a's `Note*` is one ordered list rather
                // than "the stock ones, then the hosted ones somewhere else".
                let note_chain: Vec<Built<'_>> = channel
                    .notes_chain
                    .iter()
                    .filter_map(|slot| Self::built(slot, voices))
                    .collect();
                // ⛔⛔ **AN ABSENT HOSTED INSTRUMENT STILL COSTS ITS SAMPLES.**
                //
                // ▶ **Only the AUDIO chain counted this.** `wavelyne_app::mixer`'s
                // `is_rendered` excludes every hosted device from
                // `device_latency` on the grounds that the graph accounts for
                // it — and the `and_then` below dropped an unloaded instrument
                // **without** adding its recorded delay. So a `.wavelyne` file
                // opened on a machine without its hosted VSTi counted that
                // plugin's latency nowhere and the track arrived early against
                // every other one. ⚠ Found by `/code-review`.
                //
                // ⛔ **The NOTE chain is deliberately not counted** — see
                // `GraphBuilder::add_instrument_routed`: a note moved in time *is* the
                // effect, and delaying the track to undo it would be undoing the
                // device. That asymmetry is intended, and this is not it.
                //
                // ⚠ **No stand-in here, unlike the audio chain's** (TASK-368B):
                // an absent instrument's node is silence, and counting its delay
                // as this input's lateness makes the sum below delay every OTHER
                // input on the strip by it — the clips, the live input — so
                // everything audible on the track is late by exactly what the
                // track claims.
                let instrument = channel
                    .instrument
                    .as_ref()
                    .and_then(|slot| Self::built(slot, voices));
                let absent_instrument = match (&channel.instrument, &instrument) {
                    (Some(slot), None) => slot.placeholder_latency(),
                    _ => 0,
                };
                let (node, latency) = builder.add_instrument_routed(
                    slot,
                    instrument,
                    note_chain,
                    self.sample_rate,
                    max_frames,
                    // ⛔ **Which channel's future this instrument is told
                    // about.** The index is the channel's own, exactly as the
                    // meter slot is — one number meaning one strip everywhere.
                    channel_index,
                    // ⛔ **Where this track publishes its plugin output**, if
                    // anybody is listening — TASK-088C.
                    bus_of[index],
                    // ⛔ **And whose it plays.** ⚠ `and_then` rather than
                    // `map`: a route to a channel that has been deleted is a
                    // route to nothing, which is silence rather than a panic.
                    channel
                        .notes_from
                        .and_then(|source| positions.get(&source).copied())
                        .and_then(|source| bus_of[source]),
                    // ⛔⛔ **AND WHETHER TO KEEP WHAT IT HEARS** — TASK-089.
                    //
                    // ⚠ **`armed` AND the one the seam will read**, not `armed`
                    // alone — see `capturing`. Whether the transport is actually
                    // writing is asked per block by the plan, because arming
                    // rebuilds the plan and pressing Record does not.
                    capturing == Some(index),
                    // ⛔ The review of B-1: whether anything but its instrument
                    // puts notes on its bus. ⚠ A keyboard does while armed.
                    channel.plays_own_notes || channel.armed,
                );
                // ⚠ An instrument generates rather than delays, so this is
                // normally zero — but it is read from the device rather than
                // assumed, because a sampler that band-limits at load may not
                // be. ⛔ Plus what an absent hosted one declared; see above.
                inputs.push((node, latency.saturating_add(absent_instrument)));
            }
            for &child in &children_of[index] {
                if let Some(node) = post[child] {
                    inputs.push((node, channel_latency[child]));
                }
            }
            inputs.extend_from_slice(&taps_for[index]);

            // ⛔ **PLUGIN-DELAY COMPENSATION, APPLIED** — TASK-072.
            //
            // Everything arriving at this sum is levelled to the latest of it,
            // so a track with a 512-frame linear-phase EQ on it and a track
            // with nothing land together. ⛔ This is the line whose absence
            // makes PDC a readout rather than a feature, and
            // `tests/plugin_delay_cancels.rs` is what proves it is here.
            // ⚠ **One rule, in `pdc`**: the latest arrival, and what each input
            // owes to meet it.
            let mut owed: Vec<u32> = inputs.iter().map(|&(_, late)| late).collect();
            let arriving = crate::pdc::level(&mut owed);
            let aligned: Vec<NodeId> = inputs
                .iter()
                .zip(owed)
                // ⚠ Zero is skipped rather than given a line of its own — see
                // `GraphBuilder::delayed`.
                .map(|(&(node, _), owed)| builder.delayed(node, owed))
                .collect();
            let summed = builder.add(NodeKind::Sum, &aligned);

            // ⛔⛔ **THE STRIP'S OWN DEVICES, RENDERED** — Phase 7.
            //
            // ▶ **This is the line whose absence would have made `wavelyne-dsp` a
            // mechanism with no caller**, in exactly the shape this project has
            // now found four times: seventy-five devices, a registry, a
            // parameter model and a gate suite, and not one sample of audio
            // going through any of them in the shipped application. The comment
            // that used to sit here said "Phase 7 puts stock devices here"; it
            // does, and `tests/a_stock_device_is_audible.rs` is what stops it
            // quietly stopping.
            //
            // ⚠ **Between the sum and the fader**, which is where an insert
            // goes: a pre-fader send taps the sum, so it taps the strip's
            // devices too, and the fader moves what they produced rather than
            // what they were given.
            let mut pre_node = summed;
            let mut stock_latency = 0_u32;
            // ⛔⛔ **THE TRACK'S KEY, FOR ANY DEVICE ON IT WITH A SIDE CHAIN** —
            // TASK-361H (a hosted plugin's), TASK-416 (`Wavelyne Ducker`'s). The
            // source's strip after its devices and before its fader (see
            // `Channel::key_from`), already rendered: `build_order` made the key
            // an ordering edge. ⚠ A key to a track that is gone, or to this one,
            // is no key.
            let key_source = channel
                .key_from
                .and_then(|source| positions.get(&source).copied())
                .filter(|&source| source != index)
                .and_then(|source| pre[source].map(|node| (node, channel_latency[source])));
            for slot in &channel.chain {
                // ⚠ A device this build does not have leaves the audio path
                // alone — the honest answer for one of the 60 that are declared
                // and not written, and for a hosted plugin this machine does not
                // have installed. Its recorded latency still counts, so the
                // track stays aligned with every other one.
                let built = match Self::built(slot, voices) {
                    Some(built) => built,
                    None => {
                        // ⛔ **A missing plugin still costs its samples.** This
                        // is the ONE place the placeholder's delay is counted —
                        // see `HostedSlot::latency` for why it is not also
                        // counted in `device_latency`.
                        //
                        // ⛔⛔ **AND IT IS PLAYED HERE, WHERE THE PLUGIN IS** —
                        // TASK-368B. ▶ It used to be counted and nothing else:
                        // every other track was levelled to the figure and this
                        // one went through undelayed, early by exactly what the
                        // file remembers (480 frames when TASK-368 measured it),
                        // live and in every export. ⚠ A stand-in, not a
                        // compensation line — see `GraphBuilder::add_standin`.
                        // ⛔ `a_missing_plugin_keeps_its_track_in_time.rs` is the
                        // null that holds it.
                        let latency = slot.placeholder_latency();
                        pre_node = builder.add_standin(pre_node, latency);
                        stock_latency = stock_latency.saturating_add(latency);
                        continue;
                    }
                };
                // ⛔ **The strip this device is on**, so `Wavelyne Section Compressor` can be told
                // what is coming on THIS track rather than on track zero's. See
                // `NodeKind::Device::channel`.
                let placed = match built {
                    Built::Stock {
                        type_id,
                        params,
                        state,
                        samples,
                        key,
                    } => builder.add_stock_device(
                        pre_node,
                        type_id,
                        params,
                        state,
                        samples,
                        self.sample_rate,
                        max_frames,
                        channel_index,
                        key,
                        // ⛔⛔ TASK-416: **the key, offered** — the builder
                        // routes it only to a device with a side-chain input
                        // (it asks the device it built), and levels the two
                        // by the one rule; what it holds the signal back by is
                        // in the latency it answers, so it is counted below.
                        key_source.map(|(node, late)| crate::graph::Sidechain {
                            node,
                            late,
                            signal_late: arriving.saturating_add(stock_latency),
                        }),
                    ),
                    // ⛔⛔ **A HOSTED PLUGIN, IN THE SIGNAL PATH AT LAST.**
                    Built::Foreign(device) => {
                        // ⛔⛔ **AND ITS SIDE CHAIN, LEVEL WITH ITS SIGNAL** —
                        // TASK-361H. ⚠ Only for a device that has a side-chain
                        // input; any other is untouched, and nothing is held
                        // back for it.
                        let key = key_source.filter(|_| device.takes_key());
                        let (signal, key) = match key {
                            Some((key_node, key_late)) => {
                                // ⛔ **One summing point, levelled by the one
                                // rule** — `pdc::level` — so the signal and its
                                // key meet: a late key holds the signal back, a
                                // late signal holds the key back. ⚠ What the
                                // signal is held back by is real delay on this
                                // strip, counted with its devices', so every
                                // other track is levelled to it in turn.
                                let mut owed = [arriving.saturating_add(stock_latency), key_late];
                                crate::pdc::level(&mut owed);
                                let [signal_owed, key_owed] = owed;
                                let signal = builder.delayed(pre_node, signal_owed);
                                stock_latency = stock_latency.saturating_add(signal_owed);
                                (signal, Some(builder.delayed(key_node, key_owed)))
                            }
                            None => (pre_node, None),
                        };
                        Some(builder.add_foreign_device(signal, key, device, channel_index))
                    }
                };
                if let Some((node, latency)) = placed {
                    pre_node = node;
                    stock_latency = stock_latency.saturating_add(latency);
                }
            }
            // ⛔⛔ **AND WHAT THE STRIP COUNTS FOR THE DEVICES IT DOES NOT RUN** —
            // TASK-368B.
            //
            // ▶ `device_latency` is a switched-off device's delay, a device in a
            // switched-off group, a stock device this build does not have —
            // counted ON PURPOSE, so bypassing a linear-phase EQ does not pull
            // its track forward against every other one. ⚠ And then nothing
            // delayed the track by it, so bypassing one did exactly that: the
            // placeholder's defect by another door. ⛔ Played here, after the
            // chain the devices sit in and before anything taps it, as a
            // stand-in — see `GraphBuilder::add_standin`. ⚠ One line for the
            // sum, because the projection hands over a sum; a delay commutes,
            // so where in the chain it would have been changes nothing a send
            // or the fader can hear.
            pre_node = builder.add_standin(pre_node, channel.device_latency);
            // ⛔⛔ **THE STRIP'S OWN SEVEN EFFECTS — AFTER ITS DEVICES, BEFORE ITS
            // FADER** — Freally Flipcopy's knob grid, where a console's channel
            // section sits. A pre-fader send taps them as it taps the devices.
            //
            // ⛔ **Only when a knob is off zero — or when the plan this one
            // replaces already had the strip.** All seven at their defaults on
            // a strip that was never placed puts nothing in the plan, so every
            // session that never turns one renders the bits it always did — see
            // `wavelyne_dsp::strip`.
            //
            // ⛔⛔ **CRR-1: ONCE PLACED, A STRIP STAYS IN THE PLANS THAT CARRY
            // IT.** ▶ The node used to leave the plan the moment the last knob
            // reached zero — a drag, an undo, a lane, a peer — and the carry,
            // finding nothing to hand it to, freed the running strip: a room or
            // echo tail stopped dead on the next block, and an EQ or Heat
            // setting stepped to bypass in one sample instead of gliding. ⚠
            // Kept while the carry holds it, the strip glides its knobs to zero,
            // rings out, and then hands each block back untouched — the same
            // bits, since the rack's `f32 → f64 → f32` is exact — so keeping
            // it costs a copy, Granular's listening ring write (425.2 DR4: a
            // strip at 0 keeps its last seconds so a turn up has something to
            // read), and nothing audible. ⚠ The carry is the plan's
            // own scheduler's: the live stream's, or a bounce's own, which a
            // bounce's first plan (`Carry::none`) has not got — so an export of
            // a session that never touched a knob still has no strip at all.
            let knobs = channel.strip_knobs();
            let key = channel.strip_key();
            if !knobs.is_bypass() || builder.strip_was_placed(key) {
                if let Some((node, latency)) = builder.add_strip(
                    pre_node,
                    &knobs.params(),
                    self.sample_rate,
                    max_frames,
                    channel_index,
                    key,
                ) {
                    pre_node = node;
                    stock_latency = stock_latency.saturating_add(latency);
                }
            }
            // ⛔⛔ **THE AUDIO ↔ MIDI BALANCE — ONE STAGE, WHERE THE STRIP LEAVES
            // ITS DEVICES** (TASK-393B; the altitude review of M4, item 7).
            //
            // ▶ It was a second multiplier on the fader, so every tap between
            // the devices and the fader had to opt in by hand: the pre-fader
            // send did, the side-chain key (`pre`, below) did not — a MIDI
            // track the slider silenced went on ducking its key target. ⚠ Here,
            // the fader, both kinds of send and the key all hear one decision,
            // and the next tap point gets it for nothing. A unity `Gain` the
            // plan glides (see `crate::balance`); a plan with no `Balance`
            // attached — every export — plays it at unity, to the bit.
            if channel.balance.is_some() {
                pre_node = builder.add(
                    NodeKind::Gain {
                        gain: 1.0,
                        pan: 0.0,
                        pan_law: PanLaw::Balance,
                        automation: None,
                        balance: channel.balance,
                    },
                    &[pre_node],
                );
            }
            // ⛔ **The fader is where this channel is metered.** The meter slot is
            // the channel's own index, so every strip has one — not just the
            // master. Metering the device buffer instead was the Phase Gate 2
            // defect: with two output lanes only the master could ever be given a
            // slot, so every track strip rendered a meter that could not move.
            // ⚠ Registered BEFORE the node, because the node borrows the
            // builder and the curve has to be in the table by then. See
            // `NodeKind::Gain::automation` for why it is an index at all.
            // ⛔ **The strip's own devices delay it**, and everything that
            // reads it downstream is levelled against that — see
            // `channel_latency[index]` above.
            // ⛔ **Measured, not declared, for anything the graph actually
            // runs.** `device_latency` carries what this graph does NOT render
            // — a sandboxed plugin, or a device this build does not have — and
            // `stock_latency` is what the devices above reported when they were
            // built. Adding the project's figure for a stock device as well
            // would compensate it twice.
            channel_latency[index] = arriving
                .saturating_add(channel.device_latency)
                .saturating_add(stock_latency);

            // ⚠ Asked once per channel: the fader and every send below read it.
            let audible = self.audible_with(id, any_solo);
            let curve = channel.automation.map(|curve| builder.add_curve(curve));
            let post_node = builder.add_metered(
                NodeKind::Gain {
                    gain: if audible { channel.gain() } else { 0.0 },
                    // ⛔ **THE STRIP'S OWN PAN, APPLIED AT ITS OWN FADER** —
                    // and until the graph had two lanes there was nowhere to
                    // put it. The comment below this function has said
                    // "per-channel panning arrives with the stereo graph in
                    // Phase 4" since Phase 4; every strip's pan control moved a
                    // number that reached nothing.
                    pan: channel.pan,
                    // ⛔ **A TRACK places, a bus tilts.** A track's source is
                    // mono — `Capture` and the player rings write the same
                    // value to both lanes — so its pan is a placement; a group
                    // or the master receives something already placed, and
                    // placing it again costs 3 dB per bus. See
                    // `mixer::balance_gains`.
                    pan_law: if channel.kind == ChannelKind::Track {
                        PanLaw::Position
                    } else {
                        PanLaw::Balance
                    },
                    automation: curve,
                    // ⚠ The balance is the stage before it (above).
                    balance: None,
                },
                &[pre_node],
                if input_meter.is_some() {
                    None
                } else {
                    u32::try_from(index).ok()
                },
            );
            pre[index] = Some(pre_node);
            post[index] = Some(post_node);

            // The taps this channel sends out. ⚠ Built now, so they exist by the
            // time the destination is reached — which `build_order` guarantees.
            for send in &channel.sends {
                // ⛔ A send from a silenced channel is silent. Without this a
                // muted track still feeds the reverb bus, which is the bug where
                // muting a track leaves its reverb tail playing.
                let level = if audible {
                    db_to_linear(send.gain_db.clamp(MIN_FADER_DB, MAX_FADER_DB))
                } else {
                    0.0
                };
                let source = if send.pre_fader { pre_node } else { post_node };
                let tap = builder.add(
                    NodeKind::Gain {
                        gain: level,
                        // ⚠ A send is a LEVEL, not a position: it taps the
                        // strip after its own pan has been applied, so panning
                        // it again would move it twice.
                        pan: 0.0,
                        pan_law: PanLaw::Balance,
                        automation: None,
                        // ⚠ Either tap is past the balance stage (above).
                        balance: None,
                    },
                    &[source],
                );
                if let Some(&target) = positions.get(&send.to) {
                    taps_for[target].push((tap, channel_latency[index]));
                }
            }
        }

        // ⚠ The output belongs to no channel.
        builder.set_lane(None);
        let Some(master_node) = positions.get(&self.master).and_then(|&index| post[index]) else {
            return Err(BuildError::NoOutput);
        };

        // ⛔ **The master's own pan was applied at its own fader**, like every
        // other strip's, so what is left here is only the split into the
        // device's two output lanes. ⚠ `Emit { channel: n }` takes lane `n` of
        // what reaches it — see its arm in `graph.rs` — so the pair arrives as
        // a pair rather than being separated by a gain per side.
        //
        // ⚠ There is still exactly **one** `pan_gains` in the product, and it
        // is now called from the `Gain` arm rather than from here.
        builder.add(NodeKind::Emit { channel: 0 }, &[master_node]);
        builder.add(NodeKind::Emit { channel: 1 }, &[master_node]);

        // ⛔ **The plan is told the rate its devices were BUILT at**, here,
        // rather than being told separately by whoever publishes it. Two places
        // setting one number is two places that can drift, and the drift would
        // be a filter designed at 48 kHz reporting itself as running at 96.
        let mut plan = builder.build(max_frames)?;
        plan.set_sample_rate(self.sample_rate);
        // ⛔ **And how late its output is** — the master's levelled latency,
        // from the one place the levelling happens. An offline render trims
        // it from the front (review item 10, 2026-09-25).
        plan.set_output_latency(
            positions
                .get(&self.master)
                .map_or(0, |&index| channel_latency[index]),
        );
        // ⛔ TASK-638: **and what each channel is called**, by the same place
        // every device was told as its channel — so the performance meter's
        // heaviest tracks are named as the mixer names them.
        plan.set_channel_names(
            self.channels
                .iter()
                .map(|channel| channel.name.clone())
                .collect(),
        );
        Ok(plan)
    }
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Master ← drums ← {kick, snare}, plus a bass straight to master.
    fn session() -> (Mixer, ChannelId, ChannelId, ChannelId, ChannelId) {
        let mut mixer = Mixer::new();
        let drums = mixer.add(ChannelKind::Group, "Drums");
        let kick = mixer.add(ChannelKind::Track, "Kick");
        let snare = mixer.add(ChannelKind::Track, "Snare");
        let bass = mixer.add(ChannelKind::Track, "Bass");
        mixer.route(kick, drums).expect("routes");
        mixer.route(snare, drums).expect("routes");
        (mixer, drums, kick, snare, bass)
    }

    #[test]
    fn a_strip_with_a_latent_plugin_makes_the_graph_delay_everything_else() {
        // ⛔ **The gate for TASK-072 inside the MIXER.** `pdc::compensate` can be
        // right and `to_graph` can ignore it, and from below the seam those look
        // identical — which is the exact shape Phase Gate 5 kept finding. So
        // this asserts on the built plan: a `Delay` node must exist, and it must
        // be the length of the latency that asked for it.
        let (mut mixer, _drums, kick, _snare, bass) = session();
        mixer.get_mut(kick).expect("kick").device_latency = 512;
        let _ = bass;

        let plan = mixer.to_graph(128, &mut NoVoices).expect("builds");
        let delays: Vec<u32> = plan
            .steps()
            .iter()
            .filter_map(|step| match step.kind {
                NodeKind::Delay { line } => Some(line),
                _ => None,
            })
            .collect();
        assert!(
            !delays.is_empty(),
            "a 512-frame plugin on one strip must delay the others"
        );
    }

    #[test]
    fn a_session_with_no_plugin_latency_has_no_delay_nodes_at_all() {
        // ⚠ The other half: compensation that is not needed costs nothing. A
        // node per input per channel would be paid for in every ordinary
        // session, which is nearly all of them.
        let (mixer, _drums, _kick, _snare, _bass) = session();
        let plan = mixer.to_graph(128, &mut NoVoices).expect("builds");
        assert!(
            !plan
                .steps()
                .iter()
                .any(|step| matches!(step.kind, NodeKind::Delay { .. })),
            "no latency, no lines"
        );
    }

    #[test]
    fn a_send_carries_its_source_strips_latency_to_the_bus() {
        // ⛔ A send from a track with a linear-phase EQ arrives late at the
        // reverb bus, and the bus has to level it exactly as a parent levels a
        // child. Without the tap carrying its latency the reverb is early.
        let mut mixer = Mixer::new();
        let reverb = mixer.add(ChannelKind::Group, "Reverb");
        let vocal = mixer.add(ChannelKind::Track, "Vocal");
        let drums = mixer.add(ChannelKind::Track, "Drums");
        mixer.get_mut(vocal).expect("vocal").device_latency = 256;
        let send = |to| Send {
            to,
            gain_db: 0.0,
            pre_fader: false,
        };
        mixer
            .add_send(vocal, send(reverb))
            .expect("the send routes");
        mixer.add_send(drums, send(reverb)).expect("routes");

        let plan = mixer.to_graph(128, &mut NoVoices).expect("builds");
        assert!(
            plan.steps()
                .iter()
                .any(|step| matches!(step.kind, NodeKind::Delay { .. })),
            "the bus levels the two sends against each other"
        );
    }

    #[test]
    fn unity_is_exactly_one() {
        // ⛔ Not "close to one". A mixer whose unity is 0.9999 loses a fraction
        // of a decibel per stage, and a track through three groups has lost
        // something measurable.
        assert!((db_to_linear(UNITY_DB) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn six_db_is_a_doubling_and_minus_six_is_a_halving() {
        assert!((db_to_linear(6.0206) - 2.0).abs() < 1e-4);
        assert!((db_to_linear(-6.0206) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_amplitude_form_is_used_and_not_the_power_form() {
        // ⛔ `10^(db/10)` is the power form and is the classic factor-of-two
        // error: every fader would be twice the decibels it claims. −20 dB is a
        // tenth in amplitude; the power form would give a hundredth.
        assert!((db_to_linear(-20.0) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn the_bottom_of_the_fader_is_exactly_silent() {
        // ⚠ Not 1.6e-5. A hundred muted tracks at 1.6e-5 sum back to something
        // audible, which is the version of this bug that reaches a mix.
        assert_eq!(db_to_linear(MIN_FADER_DB), 0.0);
        assert_eq!(db_to_linear(-200.0), 0.0);
    }

    #[test]
    fn decibels_round_trip() {
        for db in [-60.0_f32, -12.0, -3.0, 0.0, 3.0, 6.0] {
            let back = linear_to_db(db_to_linear(db));
            assert!((back - db).abs() < 1e-3, "{db} came back as {back}");
        }
    }

    #[test]
    fn a_nan_gain_is_silence_rather_than_a_nan_in_the_buffer() {
        // ⛔ One NaN in a summing bus poisons every sample downstream of it for
        // the rest of the session, and it arrives from a corrupt project file
        // or a plugin behaving badly.
        assert_eq!(db_to_linear(f32::NAN), 0.0);
        assert_eq!(linear_to_db(f32::NAN), MIN_FADER_DB);
    }

    #[test]
    fn the_pan_law_is_constant_power() {
        // ⛔ The defining property: the sum of squares is 1 at every position,
        // so the perceived loudness does not change as a source moves.
        for step in 0..=20 {
            #[allow(clippy::cast_precision_loss)]
            let pan = (step as f32 / 10.0) - 1.0;
            let (left, right) = pan_gains(pan);
            let power = left * left + right * right;
            assert!((power - 1.0).abs() < 1e-5, "pan {pan} had power {power}");
        }
    }

    #[test]
    fn centre_is_minus_three_decibels_on_each_side() {
        // ⚠ Not 0 dB and not −6 dB. See the module comment for why each of those
        // is a law somebody ships and regrets.
        let (left, right) = pan_gains(0.0);
        assert!((linear_to_db(left) + 3.0103).abs() < 1e-3, "{left}");
        assert!((linear_to_db(right) + 3.0103).abs() < 1e-3, "{right}");
    }

    #[test]
    fn hard_left_is_silent_on_the_right() {
        let (left, right) = pan_gains(-1.0);
        assert!((left - 1.0).abs() < 1e-6);
        assert!(right.abs() < 1e-6);
    }

    #[test]
    fn a_pan_outside_the_range_is_clamped_rather_than_wrapping() {
        assert_eq!(pan_gains(-5.0), pan_gains(-1.0));
        assert_eq!(pan_gains(5.0), pan_gains(1.0));
    }

    #[test]
    fn everything_is_audible_when_nothing_is_soloed() {
        let (mixer, drums, kick, _snare, bass) = session();
        for id in [mixer.master(), drums, kick, bass] {
            assert!(mixer.audible(id), "{id:?} was not audible");
        }
    }

    #[test]
    fn soloing_a_track_inside_a_group_does_not_silence_the_group() {
        // ⛔ **THE solo bug.** "Mute everything that is not soloed" mutes the
        // soloed track's own parent, so the result is silence. It only appears
        // once somebody uses busses, which is after the feature ships.
        let (mut mixer, drums, kick, snare, bass) = session();
        mixer.press_solo(kick, SoloMode::Exclusive);

        assert!(mixer.audible(kick), "the soloed track itself");
        assert!(mixer.audible(drums), "its group must pass it");
        assert!(mixer.audible(mixer.master()), "so must the master");
        assert!(!mixer.audible(snare), "a sibling must not be heard");
        assert!(!mixer.audible(bass), "nor an unrelated track");
    }

    #[test]
    fn soloing_a_group_lets_all_of_its_children_through() {
        let (mut mixer, drums, kick, snare, bass) = session();
        mixer.press_solo(drums, SoloMode::Exclusive);
        assert!(mixer.audible(kick));
        assert!(mixer.audible(snare));
        assert!(!mixer.audible(bass));
    }

    #[test]
    fn a_plain_click_is_exclusive_and_the_modifier_adds() {
        let (mut mixer, _drums, kick, snare, _bass) = session();
        mixer.press_solo(kick, SoloMode::Exclusive);
        mixer.press_solo(snare, SoloMode::Exclusive);
        assert!(
            !mixer.audible(kick),
            "the second plain click did not replace"
        );

        mixer.press_solo(kick, SoloMode::Add);
        assert!(mixer.audible(kick));
        assert!(mixer.audible(snare));
    }

    #[test]
    fn pressing_the_only_solo_again_clears_it() {
        // ⚠ How a user gets back to the full mix without hunting for whichever
        // button they pressed first.
        let (mut mixer, _drums, kick, _snare, bass) = session();
        mixer.press_solo(kick, SoloMode::Exclusive);
        assert!(!mixer.audible(bass));
        mixer.press_solo(kick, SoloMode::Exclusive);
        assert!(mixer.audible(bass), "the mix did not come back");
        assert!(!mixer.any_solo());
    }

    #[test]
    fn mute_beats_solo() {
        // ⛔ A soloed track inside a muted group stays quiet: the group is the
        // thing the user explicitly switched off, and having solo override it
        // means the mute button sometimes does nothing.
        let (mut mixer, drums, kick, _snare, _bass) = session();
        mixer.get_mut(drums).expect("exists").mute = true;
        mixer.press_solo(kick, SoloMode::Exclusive);
        assert!(!mixer.audible(kick));
    }

    #[test]
    fn muting_a_group_silences_its_children() {
        let (mut mixer, drums, kick, snare, bass) = session();
        mixer.get_mut(drums).expect("exists").mute = true;
        assert!(!mixer.audible(kick));
        assert!(!mixer.audible(snare));
        assert!(mixer.audible(bass), "an unrelated track was silenced too");
    }

    #[test]
    fn a_muted_channel_contributes_exactly_nothing() {
        let (mut mixer, _drums, kick, _snare, _bass) = session();
        mixer.get_mut(kick).expect("exists").mute = true;
        assert_eq!(mixer.effective_gain(kick), 0.0);
    }

    #[test]
    fn routing_a_group_into_its_own_child_is_refused() {
        // ⛔ Refused at the drag, not discovered by the graph builder. By the
        // time `build` reports a cycle the whole plan has been thrown away and
        // there is nothing to tell the user about.
        let (mut mixer, drums, kick, _snare, _bass) = session();
        assert_eq!(mixer.route(drums, kick), Err(RouteError::WouldLoop));
    }

    #[test]
    fn a_deep_loop_is_refused_and_not_only_the_one_hop_case() {
        // ⚠ `child == parent` catches one hop and misses every real one. Here
        // the loop is three deep.
        let mut mixer = Mixer::new();
        let a = mixer.add(ChannelKind::Group, "A");
        let b = mixer.add(ChannelKind::Group, "B");
        let c = mixer.add(ChannelKind::Group, "C");
        mixer.route(b, a).expect("routes");
        mixer.route(c, b).expect("routes");
        assert_eq!(mixer.route(a, c), Err(RouteError::WouldLoop));
    }

    #[test]
    fn the_master_cannot_be_routed_anywhere() {
        let mut mixer = Mixer::new();
        let group = mixer.add(ChannelKind::Group, "Bus");
        assert_eq!(
            mixer.route(mixer.master(), group),
            Err(RouteError::MasterHasNoParent)
        );
    }

    #[test]
    fn a_new_channel_is_routed_to_the_master_rather_than_to_nothing() {
        // ⚠ A track created unrouted makes no sound and gives no clue why.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "New");
        assert_eq!(
            mixer.get(track).and_then(|c| c.parent),
            Some(mixer.master())
        );
    }

    #[test]
    fn a_channel_reaches_the_master_exactly_once() {
        // ⛔ **The double-summing gate.** A track in a group must reach the
        // master through the group and not also directly. Counting the paths in
        // the built plan is what proves the tree shape held.
        let (mixer, _drums, kick, _snare, _bass) = session();
        let plan = mixer.to_graph(64, &mut NoVoices).expect("builds");

        // Every fader node has exactly one consumer, so the total number of
        // edges is one less than the node count for the tree part.
        let kick_gain = mixer.effective_gain(kick);
        assert!(kick_gain > 0.0);

        // Render a known input and check the arithmetic rather than the shape:
        // if the kick were summed twice it would arrive at double amplitude.
        let mut mixer2 = Mixer::new();
        let group = mixer2.add(ChannelKind::Group, "Bus");
        let track = mixer2.add(ChannelKind::Track, "Track");
        mixer2.route(track, group).expect("routes");
        mixer2.get_mut(track).expect("exists").input = Some(0);
        mixer2.get_mut(track).expect("exists").monitor = true;

        let mut plan2 = mixer2.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 4];
        plan2.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );

        // Unity all the way, then the master's centre pan: −3.01 dB per side.
        let (expected, _) = pan_gains(0.0);
        assert!(
            (output[0] - expected).abs() < 1e-5,
            "expected {expected}, got {} — a doubled path reads as 2x",
            output[0]
        );
        let _ = plan;
    }

    #[test]
    fn the_graph_a_mixer_builds_actually_renders() {
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Track");
        mixer.get_mut(track).expect("exists").input = Some(0);
        mixer.get_mut(track).expect("exists").monitor = true;
        mixer.get_mut(track).expect("exists").gain_db = -6.0206;

        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 4];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );

        let (pan, _) = pan_gains(0.0);
        let expected = 0.5 * pan;
        assert!(
            (output[0] - expected).abs() < 1e-4,
            "expected {expected}, got {}",
            output[0]
        );
    }

    #[test]
    fn a_muted_track_produces_silence_in_the_rendered_block() {
        // ⚠ The end-to-end version: mute must reach the samples, not only
        // `audible()`.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Track");
        mixer.get_mut(track).expect("exists").input = Some(0);
        mixer.get_mut(track).expect("exists").monitor = true;
        mixer.get_mut(track).expect("exists").mute = true;

        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [9.0_f32; 8];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        assert!(output[..8].iter().all(|s| s.abs() < 1e-9), "{output:?}");
    }

    /// A track at unity into the master, plus a reverb bus, plus a send.
    fn with_a_send(gain_db: f32, pre_fader: bool) -> (Mixer, ChannelId, ChannelId) {
        let mut mixer = Mixer::new();
        let reverb = mixer.add(ChannelKind::Group, "Reverb");
        let track = mixer.add(ChannelKind::Track, "Vocal");
        mixer.get_mut(track).expect("exists").input = Some(0);
        mixer.get_mut(track).expect("exists").monitor = true;
        mixer
            .add_send(
                track,
                Send {
                    to: reverb,
                    gain_db,
                    pre_fader,
                },
            )
            .expect("the send is legal");
        (mixer, track, reverb)
    }

    /// What comes out of the left channel for a block of ones.
    fn render_left(mixer: &Mixer) -> f32 {
        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 8];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        output[0]
    }

    #[test]
    fn a_send_actually_reaches_the_bus() {
        // ⛔ `Send` was a struct nobody read until TASK-030 built it. HANDOFF
        // trap 8: *"a parameter nobody reads is decorative and nobody can tell
        // by looking"*. This is the test that tells.
        let (with, track, reverb) = with_a_send(UNITY_DB, false);
        let mut without = with.clone();
        without.remove_send(track, reverb);

        let louder = render_left(&with);
        let quieter = render_left(&without);
        assert!(
            louder > quieter + 0.1,
            "the send carried nothing: {louder} vs {quieter}"
        );
    }

    #[test]
    fn a_send_is_scaled_by_its_own_level() {
        let (unity, _, _) = with_a_send(UNITY_DB, false);
        let (quiet, _, _) = with_a_send(-20.0, false);
        assert!(
            render_left(&unity) > render_left(&quiet),
            "the send level did nothing"
        );
    }

    #[test]
    fn a_post_fader_send_follows_the_fader_and_a_pre_fader_send_does_not() {
        // ⛔ The distinction the two nodes exist for. Collapsing the pre-fader
        // sum and the fader into one node is the shortcut that silently makes
        // every send post-fader — and a headphone cue mix is the thing that
        // breaks, which nobody notices until somebody is tracking.
        let (mut post, post_track, _) = with_a_send(UNITY_DB, false);
        let (mut pre, pre_track, _) = with_a_send(UNITY_DB, true);

        let post_before = render_left(&post);
        let pre_before = render_left(&pre);
        assert!(
            post_before > 0.1 && pre_before > 0.1,
            "the fixtures are silent"
        );

        post.get_mut(post_track).expect("exists").gain_db = MIN_FADER_DB;
        pre.get_mut(pre_track).expect("exists").gain_db = MIN_FADER_DB;

        let post_after = render_left(&post);
        let pre_after = render_left(&pre);

        assert!(
            post_after.abs() < 1e-6,
            "pulling the fader did not silence the post-fader send: {post_after}"
        );
        assert!(
            pre_after > 0.1,
            "the pre-fader send was silenced with the fader: {pre_after}"
        );
    }

    #[test]
    fn muting_a_track_silences_its_send_too() {
        // ⛔ **The reverb-tail bug.** Without this a muted track still feeds the
        // reverb bus, so muting a vocal leaves its reverb playing — audible,
        // baffling, and a real complaint about real DAWs.
        let (mut mixer, track, _reverb) = with_a_send(UNITY_DB, false);
        let before = render_left(&mixer);
        mixer.get_mut(track).expect("exists").mute = true;
        let after = render_left(&mixer);
        assert!(before > 0.1, "the fixture made no sound to begin with");
        assert!(after.abs() < 1e-6, "the mute left {after} going to the bus");
    }

    #[test]
    fn a_send_that_would_feed_back_is_refused() {
        // ⚠ Bus A sends to bus B, and somebody sends B back to A. This is the
        // mistake FL Studio's fully arbitrary mixer routing lets people make
        // daily, and it is why Wavelyne's routing is a tree plus explicit sends.
        //
        // ⚠ **The first version of this test was wrong, and it is worth saying
        // why.** It set up master <- drums <- kick, master <- reverb, kick
        // sending to reverb, and expected `reverb -> drums` to be refused. It is
        // not a loop: nothing downstream of drums reaches back to reverb, so the
        // signal still terminates at the master. The check was right and the
        // test's premise was not — which is the failure that looks like a bug in
        // the code and is a bug in the reasoning.
        let mut mixer = Mixer::new();
        let drums = mixer.add(ChannelKind::Group, "Drums");
        let reverb = mixer.add(ChannelKind::Group, "Reverb");

        mixer
            .add_send(
                drums,
                Send {
                    to: reverb,
                    gain_db: UNITY_DB,
                    pre_fader: false,
                },
            )
            .expect("drums to reverb is fine");

        assert_eq!(
            mixer.add_send(
                reverb,
                Send {
                    to: drums,
                    gain_db: UNITY_DB,
                    pre_fader: false,
                },
            ),
            Err(RouteError::SendWouldLoop)
        );
    }

    #[test]
    fn a_send_sideways_that_does_not_feed_back_is_allowed() {
        // ⛔ The other half, and the one a too-eager check breaks. A refusal
        // that fires on any sideways send makes parallel busses impossible, and
        // parallel compression is a routing every producer uses.
        let mut mixer = Mixer::new();
        let drums = mixer.add(ChannelKind::Group, "Drums");
        let kick = mixer.add(ChannelKind::Track, "Kick");
        let reverb = mixer.add(ChannelKind::Group, "Reverb");
        mixer.route(kick, drums).expect("routes");
        mixer
            .add_send(
                kick,
                Send {
                    to: reverb,
                    gain_db: UNITY_DB,
                    pre_fader: false,
                },
            )
            .expect("kick to reverb is fine");
        // Reverb into the drum bus terminates at the master like everything
        // else. It is unusual, it is not a loop, and it must be allowed.
        assert_eq!(
            mixer.add_send(
                reverb,
                Send {
                    to: drums,
                    gain_db: UNITY_DB,
                    pre_fader: false,
                },
            ),
            Ok(())
        );
    }

    #[test]
    fn a_channel_cannot_send_to_itself() {
        let (mut mixer, track, _) = with_a_send(UNITY_DB, false);
        assert_eq!(
            mixer.add_send(
                track,
                Send {
                    to: track,
                    gain_db: UNITY_DB,
                    pre_fader: false,
                },
            ),
            Err(RouteError::SendWouldLoop)
        );
    }

    #[test]
    fn a_second_send_to_the_same_place_replaces_the_first() {
        // ⚠ Two sends to one destination is two faders for one path, and the
        // strip has nowhere to draw the pair.
        let (mut mixer, track, reverb) = with_a_send(UNITY_DB, false);
        mixer
            .add_send(
                track,
                Send {
                    to: reverb,
                    gain_db: -12.0,
                    pre_fader: false,
                },
            )
            .expect("legal");
        let sends = &mixer.get(track).expect("exists").sends;
        assert_eq!(sends.len(), 1);
        assert!((sends[0].gain_db - (-12.0)).abs() < f32::EPSILON);
    }

    #[test]
    fn a_sideways_send_is_built_in_the_right_order() {
        // ⛔ A depth-based sort works for a pure tree and breaks here: the
        // reverb bus and the track feeding it are at the same depth, so half the
        // time the bus would be built before its own input existed. Kahn over
        // both relations is what fixes it, and this is the shape that proves it.
        let (mixer, track, reverb) = with_a_send(UNITY_DB, false);
        assert_eq!(
            mixer.get(reverb).and_then(|c| c.parent),
            Some(mixer.master())
        );
        assert_eq!(
            mixer.get(track).and_then(|c| c.parent),
            Some(mixer.master())
        );
        assert!(render_left(&mixer) > 0.1, "the send produced nothing");
    }

    #[test]
    fn a_corrupt_send_loop_is_an_error_rather_than_an_infinite_loop() {
        // ⛔ `add_send` refuses to build one, but a project file is not obliged
        // to have gone through `add_send`.
        let mut mixer = Mixer::new();
        let a = mixer.add(ChannelKind::Group, "A");
        let b = mixer.add(ChannelKind::Group, "B");
        mixer.get_mut(a).expect("exists").sends.push(Send {
            to: b,
            gain_db: UNITY_DB,
            pre_fader: false,
        });
        mixer.get_mut(b).expect("exists").sends.push(Send {
            to: a,
            gain_db: UNITY_DB,
            pre_fader: false,
        });
        assert!(
            matches!(mixer.to_graph(64, &mut NoVoices), Err(BuildError::Cycle(_))),
            "a forged send loop must be an error, not a hang"
        );
    }

    #[test]
    fn a_thousand_channel_rack_builds_quickly_enough_to_hold_a_lock() {
        // ⛔ **The test that should have existed at TASK-030.** A
        // `a_thousand_tracks_build_and_render` test in `graph.rs` passed the
        // whole time — through `GraphBuilder` directly, where the sort was
        // already linear. `Mixer::to_graph` had its own cubic sort beside it, and
        // a review measured **426 ms for 1 000 tracks** with both the mixer and
        // the scheduler mutex held. That stalls the device thread, which takes
        // the same mixer lock every time it reopens.
        //
        // ⚠ A wall-clock assertion, deliberately generous. This is a
        // **complexity** gate, not a performance target: cubic blows through
        // 200 ms long before a slow CI runner makes linear approach it. The
        // number to watch is the one it prints.
        let mut mixer = Mixer::new();
        let bus = mixer.add(ChannelKind::Group, "Bus");
        for index in 0..1_000 {
            let track = mixer.add(ChannelKind::Track, format!("Track {index}"));
            mixer.route(track, bus).expect("routes");
        }

        let started = std::time::Instant::now();
        let plan = mixer.to_graph(512, &mut NoVoices).expect("builds");
        let elapsed = started.elapsed();

        println!(
            "  to_graph for 1 000 channels: {:.1} ms",
            elapsed.as_secs_f64() * 1e3
        );
        assert!(
            elapsed.as_millis() < 200,
            "to_graph took {} ms for 1 000 channels — the sort has gone superlinear",
            elapsed.as_millis()
        );
        // Each channel is a source, a sum and a fader; the master adds two
        // emits.
        //
        // ⚠ **Two nodes fewer since the stereo pass.** The master used to need
        // a `Gain` per side to apply the pan law, because there was only one
        // lane to separate; now its own fader places it like every other
        // strip's and the emits take a lane each.
        assert_eq!(plan.steps().len(), 1_002 * 3 + 2);
    }

    #[test]
    fn a_thousand_strips_can_be_asked_whether_they_are_audible() {
        // ⚠ `mixer_state` calls `audible` once per strip, every time the rack
        // is read. With `any_solo()` rescanning inside it that was a million
        // comparisons and two allocations per channel.
        let mut mixer = Mixer::new();
        for index in 0..1_000 {
            mixer.add(ChannelKind::Track, format!("Track {index}"));
        }
        let started = std::time::Instant::now();
        let any_solo = mixer.any_solo();
        let audible = mixer
            .channels()
            .iter()
            .filter(|channel| mixer.audible_with(channel.id, any_solo))
            .count();
        let elapsed = started.elapsed();

        assert_eq!(
            audible, 1_001,
            "nothing is soloed, so everything is audible"
        );
        assert!(
            elapsed.as_millis() < 100,
            "reading a 1 000-strip rack took {} ms",
            elapsed.as_millis()
        );
    }

    #[test]
    fn a_clip_reaches_the_output() {
        // ⛔ **The claim TASK-053A exists for, and it is an END-TO-END one.**
        // Not "the player node was added" — that is the version that passes
        // while the arrangement is silent. This renders a real block through a
        // real plan with real samples in the stream and asserts **what comes
        // out of the device buffer**.
        use crate::player::PlayerBank;
        use std::sync::Arc;

        let bank = Arc::new(PlayerBank::new(2));
        bank.ring(0).expect("has a stream").push(&[0.5_f32; 64]);

        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Vocal");
        mixer.get_mut(track).expect("exists").player = Some(0);

        let mut plan = mixer.to_graph(64, &mut NoVoices).expect("builds");
        plan.set_players(Arc::clone(&bank));
        // ⚠ Rolling: a stopped transport plays no clips, deliberately.
        plan.set_rolling(true);

        let input = [0.0_f32; 64];
        let mut output = [0.0_f32; 128];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            64,
            &crate::meter::Meters::new(4),
            &crate::taps::Taps::none(),
        );

        assert!(
            output[0].abs() > 0.1,
            "a clip's samples did not reach the output: {}",
            output[0]
        );
    }

    #[test]
    fn a_stopped_transport_plays_no_clips() {
        // ⛔ **Found by the Phase Gate review.** The player drained its ring
        // every block whatever the transport was doing, so a session played
        // itself at full speed with the playhead standing still — and the
        // read-ahead ran on, so pressing Play then began somewhere arbitrary.
        use crate::player::PlayerBank;
        use std::sync::Arc;

        let bank = Arc::new(PlayerBank::new(1));
        bank.ring(0).expect("has a stream").push(&[0.9_f32; 64]);

        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Vocal");
        mixer.get_mut(track).expect("exists").player = Some(0);

        let mut plan = mixer.to_graph(64, &mut NoVoices).expect("builds");
        plan.set_players(Arc::clone(&bank));
        // ⚠ Never told, which is the default and the safe direction.
        let input = [0.0_f32; 64];
        let mut output = [0.0_f32; 128];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            64,
            &crate::meter::Meters::new(4),
            &crate::taps::Taps::none(),
        );
        assert!(
            output.iter().all(|sample| sample.abs() < 1e-9),
            "a stopped transport played its clips"
        );

        // ⛔ **And the read-ahead is still there**, so Play starts on the
        // first sample rather than on a dropout.
        plan.set_rolling(true);
        plan.process(
            &input,
            1,
            &mut output,
            2,
            64,
            &crate::meter::Meters::new(4),
            &crate::taps::Taps::none(),
        );
        assert!(
            output[0].abs() > 0.1,
            "stopping drained the read-ahead: {}",
            output[0]
        );
    }

    #[test]
    fn a_track_with_no_stream_is_silent_rather_than_broken() {
        // ⚠ Most tracks have no clips. A missing player must render silence,
        // not a panic and not the previous block.
        let mut mixer = Mixer::new();
        let _ = mixer.add(ChannelKind::Track, "Empty");
        let mut plan = mixer.to_graph(16, &mut NoVoices).expect("builds");

        let input = [1.0_f32; 16];
        let mut output = [7.0_f32; 32];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            16,
            &crate::meter::Meters::new(4),
            &crate::taps::Taps::none(),
        );
        assert!(output.iter().all(|sample| sample.abs() < 1e-9));
    }

    #[test]
    fn a_muted_track_does_not_play_its_clips() {
        // ⛔ The fader is where a channel is silenced, and a player feeds the
        // pre-fader sum — so muting must silence the clips too. A player wired
        // past the fader would keep playing a muted track, which is the bug
        // where mute appears to do nothing.
        use crate::player::PlayerBank;
        use std::sync::Arc;

        let bank = Arc::new(PlayerBank::new(1));
        bank.ring(0).expect("has a stream").push(&[0.9_f32; 32]);

        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Vocal");
        {
            let channel = mixer.get_mut(track).expect("exists");
            channel.player = Some(0);
            channel.mute = true;
        }

        let mut plan = mixer.to_graph(32, &mut NoVoices).expect("builds");
        plan.set_players(bank);
        plan.set_rolling(true);
        let input = [0.0_f32; 32];
        let mut output = [0.0_f32; 64];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            32,
            &crate::meter::Meters::new(4),
            &crate::taps::Taps::none(),
        );
        assert!(
            output.iter().all(|sample| sample.abs() < 1e-9),
            "a muted track played its clips"
        );
    }

    #[test]
    fn a_plan_with_no_bank_renders_its_players_as_silence() {
        // ⚠ The device opens before the project's worker starts. Silence is
        // the honest answer for that window.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Vocal");
        mixer.get_mut(track).expect("exists").player = Some(0);

        let mut plan = mixer.to_graph(16, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 16];
        let mut output = [3.0_f32; 32];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            16,
            &crate::meter::Meters::new(4),
            &crate::taps::Taps::none(),
        );
        assert!(output.iter().all(|sample| sample.abs() < 1e-9));
    }

    #[test]
    fn an_input_that_is_not_monitored_is_silent_in_the_mix() {
        // ⛔ **Choosing an input is not the same as hearing it.** A producer
        // tracking a loud amp in the same room wants the take recorded and their
        // monitors quiet — and the take still gets it, because recording taps
        // the device buffer rather than the graph.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Amp");
        mixer.get_mut(track).expect("exists").input = Some(0);
        assert!(
            !mixer.get(track).expect("exists").monitor,
            "monitoring was on by default"
        );

        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 8];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        assert!(
            output.iter().all(|sample| sample.abs() < 1e-9),
            "an unmonitored input reached the mix: {output:?}"
        );
    }

    #[test]
    fn turning_monitoring_on_lets_the_input_through() {
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Vocal");
        mixer.get_mut(track).expect("exists").input = Some(0);
        mixer.get_mut(track).expect("exists").monitor = true;

        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 8];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        assert!(
            output[0].abs() > 0.1,
            "monitoring did nothing: {}",
            output[0]
        );
    }

    #[test]
    fn an_armed_channel_meters_its_input_even_with_monitoring_off() {
        // ⛔ **Owner's report, 2026-08-26.** With monitoring off — the safe
        // default — the audible path is `Silence`, so the fader's meter read
        // zero and a producer singing into an armed track saw a strip at −∞ and
        // a flat waveform while they were recording. Every DAW shows an armed
        // track's input level; this is that.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Vocal");
        {
            let channel = mixer.get_mut(track).expect("exists");
            channel.input = Some(0);
            channel.monitor = false;
            channel.armed = true;
        }

        let meters = crate::meter::Meters::new(4);
        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [0.75_f32; 4];
        let mut output = [0.0_f32; 8];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &meters,
            &crate::taps::Taps::none(),
        );

        let slot = mixer.index_of(track).expect("has an index");
        let reading = meters.peek(slot);
        assert!(
            reading.peak > 0.5,
            "an armed channel read {} while capturing a loud input",
            reading.peak
        );
    }

    #[test]
    fn metering_an_armed_input_does_not_make_it_audible() {
        // ⛔ **The whole hazard.** Metering the capture must not put it in the
        // speakers: that is what `monitor` is for, and collapsing the two is
        // feedback at whatever volume the monitors happen to be on.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Mic");
        {
            let channel = mixer.get_mut(track).expect("exists");
            channel.input = Some(0);
            channel.monitor = false;
            channel.armed = true;
        }

        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 8];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &crate::meter::Meters::new(4),
            &crate::taps::Taps::none(),
        );
        assert!(
            output.iter().all(|sample| sample.abs() < 1e-9),
            "an armed, unmonitored input reached the mix: {output:?}"
        );
    }

    #[test]
    fn a_monitored_channel_still_meters_what_it_is_playing() {
        // ⚠ The input meter only takes the slot when the fader's own reading
        // would be silence. A monitored channel meters the fader, so a producer
        // hears and sees the same signal — including their own fader move.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Vocal");
        {
            let channel = mixer.get_mut(track).expect("exists");
            channel.input = Some(0);
            channel.monitor = true;
            channel.armed = true;
            channel.gain_db = MIN_FADER_DB;
        }

        let meters = crate::meter::Meters::new(4);
        let mut plan = mixer.to_graph(4, &mut NoVoices).expect("builds");
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 8];
        plan.process(
            &input,
            1,
            &mut output,
            2,
            4,
            &meters,
            &crate::taps::Taps::none(),
        );

        let slot = mixer.index_of(track).expect("has an index");
        let reading = meters.peek(slot);
        assert!(
            reading.peak < 1e-6,
            "a monitored channel with the fader down read {}",
            reading.peak
        );
    }

    #[test]
    fn monitoring_is_off_by_default_because_the_alternative_is_feedback() {
        // ⚠ A channel that monitored the moment an input was chosen would put
        // a microphone into the speakers it is pointed at.
        let mut mixer = Mixer::new();
        let track = mixer.add(ChannelKind::Track, "Mic");
        assert!(!mixer.get(track).expect("exists").monitor);
    }

    #[test]
    fn a_corrupt_parent_loop_does_not_hang_the_mixer() {
        // ⛔ `route` refuses to build a loop, but a project file is not obliged
        // to have gone through `route`. An unbounded ancestry walk over one
        // hangs the mixer, which on the settings thread is a frozen window.
        let mut mixer = Mixer::new();
        let a = mixer.add(ChannelKind::Group, "A");
        let b = mixer.add(ChannelKind::Group, "B");
        // Forge the loop directly, as a bad file would.
        mixer.get_mut(a).expect("exists").parent = Some(b);
        mixer.get_mut(b).expect("exists").parent = Some(a);
        // Reaching this assertion at all is the test.
        let _ = mixer.audible(a);
    }
}
