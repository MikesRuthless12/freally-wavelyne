//! ⛔⛔ **Multisample mode** (TASK-664): an instrument from Freally MIDI Master's library,
//! rendered into zones — a root every few semitones, velocity layers, takes for round robins —
//! and played through the [`super::player`] like a sample, each note from its nearest zone.
//!
//! ## Where the zones come from
//!
//! ▶ MIDI Master's library is instruments rendered by its synth engines, not recordings, so a
//! multisample of one is **rendered**: each zone the instrument's own preset playing that note,
//! held for the layout's hold and let ring a second, through the library's one note renderer
//! ([`crate::secretarium::render_phrase_take`] — the same bytes MIDI Master's audition would
//! make). A take past the first is the same preset with its voices seeded again, so a round
//! robin alternates between performances of one instrument, never between instruments.
//!
//! ⛔ **Off the audio thread, and once.** A render is seconds of the synth; [`prepared`] keeps
//! each multisample for as long as anything holds it (weakly, like the grain levels), so a rack
//! rebuilt fifty times renders it once — and the app can warm it on a worker before it hands
//! the device the patch that names it.
//!
//! ## How a note is played
//!
//! The zone whose root is nearest the note **plus *Timbre Shift*** (so a shift plays a
//! neighbouring zone transposed to the note: a darker or brighter take of it), in the velocity
//! layer the note's velocity falls in, the take *Round Robin* says (each zone group's own
//! cursor, or a draw from the voice's seed). Then the region, the loop, the speed and the warps
//! are the Sample mode's, over that zone.

use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use wavelyne_wavetable::noise::Random;
use wavelyne_wavetable::osc::{OscFrame, OscKind, Start};
use wavelyne_wavetable::params::sample as fields;
use wavelyne_wavetable::state::sample::Layout;

use super::player::{Player, Sound};
use crate::devices::grain_layers::grain::LayerData;
use crate::devices::robin::SharedRobin;
use crate::sample::SampleData;

/// ⛔ **A multisample**: zones by root, velocity layer and take.
pub struct Multisample {
    /// Each zone group's root, as a MIDI note, rising.
    roots: Vec<f64>,
    /// Velocity layers.
    layers: usize,
    /// Takes of each zone.
    takes: usize,
    /// `roots × layers × takes` zones, root first, then layer, then take — each with its mip
    /// levels, as an oscillator's own sample has.
    zones: Vec<Arc<LayerData>>,
}

impl std::fmt::Debug for Multisample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Multisample")
            .field("roots", &self.roots)
            .field("layers", &self.layers)
            .field("takes", &self.takes)
            .field("zones", &self.zones.len())
            .finish()
    }
}

impl Multisample {
    /// ⛔ A multisample from its zones, or `None` when the counts do not agree (or there are
    /// none).
    #[must_use]
    pub fn new(
        roots: Vec<f64>,
        layers: usize,
        takes: usize,
        zones: Vec<Arc<LayerData>>,
    ) -> Option<Self> {
        let sound = !roots.is_empty()
            && layers > 0
            && takes > 0
            && zones.len() == roots.len() * layers * takes
            && roots.windows(2).all(|pair| pair[0] < pair[1]);
        sound.then_some(Self {
            roots,
            layers,
            takes,
            zones,
        })
    }

    /// How many zones.
    #[must_use]
    pub fn zones(&self) -> usize {
        self.zones.len()
    }

    /// A zone's sample.
    #[must_use]
    pub fn zone(&self, index: usize) -> Option<&Arc<LayerData>> {
        self.zones.get(index)
    }

    /// How many zone groups (a root and a layer each) — what the round robin's cursors count.
    #[must_use]
    pub fn groups(&self) -> usize {
        self.roots.len() * self.layers
    }

