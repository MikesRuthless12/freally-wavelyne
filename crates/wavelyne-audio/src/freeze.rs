//! ⛔ **Freeze and bounce-in-place** — TASK-074.
//!
//! > *"Freezing releases the plugin sandboxes for that track — which is the
//! > whole point on a machine that is running out of cores."*
//!
//! ## ⛔ Freeze and bounce are not the same gesture and must not share a button
//!
//! | | Freeze | Bounce in place |
//! |---|---|---|
//! | The devices | ⛔ **Released** — the sandbox processes exit and the cores come back. The chain is still *in the project* | ⛔ **Removed from the project.** Gone |
//! | The clips | Untouched. Still there, still editable after unfreezing | Replaced by the rendered audio |
//! | Reversible | ⛔ **Yes, exactly.** *Unfreeze* puts everything back and nothing was lost | ⚠ Only by Undo, like any other edit |
//! | What it is for | A machine out of CPU | A decision the producer has made |
//!
//! ⚠ Ableton calls the second one "flatten" and it is behind a second click for
//! exactly this reason.
//!
//! ## ⛔ A stale freeze is worse than no freeze
//!
//! **The failure this module exists to prevent:** a producer freezes a track,
//! then edits a clip on it, and hears the *old* audio. Every parameter of what
//! was rendered is therefore recorded as a [`Fingerprint`], and
//! [`Freeze::is_stale`] answers before a single sample is played. A stale freeze
//! is **thawed**, never played.
//!
//! ⚠ **The fingerprint is a change detector, not a hash of the audio.** It is
//! FNV-1a over the things that decide the rendering — the clips, the chain, the
//! automation, the tempo, the sample rate. Two different sessions colliding
//! costs a needless re-render; a *missed* change costs a producer their
//! afternoon, which is why every input is folded in rather than a chosen few.
//!
//! ## ⚠ What offline rendering is, and what it is not
//!
//! [`render_offline`] drives a [`crate::graph::RenderPlan`] with no audio device
//! attached, as fast as the CPU allows. ⛔ It is **not** the audio thread and it
//! is allowed to be slow — but it runs the *same plan*, so what a bounce
//! contains is what a producer heard. A separate "offline path" is how a bounce
//! ends up sounding different from the mix, and it is a bug nobody can hear
//! until they have sent the file.

use crate::graph::RenderPlan;
use crate::meter::Meters;

/// ⛔ **The most frames one offline render will produce.**
///
/// Two hours of stereo at 192 kHz. ⚠ A bound before an allocation on a number
/// that comes from a project file's length, which is untrusted.
pub const MAX_OFFLINE_FRAMES: usize = 192_000 * 60 * 120;

/// What was true when a track was frozen.
///
/// ⚠ A `u64`, not a cryptographic digest. See the module header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fingerprint(pub u64);

impl Fingerprint {
    /// The starting value of an FNV-1a 64 hash.
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    /// The FNV-1a 64 prime.
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    /// A fingerprint with nothing folded in.
    #[must_use]
    pub fn new() -> Self {
        Self(Self::OFFSET)
    }

    /// Fold in a run of bytes.
    #[must_use]
    pub fn feed(mut self, bytes: &[u8]) -> Self {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
        self
    }

    /// Fold in a number.
    #[must_use]
    pub fn feed_u64(self, value: u64) -> Self {
        self.feed(&value.to_le_bytes())
    }

    /// Fold in a float.
    ///
    /// ⚠ Through its bits rather than its text: `0.1 + 0.2` and `0.3` are
    /// different renderings and must be different fingerprints, and they print
    /// the same at any sane precision.
    #[must_use]
    pub fn feed_f64(self, value: f64) -> Self {
        // ⚠ Every NaN folds in as the same NaN, so a fingerprint is stable for
        // a project that contains one rather than depending on which NaN it is.
        let bits = if value.is_nan() {
            f64::NAN.to_bits()
        } else {
            value.to_bits()
        };
        self.feed(&bits.to_le_bytes())
    }

