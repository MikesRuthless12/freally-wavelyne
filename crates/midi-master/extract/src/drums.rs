//! Which drum each hit is (TASK-058F, TASK-058H).
//!
//! ⛔⛔ **THE ARCHITECTURE IS MIKE'S OWN**, 2026-08-10:
//!
//! > *"can't there be like something that has a condition that when it's met like
//! > triplets being heard for hihats, snares on the 4 beat, or multiple snare
//! > rolls, and percussions sounds going up and down, etc. that it splits it into
//! > the proper channels and routes the proper default instruments to them based
//! > on what conditions have been met?"*
//!
//! Two passes, and the split between them is the whole design:
//!
//! - **Pass 1 proposes from the spectrum.** Kick under 120 Hz; snare and clap
//!   broadband; hats up top, closed or open by how long they ring; anything with
//!   a body and no crack is percussion.
//! - **Pass 2 disambiguates with music**, because pass 1 physically cannot. A
//!   snare and a clap are near-identical spectrally, and a hat roll is just more
//!   hat hits — those are not facts about the sound, they are facts about *where
//!   in the bar it happened*.
//!
//! ⛔⛔ **PASS 2 MAY ONLY REASSIGN WHAT PASS 1 DETECTED.** It never invents a hit
//! no onset supports. That is the line between a detector and a generator, and
//! crossing it would make an import into a generation wearing an import's name.
//!
//! ⚠ **What this cannot do**, stated here rather than discovered: a quiet hit
//! masked under a loud one on the same frame is gone — recovering it is source
//! separation. Heavily bus-compressed loops smear their transients and lose
//! onsets before this ever sees them. And if the classifier cannot separate a rim
//! from a snap it picks one; TASK-058H's rule is that it must not invent a lane
//! to fill the grid.

use engine::midi::gm_drum_note;
use engine::pattern::{Lane, Note};

use super::grid::{division_ticks, Grid, QUARTER};
use super::onsets::Onset;

/// How much of a hit's energy UNDER 400 Hz must be in the kick band.
///
/// ⛔⛔ **A share of the whole hit was the wrong question, and it cost the drum
/// profiles.** The rule used to be `low / everything >= 0.5`, which is true of
/// an isolated kick and false of the same kick with a hat over it: measured
/// medians say a kick is `low .626 / body .212 / presence .065 / air .013` and a
/// closed hat is `.011 / .050 / .426 / .509` (E-GMD, below), so a hat only 6 dB
/// down drags the share under the bar. The kick then read `Broadband`, and
/// [`snare_lane`] filed it as a snare variant. That is why
/// `research/style/drum-profiles.json` had `Kick` in **34–49%** of percussive
/// loops when nearly every drum loop has one, and `OffSnare` at 44–79%.
///
/// ▶ **Asked below 400 Hz instead, the question survives company**, because a
/// hat puts almost nothing there: `low / (low + body)` measures **0.739** for a
/// kick and at most **0.408** for anything else in the kit (a tom's median; a
/// low floor tom reaches 0.67, the honest limit) — the widest gap the four
/// bands offer.
///
/// ⛔⛔ **MEASURED ON E-GMD** (2026-12-05; the legal register's *tuning
/// constants* flag). Every drum figure in this file was first measured, in
/// September 2026, on one-shots from purchased sample packs, which the owner's
/// rules forbid in any statistic. They were measured again on **E-GMD** (Google
/// Magenta's Expanded Groove MIDI Dataset, CC BY 4.0, credited): human
/// performances on ten acoustic kits and the `808 Simple` and `909 Simple`
/// kits, each hit cut by its MIDI where nothing else sounds half a second
/// before it or 0.35 s after (`tests/reference_drums.rs`; 341 closed hats, 72
/// snares, 16 toms, 9 kicks from 562 performances). Every threshold here
/// still sits between the medians it separates, so each kept its value; the
/// figures in the comments are E-GMD's.
const KICK_LOW_OF_BOTTOM: f32 = 0.55;

/// ...and how much of the whole hit has to be down there at all.
///
/// ⚠ **Because the ratio above divides two small numbers.** A hat with a little
/// room rumble and no body can reach 0.55 on noise alone; a kick cannot be
/// quiet in its own band. Measured (E-GMD), a kick is 0.626 of the hit (0.60 at
/// its tenth percentile) and a closed hat 0.011; only a tom, at 0.31, has
/// anything like it, and a tom fails the ratio above.
const KICK_LOW_FLOOR: f32 = 0.2;

/// ...and how much must be above 2 kHz for it to be a hat or a cymbal.
///
/// ⚠ **0.55 rather than something higher**, because real hats are recorded with
/// a room in them and a room has a low end. What matters is that the majority is
/// up top, which a snare's never is.
const HAT_HIGH_SHARE: f32 = 0.55;

/// How much body a broadband hit needs before it is a snare rather than a hat.
///
/// ⛔ **This is what separates a clap from an open hat**, which otherwise look
/// alike: both are wide, both ring. A clap has 150–400 Hz in it because it is
/// hands hitting; a hat has almost none.
const SNARE_BODY_SHARE: f32 = 0.18;

/// ...and how much crack, because a tom has body and no crack at all.
const SNARE_HIGH_SHARE: f32 = 0.15;

/// The longest a broadband hit may ring and still be a snare, in seconds.
///
/// ⛔ **"A tom has body and no crack at all" is not true of real toms**, and the
/// four bands say so: measured on E-GMD's isolated hits, a snare is
/// `low .128 / body .621 / presence .185 / air .073` and a tom is
/// `.312 / .483 / .160 / .025`. They are nearly the same hit spectrally, so
/// [`SNARE_HIGH_SHARE`] alone filed **85% of toms as `Broadband`** — and from
/// there every one landed in a snare lane.
///
/// ▶ **What does separate them is that a tom rings**: median decay 0.226 s
/// against a snare's 0.050 (E-GMD; a snare's three-quarter mark is 0.075 and a
/// tom's quarter mark 0.110, so 0.12 sits between them). It is a soft boundary and it is the only one the
/// bands offer, so a gated snare reads as a tom and a damped tom as a snare.
/// That is the honest limit; inventing a lane to cover it is what TASK-058H
/// forbids.
const SNARE_MAX_DECAY: f32 = 0.12;

/// The loudest a hit may be WRITTEN at and still be a ghost.
///
/// ⛔ [`Lane::GhostSnare`] is documented as *"the quiet answering snare on the
/// e/a slots, at 20–40%"* — **a statement about velocity as much as position**
/// — and the classifier read only the position. Every broadband hit on an odd
/// sixteenth became one, which is how a specialist lane reached 41–73% of
/// loops.
///
/// ⚠ **In velocity, not in amplitude, and the difference is the whole rule.**
/// The first cut of this gate asked for a level under 0.45 of the loudest hit,
/// which sounds quiet and is not: [`velocity`] spreads 30 dB over the range, so
/// −6.9 dB writes as **104 of 127**. The lane still came back at 30–58%. Asked
/// of the velocity the note actually carries, the top of the documented 20–40%
/// band is 51 — about 7% of the loudest hit's amplitude, which is a ghost.
const GHOST_VELOCITY: u8 = 51;

/// How long a hat may ring and still be a closed one, in seconds.
///
/// ⚠ Measured against the envelope's own floor: the 2–8 kHz band is smoothed at
/// 200 Hz, so the shortest decay it can report is about 5 ms. A closed hat lands
/// at 35–50 ms (E-GMD's quartiles; the 909's at 25) and an open one does not
/// reach −12 dB for 150 ms or more.
const CLOSED_HAT_DECAY: f32 = 0.09;

/// How many hits at an off-duple spacing make a roll.
///
/// ⚠ Three. Two hats a triplet apart is an accident of where the grid fell;
/// three in a row is a player.
const ROLL_RUN: usize = 3;

/// How many pitched hits in a row make a fill.
const FILL_RUN: usize = 3;

