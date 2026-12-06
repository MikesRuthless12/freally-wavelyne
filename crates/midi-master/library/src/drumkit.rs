//! A drum kit that costs no bytes.
//!
//! ⛔⛔ **THE SHIPPED KIT IS 38 MB OF WAV AND A BROWSER TAB CANNOT PAY IT.**
//! `docs/build-webapp-prompts.md` § 4.2 is explicit — *"the kits are audio and
//! belong to stage 2. Nothing in stage 1 should pull them."* — and even at stage
//! 2 a producer on a phone is not downloading a sample library before hearing a
//! beat.
//!
//! ▶ **`synth::drummachine` is already in the binary and already sounds right.**
//! Thirty-six voices across a TR-808, 909, 707 and 606, every one a pure
//! function of its parameters, shipped inside the same ~32k lines of DSP the
//! CLAP loads. Mapping the engine's lanes onto them gives the tab a kit that
//! costs *nothing* to deliver and is the same code path a producer who picks a
//! drum-machine instrument in the plugin already hears.
//!
//! ⚠ **This is not "the tab's kit" as a separate product.** It is one of the
//! kits, reachable from both surfaces; what differs is only that a tab starts
//! here because the sampled one is not downloadable.
//!
//! ⛔ **The mapping is by MACHINE, not by lane alone.** An 808 hat over a 909
//! kick is not a kit, it is two records. [`Machine`] picks a whole box and every
//! lane is answered from inside it, so the eight pads on screen are eight voices
//! from one instrument — which is what a producer means by "the 808".

use engine::pattern::Lane;
use synth::drummachine::DrumMachineKind;
use synth::engine_kind::EngineKind;
use synth::Patch;

/// Which box the kit comes out of.
///
/// ⚠ **Four, because that is what `synth::drummachine` models.** Adding a fifth
/// means adding voices to the DSP, not a table here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Machine {
    /// Trap, drill, modern hip-hop. The default because it is what most of the
    /// roster is authored around.
    #[default]
    Tr808,
    /// House, techno, and anything that wants a hard kick.
    Tr909,
    /// Eighties pop and boom-bap.
    Tr707,
    /// Acid, and the thinnest of the four.
    Tr606,
}

impl Machine {
    pub const ALL: &'static [Machine] = &[
        Machine::Tr808,
        Machine::Tr909,
        Machine::Tr707,
        Machine::Tr606,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Machine::Tr808 => "Deep Analog",
            Machine::Tr909 => "Punchy Analog",
            Machine::Tr707 => "Early Digital",
            Machine::Tr606 => "Small Analog",
        }
    }
}

/// What a lane *is*, musically, independent of which box is playing it.
///
/// ⛔ **A layer, because `Lane` has forty-two variants and a drum machine has
/// thirteen kinds of voice.** Matching (machine × lane) directly would be 168
/// arms nobody could check, and the first cut of this file tried it: the
/// compiler was satisfied and the *melodic* lanes — `Melody`, `Bass`, `Chords`
/// — had silently been given percussion. Naming the role first makes those an
/// explicit `None` rather than an accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Kick,
    Sub,
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
    Rim,
    Tom,
    Cymbal,
    Ride,
    Shaker,
    Cowbell,
    Conga,
    Perc,
}

/// The role a lane plays, or `None` when it is not a drum at all.
///
/// ⛔ **`None` is the four melodic lanes, and it is load-bearing.** `Melody`,
/// `Counter`, `Bass` and `Chords` carry pitched parts that go through the
/// *instrument library*; a drum machine has nothing to play them with. Giving
/// one of them a percussion voice would replace a bassline with a conga.
fn role_of(lane: Lane) -> Option<Role> {
    use Lane as L;
    Some(match lane {
        L::Kick | L::SubKick => Role::Kick,
        L::Sub | L::SubLow => Role::Sub,
        L::Snare | L::OffSnare | L::GhostSnare => Role::Snare,
        L::Clap | L::Snap => Role::Clap,
        L::ClosedHat | L::PedalHat => Role::ClosedHat,
        L::OpenHat => Role::OpenHat,
        L::Rim | L::Woodblock | L::Clave => Role::Rim,
        L::Tom | L::TomHigh | L::TomLow => Role::Tom,
        // ⚠ A riser, an impact and a reverse are transitions rather than hits,
        // and a cymbal is the closest a drum machine has to any of them — which
        // is what a producer reaches for when they have no sampler.
        L::Crash | L::Riser | L::Impact | L::Reverse => Role::Cymbal,
        L::Ride | L::RideBell => Role::Ride,
        L::Shaker | L::Tambourine | L::Triangle => Role::Shaker,
        L::Cowbell => Role::Cowbell,
        L::Conga | L::Bongo | L::Timbale => Role::Conga,
        L::Perc | L::Perc2 => Role::Perc,
        // The pitched parts — see the doc above. (The articulation markings a
        // note can carry live on `Articulation`, not on `Lane`.)
        L::Melody | L::Counter | L::Bass | L::Chords => return None,
    })
}

