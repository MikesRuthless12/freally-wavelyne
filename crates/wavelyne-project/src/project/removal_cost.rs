//! ⛔⛔ **A PEER'S REMOVAL OF SAMPLES COSTS ONE WALK OF THE PROJECT, NOT ONE
//! PER SAMPLE** — S-1, the M3 closeout's security review (387.2,
//! 2026-10-31).
//!
//! ▶ `Project::mend_slots` asked `Staged::slots_playing` once per removed
//! source — a walk of every device of every track — and then searched the
//! edits it had already made, backwards, once per device it found; `Sync::admit`
//! held the result to the edit bound only once the mend had finished, and F4-2
//! had made that refusal free to repeat. Measured by the reviewer at opt-level
//! 2: 128 removals over 8,192 devices held the session lock for 14.7 s, every
//! time they were sent; 1,024 removals of samples this machine never had cost
//! 4.0 s in admit and 2.0 s in apply, and landed.
//!
//! ⛔ **Counted, not timed** — a machine busy with something else makes a clock
//! flaky. `SLOT_WORK` counts every device whose slots are read on the way to
//! who plays a source and every earlier edit compared on the way to the one a
//! mend writes into, and each gate holds it to a bound linear in the devices
//! here and the edits sent.

use super::SLOT_WORK;
use crate::chain::MAX_DEVICE_SAMPLES;
use crate::id::{AudioSourceId, AuthorId, DeviceId};
use crate::kumite::Battle;
use crate::op::{Edit, OpKind, Operation, Target, Value};
use crate::peer::PeerId;
use crate::source::AudioSource;
use crate::sync::{Permissions, Sync, SyncError, Verdict, MAX_EDITS};
use crate::takeover::Grants;
use crate::track::{Device, DeviceKind, Domain, Track, TrackKind, MAX_CHAIN_LENGTH};
use crate::Project;

/// How many tracks of full kits the room holds — each a chain as long as one
/// may be, so 4,096 devices in all.
const TRACKS: usize = 64;

/// The work counted on this thread since the last call; the count starts again.
fn work_since() -> usize {
    SLOT_WORK.with(|work| work.replace(0))
}

/// A sample set, one of a kind — `seed` sets it apart.
fn a_sample(seed: usize) -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: format!("One-shot {seed}"),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 4_800,
        peaks_chunk: None,
        sha256: [u8::try_from(seed % 256).unwrap_or(0); 32],
        need: None,
        recorded: false,
    }
}

