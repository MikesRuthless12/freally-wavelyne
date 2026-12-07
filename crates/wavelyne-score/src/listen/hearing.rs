//! What a lesson hears, placed (Wavelyne's TASK-405; Handscore's FR-158 and Live Listening
//! decision 9): the input a live-listening tap delivered — the samples of each stretch, and
//! where the song was over it — fed to a [`Listener`], and each detection placed on the song's
//! ticks, less the input's latency, the metronome's own clicks coming back told apart from the
//! learner.
//!
//! - **Ported from Handscore's `plugin/src/listen.rs`** (its `Listening::block`, `Anchors`,
//!   `Recent` and `Clicks`), which ran on the plugin's audio thread. In Wavelyne the analysis
//!   runs on a worker that drains the engine's tap (`wavelyne_audio::listentap`); this is that
//!   worker's whole judgement, pure — no clock, no thread, no I/O — so the synthesized fixtures
//!   can be fed through it exactly as the engine's input is.
//! - **One sample clock**: the tap numbers its samples from the input's open, one a frame, the
//!   input's and the output's alike (each block's input is drained in step with its output). A
//!   detection's sample is that number, less the latency.
//! - ⛔ **Allocates only in [`Hearing::new`]**, and ⛔ **keeps nothing**: the last 400 ms of input
//!   (no longer than the listener's own window) to tell a click from the learner, and numbers.

use super::frames;
use super::latency::{click_reach, only_the_click, BEAT_HZ, DOWNBEAT_HZ};
use super::tuner::Tuning;
use super::{Detected, ListenKind, Listener};
use crate::follow::heard::{is_onset, Detection};

/// The song's places kept: one each time the song's mapping breaks (a play, a stop, a seek, a
/// loop's wrap, a tempo), never one a stretch.
const ANCHORS: usize = 32;
/// The input's places kept: one a stretch.
const INPUTS: usize = 64;
/// A calibration's finds kept (each at least 30 ms apart: more than ever fit in its run).
pub const FOUND: usize = 64;
/// A play-along onset may come this early (ms) before the first click: nothing earlier is kept.
pub const EARLY_MS: f32 = 150.0;
/// The metronome's clicks kept: a click a beat, more than sound in the second before a
/// detection is told.
const SOUNDED: usize = 16;
/// A click comes back this close (ms) to where the calibrated latency puts it …
const CLICK_NEAR_MS: f32 = 15.0;
/// … or, with no latency measured, up to this long (ms) after it sounded.
const CLICK_LOOP_MS: f32 = 500.0;
/// The input kept to tell a click from the learner (ms).
const RECENT_MS: f32 = 400.0;
/// Detections held while the input runs past a click they may be.
const HELD: usize = 32;
/// A detection at most this long (ms) before the take begins to play is on its first tick
/// (Handscore FR-166's onset tolerance).
const TAKE_EARLY_MS: f32 = 20.0;

/// Where the song was over a stretch of the input, from its first sample on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stretch {
    /// The tap's sample number of its first sample.
    pub at: u64,
    /// The song's tick there (fractional).
    pub tick: f64,
    /// How far the song moves a sample, in ticks (`0` while it stands).
    pub per_sample: f64,
    /// Whether the song plays through it (`false` stopped or counting in).
    pub playing: bool,
}

/// One thing heard, placed: the sample it began on (less the input's latency) and the song's
/// tick there — `None` while the clock stood, counted in, or before the take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub detected: Detected,
    pub tick: Option<u32>,
    pub sample: u64,
}

impl Placed {
    /// As the lessons read it ([`crate::follow::heard::keys`]).
    pub fn detection(&self) -> Detection {
        Detection {
            detected: self.detected,
            tick: self.tick,
        }
    }
}

/// Where the song was from a sample on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Anchor {
    sample: u64,
    tick: f64,
    per_sample: f64,
    playing: bool,
}