/// The dynamic range velocity is spread over, in decibels.
///
/// ⚠ **30 dB, referenced to the loudest hit in the file rather than to full
/// scale.** A loop mastered four decibels quieter must produce the same
/// velocities, or the same beat imported twice would play differently depending
/// on how the producer's sample pack was rendered.
const VELOCITY_RANGE_DB: f32 = 30.0;

/// The quietest a detected hit is written at.
///
/// ⚠ Not 1. A hit the detector found is a hit that was audible, and a velocity of
/// 1 through a sampler is silence — which would be the readout-that-lies failure
/// on the pad grid: a dot showing where nothing sounds.
const MIN_VELOCITY: u8 = 28;

/// What pass 1 thinks a hit is, before the bar gets a say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proposal {
    Kick,
    /// A snare or a clap. **Pass 1 cannot tell these apart and does not try** —
    /// see the module note.
    Broadband,
    ClosedHat,
    OpenHat,
    /// Body, no crack: a tom, a conga, a woodblock.
    Pitched,
    /// Detected, and none of the above described it.
    Other,
}

/// How few hits a file may have and still be a drum loop.
///
/// ⚠ Four. Two bars of a kick on one and three is four hits, which is the
/// sparsest thing anyone would call a beat.
const MIN_HITS: usize = 4;

/// ...and what share of them must read as a kit.
const KIT_SHARE: f32 = 0.5;

/// The longest a kit's hits may typically ring, in seconds.
///
/// ⛔⛔ **The spectral test alone was not enough and four real stems proved it.**
/// Almost anything with an attack has some 150–400 Hz body and some 2–8 kHz
/// crack, so `Broadband` fires on a piano, a brass stab and a syllable — the
/// Anthem Keys stem came back as **662 drum notes** and the *Vocal* stem as 621.
///
/// ▶ **What actually separates a kit from an instrument is that a kit stops.**
/// Measured as the median time to fall 12 dB: E-GMD's performances read
/// **0.125 s** on the acoustic kits, 0.145 on the 808 and 0.085 on the 909
/// (medians over 380, 84 and 80 performances); the Keys, Pad, Brass and Vocal
/// stems are all **0.500** — which is the cap, meaning none of them had decayed
/// at all. A quarter of a second sits between them with room on both sides.
///
/// ⚠ It is a *median*, so a loop full of open hats and a crash still reads as
/// drums as long as most of it is short.
const KIT_MAX_MEDIAN_DECAY: f32 = 0.25;

/// How much of a kick's hit may sit above 2 kHz before a hat was struck with
/// it.
///
/// ⛔ **One hit, two drums** (Freally Flipcopy's round trip, TASK-107): a kick
/// and a hat struck together are one onset, and the kick took it — so every
/// hat the loop played on a kick was lost. A kick puts a twelfth of itself up
/// there (`.079`, E-GMD's isolated kicks) and a drum machine's kick, its click
/// included, a fifth (`.19`, rendered); struck with a closed hat it is `.19` at
/// E-GMD's median and `.36` at its ninetieth percentile. ⚠ So this catches the
/// hats struck as loud as the kick, and a player's softer hat on the kick stays
/// under it: the threshold cannot go lower without filing a drum machine's own
/// kick as two drums.
const KICK_WITH_HAT: f32 = 0.3;

/// How much more of a backbeat "hat" must sit below 400 Hz than the loop's own
/// hats off the backbeat, for a snare to have been struck with it.
///
/// ⛔ **A bright snare under a hat reads as a hat** (TASK-107): a drum
/// machine's snare struck with the loop's hat on two and four is 73% above
/// 2 kHz, and every one was filed as a hat — the snare lane came back empty.
/// Measured against the same kit's own hats, which is the only fair
/// reference: off the backbeat they carry `.11–.13` of themselves below
/// 400 Hz, and with the snare under them `.23–.28`.
const SNARE_UNDER_HAT: f32 = 0.08;

/// How long a kick may ring under the next hit, in seconds.
///
/// ⛔ **A kick still ringing is not struck again** (TASK-107): a drum
/// machine's long kick is still sounding a sixteenth later, so the hat struck
/// there has the kick's low end under it and read as another kick — a trap
/// loop came back with fourteen kicks too many. By then the tail is about half
/// the kick's level below 120 Hz; a kick struck again is its own level.
const KICK_RING: f32 = 0.3;

/// ...and the share of the ringing kick's low level a hit must reach to be a
/// kick of its own: a tail measures `0.43–0.6` of it, a kick struck again on
/// the next sixteenth `0.91–1.18`.
const KICK_TAIL: f32 = 0.7;

/// How much louder than the loop's own hats a backbeat "hat" must be, above
/// 2 kHz, for a snare to have been struck with it.
///
/// ⛔ **A snare can be all crack** (TASK-107): a drum machine's snare struck
/// with the hat on two and four carries no more body than the hat
/// ([`SNARE_UNDER_HAT`] cannot see it), but it doubles the level up top —
/// `0.13–0.14` against the hats' `0.06–0.09` — on every backbeat.
const SNARE_LOUDER: f32 = 1.6;

/// The closest one foot strikes two kicks, in seconds.
///
/// ⛔ Under a hat the detector fires on the hat's crack and again on the
/// kick's body 30 ms later (TASK-107): two ticks apart at 120, so the loop's
/// kicks were written twice. Even a double pedal is 60 ms or more apart.
const KICK_ONCE: f32 = 0.04;

/// Is this a drum loop at all?
///
/// ⛔⛔ **Every note start is an onset, so without this a pad is a drum
/// pattern.** A held string chord produces a perfectly good onset for each note
/// it enters on, none of which is percussion — and pass 1 has an `Other` arm, so
/// they would all arrive on `Perc` and the producer would be looking at a grid of
/// hits for a file with no drums in it. That is the silent mis-file the whole
/// feature is written to avoid, and it is the audio twin of `looks_like_a_kit`
/// on the MIDI side.
///
/// ▶ **Asked of the proposals rather than of the audio**, so there is one
/// spectral rule and not two: a file is a drum loop when half of what is in it
/// looks like a drum.
pub fn percussive(onsets: &[Onset]) -> bool {
    if onsets.len() < MIN_HITS {
        return false;
    }
    // ⛔ **The decay test first, because it is the one that works on real
    // material** — see [`KIT_MAX_MEDIAN_DECAY`].
    let mut decays: Vec<f32> = onsets.iter().map(|onset| onset.decay).collect();
    decays.sort_by(f32::total_cmp);
    if decays[decays.len() / 2] > KIT_MAX_MEDIAN_DECAY {
        return false;
    }

    // ⛔⛔ **`Pitched` COUNTS, BECAUSE A TOM IS A KIT PIECE.** This list decides
    // whether a file is drums AT ALL, and it used to be reached before
    // `SNARE_MAX_DECAY` existed. That gate now sends any broadband hit ringing
    // past 0.12 s to `Pitched` — which is exactly what a tom is — and this share
    // is computed from `propose` directly, so `backbeat`'s later
    // `Pitched → Broadband` promotion cannot rescue it.
    //
    // ⚠ **Measured consequence:** a two-bar tom fill of twelve toms and four
    // kicks proposed 4/16 = 0.25 against a `KIT_SHARE` of 0.5, so a file that is
    // unambiguously drums imported as **nothing at all**. It imported fine
    // before the decay gate landed.
    //
    // ▶ The decay gate still does its real job one layer up — keeping a tom out
    // of the *snare lane* — which is what it was written for. What it must not do
    // is argue that a tom is not percussion.
    let kit = onsets
        .iter()
        .filter(|onset| {
            matches!(
                propose(onset),
                Proposal::Kick
                    | Proposal::Broadband
                    | Proposal::ClosedHat
                    | Proposal::OpenHat
                    | Proposal::Pitched
            )
        })
        .count();
    kit as f32 / onsets.len() as f32 >= KIT_SHARE
}