    /// ⛔ **The group a note and a velocity land in**: the root nearest `note`, the layer
    /// `velocity` (0–1) falls in. ⚠ No allocation: a note start on the audio thread asks it.
    #[must_use]
    pub fn group_for(&self, note: f64, velocity: f64) -> (usize, f64) {
        let mut nearest = 0;
        for (index, root) in self.roots.iter().enumerate() {
            if (root - note).abs() < (self.roots[nearest] - note).abs() {
                nearest = index;
            }
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let layer = ((velocity.clamp(0.0, 1.0) * self.layers as f64) as usize).min(self.layers - 1);
        (nearest * self.layers + layer, self.roots[nearest])
    }

    /// The zone of `group`'s take `take`.
    #[must_use]
    pub fn zone_of(&self, group: usize, take: usize) -> usize {
        group * self.takes + take.min(self.takes - 1)
    }

    /// Takes of each zone.
    #[must_use]
    pub const fn takes(&self) -> usize {
        self.takes
    }
}

/// How long each library note rings after its release, in seconds.
const TAIL_SECS: f32 = 1.0;

/// ⛔ **The rate a library multisample is rendered at** — one rate, whatever the session's, so
/// one render serves every project; the read head plays it at the session's rate and the note's
/// pitch through one interpolation (`crate::sample`'s rule).
pub const LIBRARY_RATE: f64 = 48_000.0;

/// ⛔ **One library instrument rendered into a multisample**, by `layout`, at
/// [`LIBRARY_RATE`]. `None` for an id that is no factory instrument, or one that renders
/// silence. ⚠ Off the audio thread: seconds of the synth. Use [`prepared`], which renders each
/// once.
#[must_use]
pub fn render(type_id: &str, layout: &Layout) -> Option<Multisample> {
    let rate = LIBRARY_RATE;
    if !layout.is_sound() {
        return None;
    }
    let layers = usize::from(layout.layers);
    let takes = usize::from(layout.takes);
    let mut roots = Vec::new();
    let mut zones = Vec::new();
    for root in layout.roots() {
        for layer in 0..layers {
            // ⚠ Each layer at the top of its own velocity band.
            let velocity = u8::try_from((layer + 1) * 127 / layers)
                .unwrap_or(127)
                .max(1);
            for take in 0..takes {
                let notes = [crate::secretarium::NoteEvent {
                    at: 0.0,
                    hold: f64::from(layout.hold),
                    pitch: root,
                    velocity,
                }];
                let samples = crate::secretarium::render_phrase_take(
                    type_id,
                    &notes,
                    TAIL_SECS,
                    rate,
                    take as u64,
                )?;
                zones.push(Arc::new(LayerData::build(Arc::new(trimmed(
                    &samples, rate,
                )))));
            }
        }
        roots.push(f64::from(root));
    }
    let multisample = Multisample::new(roots, layers, takes, zones)?;
    let audible = multisample
        .zones
        .iter()
        .any(|zone| zone.source().peak() > 1e-4);
    audible.then_some(multisample)
}

/// ⛔ An interleaved render, its silent end cut off (−90 dB and below) — memory a zone would
/// only spend on nothing.
fn trimmed(interleaved: &[f32], rate: f64) -> SampleData {
    let frames = interleaved.len() / 2;
    let last = (0..frames)
        .rev()
        .find(|frame| {
            interleaved[2 * frame].abs() > 3e-5 || interleaved[2 * frame + 1].abs() > 3e-5
        })
        .map_or(0, |frame| frame + 1);
    // ⚠ A few milliseconds past the last audible frame, so the release reaches nothing gently.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let keep = (last + (rate * 0.005) as usize).min(frames);
    SampleData::from_interleaved(&interleaved[..keep * 2], 2, rate)
}

/// One kept render's key.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    /// The instrument's type id.
    id: String,
    /// Its layout.
    layout: Layout,
}

/// ⛔⛔ **A library multisample, rendered once for as long as anything holds it.** The device
/// asks it in `load_state`; the app may ask it first, on a worker, so the device finds it made.
#[must_use]
pub fn prepared(type_id: &str, layout: &Layout) -> Option<Arc<Multisample>> {
    /// Every multisample anything still holds.
    type Kept = Mutex<Vec<(Key, Weak<Multisample>)>>;
    static KEPT: OnceLock<Kept> = OnceLock::new();
    let kept = KEPT.get_or_init(|| Mutex::new(Vec::new()));
    let key = Key {
        id: type_id.to_owned(),
        layout: *layout,
    };
    {
        let mut held = kept.lock().unwrap_or_else(PoisonError::into_inner);
        held.retain(|(_, multisample)| multisample.strong_count() > 0);
        if let Some(found) = held
            .iter()
            .find(|(known, _)| *known == key)
            .and_then(|(_, multisample)| multisample.upgrade())
        {
            return Some(found);
        }
    }
    // ⚠ Rendered outside the lock: a second device asking for another instrument must not wait.
    let made = Arc::new(render(type_id, layout)?);
    kept.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push((key, Arc::downgrade(&made)));
    Some(made)
}

/// One voice's zone.
#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// ⛔ Started and not yet given its zone (its first render chooses).
    pending: bool,
    /// Its zone.
    zone: usize,
    /// Its zone's root.
    root: f64,
    /// Its note.
    note: u8,
    /// Its velocity.
    velocity: f64,
    /// Its seed.
    seed: u64,
    /// ⛔ Its step of the kind's one round-robin cycle, taken when it started.
    turn: u64,
}

/// ⛔ The Multisample kind, for every voice of one oscillator.
#[derive(Default)]
pub struct MultisampleKind {
    /// What it plays, if anything.
    multisample: Option<Arc<Multisample>>,
    /// The read heads.
    player: Player,
    /// Each voice's zone.
    voices: Vec<Voice>,
    /// ⛔⛔ **The oscillator's one round-robin cycle** (`crate::devices::robin`), read by every
    /// zone group — never a cursor kept per group (Fable Sounds US 8,404,958 B2, to 2028-01-17;
    /// `docs/legal/decisions-2026-12-07.md` § 1).
    robin: SharedRobin,
}