impl Anchor {
    #[allow(clippy::cast_precision_loss)]
    fn tick_at(&self, sample: f64) -> f64 {
        self.tick + (sample - self.sample as f64) * self.per_sample
    }

    /// Whether `next` is where this one already says the song is.
    #[allow(clippy::cast_precision_loss)]
    fn holds(&self, next: &Self) -> bool {
        match (self.playing, next.playing) {
            (false, false) => true,
            (true, true) => {
                (self.per_sample - next.per_sample).abs() <= 1e-12
                    && (self.tick_at(next.sample as f64) - next.tick).abs() < 0.5
            }
            _ => false,
        }
    }
}

/// The song's place at each sample — kept only where its mapping breaks, so a detection told a
/// few hundred milliseconds after it was played still finds its tick.
#[derive(Clone, Debug)]
struct Anchors {
    ring: [Anchor; ANCHORS],
    len: usize,
    next: usize,
}

impl Default for Anchors {
    fn default() -> Self {
        Self {
            ring: [Anchor::default(); ANCHORS],
            len: 0,
            next: 0,
        }
    }
}

impl Anchors {
    fn newest(&self, back: usize) -> &Anchor {
        &self.ring[(self.next + ANCHORS - 1 - back) % ANCHORS]
    }

    /// A stretch's place: kept when it breaks from the last.
    fn follow(&mut self, stretch: Stretch) {
        let next = Anchor {
            sample: stretch.at,
            tick: stretch.tick,
            per_sample: stretch.per_sample,
            playing: stretch.playing,
        };
        if self.len > 0 && self.newest(0).holds(&next) {
            return;
        }
        self.ring[self.next] = next;
        self.next = (self.next + 1) % ANCHORS;
        self.len = (self.len + 1).min(ANCHORS);
    }

    /// The song's tick at sample `sample`: `None` while the clock stood or counted in there, or
    /// before the first place kept.
    fn tick_of(&self, sample: u64) -> Option<u32> {
        let anchor = (0..self.len)
            .map(|back| self.newest(back))
            .find(|a| a.sample <= sample)?;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        anchor
            .playing
            .then(|| anchor.tick_at(sample as f64).max(0.0) as u32)
    }

    /// The song's tick for something heard on sample `heard` (before the first, when negative):
    /// [`Self::tick_of`] — or, where that is none and the clock begins to play at most `early`
    /// samples later (out of a count-in or a stop), the tick it begins on.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn tick_heard(&self, heard: f64, early: f64) -> Option<u32> {
        if let Some(tick) = (heard >= 0.0)
            .then(|| self.tick_of(heard.round() as u64))
            .flatten()
        {
            return Some(tick);
        }
        let next = (0..self.len)
            .rev()
            .map(|back| self.newest(back))
            .find(|a| a.sample as f64 > heard)?;
        (next.playing && next.sample as f64 - heard <= early).then(|| next.tick.max(0.0) as u32)
    }
}

/// An input sample's tap sample: from listener sample `input`, the input's samples land from
/// tap sample `output`.
#[derive(Clone, Copy, Debug, Default)]
struct InputAnchor {
    input: u64,
    output: u64,
}

/// Where the listener's samples land among the tap's, one place a stretch (a listener reset
/// numbers its samples from 0 again; a ring that dropped samples skips the tap's).
#[derive(Clone, Debug)]
struct Inputs {
    ring: [InputAnchor; INPUTS],
    len: usize,
    next: usize,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            ring: [InputAnchor::default(); INPUTS],
            len: 0,
            next: 0,
        }
    }
}

impl Inputs {
    fn clear(&mut self) {
        self.len = 0;
        self.next = 0;
    }

    fn push(&mut self, input: u64, output: u64) {
        self.ring[self.next] = InputAnchor { input, output };
        self.next = (self.next + 1) % INPUTS;
        self.len = (self.len + 1).min(INPUTS);
    }