/// Every hit, on the lane it belongs to.
///
/// ⚠ Returns lanes rather than notes so the caller can ask *"which lanes did this
/// file actually use"* — which is what TASK-058H's muting is.
pub fn classify(onsets: &[Onset], grid: &Grid) -> Vec<(Lane, Note)> {
    let mut proposals: Vec<Proposal> = onsets.iter().map(propose).collect();

    // ⚠ **Derived once.** `snare_lane` used to call `backbeat_steps` itself,
    // which allocates — so a file with five hundred snare hits allocated a
    // two-element `Vec` five hundred times for a list that depends only on the
    // meter.
    kick_tails(onsets, &mut proposals);
    let steps = backbeat_steps(grid);
    let has_backbeat = backbeat(onsets, grid, &steps, &mut proposals);
    let hats = struck_with_hats(onsets, grid, &steps, has_backbeat, &mut proposals);
    let rolling = rolls(onsets, grid, &proposals);
    let fills = fill_order(onsets, &proposals);

    let division = division_ticks(grid.time_sig_num, grid.time_sig_den);

    // ⛔⛔ **THE INSTRUMENT IS KNOWN BEFORE THE VELOCITY IS, AND THAT IS WHAT
    // LETS THE GHOST RULE BE RIGHT.** The first cut referenced velocity to the
    // loudest hit in the *file* and then re-referenced it per instrument in a
    // second pass — which left `snare_lane` deciding Snare against GhostSnare on
    // the file-wide number. In a kick-dominant mix a real backbeat snare reads
    // below [`GHOST_VELOCITY`] against the kick, so it was filed as a ghost and
    // pass 2 then normalised it *loud*: a "ghost" at velocity 110, which is a
    // contradiction the lane name cannot survive.
    //
    // ▶ **Nothing about the family needs the velocity.** `proposals`, `rolling`
    // and `fills` are all settled above, and every branch of the match below
    // reaches a family from those alone — Broadband is the snare whichever snare
    // lane it lands on, and a roll only chooses between two hats that share one.
    // So the reference is built first and there is one pass, not two.
    let families: Vec<Lane> = (0..onsets.len())
        .map(|at| proposed_family(proposals[at], fills[at]))
        .collect();
    // ⚠ A `Vec` rather than a map: there are at most a dozen families in a kit,
    // and a linear scan over twelve is cheaper than a tree descent per onset.
    let mut references: Vec<(Lane, f32)> = Vec::new();
    for (at, onset) in onsets.iter().enumerate() {
        let family = families[at];
        match references.iter_mut().find(|(held, _)| *held == family) {
            Some((_, loudest)) => *loudest = loudest.max(onset.level()),
            None => references.push((family, onset.level().max(f32::MIN_POSITIVE))),
        }
    }

    let mut out: Vec<(Lane, Note)> = Vec::with_capacity(onsets.len());
    // the last kick written: where it is in `out`, and when it was struck
    let mut last_kick: Option<(usize, f32)> = None;
    for (at, onset) in onsets.iter().enumerate() {
        // ⚠ **Referenced to this instrument's own loudest hit**, so the number
        // the ghost rule reads is the number the note carries — and both are
        // about the drum that was struck rather than about the kick. Read once
        // and used twice: the ghost rule asks how loud the note will be WRITTEN.
        let reference = references
            .iter()
            .find(|(held, _)| *held == families[at])
            .map_or(f32::MIN_POSITIVE, |(_, loudest)| *loudest);
        let vel = velocity(onset.level(), reference);
        let lane = match proposals[at] {
            Proposal::Kick => Lane::Kick,
            Proposal::Broadband => snare_lane(grid.sixteenth_of(onset.at), &steps, vel),
            // ⛔ **A roll is one lane**, whatever each hit's own decay said.
            // Mike: *"triplets being heard for hihats … it splits it into the
            // proper channels"* — a roll that alternates closed and open
            // because two of its hits rang 10 ms longer is not what anybody
            // played.
            Proposal::OpenHat if rolling[at] => Lane::ClosedHat,
            Proposal::ClosedHat => Lane::ClosedHat,
            Proposal::OpenHat => Lane::OpenHat,
            Proposal::Pitched => fills[at].unwrap_or(Lane::Perc),
            Proposal::Other => Lane::Perc,
        };
        // ⛔ a kick is struck once ([`KICK_ONCE`]): its second reading is the
        // same kick, written at the louder of the two
        if lane == Lane::Kick {
            if let Some((written, when)) = last_kick {
                if onset.at - when < KICK_ONCE {
                    out[written].1.vel = out[written].1.vel.max(vel);
                    continue;
                }
            }
            last_kick = Some((out.len(), onset.at));
        }
        let note = Note {
            start_tick: grid.tick_of(onset.at),
            // ⚠ From the hit's own decay, so an open hat draws longer than
            // a closed one — bounded below by a division (a zero-length
            // note is invisible in the roll) and above by a quarter (a
            // ride's tail is not a held note).
            len_ticks: ((onset.decay * grid.bpm.max(1.0) / 60.0 * QUARTER as f32) as u32)
                .clamp(division, QUARTER),
            pitch: gm_drum_note(lane),
            vel,
            model_vel: None,
            slide_to_pitch: None,
            slide_ms: None,
            slide_overlap_ticks: None,
            timing_locked: false,
            articulation: None,
            reversed: false,
            chance: None,
            vel_range: None,
        };
        // ⛔ and the hat struck with it ([`struck_with_hats`])
        let hat = hats[at].map(|hat| {
            (
                hat,
                Note {
                    pitch: gm_drum_note(hat),
                    len_ticks: division,
                    ..note.clone()
                },
            )
        });
        out.push((lane, note));
        out.extend(hat);
    }
    out
}

/// Which instrument a hit belongs to, decided from pass 1 alone.
///
/// ⛔ **No velocity, which is the whole point.** [`family`] answers the same
/// question from a finished [`Lane`]; this answers it from a [`Proposal`], which
/// is what makes the reference available *before* `snare_lane` needs it. The two
/// must agree — `a_proposed_family_matches_the_lane_it_becomes` holds them to it.
fn proposed_family(proposal: Proposal, fill: Option<Lane>) -> Lane {
    match proposal {
        Proposal::Kick => Lane::Kick,
        // ⚠ Snare, OffSnare and GhostSnare are one drum played three ways, so
        // every Broadband hit shares a reference whichever of them it becomes.
        Proposal::Broadband => Lane::Snare,
        // ⚠ A roll only ever chooses between closed and open, and those are one
        // instrument — so `rolling` cannot change the answer here.
        Proposal::ClosedHat | Proposal::OpenHat => Lane::ClosedHat,
        Proposal::Pitched => family(fill.unwrap_or(Lane::Perc)),
        Proposal::Other => Lane::Perc,
    }
}

/// Pass 1's verdict, by name.
///
/// ⚠ **So the probe can measure pass 1 on its own.** `classify` folds
/// `Broadband` into a snare lane and both `Pitched` and `Other` into `Perc`, so
/// reading lanes cannot say which spectral rule fired — and the rules are what
/// the labelled one-shots test.
///
/// ⚠ **Public, and hidden from the docs**: MIDI Master's drum bench reads it
/// from its own crate (`plugin/src/synth/bench.rs`), which a `#[cfg(test)]`
/// item cannot reach once `freally-extract` is a crate of its own.
#[doc(hidden)]
pub fn proposal_name(onset: &Onset) -> &'static str {
    match propose(onset) {
        Proposal::Kick => "Kick",
        Proposal::Broadband => "Broadband",
        Proposal::ClosedHat => "ClosedHat",
        Proposal::OpenHat => "OpenHat",
        Proposal::Pitched => "Pitched",
        Proposal::Other => "Other",
    }
}