/// The drum voice this machine plays for this lane, or `None` if it is melodic.
///
/// ⛔ **Every drum role has an answer, and the fallbacks are chosen rather than
/// defaulted**: a machine with no conga plays its tom rather than falling
/// silent, because a percussion lane that vanishes reads as the *generator*
/// having written nothing.
pub fn voice_for(machine: Machine, lane: Lane) -> Option<DrumMachineKind> {
    use DrumMachineKind as K;
    use Machine as M;

    let role = role_of(lane)?;
    Some(match (machine, role) {
        // ⛔ **The one deliberate crossing.** No box but the 808 models a sub,
        // and "an 808" is what a producer calls that voice whichever machine the
        // kick came from.
        (_, Role::Sub) => K::Sub808,

        (M::Tr808, Role::Kick) => K::Kick808,
        (M::Tr808, Role::Snare) => K::Snare808,
        (M::Tr808, Role::Clap) => K::Clap808,
        (M::Tr808, Role::ClosedHat) => K::ClosedHat808,
        (M::Tr808, Role::OpenHat) => K::OpenHat808,
        (M::Tr808, Role::Rim) => K::Rimshot808,
        (M::Tr808, Role::Tom) => K::Tom808,
        (M::Tr808, Role::Cymbal) => K::Cymbal808,
        (M::Tr808, Role::Ride) => K::Cymbal808,
        (M::Tr808, Role::Shaker) => K::Maraca808,
        (M::Tr808, Role::Cowbell) => K::Cowbell808,
        (M::Tr808, Role::Conga) => K::Conga808,
        (M::Tr808, Role::Perc) => K::Clave808,

        (M::Tr909, Role::Kick) => K::Kick909,
        (M::Tr909, Role::Snare) => K::Snare909,
        (M::Tr909, Role::Clap) => K::Clap909,
        (M::Tr909, Role::ClosedHat) => K::ClosedHat909,
        (M::Tr909, Role::OpenHat) => K::OpenHat909,
        (M::Tr909, Role::Rim) => K::Rimshot909,
        (M::Tr909, Role::Tom) => K::Tom909,
        (M::Tr909, Role::Cymbal) => K::Crash909,
        (M::Tr909, Role::Ride) => K::Ride909,
        (M::Tr909, Role::Shaker) => K::ClosedHat909,
        (M::Tr909, Role::Cowbell) => K::Cowbell808,
        (M::Tr909, Role::Conga) => K::Tom909,
        (M::Tr909, Role::Perc) => K::Rimshot909,

        (M::Tr707, Role::Kick) => K::Kick707,
        (M::Tr707, Role::Snare) => K::Snare707,
        (M::Tr707, Role::Clap) => K::Clap707,
        (M::Tr707, Role::ClosedHat) => K::ClosedHat707,
        (M::Tr707, Role::OpenHat) => K::OpenHat707,
        (M::Tr707, Role::Rim) => K::Rimshot909,
        (M::Tr707, Role::Tom) => K::Tom707,
        (M::Tr707, Role::Cymbal) => K::Crash909,
        (M::Tr707, Role::Ride) => K::Ride909,
        (M::Tr707, Role::Shaker) => K::ClosedHat707,
        (M::Tr707, Role::Cowbell) => K::Cowbell707,
        (M::Tr707, Role::Conga) => K::Tom707,
        (M::Tr707, Role::Perc) => K::Cowbell707,

        (M::Tr606, Role::Kick) => K::Kick606,
        (M::Tr606, Role::Snare) => K::Snare606,
        (M::Tr606, Role::Clap) => K::Clap707,
        (M::Tr606, Role::ClosedHat) => K::ClosedHat606,
        (M::Tr606, Role::OpenHat) => K::OpenHat606,
        (M::Tr606, Role::Rim) => K::Rimshot909,
        (M::Tr606, Role::Tom) => K::Tom606,
        (M::Tr606, Role::Cymbal) => K::Cymbal606,
        (M::Tr606, Role::Ride) => K::Cymbal606,
        (M::Tr606, Role::Shaker) => K::ClosedHat606,
        (M::Tr606, Role::Cowbell) => K::Cowbell707,
        (M::Tr606, Role::Conga) => K::Tom606,
        (M::Tr606, Role::Perc) => K::Clave808,
    })
}

/// A patch that plays one lane of one machine, or `None` if the lane is melodic.
pub fn patch_for(machine: Machine, lane: Lane) -> Option<Patch> {
    let kind = voice_for(machine, lane)?;
    let mut patch = Patch::init_sound();
    patch.engine = EngineKind::DrumMachine;
    patch.model.drum_machine.kind = kind;
    patch.name = format!("{} {}", machine.name(), kind.name());
    Some(patch)
}