    /// The tap sample listener sample `at` landed on: from the latest place at or before it, or
    /// back from the oldest kept.
    #[allow(clippy::cast_precision_loss)]
    fn output_of(&self, at: u64) -> f64 {
        let mut oldest = None;
        for back in 0..self.len {
            let anchor = &self.ring[(self.next + INPUTS - 1 - back) % INPUTS];
            if anchor.input <= at {
                return (anchor.output + (at - anchor.input)) as f64;
            }
            oldest = Some(anchor);
        }
        oldest.map_or(at as f64, |a| a.output as f64 - (a.input - at) as f64)
    }
}

/// The input just heard, as the listener took it, to tell a metronome click come back from the
/// learner: a ring of the last [`RECENT_MS`], and the stretch [`only_the_click`] reads.
struct Recent {
    ring: Vec<f32>,
    write: usize,
    end: u64,
    span: Vec<f32>,
    reach: (usize, usize),
    rate: f32,
}

impl Recent {
    fn new(rate: f32) -> Self {
        let reach = click_reach(rate);
        let span = reach.0 + reach.1;
        Self {
            ring: vec![0.0; frames::samples(RECENT_MS, rate) + span],
            write: 0,
            end: 0,
            span: vec![0.0; span],
            reach,
            rate,
        }
    }

    /// `block` heard, its first sample the listener's `at`.
    fn keep(&mut self, at: u64, block: &[f32]) {
        for &x in block {
            self.ring[self.write] = if x.is_finite() { x } else { 0.0 };
            self.write += 1;
            if self.write == self.ring.len() {
                self.write = 0;
            }
        }
        self.end = at + block.len() as u64;
    }

    /// Whether the input around the onset on the listener's sample `at` is a metronome click —
    /// the beat's, the downbeat's, as `clicks` says it may be — and nothing more: `None` until
    /// the input has run far enough past it; `false` when what it needs is gone.
    fn only_the_click(&mut self, at: u64, clicks: [bool; 2]) -> Option<bool> {
        let (before, after) = self.reach;
        if at + after as u64 > self.end {
            return None;
        }
        let len = self.ring.len();
        let Some(from) = at
            .checked_sub(before as u64)
            .filter(|from| from + len as u64 >= self.end)
        else {
            return Some(false);
        };
        #[allow(clippy::cast_possible_truncation)]
        let start = (self.write + len - (self.end - from) as usize) % len;
        let n = self.span.len();
        let wrap = (len - start).min(n);
        self.span[..wrap].copy_from_slice(&self.ring[start..start + wrap]);
        self.span[wrap..].copy_from_slice(&self.ring[..n - wrap]);
        Some(
            [BEAT_HZ, DOWNBEAT_HZ]
                .into_iter()
                .zip(clicks)
                .any(|(hz, may)| may && only_the_click(&self.span, hz, self.rate)),
        )
    }
}

/// A detection held while the input runs past the click it may be: what goes on, the listener's
/// sample its onset is on, and which clicks it may be (the beat's, the downbeat's).
#[derive(Clone, Copy, Debug)]
struct Held {
    at: Placed,
    input: u64,
    clicks: [bool; 2],
}

/// The metronome's clicks told apart from the learner: each click struck, and the detections
/// held back, in the order heard.
#[derive(Debug)]
struct Clicks {
    sounded: [Option<(u64, bool)>; SOUNDED],
    next: usize,
    held: [Option<Held>; HELD],
    head: usize,
    len: usize,
}

impl Default for Clicks {
    fn default() -> Self {
        Self {
            sounded: [None; SOUNDED],
            next: 0,
            held: [None; HELD],
            head: 0,
            len: 0,
        }
    }
}

impl Clicks {
    fn sound(&mut self, at: u64, accented: bool) {
        self.sounded[self.next] = Some((at, accented));
        self.next = (self.next + 1) % SOUNDED;
    }