    /// Fold in a string.
    #[must_use]
    pub fn feed_str(self, value: &str) -> Self {
        // ⚠ The length as well as the bytes, so `"ab" + "c"` and `"a" + "bc"`
        // are different — which they are, when they are two different device
        // names in a chain.
        self.feed_u64(value.len() as u64).feed(value.as_bytes())
    }
}

/// What a track's freeze holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Freeze {
    /// What was true when it was rendered.
    pub fingerprint: Fingerprint,
    /// Where the rendered audio is, relative to the project.
    pub path: String,
    /// The first tick the render covers.
    pub from_tick: u64,
    /// One past the last tick it covers.
    pub to_tick: u64,
    /// How many channels it holds.
    pub channels: u16,
    /// The rate it was rendered at.
    pub sample_rate: u32,
}

impl Freeze {
    /// ⛔ **Is this freeze a lie?**
    ///
    /// ⚠ Asked before a single sample is played. A producer who froze a track
    /// and then edited it must hear the edit, not the render — and a host that
    /// checks this *lazily* plays one block of the old audio first.
    #[must_use]
    pub fn is_stale(&self, current: Fingerprint, sample_rate: u32) -> bool {
        self.fingerprint != current
            // ⛔ A rate change re-renders too. The frozen file is at the old
            // rate and resampling it would be a second, worse rendering of a
            // decision the producer already made.
            || self.sample_rate != sample_rate
    }
}

/// Whether a track is frozen, and what with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FreezeState {
    /// Playing live, through its devices.
    #[default]
    Thawed,
    /// ⛔ Playing the rendered file; its sandboxes are released.
    Frozen(Box<Freeze>),
}

impl FreezeState {
    /// Whether the track's devices may be unloaded.
    ///
    /// ⛔ **This is the whole point of the feature.** A frozen track's plugins
    /// are not merely bypassed — their processes exit, and the cores and the
    /// memory come back. A freeze that kept the sandboxes alive would be a
    /// freeze that saved nothing.
    #[must_use]
    pub fn releases_sandboxes(&self, current: Fingerprint, sample_rate: u32) -> bool {
        match self {
            Self::Thawed => false,
            // ⚠ A *stale* freeze does not release anything: the track is about
            // to be played live again, and unloading the plugins it is about to
            // need would be a stall at exactly the wrong moment.
            Self::Frozen(freeze) => !freeze.is_stale(current, sample_rate),
        }
    }

    /// The rendered file, if it is one that may be played.
    #[must_use]
    pub fn playable(&self, current: Fingerprint, sample_rate: u32) -> Option<&Freeze> {
        match self {
            Self::Thawed => None,
            Self::Frozen(freeze) if freeze.is_stale(current, sample_rate) => None,
            Self::Frozen(freeze) => Some(freeze),
        }
    }
}

/// Why an offline render could not be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FreezeError {
    /// The render is longer than this host will hold in memory.
    #[error("{frames} frames is longer than the {MAX_OFFLINE_FRAMES}-frame limit")]
    TooLong {
        /// How many were asked for.
        frames: usize,
    },
    /// The plan renders no channels, so there is nothing to write.
    #[error("the plan produces no output channels")]
    NoOutput,
}

/// ⛔ **Render a plan offline, as fast as the machine allows.**
///
/// Returns **interleaved** samples, `channels` per frame — the shape a `.wav`
/// writer wants and the shape the device callback uses, so a bounce and the
/// live mix cannot drift apart in the interleave.
///
/// ⚠ `input` is silence: an offline render has no live input, because there is
/// nobody playing. A track that captures renders nothing, which is what it
/// would do on playback too.
///
/// # Errors
/// [`FreezeError::TooLong`] before anything is allocated,
/// [`FreezeError::NoOutput`] for a plan with no channels.
pub fn render_offline(
    plan: &mut RenderPlan,
    frames: usize,
    channels: u16,
    meters: &Meters,
) -> Result<Vec<f32>, FreezeError> {
    let mut rendered = Vec::new();
    render_offline_into(plan, frames, channels, meters, &mut rendered)?;
    Ok(rendered)
}