/// Pass 1: what the spectrum alone says.
fn propose(onset: &Onset) -> Proposal {
    let bottom = onset.low + onset.body;
    if bottom > f32::EPSILON
        && onset.low / bottom >= KICK_LOW_OF_BOTTOM
        && onset.low_share() >= KICK_LOW_FLOOR
    {
        return Proposal::Kick;
    }
    if onset.body_share() >= SNARE_BODY_SHARE
        && onset.high_share() >= SNARE_HIGH_SHARE
        && onset.decay <= SNARE_MAX_DECAY
    {
        return Proposal::Broadband;
    }
    if onset.high_share() >= HAT_HIGH_SHARE {
        return if onset.decay <= CLOSED_HAT_DECAY {
            Proposal::ClosedHat
        } else {
            Proposal::OpenHat
        };
    }
    if onset.body_share() >= SNARE_BODY_SHARE {
        return Proposal::Pitched;
    }
    Proposal::Other
}

/// Which sixteenths of the bar the backbeat is on.
///
/// 4 and 12 in 4/4 — beats two and four. ⚠ Derived from the meter rather than
/// written down, because "the 4 beat" in 6/8 is not sixteenth 12.
fn backbeat_steps(grid: &Grid) -> Vec<u32> {
    let per_bar = u32::from(grid.time_sig_num) * 16 / u32::from(grid.time_sig_den.max(1));
    let per_beat = (per_bar / u32::from(grid.time_sig_num).max(1)).max(1);
    (0..u32::from(grid.time_sig_num))
        .filter(|beat| beat % 2 == 1)
        .map(|beat| beat * per_beat)
        .collect()
}

/// Pass 2, rule 1 — anything landing on two and four is the backbeat.
///
/// ⛔ Mike: *"snares on the 4 beat"*, and *"broadband hits consistently on 2 and
/// 4 → the backbeat lane, whatever the spectrum guessed."* So a hit the spectrum
/// filed as percussion, sitting on beat two of every bar, is promoted: the bar
/// outranks the band.
///
/// ⚠ **"Consistently", which is why this counts first.** One perc hit that
/// happens to fall on beat four is not a snare. It has to be a pattern —
/// something on the backbeat in most of the bars — before the rule fires at all.
///
/// Answers whether the loop has a backbeat at all — the evidence a snare
/// struck with a hat ([`SNARE_UNDER_HAT`]) needs too.
fn backbeat(onsets: &[Onset], grid: &Grid, steps: &[u32], proposals: &mut [Proposal]) -> bool {
    if steps.is_empty() {
        return false;
    }
    let on_backbeat = |onset: &Onset| steps.contains(&grid.sixteenth_of(onset.at));

    let hits = onsets.iter().filter(|onset| on_backbeat(onset)).count();
    // Two thirds of the bars carrying one, which is what "consistently" means for
    // a backbeat and what a stray coincidence cannot reach.
    if (hits as f32) < f32::from(grid.bars) * 1.3 {
        return false;
    }

    for (at, onset) in onsets.iter().enumerate() {
        if on_backbeat(onset) && matches!(proposals[at], Proposal::Pitched | Proposal::Other) {
            proposals[at] = Proposal::Broadband;
        }
    }
    true
}

/// A "kick" on the tail of a kick still ringing is the hit struck over it
/// ([`KICK_RING`]): judged again without the low end the tail lent it.
fn kick_tails(onsets: &[Onset], proposals: &mut [Proposal]) {
    // the last kick struck: when, and how loud below 120 Hz
    let mut ringing: Option<(f32, f32)> = None;
    for (at, onset) in onsets.iter().enumerate() {
        if proposals[at] != Proposal::Kick {
            continue;
        }
        match ringing {
            Some((when, low))
                if onset.at - when < KICK_RING
                    && onset.at - when >= KICK_ONCE
                    && onset.low < KICK_TAIL * low =>
            {
                proposals[at] = propose(&Onset { low: 0.0, ..*onset });
            }
            _ => ringing = Some((onset.at, onset.low)),
        }
    }
}

/// The hats struck with a kick or a snare: one hit, two drums (TASK-107).
///
/// ⚠ **Judged against this loop's own hats**, and only where it has some: a
/// kit with no hat off the backbeat gives nothing to measure a snare against,
/// and a loop with no hat at all puts none under its kicks. The hat written is
/// the loop's usual one, closed or open, since under a kick its own ring
/// cannot be heard.
fn struck_with_hats(
    onsets: &[Onset],
    grid: &Grid,
    steps: &[u32],
    has_backbeat: bool,
    proposals: &mut [Proposal],
) -> Vec<Option<Lane>> {
    let off_beat: Vec<&Onset> = onsets
        .iter()
        .zip(proposals.iter())
        .filter(|(onset, proposal)| {
            matches!(proposal, Proposal::ClosedHat | Proposal::OpenHat)
                && !steps.contains(&grid.sixteenth_of(onset.at))
        })
        .map(|(onset, _)| onset)
        .collect();
    let mut hats = vec![None; onsets.len()];
    if off_beat.is_empty() {
        return hats;
    }
    let open = off_beat
        .iter()
        .filter(|onset| onset.decay > CLOSED_HAT_DECAY)
        .count();
    let usual = if open * 2 > off_beat.len() {
        Lane::OpenHat
    } else {
        Lane::ClosedHat
    };
    let median = |of: &dyn Fn(&Onset) -> f32| {
        let mut values: Vec<f32> = off_beat.iter().map(|onset| of(onset)).collect();
        values.sort_by(f32::total_cmp);
        values[values.len() / 2]
    };
    let hat_bottom = median(&|onset| onset.low_share() + onset.body_share());
    let hat_top = median(&|onset| onset.presence + onset.air);

    for (at, onset) in onsets.iter().enumerate() {
        match proposals[at] {
            Proposal::Kick if onset.high_share() >= KICK_WITH_HAT => hats[at] = Some(usual),
            Proposal::ClosedHat | Proposal::OpenHat
                if has_backbeat
                    && off_beat.len() >= 2
                    && steps.contains(&grid.sixteenth_of(onset.at))
                    && (onset.low_share() + onset.body_share() >= hat_bottom + SNARE_UNDER_HAT
                        || onset.presence + onset.air >= SNARE_LOUDER * hat_top) =>
            {
                hats[at] = Some(usual);
                proposals[at] = Proposal::Broadband;
            }
            _ => {}
        }
    }
    hats
}

/// Which snare lane a broadband hit lands on.
///
/// ⛔⛔ **A snare unless there is evidence otherwise, and position alone is not
/// evidence.** This used to route every broadband hit by its slot: the backbeat
/// to `Snare`, an odd sixteenth to `GhostSnare`, anything else to `OffSnare`.
/// Nothing could reach `Snare` except a hit on two and four, so a plain snare on
/// the *and* of four was filed as a second snare voice — and
/// `research/style/drum-profiles.json` came back with **`OffSnare` in 44–79%**
/// of loops and **`GhostSnare` in 41–73%**, for two lanes that are specialist by
/// definition.
///
/// ▶ [`Lane::OffSnare`] is documented as *"a second snare voice on the
/// off-beats, **authored per model**"* — a thing a generator is told, not a
/// thing four bands can hear. There is no measurement that distinguishes a
/// second snare sample from the first one struck off the beat, so the extractor
/// no longer claims one. That is TASK-058H's rule: it *"must not invent a lane
/// to fill the grid"*.
///
/// ▶ [`Lane::GhostSnare`] survives because it has a test. Its own doc calls it
/// *"the quiet answering snare on the e/a slots, at 20–40%"* — **quiet** is half
/// the definition and was the half not being read. It now needs both: an e or
/// an a, and a written velocity no louder than [`GHOST_VELOCITY`].
///
/// ⚠ **A clap is not separated out, and that is honesty rather than an
/// oversight.** A clap and a snare on the backbeat are spectrally the same event,
/// and TASK-058H's rule for exactly this case is that the classifier *"picks one
/// and says so"* rather than inventing a distinction. The producer moves the
/// sample; the notes are right either way.
fn snare_lane(sixteenth: u32, steps: &[u32], vel: u8) -> Lane {
    // The e and a of a beat — the odd sixteenths — are where a ghost lives, and
    // it has to be quiet to be one.
    if !steps.contains(&sixteenth) && sixteenth % 2 == 1 && vel <= GHOST_VELOCITY {
        return Lane::GhostSnare;
    }
    Lane::Snare
}