    /// Which clicks `detected`, placed on sample `heard` (less the latency), may be as it comes
    /// back: an onset near where the latency puts one, or — `calibrated` false — up to
    /// [`CLICK_LOOP_MS`] after it.
    #[allow(clippy::cast_precision_loss)]
    fn may_be(&self, detected: Detected, heard: f64, calibrated: bool, rate: f32) -> [bool; 2] {
        let mut clicks = [false; 2];
        if !is_onset(detected) {
            return clicks;
        }
        let near = frames::samples(CLICK_NEAR_MS, rate) as f64;
        let back = if calibrated {
            near
        } else {
            frames::samples(CLICK_LOOP_MS, rate) as f64
        };
        for &(at, accented) in self.sounded.iter().flatten() {
            if (-near..=back).contains(&(heard - at as f64)) {
                clicks[usize::from(accented)] = true;
            }
        }
        clicks
    }

    /// `held` heard: on at once when it may be no click and nothing is held before it, else
    /// held in turn (when full, the oldest goes on unjudged).
    fn hold(&mut self, held: Held, out: &mut impl FnMut(Placed)) {
        if self.len == 0 && held.clicks == [false; 2] {
            out(held.at);
            return;
        }
        if self.len == HELD {
            if let Some(oldest) = self.pop() {
                out(oldest.at);
            }
        }
        self.held[(self.head + self.len) % HELD] = Some(held);
        self.len += 1;
    }

    /// Each detection held, in order, whose input has now run far enough past it: dropped when
    /// it was only a click come back, else on.
    fn release(&mut self, recent: &mut Recent, out: &mut impl FnMut(Placed)) {
        while let Some(held) = self.held[self.head] {
            if held.clicks != [false; 2] {
                match recent.only_the_click(held.input, held.clicks) {
                    None => return,
                    Some(true) => {
                        self.pop();
                        continue;
                    }
                    Some(false) => {}
                }
            }
            self.pop();
            out(held.at);
        }
    }

    fn pop(&mut self) -> Option<Held> {
        if self.len == 0 {
            return None;
        }
        let held = self.held[self.head].take();
        self.head = (self.head + 1) % HELD;
        self.len -= 1;
        held
    }

    /// The listener was reset: what it heard is numbered afresh, so those held go on unjudged.
    fn unjudge(&mut self) {
        for held in self.held.iter_mut().flatten() {
            held.clicks = [false; 2];
        }
    }
}

/// A calibration's finds (FR-162): from a sample on, each click — or, playing along, each
/// onset — heard, by the tap sample it landed on (not less the latency).
struct Finds {
    from: Option<u64>,
    found: Vec<u64>,
}

impl Finds {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn heard(&mut self, detected: Detected, output: f64) {
        let Some(from) = self.from else {
            return;
        };
        if self.found.len() >= FOUND
            || !matches!(detected, Detected::Click { .. } | Detected::Onset { .. })
            || output < from as f64
        {
            return;
        }
        self.found.push(output.max(0.0).round() as u64);
    }
}

/// ⛔ **A lesson's hearing** — the listener, and everything that places what it hears.
pub struct Hearing {
    listener: Listener,
    anchors: Anchors,
    inputs: Inputs,
    recent: Recent,
    clicks: Clicks,
    finds: Finds,
    /// The input's latency (samples), taken off every detection.
    latency: u32,
    /// The input's peak and clip since they were last taken, and its run of exact zeros.
    peak: f32,
    clip: bool,
    zeros: u64,
}

impl Hearing {
    /// Hearing at `rate` for `kind`. Allocates every buffer it will ever need.
    pub fn new(rate: f32, kind: ListenKind) -> Self {
        let listener = Listener::new(rate, kind);
        let rate = listener.rate();
        Self {
            recent: Recent::new(rate),
            listener,
            anchors: Anchors::default(),
            inputs: Inputs::default(),
            clicks: Clicks::default(),
            finds: Finds {
                from: None,
                found: Vec::with_capacity(FOUND),
            },
            latency: 0,
            peak: 0.0,
            clip: false,
            zeros: 0,
        }
    }