/// ⛔ **[`render_offline`], appended to a buffer the caller already has.**
///
/// ▶ **For a caller that renders a block at a time into one growing buffer** —
/// a bounce, whose note and clip windows have to advance between blocks.
/// `render_offline` allocates the whole result and a block of scratch per call,
/// and that caller then copied the result again into its own; here each block
/// is rendered straight into the tail of `out`.
///
/// ⚠ **Appends, never clears.** On success `out` has grown by `channels`
/// samples per frame rendered — fewer than `frames` only when the plan stops
/// producing, which is the same early stop `render_offline` makes. On an error
/// nothing is written.
///
/// # Errors
/// As [`render_offline`].
pub fn render_offline_into(
    plan: &mut RenderPlan,
    frames: usize,
    channels: u16,
    meters: &Meters,
    out: &mut Vec<f32>,
) -> Result<(), FreezeError> {
    if channels == 0 {
        return Err(FreezeError::NoOutput);
    }
    if frames > MAX_OFFLINE_FRAMES {
        return Err(FreezeError::TooLong { frames });
    }

    // ⛔⛔ **FLUSH-TO-ZERO FOR THE WHOLE RENDER** — CRD20. A freeze is a tail
    // rendered to silence by design, which is exactly where a feedback path
    // sinks into the subnormals and every sample costs microcode. The caller's
    // mode comes back when this returns.
    let _flush = crate::denormal::Guard::new();
    let block = plan.max_frames();
    let lanes = usize::from(channels);
    out.reserve(frames * lanes);
    // ⛔ **Nothing at all, not a block of zeroes.** An offline render has no
    // live input, and `process` reads its input only for the channels it is
    // told there are — so `input_channels: 0` means the slice is never touched.
    // A `vec![0.0; block * lanes]` here would be up to sixty-four kilobytes
    // allocated to be ignored.
    let silence: [f32; 0] = [];

    let mut done = 0;
    while done < frames {
        let wanted = block.min(frames - done);
        // ⚠ **Zeroed, then rendered in place.** `process` writes only the
        // lanes the plan emits, so a lane nothing reaches stays silent rather
        // than holding whatever the buffer had.
        let start = out.len();
        out.resize(start + wanted * lanes, 0.0);
        let produced = plan.process(
            &silence,
            0,
            &mut out[start..],
            channels,
            wanted,
            meters,
            // ⛔ An offline freeze is not the mix a producer is listening to, so
            // the radar must not see it — a frozen render would otherwise arrive
            // as a burst of audio with no relation to the transport.
            &crate::taps::Taps::none(),
        );
        out.truncate(start + produced * lanes);
        if produced == 0 {
            // ⛔ A plan that renders nothing would loop for ever. Stopping and
            // returning what there is beats a bounce that never finishes.
            break;
        }
        done += produced;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{GraphBuilder, NodeKind, PanLaw};

    fn freeze(fingerprint: Fingerprint) -> Freeze {
        Freeze {
            fingerprint,
            path: "freeze/track-1.wav".to_owned(),
            from_tick: 0,
            to_tick: 3_840,
            channels: 2,
            sample_rate: 48_000,
        }
    }

    #[test]
    fn a_fingerprint_changes_when_anything_folded_into_it_changes() {
        let base = Fingerprint::new()
            .feed_str("Reverb")
            .feed_u64(4)
            .feed_f64(0.5);
        assert_ne!(
            base,
            Fingerprint::new()
                .feed_str("Reverb")
                .feed_u64(4)
                .feed_f64(0.6),
            "a parameter moved"
        );
        assert_ne!(
            base,
            Fingerprint::new()
                .feed_str("Delay")
                .feed_u64(4)
                .feed_f64(0.5),
            "a device changed"
        );
        assert_ne!(
            base,
            Fingerprint::new()
                .feed_str("Reverb")
                .feed_u64(5)
                .feed_f64(0.5),
            "a clip moved"
        );
    }

    #[test]
    fn the_same_inputs_fold_to_the_same_fingerprint() {
        let once = Fingerprint::new().feed_str("Reverb").feed_f64(0.25);
        let twice = Fingerprint::new().feed_str("Reverb").feed_f64(0.25);
        assert_eq!(once, twice, "a re-render must not be triggered for nothing");
    }

    #[test]
    fn two_strings_that_join_the_same_way_are_still_different() {
        // ⚠ `"ab" + "c"` and `"a" + "bc"` are two different device chains.
        let left = Fingerprint::new().feed_str("ab").feed_str("c");
        let right = Fingerprint::new().feed_str("a").feed_str("bc");
        assert_ne!(left, right);
    }

    #[test]
    fn a_float_is_folded_through_its_bits_and_not_its_text() {
        // ⛔ `0.1 + 0.2` renders differently from `0.3` and prints the same.
        let sum = Fingerprint::new().feed_f64(0.1 + 0.2);
        let exact = Fingerprint::new().feed_f64(0.3);
        assert_ne!(sum, exact);
    }

    #[test]
    fn every_nan_folds_the_same_way() {
        let one = Fingerprint::new().feed_f64(f64::NAN);
        let other = Fingerprint::new().feed_f64(-f64::NAN);
        assert_eq!(one, other, "a project with a NaN in it is still stable");
    }

    #[test]
    fn an_edit_after_a_freeze_makes_it_stale() {
        // ⛔ **The failure this module exists to prevent.** A producer freezes,
        // edits a clip, and hears the old audio.
        let before = Fingerprint::new().feed_u64(1);
        let after = Fingerprint::new().feed_u64(2);
        let frozen = freeze(before);
        assert!(!frozen.is_stale(before, 48_000));
        assert!(frozen.is_stale(after, 48_000));
    }

    #[test]
    fn a_sample_rate_change_makes_a_freeze_stale() {
        // ⚠ Resampling the frozen file would be a second, worse rendering of a
        // decision the producer already made.
        let print = Fingerprint::new().feed_u64(1);
        assert!(freeze(print).is_stale(print, 44_100));
    }

    #[test]
    fn a_frozen_track_releases_its_sandboxes_and_a_thawed_one_does_not() {
        // ⛔ The whole point of the feature.
        let print = Fingerprint::new().feed_u64(7);
        let state = FreezeState::Frozen(Box::new(freeze(print)));
        assert!(state.releases_sandboxes(print, 48_000));
        assert!(!FreezeState::Thawed.releases_sandboxes(print, 48_000));
    }

    #[test]
    fn a_stale_freeze_holds_on_to_its_sandboxes() {
        // ⚠ The track is about to be played live again, and unloading the
        // plugins it is about to need is a stall at exactly the wrong moment.
        let state = FreezeState::Frozen(Box::new(freeze(Fingerprint::new().feed_u64(1))));
        let now = Fingerprint::new().feed_u64(2);
        assert!(!state.releases_sandboxes(now, 48_000));
        assert!(
            state.playable(now, 48_000).is_none(),
            "and it is not played"
        );
    }

    #[test]
    fn a_fresh_freeze_is_what_gets_played() {
        let print = Fingerprint::new().feed_u64(9);
        let state = FreezeState::Frozen(Box::new(freeze(print)));
        let playing = state.playable(print, 48_000).expect("fresh");
        assert_eq!(playing.path, "freeze/track-1.wav");
        assert_eq!(playing.to_tick, 3_840);
    }

    /// A plan that emits a constant on two channels.
    fn constant_plan(value: f32, block: usize) -> RenderPlan {
        let mut builder = GraphBuilder::new();
        let silence = builder.add(NodeKind::Silence, &[]);
        // ⚠ A gain of `value` over silence is silence; the constant comes from
        // a capture the offline render never feeds, so this plan is
        // deliberately silent. What is being tested is the LENGTH and the
        // INTERLEAVE, which is what a bounce gets wrong.
        let gain = builder.add(
            NodeKind::Gain {
                gain: value,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: None,
            },
            &[silence],
        );
        builder.add(NodeKind::Emit { channel: 0 }, &[gain]);
        builder.add(NodeKind::Emit { channel: 1 }, &[gain]);
        match builder.build(block) {
            Ok(plan) => plan,
            Err(error) => panic!("{error:?}"),
        }
    }

    #[test]
    fn an_offline_render_is_exactly_as_long_as_it_was_asked_for() {
        let mut plan = constant_plan(1.0, 128);
        let meters = Meters::new(4);
        // ⚠ 1 000 frames over a 128-frame block: a length that is not a whole
        // number of blocks is the case a bounce gets wrong, and it is nearly
        // every length.
        let rendered = render_offline(&mut plan, 1_000, 2, &meters).expect("renders");
        assert_eq!(
            rendered.len(),
            1_000 * 2,
            "interleaved stereo, exact length"
        );
    }

    /// ⚠ **Appended, never cleared** — a bounce renders a block at a time into
    /// one buffer, and a render that overwrote what came before would keep only
    /// the last block.
    #[test]
    fn rendering_into_a_buffer_appends_to_what_is_already_there() {
        let mut plan = constant_plan(1.0, 128);
        let meters = Meters::new(4);
        let mut out = vec![0.5_f32; 6];
        render_offline_into(&mut plan, 300, 2, &meters, &mut out).expect("renders");
        render_offline_into(&mut plan, 5, 2, &meters, &mut out).expect("renders");
        assert_eq!(out.len(), 6 + (300 + 5) * 2);
        assert_eq!(out[..6], [0.5; 6], "what was there before survived");
        assert_eq!(
            render_offline_into(&mut plan, 5, 0, &meters, &mut out),
            Err(FreezeError::NoOutput)
        );
        assert_eq!(out.len(), 6 + (300 + 5) * 2, "a refusal writes nothing");
    }

    /// ⛔ **CRD20: the render gives the caller its mode back.**
    ///
    /// ⚠ What flushing does to arithmetic is `denormal`'s own gate; what this
    /// pins is the contract a caller relies on — its own thread's arithmetic
    /// is not changed by asking for a freeze, in either direction.
    #[test]
    fn an_offline_render_leaves_the_callers_mode_as_it_found_it() {
        if !crate::denormal::SUPPORTED {
            return;
        }
        let mut plan = constant_plan(1.0, 128);
        let meters = Meters::new(4);
        assert!(!crate::denormal::flushing());
        let _ = render_offline(&mut plan, 1_000, 2, &meters).expect("renders");
        assert!(
            !crate::denormal::flushing(),
            "a freeze left the caller's thread flushing"
        );
        // ⚠ And a caller that was already flushing stays flushing.
        let outer = crate::denormal::Guard::new();
        let _ = render_offline(&mut plan, 1_000, 2, &meters).expect("renders");
        assert!(
            crate::denormal::flushing(),
            "a freeze cleared the caller's mode"
        );
        drop(outer);
    }

    #[test]
    fn an_offline_render_of_nothing_is_empty_rather_than_an_error() {
        let mut plan = constant_plan(1.0, 128);
        let meters = Meters::new(4);
        assert!(render_offline(&mut plan, 0, 2, &meters)
            .expect("renders")
            .is_empty());
    }

    #[test]
    fn a_plan_with_no_channels_is_refused_by_name() {
        let mut plan = constant_plan(1.0, 128);
        let meters = Meters::new(4);
        assert_eq!(
            render_offline(&mut plan, 100, 0, &meters),
            Err(FreezeError::NoOutput)
        );
    }

    #[test]
    fn a_length_past_the_limit_is_refused_before_it_is_allocated_for() {
        // ⛔ A project file's length is untrusted.
        let mut plan = constant_plan(1.0, 128);
        let meters = Meters::new(4);
        let error =
            render_offline(&mut plan, MAX_OFFLINE_FRAMES + 1, 2, &meters).expect_err("refused");
        assert!(matches!(error, FreezeError::TooLong { .. }), "{error}");
    }
}