/// Pass 2, rule 2 — high-band hits at a spacing the duple grid does not have.
///
/// ⛔ Mike: *"triplets being heard for hihats"*, and the roadmap: *"high-band hits
/// at triplet spacing inside one beat → a hat roll, one lane."*
///
/// ⚠ **Measured on the SPACING, not on the count.** Six hats in a beat could be
/// sixteenth-triplets or thirty-seconds, and those are different performances;
/// what says which is whether the gaps divide the beat into three. A run of at
/// least [`ROLL_RUN`] hits whose *every gap* is not a whole number of sixteenths
/// is a roll.
///
/// ⚠ **It does NOT require the gaps to be equal to each other**, and the
/// difference is worth naming: a roll that accelerates is still a roll, and
/// demanding evenness would drop exactly the fills a producer plays by hand.
fn rolls(onsets: &[Onset], grid: &Grid, proposals: &[Proposal]) -> Vec<bool> {
    let mut rolling = vec![false; onsets.len()];
    let beat_seconds = grid.bar_seconds() / f32::from(grid.time_sig_num.max(1));
    if beat_seconds <= 0.0 {
        return rolling;
    }

    let high: Vec<usize> = (0..onsets.len())
        .filter(|at| matches!(proposals[*at], Proposal::ClosedHat | Proposal::OpenHat))
        .collect();

    // ⚠ **A run is a contiguous window of `high`, so it is two indices rather
    // than a `Vec`.** The first cut collected the members and needed a closure
    // taking both pieces of state as arguments purely to dodge a borrow.
    let mut from: Option<usize> = None;
    // `at` is an index *into `high`*, and the run being closed is `high[from..=at]`.
    let close = |from: &mut Option<usize>, at: usize, rolling: &mut Vec<bool>| {
        let Some(start) = from.take() else { return };
        if at + 1 - start >= ROLL_RUN {
            for onset in &high[start..=at] {
                rolling[*onset] = true;
            }
        }
    };

    for at in 1..high.len() {
        let gap = onsets[high[at]].at - onsets[high[at - 1]].at;
        // In sixteenths of a beat's quarter: 1.0 is a sixteenth, 1.333 a
        // sixteenth triplet, 0.667 a thirty-second triplet.
        let sixteenths = gap / (beat_seconds / 4.0);
        let off_duple = (sixteenths - sixteenths.round()).abs() > 0.15;
        let inside_a_beat = gap < beat_seconds;
        if off_duple && inside_a_beat && sixteenths > 0.2 {
            from.get_or_insert(at - 1);
        } else {
            close(&mut from, at - 1, &mut rolling);
        }
    }
    close(&mut from, high.len().saturating_sub(1), &mut rolling);
    rolling
}

/// Pass 2, rule 3 — a run of pitched hits that climbs or falls is a fill.
///
/// ⛔ Mike: *"percussions sounds going up and down"*, and the roadmap: *"evenly
/// spaced pitched hits with a rising/falling centroid → a tom/perc fill, routed
/// in pitch order."*
///
/// ⚠ **Routed in pitch ORDER rather than by pitch**, and the difference matters:
/// four bands cannot tell you what note a tom is, only which of two toms is
/// higher. So the run is sorted by [`Onset::centroid`] and split into low, mid and
/// high thirds — which is what a three-tom fill *is*, and which stays right
/// whatever the drums were actually tuned to.
fn fill_order(onsets: &[Onset], proposals: &[Proposal]) -> Vec<Option<Lane>> {
    let mut out: Vec<Option<Lane>> = vec![None; onsets.len()];

    let mut at = 0;
    while at < onsets.len() {
        if proposals[at] != Proposal::Pitched {
            at += 1;
            continue;
        }
        let mut end = at;
        while end + 1 < onsets.len() && proposals[end + 1] == Proposal::Pitched {
            end += 1;
        }
        let run = at..=end;
        at = end + 1;
        if end + 1 - *run.start() < FILL_RUN {
            continue;
        }

        // Monotone in centroid — up or down, and it has to be one of them. A run
        // that wanders is percussion, not a fill.
        let centroids: Vec<f32> = run.clone().map(|index| onsets[index].centroid()).collect();
        let rising = centroids.windows(2).all(|pair| pair[1] >= pair[0]);
        let falling = centroids.windows(2).all(|pair| pair[1] <= pair[0]);
        if !rising && !falling {
            continue;
        }

        let low = centroids.iter().copied().fold(f32::INFINITY, f32::min);
        let high = centroids.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let span = (high - low).max(f32::MIN_POSITIVE);
        for (index, centroid) in run.zip(&centroids) {
            let share = (centroid - low) / span;
            out[index] = Some(if share < 1.0 / 3.0 {
                Lane::TomLow
            } else if share < 2.0 / 3.0 {
                Lane::Tom
            } else {
                Lane::TomHigh
            });
        }
    }

    out
}

/// Which instrument a lane belongs to, for the purpose of reading a velocity.
///
/// ⛔⛔ **A VELOCITY IS DYNAMICS WITHIN ONE INSTRUMENT, AND REFERENCING IT TO
/// THE WHOLE FILE PINNED THREE LANES TO THE FLOOR.** Measured on
/// `audioTest/EmberTestDrumsOnly.wav` on 2026-09-21: every `OpenHat` and every
/// `GhostSnare` came out at **exactly `MIN_VELOCITY`**, with no variation at
/// all, and the closed hats averaged 36 against a kick's 127. That is not a
/// quiet performance — a hi-hat simply sits more than [`VELOCITY_RANGE_DB`]
/// below a kick peak in any mix, so `share` clamped to zero for the whole lane
/// and the extractor reported a floor as if it were a reading.
///
/// ▶ **So the reference is the loudest hit of the same INSTRUMENT.** A sampler
/// plays each lane through its own pad at its own gain, so what a velocity has
/// to carry is how hard *that* drum was hit — which is exactly what a human
/// transcribing the part would write.
///
/// ⛔ **Family, not lane, and the snare is why.** [`Lane::GhostSnare`] is the
/// same drum as [`Lane::Snare`] played quietly; referencing it to its own
/// loudest ghost would normalise the ghosts up to full velocity and delete the
/// one thing that makes them ghosts. Closed and open hats are one instrument
/// for the same reason, and so are the three toms.
///
/// ⚠ **Everything not named here is its own family**, which is the honest
/// default: two unrelated percussion sounds sharing a reference would put one
/// of them back on the floor.
fn family(lane: Lane) -> Lane {
    match lane {
        Lane::SubKick => Lane::Kick,
        Lane::OffSnare | Lane::GhostSnare | Lane::Rim => Lane::Snare,
        Lane::OpenHat | Lane::PedalHat => Lane::ClosedHat,
        Lane::RideBell => Lane::Ride,
        Lane::TomHigh | Lane::TomLow => Lane::Tom,
        other => other,
    }
}