    /// Its rate (Hz).
    pub fn rate(&self) -> f32 {
        self.listener.rate()
    }

    /// What it listens for.
    pub fn kind(&self) -> ListenKind {
        self.listener.kind()
    }

    /// Listens for `kind` from now on — a live setting: the listener starts afresh, what is held
    /// goes on unjudged. Allocates nothing.
    pub fn set_kind(&mut self, kind: ListenKind) {
        if kind == self.listener.kind() {
            return;
        }
        self.listener.set_kind(kind);
        self.inputs.clear();
        self.clicks.unjudge();
    }

    /// A4 (Hz) the notes and the tuner are named against.
    pub fn set_a4(&mut self, a4: f32) {
        self.listener.set_a4(a4);
    }

    /// The input's latency (samples) every detection is placed less, from now on.
    pub fn set_latency(&mut self, samples: u32) {
        self.latency = samples;
    }

    /// A metronome click struck on tap sample `at` (`accent`: the downbeat's).
    pub fn beat(&mut self, at: u64, accent: bool) {
        self.clicks.sound(at, accent);
    }

    /// A calibration listens from tap sample `from` on: each click (or onset) heard from there
    /// is kept, those of a run before let go.
    pub fn listen_for_clicks(&mut self, from: u64) {
        self.finds.from = Some(from);
        self.finds.found.clear();
    }

    /// No calibration listens.
    pub fn stop_listening_for_clicks(&mut self) {
        self.finds.from = None;
        self.finds.found.clear();
    }

    /// The calibration's finds so far: tap samples, in order.
    pub fn found(&self) -> &[u64] {
        &self.finds.found
    }

    /// The tuner's reading ([`ListenKind::Tuner`]; `None` while nothing has a pitch).
    pub fn tuning(&self) -> Option<Tuning> {
        (self.listener.kind() == ListenKind::Tuner)
            .then(|| self.listener.tuning())
            .flatten()
    }

    /// The input's largest magnitude since the last call; it starts again from silence.
    pub fn take_peak(&mut self) -> f32 {
        std::mem::take(&mut self.peak)
    }

    /// Whether anything clipped since the last call.
    pub fn take_clip(&mut self) -> bool {
        std::mem::take(&mut self.clip)
    }

    /// How long the input has been exact zeros at its end (samples): a muted microphone, a
    /// privacy setting, a lane the device does not have.
    pub fn silent(&self) -> u64 {
        self.zeros
    }

    /// ⛔ **A stretch of the input heard**: metered, analysed, and each detection placed and
    /// handed to `out` — held first while it may be a metronome click come back. Allocates
    /// nothing.
    pub fn hear(&mut self, stretch: Stretch, samples: &[f32], out: &mut impl FnMut(Placed)) {
        self.meter(samples);
        let Self {
            listener,
            anchors,
            inputs,
            recent,
            clicks,
            finds,
            latency,
            ..
        } = self;
        anchors.follow(stretch);
        inputs.push(listener.seen(), stretch.at);
        recent.keep(listener.seen(), samples);
        let rate = listener.rate();
        let latency = f64::from(*latency);
        #[allow(clippy::cast_precision_loss)]
        let early = frames::samples(TAKE_EARLY_MS, rate) as f64;
        let anchors = &*anchors;
        let inputs = &*inputs;
        listener.feed(samples, &mut |d| {
            let output = inputs.output_of(d.at());
            finds.heard(d, output);
            let heard = output - latency;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let held = Held {
                at: Placed {
                    detected: d,
                    tick: anchors.tick_heard(heard, early),
                    sample: heard.max(0.0).round() as u64,
                },
                input: d.at(),
                clicks: clicks.may_be(d, heard, latency > 0.0, rate),
            };
            clicks.hold(held, out);
        });
        clicks.release(recent, out);
    }