impl MultisampleKind {
    /// ⛔ **What it plays from now on.** Off the audio thread: every voice stops, the round robins
    /// start again, and the multisample it replaces is handed back to be dropped there.
    pub fn set_multisample(
        &mut self,
        multisample: Option<Arc<Multisample>>,
    ) -> Option<Arc<Multisample>> {
        self.player.reset();
        for voice in &mut self.voices {
            *voice = Voice::default();
        }
        self.robin.reset();
        std::mem::replace(&mut self.multisample, multisample)
    }

    /// What it plays.
    #[must_use]
    pub fn multisample(&self) -> Option<&Arc<Multisample>> {
        self.multisample.as_ref()
    }

    /// ⛔ A voice's zone, chosen at its first render.
    fn choose(&mut self, voice: usize, frame: &OscFrame<'_>) {
        let Some(multisample) = self.multisample.as_deref() else {
            return;
        };
        let Some(state) = self.voices.get_mut(voice) else {
            return;
        };
        state.pending = false;
        let shift = frame.control_now(fields::TIMBRE_SHIFT, 0.0);
        let (group, root) = multisample.group_for(f64::from(state.note) + shift, state.velocity);
        let takes = multisample.takes();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mode = frame.control_now(fields::ROUND_ROBIN, 0.0).round().max(0.0) as usize;
        let take = match mode {
            0 => {
                #[allow(clippy::cast_possible_truncation)]
                let take = (state.turn % takes as u64) as usize;
                take
            }
            1 => {
                let mut draw = Random::new(state.seed ^ 0x0D15_EA5E_B0BA_CAFE);
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss
                )]
                let take = ((draw.unit() * takes as f64) as usize).min(takes - 1);
                take
            }
            _ => 0,
        };
        state.zone = multisample.zone_of(group, take);
        state.root = root;
    }
}

impl OscKind for MultisampleKind {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.player.prepare(voices);
        self.voices = vec![Voice::default(); voices];
    }

    fn reset(&mut self) {
        self.player.reset();
        for voice in &mut self.voices {
            *voice = Voice::default();
        }
        self.robin.reset();
    }

    fn start(&mut self, voice: usize, start: &Start) {
        let fresh = start.restart || !self.player.sounding(voice);
        self.player.start(voice, start);
        if let Some(state) = self.voices.get_mut(voice) {
            if fresh {
                *state = Voice {
                    pending: true,
                    zone: 0,
                    root: 60.0,
                    note: start.note,
                    velocity: start.velocity,
                    seed: start.seed,
                    // ⛔ Notes started before the next render share one instant's step.
                    turn: self.robin.turn(start.note),
                };
            }
        }
    }

    fn render(&mut self, voice: usize, frame: &OscFrame<'_>, left: &mut [f64], right: &mut [f64]) {
        // ⛔ Sound moving on: the next start is another instant for the round robin.
        if !left.is_empty() {
            self.robin.close();
        }
        if self.voices.get(voice).is_some_and(|state| state.pending) {
            self.choose(voice, frame);
        }
        let (Some(multisample), Some(state)) =
            (self.multisample.as_deref(), self.voices.get(voice))
        else {
            return;
        };
        let Some(zone) = multisample.zone(state.zone) else {
            return;
        };
        let sound = Sound {
            levels: zone,
            root: state.root,
            slices: &[],
        };
        self.player.render(voice, frame, &sound, left, right);
    }

    fn is_silent(&self) -> bool {
        self.multisample.is_none()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frames: usize) -> Arc<LayerData> {
        Arc::new(LayerData::build(Arc::new(SampleData::from_lanes(
            vec![0.25; frames],
            vec![0.25; frames],
            48_000.0,
        ))))
    }

    #[test]
    fn a_note_lands_in_the_nearest_root_and_its_velocitys_layer() {
        let zones = (0..3 * 2 * 2).map(|_| tone(16)).collect();
        let multisample = Multisample::new(vec![48.0, 60.0, 72.0], 2, 2, zones).expect("sound");
        assert_eq!(multisample.group_for(59.0, 0.2), (2, 60.0));
        assert_eq!(multisample.group_for(59.0, 0.9), (3, 60.0));
        assert_eq!(multisample.group_for(10.0, 1.0), (1, 48.0));
        assert_eq!(multisample.group_for(127.0, 0.0), (4, 72.0));
        assert_eq!(multisample.zone_of(3, 1), 7);
        // ⚠ Counts that do not agree, or roots not rising, are no multisample.
        assert!(Multisample::new(vec![60.0], 2, 2, vec![tone(4)]).is_none());
        assert!(Multisample::new(vec![60.0, 48.0], 1, 1, vec![tone(4), tone(4)]).is_none());
    }
}