/// A hit's level as a MIDI velocity, referenced to the loudest hit of its own
/// instrument — see [`family`].
fn velocity(level: f32, reference: f32) -> u8 {
    let db = 20.0 * (level.max(f32::MIN_POSITIVE) / reference).log10();
    let share = (1.0 + db / VELOCITY_RANGE_DB).clamp(0.0, 1.0);
    let vel = f32::from(MIN_VELOCITY) + share * f32::from(127 - MIN_VELOCITY);
    vel.round().clamp(f32::from(MIN_VELOCITY), 127.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid::at(120.0, 1, 4, 4);

    /// A hit at `sixteenth` of the bar with the given band mix.
    fn hit(sixteenth: f32, low: f32, body: f32, presence: f32, air: f32, decay: f32) -> Onset {
        Onset {
            at: sixteenth * GRID.bar_seconds() / 16.0,
            low,
            body,
            presence,
            air,
            decay,
            strength: 1.0,
        }
    }

    fn kick(sixteenth: f32) -> Onset {
        hit(sixteenth, 1.0, 0.15, 0.02, 0.005, 0.12)
    }

    fn snare(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.05, 0.5, 0.6, 0.25, 0.1)
    }

    /// A tom as the SPECTRUM sees it: broadband like a snare but RINGING.
    ///
    /// ⚠ Decay 0.15 sits above `SNARE_MAX_DECAY` (0.12) and below
    /// `KIT_MAX_MEDIAN_DECAY` (0.25) — exactly the window that broke. (The
    /// `tom(pos, vel)` fixture above is the lane-routing one; this is about
    /// whether the file counts as drums in the first place.)
    fn ringing_tom(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.20, 0.55, 0.30, 0.10, 0.15)
    }

    fn closed_hat(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.002, 0.02, 0.5, 0.4, 0.03)
    }

    fn open_hat(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.002, 0.02, 0.5, 0.4, 0.25)
    }

    /// A tom: body, and no crack at all.
    ///
    /// ⚠ `height` (`0..1`) moves the centroid by shifting energy from the low
    /// band into the body — **not** by adding presence, which is what the first
    /// cut of this fixture did. Presence is exactly what separates a tom from a
    /// snare, so the "highest tom" in that version was classified broadband and
    /// the test was measuring the fixture rather than the rule.
    fn tom(sixteenth: f32, height: f32) -> Onset {
        hit(
            sixteenth,
            0.5 * (1.0 - height),
            0.5 + 0.5 * height,
            0.05,
            0.005,
            0.15,
        )
    }

    fn lanes_of(onsets: &[Onset]) -> Vec<Lane> {
        classify(onsets, &GRID)
            .into_iter()
            .map(|(lane, _)| lane)
            .collect()
    }

    #[test]
    fn the_spectrum_alone_separates_a_kick_a_snare_and_two_hats() {
        let found = lanes_of(&[kick(0.0), closed_hat(2.0), snare(4.0), open_hat(6.0)]);
        assert_eq!(
            found,
            vec![Lane::Kick, Lane::ClosedHat, Lane::Snare, Lane::OpenHat],
        );
    }

    /// The band mix of a real drum, as E-GMD's isolated hits measure it
    /// (`tests/reference_drums.rs`).
    ///
    /// ⚠ **The old fixtures were too clean to catch anything.** `kick()` above
    /// is `low 1.0 / presence 0.02` — a low share of 0.85, which nothing in a
    /// real kit reaches. These are E-GMD's medians.
    fn measured(sixteenth: f32, bands: [f32; 4], decay: f32, gain: f32) -> Onset {
        hit(
            sixteenth,
            bands[0] * gain,
            bands[1] * gain,
            bands[2] * gain,
            bands[3] * gain,
            decay,
        )
    }

    const REAL_KICK: [f32; 4] = [0.626, 0.212, 0.065, 0.013];
    const REAL_HAT: [f32; 4] = [0.011, 0.050, 0.426, 0.509];
    const REAL_SNARE: [f32; 4] = [0.128, 0.621, 0.185, 0.073];
    const REAL_TOM: [f32; 4] = [0.312, 0.483, 0.160, 0.025];

    /// Sum two hits that land on the same frame.
    fn together(a: Onset, b: Onset) -> Onset {
        Onset {
            low: a.low + b.low,
            body: a.body + b.body,
            presence: a.presence + b.presence,
            air: a.air + b.air,
            ..a
        }
    }

    #[test]
    fn a_kick_under_an_equally_loud_hat_is_still_a_kick() {
        // ⛔⛔ The defect that cost the drum profiles: `low / everything` falls
        // to 0.32 when a hat shares the frame, so the kick read `Broadband` and
        // was filed as a snare variant. Measured below 400 Hz it is still 0.71.
        let stacked = together(
            measured(0.0, REAL_KICK, 0.140, 1.0),
            measured(0.0, REAL_HAT, 0.045, 1.0),
        );
        assert_eq!(
            proposal_name(&stacked),
            "Kick",
            "a hat on the same frame must not cost the kick its identity"
        );
    }

    #[test]
    fn the_extractor_never_claims_a_second_snare_voice() {
        // `OffSnare` is "a second snare voice, authored per model" — nothing in
        // four bands can hear the difference between a second sample and the
        // first one struck off the beat, so it is never proposed.
        let loud = |sixteenth: f32| measured(sixteenth, REAL_SNARE, 0.050, 1.0);
        let found = lanes_of(&[loud(0.0), loud(2.0), loud(6.0), loud(10.0), loud(14.0)]);
        // ⛔⛔ **ASSERT THE SEQUENCE, NOT THE ABSENCE.** `snare_lane` can only
        // return `Snare` or `GhostSnare`, so "no `OffSnare`" held even when the
        // routing was wrong — it would have passed if every hit had come back a
        // Kick. The claim worth making is where these five loud hits actually
        // went, which is the code the decay gate changed.
        assert_eq!(
            found,
            vec![Lane::Snare; 5],
            "five loud snares must all route to the snare lane"
        );
        assert!(
            !found.contains(&Lane::OffSnare),
            "the extractor invented a second snare voice: {found:?}"
        );
    }

    #[test]
    fn a_ghost_has_to_be_quiet_as_well_as_offbeat() {
        // "The quiet answering snare on the e/a slots, at 20-40%" — both halves.
        //
        // ⚠ The gain is 0.05 rather than something that merely looks small:
        // velocity spreads 30 dB over its range, so 0.3 of the loudest hit is
        // -10.5 dB and writes as 92 of 127. A ghost has to be about 7% of the
        // loudest to be written like one.
        let loud = measured(0.0, REAL_SNARE, 0.050, 1.0);
        let on_an_e = |gain: f32| measured(5.0, REAL_SNARE, 0.050, gain);

        let quiet = lanes_of(&[loud, on_an_e(0.05)]);
        assert!(
            quiet.contains(&Lane::GhostSnare),
            "a quiet hit on an e is a ghost: {quiet:?}"
        );

        let struck = lanes_of(&[loud, on_an_e(1.0)]);
        assert!(
            !struck.contains(&Lane::GhostSnare),
            "a full-level hit on an e is a snare, not a ghost: {struck:?}"
        );
    }

    #[test]
    fn a_broadband_hit_that_rings_is_a_tom_rather_than_a_snare() {
        // A snare and a tom are the same hit spectrally -- .135/.465/.261/.098
        // against .151/.445/.234/.133 -- and only the decay separates them.
        let snare = measured(0.0, REAL_SNARE, 0.050, 1.0);
        let tom = measured(0.0, REAL_TOM, 0.226, 1.0);
        assert_eq!(proposal_name(&snare), "Broadband");
        assert_eq!(proposal_name(&tom), "Pitched");
    }

    #[test]
    fn the_backbeat_outranks_the_spectrum() {
        // ⛔ Mike's rule: *"broadband hits consistently on 2 and 4 → the backbeat
        // lane, whatever the spectrum guessed."* These read as percussion — body,
        // no crack — and they are on two and four of every bar.
        let grid = Grid { bars: 2, ..GRID };
        let bar = grid.bar_seconds();
        let at = |beat: f32| Onset {
            at: beat * bar / 4.0,
            ..tom(0.0, 0.5)
        };
        let onsets = [at(1.0), at(3.0), at(5.0), at(7.0)];
        let found: Vec<Lane> = classify(&onsets, &grid)
            .into_iter()
            .map(|(l, _)| l)
            .collect();
        assert!(
            found.iter().all(|lane| *lane == Lane::Snare),
            "the bar has to outrank the band: {found:?}"
        );
    }

    #[test]
    fn one_stray_hit_on_beat_four_is_not_a_snare() {
        // ⚠ "Consistently" is load-bearing: a single perc hit that happens to
        // land on the backbeat must not promote itself.
        let found = lanes_of(&[tom(0.0, 0.5), tom(2.0, 0.5), tom(12.0, 0.5)]);
        assert!(
            !found.contains(&Lane::Snare),
            "three toms became a snare: {found:?}"
        );
    }

    #[test]
    fn a_triplet_hat_roll_lands_on_one_lane() {
        // ⛔ Mike: *"triplets being heard for hihats."* These six sit at sixteenth
        // triplets across two beats, and two of them ring long enough that the
        // spectrum alone would call them open hats — which would draw the roll
        // alternating between two lanes.
        let third = 4.0 / 3.0;
        let mut onsets: Vec<Onset> = (0..6).map(|step| closed_hat(step as f32 * third)).collect();
        onsets[2].decay = 0.2;
        onsets[4].decay = 0.2;

        let found = lanes_of(&onsets);
        assert!(
            found.iter().all(|lane| *lane == Lane::ClosedHat),
            "a roll is one lane: {found:?}"
        );
    }

    #[test]
    fn plain_eighth_hats_are_not_a_roll_and_keep_their_own_decays() {
        let onsets = [
            closed_hat(0.0),
            closed_hat(2.0),
            open_hat(4.0),
            closed_hat(6.0),
        ];
        assert_eq!(
            lanes_of(&onsets),
            vec![
                Lane::ClosedHat,
                Lane::ClosedHat,
                Lane::OpenHat,
                Lane::ClosedHat
            ],
        );
    }

    #[test]
    fn a_tom_fill_is_routed_in_pitch_order() {
        // ⛔ Mike: *"percussions sounds going up and down … routed in pitch
        // order."* Four toms climbing.
        let found = lanes_of(&[
            tom(8.0, 0.0),
            tom(10.0, 0.35),
            tom(12.0, 0.7),
            tom(14.0, 1.0),
        ]);
        assert_eq!(found[0], Lane::TomLow);
        assert_eq!(*found.last().expect("four"), Lane::TomHigh);
        // Monotone, which is what "in order" means.
        assert!(
            found
                .windows(2)
                .all(|pair| lane_height(pair[0]) <= lane_height(pair[1])),
            "{found:?}"
        );
    }

    /// Low to high, for the assertion above.
    fn lane_height(lane: Lane) -> u8 {
        match lane {
            Lane::TomLow => 0,
            Lane::Tom => 1,
            Lane::TomHigh => 2,
            _ => 3,
        }
    }

    #[test]
    fn a_run_that_wanders_is_percussion_rather_than_a_fill() {
        // ⚠ A fill goes somewhere. Three toms at random heights is a groove.
        let found = lanes_of(&[tom(0.0, 0.9), tom(4.0, 0.0), tom(8.0, 0.5)]);
        assert!(found.iter().all(|lane| *lane == Lane::Perc), "{found:?}");
    }

    /// ⛔⛔ **THE TWO FAMILY ANSWERS MUST AGREE, OR THE VELOCITY IS REFERENCED
    /// TO A DRUM THE HIT DID NOT LAND ON.** `proposed_family` reads a
    /// [`Proposal`] so the reference exists before `snare_lane` needs it;
    /// [`family`] reads the finished [`Lane`]. If they ever disagree, a hit is
    /// measured against one instrument and filed under another — which is the
    /// floor bug this pair was written to fix, arrived at from the other side.
    #[test]
    fn a_proposed_family_matches_the_lane_it_becomes() {
        // Every lane each branch of `classify`'s match can actually produce.
        let cases: &[(Proposal, Option<Lane>, &[Lane])] = &[
            (Proposal::Kick, None, &[Lane::Kick]),
            (
                Proposal::Broadband,
                None,
                &[Lane::Snare, Lane::OffSnare, Lane::GhostSnare],
            ),
            (Proposal::ClosedHat, None, &[Lane::ClosedHat]),
            (Proposal::OpenHat, None, &[Lane::ClosedHat, Lane::OpenHat]),
            (Proposal::Other, None, &[Lane::Perc]),
            (Proposal::Pitched, None, &[Lane::Perc]),
            (Proposal::Pitched, Some(Lane::TomLow), &[Lane::TomLow]),
            (Proposal::Pitched, Some(Lane::Tom), &[Lane::Tom]),
            (Proposal::Pitched, Some(Lane::TomHigh), &[Lane::TomHigh]),
        ];
        for (proposal, fill, lanes) in cases {
            let proposed = proposed_family(*proposal, *fill);
            for lane in *lanes {
                assert_eq!(
                    proposed,
                    family(*lane),
                    "{proposal:?} with {fill:?} can become {lane:?}, whose family disagrees"
                );
            }
        }
    }

    #[test]
    fn velocity_is_relative_to_the_loudest_hit_rather_than_to_full_scale() {
        // ⛔ The same beat rendered four decibels quieter must import identically,
        // or a producer's sample pack decides how hard their drums are played.
        let loud = [kick(0.0), snare(4.0)];
        let quiet: Vec<Onset> = loud
            .iter()
            .map(|onset| Onset {
                low: onset.low * 0.63,
                body: onset.body * 0.63,
                presence: onset.presence * 0.63,
                air: onset.air * 0.63,
                ..*onset
            })
            .collect();
        let vels = |onsets: &[Onset]| -> Vec<u8> {
            classify(onsets, &GRID)
                .into_iter()
                .map(|(_, note)| note.vel)
                .collect()
        };
        assert_eq!(vels(&loud), vels(&quiet));
    }

    #[test]
    fn a_detected_hit_is_never_written_at_a_velocity_that_is_silence() {
        // ⚠ The pad grid draws a dot per note. A dot where nothing sounds is the
        // readout-that-lies failure in miniature.
        let onsets = [kick(0.0), hit(4.0, 0.00002, 0.00001, 0.0, 0.0, 0.02)];
        for (_, note) in classify(&onsets, &GRID) {
            assert!(note.vel >= MIN_VELOCITY, "velocity {}", note.vel);
        }
    }

    #[test]
    fn every_hit_lands_on_the_gm_pitch_its_lane_owns() {
        // ⛔ **The routing is `into_lanes`' job and this has to speak its
        // language.** `engine::smf_read` puts a drum note on a lane by inverting
        // `gm_drum_note`, so a note written at anything else is a note that
        // silently disappears on the way into a pattern.
        for (lane, note) in classify(&[kick(0.0), snare(4.0), closed_hat(2.0)], &GRID) {
            assert_eq!(note.pitch, gm_drum_note(lane));
        }
    }

    /// The hats, kicks and snares of a drum machine's loop rendered and read
    /// back (Freally Flipcopy's round trip, TASK-107: kick and hat on one,
    /// snare and hat on two and four): their four bands, as measured.
    fn rendered_hat(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.045, 0.07, 0.45, 0.435, 0.037)
    }
    fn hat_on_a_snare(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.14, 0.12, 0.40, 0.34, 0.045)
    }
    fn hat_on_a_kick(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.53, 0.065, 0.20, 0.205, 0.14)
    }
    fn rendered_kick(sixteenth: f32) -> Onset {
        hit(sixteenth, 0.77, 0.038, 0.098, 0.092, 0.10)
    }

    /// Two bars of eighth hats, the kick on one and three, the snare on two and
    /// four — every one of them struck with a hat, as the loop was written.
    fn rendered_loop() -> (Grid, Vec<Onset>) {
        let grid = Grid { bars: 2, ..GRID };
        let mut onsets = Vec::new();
        for bar in 0..2 {
            for eighth in 0..8 {
                let at = (bar * 16 + eighth * 2) as f32;
                onsets.push(match eighth {
                    0 | 4 => hat_on_a_kick(at),
                    2 | 6 => hat_on_a_snare(at),
                    _ => rendered_hat(at),
                });
            }
        }
        (grid, onsets)
    }

    fn count(found: &[(Lane, Note)], lane: Lane) -> usize {
        found.iter().filter(|(l, _)| *l == lane).count()
    }

    /// ⛔ **A snare struck with a hat is a snare and a hat** (TASK-107): on two
    /// and four a bright snare under a hat measures 73% above 2 kHz, and the
    /// spectrum filed it as a hat — the loop's snare came back as nothing. What
    /// gives it away is the loop's own hats: on the backbeat the hit carries
    /// twice the low and body the off-beat hats do.
    #[test]
    fn a_snare_struck_with_a_hat_on_the_backbeat_is_a_snare_and_a_hat() {
        let (grid, onsets) = rendered_loop();
        let found = classify(&onsets, &grid);
        assert_eq!(count(&found, Lane::Snare), 4, "{found:?}");
        assert_eq!(count(&found, Lane::ClosedHat), 16, "{found:?}");
    }

    /// …and a kick struck with a hat is a kick and a hat: a kick puts a twentieth
    /// of itself above 2 kHz, a rendered one with its click a fifth; under a hat
    /// it is two fifths.
    #[test]
    fn a_kick_struck_with_a_hat_is_a_kick_and_a_hat() {
        let (grid, onsets) = rendered_loop();
        let found = classify(&onsets, &grid);
        assert_eq!(count(&found, Lane::Kick), 4, "{found:?}");
        for (_, kick) in found.iter().filter(|(lane, _)| *lane == Lane::Kick) {
            assert!(
                found
                    .iter()
                    .any(|(lane, note)| *lane == Lane::ClosedHat
                        && note.start_tick == kick.start_tick),
                "no hat with the kick at {}: {found:?}",
                kick.start_tick
            );
        }
        // a kick on its own, the real one and the rendered one, is a kick alone
        let alone = classify(
            &[
                measured(0.0, REAL_KICK, 0.140, 1.0),
                rendered_kick(8.0),
                rendered_hat(2.0),
                rendered_hat(6.0),
            ],
            &GRID,
        );
        assert_eq!(count(&alone, Lane::Kick), 2, "{alone:?}");
        assert_eq!(count(&alone, Lane::ClosedHat), 2, "{alone:?}");
    }

    /// ⛔ **A kick is struck once** (TASK-107): under a hat the detector fires on
    /// the hat's crack and again on the kick's body 30 ms later, two ticks
    /// apart, and the loop's every other kick was written twice. No foot plays
    /// two kicks inside 40 ms.
    #[test]
    fn a_kick_read_twice_inside_forty_milliseconds_is_one_kick() {
        let late = Onset {
            at: 0.030,
            ..rendered_kick(0.0)
        };
        let found = classify(
            &[
                hat_on_a_kick(0.0),
                late,
                rendered_hat(2.0),
                rendered_hat(6.0),
            ],
            &GRID,
        );
        assert_eq!(count(&found, Lane::Kick), 1, "{found:?}");
        // the louder of the two is the one written
        let vel = found.iter().find(|(l, _)| *l == Lane::Kick).unwrap().1.vel;
        assert_eq!(vel, 127, "{found:?}");
    }

    /// A hit by its absolute bands: a drum machine's trap loop, rendered and
    /// read back (TASK-107), as measured.
    fn at(seconds: f32, low: f32, body: f32, presence: f32, air: f32, decay: f32) -> Onset {
        Onset {
            at: seconds,
            low,
            body,
            presence,
            air,
            decay,
            strength: 1.0,
        }
    }

    /// ⛔ **A kick still ringing is not struck again** (TASK-107): a hat a
    /// sixteenth after a long kick lands on its tail, and the tail's low end
    /// made the hat a kick — the trap loop read fourteen kicks too many. The
    /// tail is half the kick's level by then; a kick struck again is its own.
    #[test]
    fn a_hat_on_a_ringing_kick_is_a_hat_and_a_kick_struck_again_is_a_kick() {
        let grid = Grid::at(127.0, 1, 4, 4);
        let found = classify(
            &[
                at(0.000, 0.2005, 0.0219, 0.0256, 0.0218, 0.135),
                // a hat on its tail
                at(0.115, 0.1086, 0.0034, 0.0287, 0.0290, 0.085),
                at(0.236, 0.0144, 0.0040, 0.0325, 0.0304, 0.035),
                at(0.471, 0.0048, 0.0081, 0.0718, 0.0718, 0.030),
                // a kick struck again a sixteenth after another
                at(0.942, 0.1734, 0.0198, 0.0298, 0.0310, 0.246),
                at(1.062, 0.2053, 0.0203, 0.0286, 0.0314, 0.120),
                at(1.178, 0.0011, 0.0035, 0.0372, 0.0330, 0.035),
            ],
            &grid,
        );
        assert_eq!(count(&found, Lane::Kick), 3, "{found:?}");
    }

    /// ⛔ **A snare can be all crack** (TASK-107): a drum machine's snare struck
    /// with the hat on two and four has no more body than the hat — the bands
    /// cannot tell them apart — but it is twice as loud as the loop's hats,
    /// every time, on the backbeat.
    #[test]
    fn a_hat_twice_as_loud_as_the_loops_hats_on_the_backbeat_is_a_snare_too() {
        let grid = Grid { bars: 2, ..GRID };
        let mut onsets = Vec::new();
        for bar in 0..2 {
            for eighth in 0..8 {
                let sixteenth = (bar * 16 + eighth * 2) as f32;
                let loud = if eighth == 2 || eighth == 6 { 2.0 } else { 1.0 };
                onsets.push(hit(
                    sixteenth,
                    0.003 * loud,
                    0.005 * loud,
                    0.036 * loud,
                    0.036 * loud,
                    0.035,
                ));
            }
        }
        let found = classify(&onsets, &grid);
        assert_eq!(count(&found, Lane::Snare), 4, "{found:?}");
        assert_eq!(count(&found, Lane::ClosedHat), 16, "{found:?}");
        // …and accents anywhere else are only accents
        let mut accented = onsets.clone();
        for onset in &mut accented {
            if grid.sixteenth_of(onset.at) % 4 == 2 {
                onset.presence *= 2.0;
                onset.air *= 2.0;
            }
        }
        let quiet: Vec<Onset> = accented
            .iter()
            .map(|onset| {
                if steps_of(&grid).contains(&grid.sixteenth_of(onset.at)) {
                    Onset {
                        presence: 0.036,
                        air: 0.036,
                        low: 0.003,
                        body: 0.005,
                        ..*onset
                    }
                } else {
                    *onset
                }
            })
            .collect();
        assert_eq!(count(&classify(&quiet, &grid), Lane::Snare), 0);
    }

    fn steps_of(grid: &Grid) -> Vec<u32> {
        backbeat_steps(grid)
    }

    #[test]
    fn a_tom_heavy_fill_is_still_drums() {
        // ⛔⛔ **A REGRESSION THE DECAY GATE CAUSED, AND NOTHING WOULD HAVE SAID
        // SO.** `SNARE_MAX_DECAY` was added to keep a ringing hit out of the
        // SNARE LANE, which is right. But `percussive` — the gate that decides
        // whether a file is drums at all — counts proposals directly, so every
        // tom became `Pitched`, the kit share fell to 0.25 against a floor of
        // 0.5, and a two-bar tom fill imported as **zero notes**. Silently: the
        // producer drags in a drum loop and gets an empty clip.
        let mut fill: Vec<Onset> = (0..12).map(|i| ringing_tom(i as f32 * 1.25)).collect();
        fill.extend((0..4).map(|i| kick(i as f32 * 4.0)));
        fill.sort_by(|a, b| a.at.total_cmp(&b.at));
        assert!(
            percussive(&fill),
            "a fill of twelve toms and four kicks is drums, and this said it was not"
        );
    }
}