    /// The input's peak, clip and run of exact zeros.
    fn meter(&mut self, block: &[f32]) {
        let peak = block
            .iter()
            .filter(|s| s.is_finite())
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        self.peak = self.peak.max(peak);
        self.clip |= peak >= 1.0;
        // ⚠ Exact zeros, not quiet: a privacy switch delivers nothing at all, where the
        // quietest microphone still hisses.
        let trailing = block.iter().rev().take_while(|&&s| s == 0.0).count() as u64;
        self.zeros = if trailing == block.len() as u64 {
            self.zeros + trailing
        } else {
            trailing
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stretch(at: u64, tick: f64, playing: bool) -> Stretch {
        Stretch {
            at,
            tick,
            per_sample: if playing { 0.02 } else { 0.0 },
            playing,
        }
    }

    #[test]
    fn anchors_keep_only_where_the_mapping_breaks() {
        let mut anchors = Anchors::default();
        assert_eq!(anchors.tick_of(0), None, "nothing kept: before the take");
        anchors.follow(stretch(0, 0.0, false));
        anchors.follow(stretch(1_100, 0.0, true));
        // The next stretches, where the clock already says it is: nothing new kept.
        anchors.follow(stretch(2_000, 18.0, true));
        anchors.follow(stretch(3_000, 38.0, true));
        assert_eq!(anchors.len, 2);
        assert_eq!(anchors.tick_of(500), None, "the clock stood there");
        assert_eq!(anchors.tick_of(1_100), Some(0));
        assert_eq!(anchors.tick_of(2_600), Some(30));
        // A seek (or a loop's wrap) breaks it: a new place from there.
        anchors.follow(stretch(4_000, 960.0, true));
        assert_eq!(anchors.len, 3);
        assert_eq!(anchors.tick_of(4_050), Some(961));
        assert_eq!(
            anchors.tick_of(3_500),
            Some(48),
            "the place before still holds before it"
        );
        anchors.follow(stretch(9_000, 1_060.0, false));
        assert_eq!(anchors.tick_of(9_500), None, "stopped: none from there on");
        // Out of a stop, a sound a little early lands on the take's first tick.
        anchors.follow(stretch(10_000, 1_060.0, true));
        assert_eq!(anchors.tick_heard(9_990.0, 20.0), Some(1_060));
        assert_eq!(anchors.tick_heard(9_900.0, 20.0), None);
    }

    #[test]
    fn listener_samples_land_on_their_tap_samples() {
        let mut inputs = Inputs::default();
        inputs.push(0, 1_000);
        inputs.push(256, 1_300);
        assert!((inputs.output_of(10) - 1_010.0).abs() < 1e-9);
        assert!((inputs.output_of(300) - 1_344.0).abs() < 1e-9);
    }

    #[test]
    fn the_meter_reads_the_peak_the_clip_and_the_run_of_zeros() {
        let mut hearing = Hearing::new(48_000.0, ListenKind::Notes);
        hearing.meter(&[0.1, -0.5, 0.0, 0.0]);
        assert_eq!(hearing.take_peak(), 0.5);
        assert_eq!(hearing.take_peak(), 0.0, "taken: from silence again");
        assert!(!hearing.take_clip());
        hearing.meter(&[0.0; 4_800]);
        assert_eq!(hearing.silent(), 4_802, "two zeros and 4,800 more");
        hearing.meter(&[1.2, 0.0]);
        assert!(hearing.take_clip());
        assert!(!hearing.take_clip());
        assert_eq!(hearing.take_peak(), 1.2);
        assert_eq!(hearing.silent(), 1);
        hearing.meter(&[f32::NAN]);
        assert_eq!(hearing.take_peak(), 0.0, "a NaN is no reading");
    }
}