/// A stock device whose slots hold `samples`, one each.
fn a_kit(samples: &[AudioSourceId]) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "drums".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: samples.iter().copied().map(Some).collect(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// ▶ The reviewer's room: [`TRACKS`] tracks of 64 stock devices, every slot
/// of every one naming the same 128 samples — built through ordinary
/// operations, which is all a peer needs: a chain's check counts slots, and a
/// sample costs nothing to add.
fn a_room_of_full_kits() -> (Project, Vec<AudioSource>) {
    let mut project = Project::new(AuthorId::new(), "Kits", 0);
    let sources: Vec<AudioSource> = (0..MAX_DEVICE_SAMPLES).map(a_sample).collect();
    let ids: Vec<AudioSourceId> = sources.iter().map(|source| source.id).collect();
    let mut edits = Vec::new();
    for source in &sources {
        edits.extend(crate::ops::add_audio_source(source.clone()).1);
    }
    if let Err(error) = project.commit((OpKind::AddTrack, edits), 0) {
        panic!("the samples are refused: {error}");
    }
    for at in 0..TRACKS {
        let mut track = Track::new(TrackKind::Audio, format!("Kits {at}"));
        track.chain.devices = (0..MAX_CHAIN_LENGTH).map(|_| a_kit(&ids)).collect();
        if let Err(error) = project.commit(crate::ops::add_track(track), 0) {
            panic!("a track of full kits is refused: {error}");
        }
    }
    (project, sources)
}

/// A peer's bare removal of `sources`. ⚠ Only the first carries what it
/// removes as its `before`: the rest stay small, as a hostile list inside the
/// byte bound would.
fn a_removal_of(sources: &[AudioSource], lamport: u64) -> Operation {
    let edits = sources
        .iter()
        .enumerate()
        .map(|(at, source)| {
            let before = if at == 0 {
                Value::AudioSource(Box::new(source.clone()))
            } else {
                Value::Absent
            };
            Edit::new(Target::AudioSource { id: source.id }, before, Value::Absent)
        })
        .collect();
    Operation::new(AuthorId::new(), lamport, OpKind::EditTrack, edits, 0)
}

/// `operation` arriving from its author, as `Session::admit` hands it over.
fn admitted(project: &Project, operation: &Operation) -> Result<Verdict, SyncError> {
    admitted_under(project, operation, &Grants::default())
}

/// [`admitted`], on a machine that has handed tracks over as `grants` says.
fn admitted_under(
    project: &Project,
    operation: &Operation,
    grants: &Grants,
) -> Result<Verdict, SyncError> {
    let raw = match serde_json::to_string(operation) {
        Ok(raw) => raw,
        Err(error) => panic!("an operation serialises: {error}"),
    };
    let battle = Battle::default();
    Sync::new().admit(
        &raw,
        &PeerId::new(&operation.author.to_string()),
        project.log().author(),
        project.log().lamport(),
        Permissions {
            grants,
            tracks: project,
            battle: &battle,
            clips: project,
        },
    )
}

/// ⛔⛔ **128 REMOVALS OVER 4,096 FULL KITS: LANDED, AFTER ONE WALK.**
///
/// ▶ Every device plays every sample, so the mend writes all 4,096 of them.
/// ⚠ It used to find who played each sample by 128 walks of the project and a
/// backwards search per device per removal: about 128 × 4,096² / 2
/// comparisons. ⛔ It was then refused at `MAX_EDITS` (S-1); since R5A-2 —
/// the closeout's fifth review round, 2026-10-31 — it lands: what a mend adds
/// depends on what this machine holds, and refusing it split the room by
/// arrival order. ⚠ So this gate now asks that it LANDS, with the same
/// linear work — each kit emptied once, of all 128 samples.
#[test]
fn a_removal_of_every_sample_four_thousand_kits_play_lands_after_one_walk() {
    let (mut project, sources) = a_room_of_full_kits();
    let devices = TRACKS * MAX_CHAIN_LENGTH;
    let removal = a_removal_of(&sources, project.log().lamport() + 1);

    let _ = work_since();
    let started = std::time::Instant::now();
    let answer = admitted(&project, &removal);
    let took = started.elapsed();
    let work = work_since();
    eprintln!(
        "{} removals over {devices} kits: {work} steps of slot work, {took:?}",
        sources.len()
    );

    let Ok(Verdict::Apply(landed)) = answer else {
        panic!("⛔⛔ the mend of a removal every kit plays did not land: {answer:?}");
    };
    assert_eq!(
        landed.edits.len(),
        sources.len() + devices,
        "⛔ not one write per kit: each is emptied once, of every sample removed"
    );
    assert_eq!(
        landed.mended.len(),
        devices,
        "⛔ the mend's own writes are not named"
    );
    if let Err(error) = project.accept(&landed) {
        panic!("⛔ the mended removal did not apply: {error}");
    }
    assert!(
        project
            .tracks()
            .iter()
            .flat_map(|track| track.chain.devices.iter())
            .all(|device| device.samples.iter().all(Option::is_none)),
        "⛔ a kit still names a removed sample"
    );
    let linear = 4 * (devices + MAX_EDITS);
    assert!(
        work <= linear,
        "⛔⛔ a peer's removal of {} samples over {devices} kits cost {work} steps of slot \
         work under the session lock — past {linear}, a bound linear in the devices here and \
         the edits sent",
        sources.len()
    );
}

/// ⛔⛔ **1,024 REMOVALS OF SAMPLES THIS MACHINE NEVER HAD WALK NOTHING.**
///
/// ▶ No slot can name a sample that is not here (`check_sources` on every
/// write, `repair_slots` on every file), so neither the mend nor the check
/// has anybody to look for — and each walked every device, per removal, in
/// admit and again in apply.
#[test]
fn a_thousand_removals_of_samples_never_here_walk_no_kit() {
    let (mut project, sources) = a_room_of_full_kits();
    let devices = TRACKS * MAX_CHAIN_LENGTH;
    let never: Vec<AudioSource> = (0..MAX_EDITS)
        .map(|seed| a_sample(MAX_DEVICE_SAMPLES + seed))
        .collect();
    let removal = a_removal_of(&never, project.log().lamport() + 1);

    let _ = work_since();
    let started = std::time::Instant::now();
    let answer = admitted(&project, &removal);
    let applied = match &answer {
        Ok(Verdict::Apply(operation)) => Some(project.accept(operation).is_ok()),
        _ => None,
    };
    let took = started.elapsed();
    let work = work_since();
    eprintln!(
        "{} removals of samples never here over {devices} kits: {work} steps of slot work, \
         {took:?} (refused: {:?}, applied: {applied:?})",
        never.len(),
        answer.as_ref().err()
    );

    let linear = 4 * (devices + MAX_EDITS);
    assert!(
        work <= linear,
        "⛔⛔ {} removals of samples this machine never had cost {work} steps of slot work \
         over {devices} kits — past {linear}, a bound linear in the devices here and the edits \
         sent",
        never.len()
    );
    assert_eq!(
        project.audio_sources().count(),
        sources.len(),
        "⛔ removals of samples that are not here took one that is"
    );
}

/// A last edit the project refuses — a timeline shorter than a bar — which an
/// honest peer can send (no strike).
fn a_refused_length() -> Edit {
    Edit::new(
        Target::ProjectField {
            field: crate::op::ProjectField::Length,
        },
        Value::Absent,
        Value::Ticks(0),
    )
}

/// ⛔⛔ **A REMOVAL REFUSED FOR ANYTHING BUT A SLOT COSTS ONE CHECK, AND NO
/// MEND** — R6A-1, the closeout's sixth review round (387.2, 2026-10-31).
///
/// ▶ R5A-2 made the mend finish whatever its size, and it ran before the
/// project was asked: a 17 KB message of 128 removals of samples 4,096 kits
/// play, with a last edit the project refuses, was mended in full — 4,224
/// edits built, permitted and checked — and only then refused, which is no
/// strike. 153.8 ms under the session lock at 4,096 kits, 678 ms at 16,384,
/// growing with the project, and free to send again.
#[test]
fn a_removal_refused_by_another_edit_walks_no_kit() {
    let (project, sources) = a_room_of_full_kits();
    let devices = TRACKS * MAX_CHAIN_LENGTH;
    let mut removal = a_removal_of(&sources, project.log().lamport() + 1);
    removal.edits.push(a_refused_length());

    let _ = work_since();
    let answer = admitted(&project, &removal);
    let work = work_since();
    eprintln!(
        "{} removals over {devices} kits, refused by the last edit: {work} steps of slot work",
        sources.len()
    );

    assert!(
        matches!(&answer, Err(error @ SyncError::Refused(_)) if !error.is_hostile()),
        "the fixture's last edit did not refuse it: {answer:?}"
    );
    let one_walk = devices + MAX_EDITS;
    assert!(
        work <= one_walk,
        "⛔⛔ a peer's removal of {} samples over {devices} kits, refused by its last edit (no \
         strike, so free to send again), cost {work} steps of slot work — past {one_walk}, one \
         walk: it was mended in full before the project was asked",
        sources.len()
    );
}

/// ⛔⛔ **AND THE ONE REMOVAL ONLY THE MEND CAN REFUSE IS A STRIKE** — R6A-1.
///
/// ▶ A removal of a sample a kit plays, with the same kit's slots written
/// again AFTER it in the same message: mended, that kit would be written
/// twice, so it is left — and the mended message is refused, after the
/// walk. ⚠ No gesture of this build sends it (an assignment's undo writes the
/// slots back BEFORE the sample goes), so it is a strike, not a refusal free to
/// repeat.
#[test]
fn a_removal_with_a_later_write_of_a_kit_it_empties_is_a_strike() {
    let sources: Vec<AudioSource> = (0..4).map(a_sample).collect();
    let ids: Vec<AudioSourceId> = sources.iter().map(|source| source.id).collect();
    let project = a_room_of_chains(&sources, 4, 2, &ids);
    let Some((track, kit)) = project
        .tracks()
        .first()
        .and_then(|track| Some((track.id, track.chain.devices.first()?.clone())))
    else {
        panic!("the room has no kit");
    };
    let mut removal = a_removal_of(&sources[..1], project.log().lamport() + 1);
    removal.edits.push(Edit::new(
        Target::DeviceSamples {
            track,
            device: kit.id,
        },
        Value::Absent,
        Value::Samples(kit.samples[1..].to_vec()),
    ));

    let answer = admitted(&project, &removal);
    assert!(
        answer.as_ref().is_err_and(SyncError::is_hostile),
        "⛔⛔ a removal of a sample a kit plays, with that kit's slots written again after it, \
         was mended over every kit and then refused as no strike — free to send again: \
         {answer:?}"
    );
}

/// ⛔⛔ **A REMOVAL A GRANT REFUSES READS THE HELD TRACK'S KITS, AND NO
/// OTHER** — R7-1, the closeout's seventh review round (387.2, 2026-10-31).
///
/// ▶ One track of kits handed to somebody, and a peer who holds nothing sends
/// a bare removal of the samples they play. A removal is about no track, so
/// the grants let it in; the mend then walked the whole project and wrote
/// every kit, and only then was it refused — the write to the held track is
/// outside the sender's scope (F3-1). That is no strike, so free to send
/// again: 69.6 ms at 4,096 kits, against 0.47 ms for R6A-1's refusal. ⛔ The
/// tracks the sender may not write are asked first, and only theirs.
#[test]
fn a_removal_a_grant_refuses_reads_the_held_tracks_kits_and_no_other() {
    let (mut project, sources) = a_room_of_full_kits();
    let devices = TRACKS * MAX_CHAIN_LENGTH;
    let Some(held) = project.tracks().first().map(|track| track.id) else {
        panic!("the room has no track");
    };
    let mut grants = Grants::default();
    grants.give(held, PeerId::new("the-holder"));
    let removal = a_removal_of(&sources, project.log().lamport() + 1);

    let _ = work_since();
    let answer = admitted_under(&project, &removal, &grants);
    let work = work_since();
    eprintln!(
        "{} removals over {devices} kits, one track of them handed over: {work} steps of slot \
         work ({:?})",
        sources.len(),
        answer.as_ref().err()
    );

    assert!(
        matches!(&answer, Err(error @ SyncError::OutsideYourScope) if !error.is_hostile()),
        "⛔ the removal was not refused for the held track's kits: {answer:?}"
    );
    let held_kits = MAX_CHAIN_LENGTH;
    assert!(
        work <= held_kits,
        "⛔⛔ a peer's removal of {} samples, refused because the kits of a track handed to \
         somebody else play them (no strike, so free to send again), cost {work} steps of slot \
         work over {devices} kits — past {held_kits}, the held track's own: the whole project \
         was mended before the grant was asked",
        sources.len()
    );

    // ⚠ The control: a grant on a track that plays none of them refuses
    // nothing — the removal lands, every kit emptied.
    let nothing = Track::new(TrackKind::Audio, "Nothing");
    let nothing_id = nothing.id;
    if let Err(error) = project.commit(crate::ops::add_track(nothing), 0) {
        panic!("an empty track is refused: {error}");
    }
    let mut grants = Grants::default();
    grants.give(nothing_id, PeerId::new("the-holder"));
    let removal = a_removal_of(&sources, project.log().lamport() + 1);
    let answer = admitted_under(&project, &removal, &grants);
    assert!(
        matches!(&answer, Ok(Verdict::Apply(landed)) if landed.mended.len() == devices),
        "⛔ a grant on a track that plays nothing removed refused the removal, or it did not \
         land with one write per kit: {:?}",
        answer
            .as_ref()
            .map(|verdict| verdict.operation().mended.len())
    );
}

/// ▶ `tracks` tracks of `chain` stock devices each, the first of every chain
/// playing all of `named` — built through a snapshot's door (`repaired`),
/// which is where a joiner's project comes from.
fn a_room_of_chains(
    sources: &[AudioSource],
    tracks: usize,
    chain: usize,
    named: &[AudioSourceId],
) -> Project {
    let mut project = Project::new(AuthorId::new(), "Chains", 0);
    let mut edits = Vec::new();
    for source in sources {
        edits.extend(crate::ops::add_audio_source(source.clone()).1);
    }
    if let Err(error) = project.commit((OpKind::EditSource, edits), 0) {
        panic!("the samples are refused: {error}");
    }
    let Ok(mut value) = serde_json::to_value(&project) else {
        panic!("a project serialises");
    };
    for at in 0..tracks {
        let mut track = Track::new(TrackKind::Audio, format!("T{at}"));
        track.chain.devices = (0..chain)
            .map(|position| a_kit(if position == 0 { named } else { &[] }))
            .collect();
        let id = track.id.to_string();
        let Ok(track) = serde_json::to_value(&track) else {
            panic!("a track serialises");
        };
        value["tracks"][id.as_str()] = track;
        if let Some(order) = value["trackOrder"].as_array_mut() {
            order.push(serde_json::Value::String(id));
        }
    }
    let project: Project = match serde_json::from_value(value) {
        Ok(project) => project,
        Err(error) => panic!("the room does not read: {error}"),
    };
    let (project, said) = match project.repaired() {
        Ok(read) => read,
        Err(error) => panic!("the room is not one a file could hold: {error}"),
    };
    assert!(said.is_empty(), "the room needed repairs: {said:?}");
    project
}

/// ⛔⛔ **A REMOVAL COSTS THE SAME OVER CHAINS OF SIXTY-FOUR AS OVER CHAINS OF
/// ONE** — R5A-1, the closeout's fifth review round (387.2, 2026-10-31).
///
/// ▶ S-1 walked the project once to learn which devices name a removed
/// sample — and then, per removed sample, `slots_playing` walked every
/// position of every chain holding one of them to find it again. ⚠ The same
/// 13 KB message, refused by its last edit (no strike, so free to repeat),
/// cost 650 ms over chains of 64 against 100 ms over chains of 1. ⛔ What is
/// left over chains of 64 is the project walked once by the mend and once by
/// the check — one step a device each — and nothing per removed sample.
///
/// ⚠ **Changed by R6A-1, and said so.** The message was refused by a last
/// edit, which was mended in full and then checked; it is now refused before
/// the walk (`a_removal_refused_by_another_edit_walks_no_kit`) and would prove
/// nothing here. So it lands: the mend and the check, every kit emptied.
#[test]
fn a_removal_costs_the_same_over_long_chains_as_over_short_ones() {
    const SAMPLES: usize = 128;
    const KITS: usize = 128;
    let sources: Vec<AudioSource> = (0..SAMPLES).map(a_sample).collect();
    let ids: Vec<AudioSourceId> = sources.iter().map(|source| source.id).collect();
    let mut work = Vec::new();
    for chain in [1, MAX_CHAIN_LENGTH] {
        let project = a_room_of_chains(&sources, KITS, chain, &ids);
        let removal = a_removal_of(&sources, project.log().lamport() + 1);
        let _ = work_since();
        let answer = admitted(&project, &removal);
        let spent = work_since();
        assert!(
            matches!(&answer, Ok(Verdict::Apply(landed)) if landed.mended.len() == KITS),
            "the removal did not land with one write per kit: {:?}",
            answer
                .as_ref()
                .map(|verdict| verdict.operation().mended.len())
        );
        eprintln!("{SAMPLES} removals over {KITS} chains of {chain}: {spent} steps of slot work");
        work.push((KITS * chain, spent));
    }
    let (short, long) = (work[0].1, work[1].1);
    let devices = work[1].0;
    let bound = 2 * short + 2 * devices;
    assert!(
        long <= bound,
        "⛔⛔ the same removal of {SAMPLES} samples cost {long} steps of slot work over chains of \
         {MAX_CHAIN_LENGTH} against {short} over chains of 1 — past {bound}: a walk of every \
         chain position once per removed sample"
    );
}