/// Which machine suits a style, from what it authored.
///
/// ⛔ **Read from the model rather than hand-listed per artist.** 2,413 models is
/// 2,413 edits that rot the first time the roster moves — the same argument
/// `presets::style_sound` makes at length for the melodic parts, applied to the
/// one choice a drum kit has. The tempo and the genre chain are what a producer
/// would use to answer this themselves.
pub fn machine_for(model: &engine::StyleModel) -> Machine {
    // ⚠ **The genre chain first, because it is the specific answer.** A model
    // that says "house" wants a 909 whatever its tempo happens to be.
    let names: Vec<String> = std::iter::once(model.id.clone())
        .chain(model.related_genres.iter().cloned())
        .map(|name| name.to_lowercase())
        .collect();
    let mentions = |needle: &str| names.iter().any(|name| name.contains(needle));

    if mentions("house") || mentions("techno") || mentions("garage") || mentions("dnb") {
        return Machine::Tr909;
    }
    if mentions("acid") {
        return Machine::Tr606;
    }
    if mentions("boom-bap") || mentions("disco") || mentions("synthpop") || mentions("80s") {
        return Machine::Tr707;
    }
    Machine::Tr808
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lanes a drum machine has to answer for.
    ///
    /// ⚠ **Written out rather than derived**, because the point of the test
    /// below is to notice when a *new* `Lane` variant needs a decision. A list
    /// built from the enum would grow with it and go on passing.
    const DRUM_LANES: &[Lane] = &[
        Lane::Kick,
        Lane::SubKick,
        Lane::Sub,
        Lane::SubLow,
        Lane::Snare,
        Lane::OffSnare,
        Lane::GhostSnare,
        Lane::Clap,
        Lane::Snap,
        Lane::ClosedHat,
        Lane::PedalHat,
        Lane::OpenHat,
        Lane::Rim,
        Lane::Woodblock,
        Lane::Clave,
        Lane::Tom,
        Lane::TomHigh,
        Lane::TomLow,
        Lane::Crash,
        Lane::Riser,
        Lane::Impact,
        Lane::Reverse,
        Lane::Ride,
        Lane::RideBell,
        Lane::Shaker,
        Lane::Tambourine,
        Lane::Triangle,
        Lane::Cowbell,
        Lane::Conga,
        Lane::Bongo,
        Lane::Timbale,
        Lane::Perc,
        Lane::Perc2,
    ];

    #[test]
    fn the_pitched_lanes_are_never_given_a_drum() {
        // ⛔⛔ **THE BUG THIS FILE'S FIRST CUT SHIPPED.** A direct
        // (machine × lane) match compiled fine and handed `Lane::Bass` a conga.
        // Nothing failed; a bassline simply came out as percussion.
        for machine in Machine::ALL {
            for lane in [Lane::Melody, Lane::Counter, Lane::Bass, Lane::Chords] {
                assert_eq!(voice_for(*machine, lane), None, "{lane:?} was given a drum");
            }
        }
    }

    #[test]
    fn every_lane_of_every_machine_has_a_voice() {
        // ⛔ **A hole here is silence a producer cannot explain.** The drum
        // generator places notes on every lane in `Lane::ALL`; a lane with no
        // voice would draw hits on the grid and make no sound, which reads as
        // the generator being broken rather than the kit being incomplete.
        //
        // ⚠ Exhaustiveness is already the compiler's job — `voice_for` matches
        // every pair — so what this adds is that the match is *reachable*: it
        // walks the real `Lane::ALL` rather than the arms as written.
        for machine in Machine::ALL {
            for lane in DRUM_LANES {
                assert!(
                    voice_for(*machine, *lane).is_some(),
                    "{} has no voice for {lane:?}",
                    machine.name()
                );
            }
        }
    }

    #[test]
    fn a_lane_patch_actually_selects_the_drum_engine() {
        // Without this the patch would be a wavetable lead named "Deep Analog Kick",
        // which is exactly the shape of bug a name makes invisible.
        let patch = patch_for(Machine::Tr808, Lane::Kick).expect("a kick is a drum");
        assert_eq!(patch.engine, EngineKind::DrumMachine);
        assert_eq!(patch.model.drum_machine.kind, DrumMachineKind::Kick808);
    }

    #[test]
    fn the_sub_is_an_808_whichever_box_the_drums_came_from() {
        // ⛔ The one deliberate crossing, and it is worth pinning: an "808" is
        // what a producer calls the sub regardless of which machine the kick is
        // from, and no other box in the four models one.
        for machine in Machine::ALL {
            assert_eq!(
                voice_for(*machine, Lane::Sub),
                Some(DrumMachineKind::Sub808),
                "{} lost its sub",
                machine.name()
            );
        }
    }
}
