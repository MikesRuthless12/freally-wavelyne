//! ⛔⛔ **A ROOM SENDS THE REFERENCE TO A SAMPLE AND NEVER THE SAMPLE.**
//!
//! ▶ **Owner's rule, 2026-09-07:** *"this is not a sample pack
//! trading/transferring app"*, and *"i don't want them violating copyright laws
//! using my app whatsoever"*. A guest hears the host's samples **only if they
//! own the same pack**; otherwise the clip is named and silent and they go and
//! get it — from the host over Discord, or by buying it — outside Wavelyne.
//!
//! ## ⛔ Why the download half was refused, in writing
//!
//! It was asked for, twice, in the sound form: *if two machines can prove they
//! hold byte-identical files, they both bought it, so let the app move it.* It
//! does not hold, for three separate reasons and any one is enough:
//!
//! 1. ⛔⛔ **Byte-identical is what piracy PRODUCES.** A torrented copy matches
//!    a bought one perfectly — that is what copying is. The check would pass and
//!    the app becomes the transfer route.
//! 2. ⛔ **A hash is not proof of possession.** It is exactly what the far side
//!    must be told in order to look, so a peer holding nothing echoes it back.
//!    Proving possession needs a nonce and a digest over the file's bytes — and
//!    a peer that can compute that **already has the file**.
//! 3. ⚠ **Matching on 197 of 200 does not licence the other three**, and those
//!    three are the only ones a transfer would deliver.
//!
//! ⛔ So the rule is absolute and this file is what holds it that way. ▶ **Watch
//! it go red**: [`the_gate_can_see_a_path_when_there_is_one`] runs the same
//! assertions against the *unshared* project and requires them to fail, so a
//! change that quietly stopped stripping anything cannot leave this file green.

use std::path::PathBuf;

use wavelyne_app::session::Session;
use wavelyne_project::id::AuthorId;
use wavelyne_project::peer::PeerId;
use wavelyne_project::template::Template;
use wavelyne_project::{ops, AudioSource, AudioSourceId, Need};

// ⚠ Workspace dependencies this test binary does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// ⚠ A path with a real user's name in it, because that is the disclosure the
/// stripping exists to prevent and a placeholder would not prove it.
const BOUGHT: &str =
    "C:\\Users\\miken\\Documents\\Sample Packs\\Vengeance Essential House 3\\VEC3 Kick 04.wav";

/// The hash of a sample. ⚠ Not zero: zero is what every other test uses, and a
/// gate that asserted "the hash survives" against zero would pass on an empty
/// field.
const HASH: [u8; 32] = [
    0x9f, 0x86, 0xd0, 0x81, 0x88, 0x4c, 0x7d, 0x65, 0x9a, 0x2f, 0xea, 0xa0, 0xc5, 0x5a, 0xd0, 0x15,
    0xa3, 0xbf, 0x4f, 0x1b, 0x2b, 0x0b, 0x82, 0x2c, 0xd1, 0x5d, 0x6c, 0x15, 0xb0, 0xf0, 0x0a, 0x08,
];

fn bought() -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: "VEC3 Kick 04".to_owned(),
        path: Some(BOUGHT.to_owned()),
        embedded: false,
        channels: 2,
        sample_rate: 44_100,
        frames: 22_050,
        peaks_chunk: Some(7),
        sha256: HASH,
        need: None,
        recorded: false,
    }
}

/// A take recorded into the project itself — its samples live in a chunk.
/// ⛔⛔ **AND IT SAYS SO NOW.** ⚠ This fixture was called `recorded()` and
/// carried `recorded: false`, so
/// [`nothing_that_leaves_this_machine_claims_to_be_a_recording`] would have been
/// vacuous over it — a gate whose whole subject was absent from its own fixture.
/// ▶ Found while building TASK-106D's transfer half.
fn recorded() -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: "Vocal take 3".to_owned(),
        path: None,
        embedded: true,
        channels: 1,
        sample_rate: 48_000,
        frames: 480_000,
        peaks_chunk: Some(11),
        sha256: [3_u8; 32],
        need: None,
        recorded: true,
    }
}

fn session_with_both() -> Session {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    for source in [bought(), recorded()] {
        let name = source.name.clone();
        let Ok(Some(_)) = session.commit(ops::add_audio_source(source), 0) else {
            panic!("the fixture source {name} did not go in");
        };
    }
    session
}

fn snapshot_text(session: &Session) -> String {
    let Ok(text) = String::from_utf8(session.snapshot()) else {
        panic!("a manifest is UTF-8");
    };
    text
}

/// ⛔⛔ **NOTHING A ROOM SENDS NAMES A FILE ON THIS DISK.**
#[test]
fn the_snapshot_carries_no_path_at_all() {
    let text = snapshot_text(&session_with_both());

    assert!(
        !text.contains("miken"),
        "⛔⛔ the snapshot carries the producer's USER NAME. A path is the \
         machine's own business and must be replaced by a `Need` on the way out \
         — see `AudioSource::shared`."
    );
    assert!(
        !text.contains("Sample Packs"),
        "⛔⛔ the snapshot carries the shape of the producer's disk"
    );
    assert!(
        !text.contains("C:"),
        "⛔ the snapshot carries a drive letter, so some path survived"
    );
    // ⚠ Checked on the parsed document too, because a path could survive in a
    // field this test did not think to spell out.
    let document: serde_json::Value = serde_json::from_str(&text).expect("the manifest is JSON");
    for source in sources_of(&document) {
        assert_eq!(
            source.get("path"),
            Some(&serde_json::Value::Null),
            "⛔⛔ an audio source left this machine with a path on it"
        );
    }
}

/// ⛔⛔ **AND NOTHING IT SENDS CLAIMS TO CARRY AUDIO.**
///
/// ⚠ The samples of an embedded source live in a **chunk** of the `.wavelyne`, and
/// a room sends the manifest alone. Left saying `embedded: true` the far side
/// would be promised audio that is not coming, and would draw a clip that can
/// never play as though it were fine.
#[test]
fn no_source_leaves_this_machine_claiming_to_carry_audio() {
    let text = snapshot_text(&session_with_both());
    let document: serde_json::Value = serde_json::from_str(&text).expect("the manifest is JSON");

    let mut seen = 0;
    for source in sources_of(&document) {
        seen += 1;
        assert_eq!(
            source.get("embedded"),
            Some(&serde_json::Value::Bool(false)),
            "⛔⛔ a source left this machine saying its audio is embedded. No \
             chunk travels — only this JSON does."
        );
        assert_eq!(
            source.get("peaksChunk"),
            Some(&serde_json::Value::Null),
            "⛔ a source left with a chunk index, which points into a container \
             the far side does not have"
        );
    }
    assert_eq!(seen, 2, "the fixture should have put two sources in");
}

/// ⛔⛔ **WHAT MUST SURVIVE, OR OWNING THE PACK WOULD NOT BE ENOUGH.**
///
/// ⚠ The stripping is only half of the rule. A guest who **does** own the pack
/// has to be able to find their own copy, and a guest who does not has to be
/// told what to buy. Both of those ride on this.
#[test]
fn what_a_guest_needs_to_find_their_own_copy_survives() {
    let text = snapshot_text(&session_with_both());
    let document: serde_json::Value = serde_json::from_str(&text).expect("the manifest is JSON");

    let bought = sources_of(&document)
        .into_iter()
        .find(|source| source.get("name").and_then(|n| n.as_str()) == Some("VEC3 Kick 04"))
        .expect("the bought sample is in the snapshot");

    let need = bought.get("need").expect("it carries a need");
    assert_eq!(
        need.get("pack").and_then(|p| p.as_str()),
        Some("Vengeance Essential House 3"),
        "⛔ the pack's name has to travel, or a producer cannot go and buy it"
    );
    assert_eq!(
        need.get("file").and_then(|f| f.as_str()),
        Some("VEC3 Kick 04.wav"),
        "⛔ the file's name has to travel"
    );

    let hash = bought
        .get("sha256")
        .and_then(|h| h.as_array())
        .expect("the content hash travels");
    assert_eq!(hash.len(), 32);
    assert_eq!(
        hash[0].as_u64(),
        Some(u64::from(HASH[0])),
        "⛔⛔ the content hash is the ONLY thing that lets a guest tell their own \
         copy of the same pack from a different take with the same name. \
         Without it, owning the pack would not be enough."
    );
}

/// ⛔⛔ **THE GATE IS WATCHED FAILING.**
///
/// ▶ This project's recorded habit is gates that match their own text and stay
/// green over the defect they were written for. These assertions are the same
/// ones the three tests above make; run against the project **as saved** they
/// must all fail, which is what proves they can see the difference at all.
#[test]
fn the_gate_can_see_a_path_when_there_is_one() {
    let session = session_with_both();
    let saved = String::from_utf8(wavelyne_project::file::manifest::write(
        session.project(),
        &serde_json::Map::new(),
    ))
    .expect("a manifest is UTF-8");

    assert!(
        saved.contains("miken") && saved.contains("C:"),
        "⛔⛔ THE GATE IS BLIND. The saved project does not contain the path the \
         fixture put in it, so the three tests above would pass over a snapshot \
         that leaked everything."
    );
    let document: serde_json::Value = serde_json::from_str(&saved).expect("the manifest is JSON");
    assert!(
        sources_of(&document)
            .iter()
            .any(|source| source.get("embedded") == Some(&serde_json::Value::Bool(true))),
        "⛔ the saved project should still have an embedded source in it"
    );
}

/// ⛔ **A ROUND TRIP: what the far side actually receives.**
#[test]
fn a_guest_adopting_the_snapshot_is_told_what_they_need() {
    let bytes = session_with_both().snapshot();

    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    // ⚠ **The `Relinkable` is deliberately dropped.** TASK-116A made the search
    // a second step the caller runs with no lock held; this case has no library
    // and is about what crossed the wire, not about resolving it. ⛔ Naming it
    // rather than ignoring the `#[must_use]` is the point — a production caller
    // that dropped it would be a build error.
    let _nothing_to_relink = guest.adopt_snapshot(&bytes).expect("the snapshot is read");

    let missing = guest.project().missing_audio();
    assert_eq!(
        missing.len(),
        2,
        "⛔ both sources should read as missing on a machine that has neither — \
         the on-disk one because its path did not travel, the recorded one \
         because its chunk did not"
    );

    let names: Vec<Option<&str>> = missing
        .iter()
        .map(|source| source.need.as_ref().map(|need| need.file.as_str()))
        .collect();
    assert!(
        names.contains(&Some("VEC3 Kick 04.wav")),
        "⛔⛔ a missing clip must be NAMED. A guest who is not told what the \
         sample is cannot go and buy it, and a silent clip with no explanation \
         is the failure this whole rule would otherwise cause. Got: {names:?}"
    );
}

/// ⛔⛔ **NOTHING THAT LEAVES THIS MACHINE CLAIMS TO BE A RECORDING** —
/// TASK-106D.
///
/// ▶ **The field's own doc comment said so and no code did it.** `recorded`
/// decides whether a file's *bytes* may cross a room; a marker that survived the
/// wire would let a peer make this machine list their file as one of **our**
/// takes and offer it onward to a third producer — which is exactly the
/// sample-pack relay the owner refused in writing.
///
/// ⚠ **Two directions in one test**, because `shared()` is on both doors: what
/// goes out of `Session::snapshot`, and what `Session::adopt_snapshot` puts into
/// the project on the way in. ▶ **Watch it go red**: delete `recorded: false,`
/// from `AudioSource::shared` in `crates/wavelyne-project/src/source.rs`.
#[test]
fn nothing_that_leaves_this_machine_claims_to_be_a_recording() {
    let session = session_with_both();
    let text = snapshot_text(&session);
    let document: serde_json::Value = serde_json::from_str(&text).expect("the manifest is JSON");

    let mut seen = 0;
    for source in sources_of(&document) {
        seen += 1;
        assert_eq!(
            source.get("recorded"),
            Some(&serde_json::Value::Bool(false)),
            "⛔⛔ a source left this machine claiming to be a recording. The far \
             side would then offer its bytes onward as though they were theirs."
        );
    }
    assert_eq!(seen, 2, "the fixture should have put two sources in");

    // ⛔⛔ **AND THE LOG CARRIES A SECOND COPY OF EVERY SOURCE**, inside the
    // `add_audio_source` operation that created it. ▶ That is where the path
    // stripping was found leaking on its first run, after the map had already
    // been cleaned — so the whole text is checked, not only the map.
    assert!(
        !text.replace(' ', "").contains("\"recorded\":true"),
        "⛔⛔ `recorded: true` appears somewhere in the snapshot. The log holds a \
         second copy of every source and it was missed."
    );

    // ⛔ **The way IN, which is the direction that matters.** A guest who adopts
    // this must not end up holding the host's take as one of their own.
    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    // ⚠ **The `Relinkable` is deliberately dropped.** TASK-116A made the search
    // a second step the caller runs with no lock held; this case has no library
    // and is about what crossed the wire, not about resolving it. ⛔ Naming it
    // rather than ignoring the `#[must_use]` is the point — a production caller
    // that dropped it would be a build error.
    let _nothing_to_relink = guest
        .adopt_snapshot(&session.snapshot())
        .expect("the snapshot is read");
    assert!(
        guest
            .project()
            .audio_sources()
            .all(|source| !source.recorded),
        "⛔⛔ AN ARRIVING SOURCE KEPT ITS `recorded` MARKER. This machine would \
         re-send somebody else's file onward as though it were ours."
    );
}

/// ⛔⛔ **THE GATE ABOVE CAN SEE A RECORDING WHEN THERE IS ONE.**
///
/// ⚠ The same assertion, run against the project **as saved**, and required to
/// fail. ▶ Without it, a fixture that quietly stopped marking anything
/// `recorded` would leave the test above green over a boundary that had stopped
/// working — which is this project's most-repeated way of shipping a defect.
#[test]
fn the_gate_can_see_a_recording_when_there_is_one() {
    let session = session_with_both();
    let saved = String::from_utf8(wavelyne_project::file::manifest::write(
        session.project(),
        &serde_json::Map::new(),
    ))
    .expect("a manifest is UTF-8");
    let document: serde_json::Value = serde_json::from_str(&saved).expect("the manifest is JSON");
    assert!(
        sources_of(&document)
            .iter()
            .any(|source| source.get("recorded") == Some(&serde_json::Value::Bool(true))),
        "⛔⛔ THE GATE IS BLIND. The saved project holds no recording, so \
         `nothing_that_leaves_this_machine_claims_to_be_a_recording` would pass \
         over a `shared()` that had stopped clearing anything."
    );
}

/// ⛔ Reads `Need::of` at the boundary, where the two platforms disagree.
#[test]
fn a_need_keeps_two_names_and_never_a_route_to_anything() {
    let windows = Need::of(BOUGHT).expect("a path yields a need");
    assert_eq!(windows.pack.as_deref(), Some("Vengeance Essential House 3"));
    assert_eq!(windows.file, "VEC3 Kick 04.wav");

    let unix = Need::of("/home/sam/Packs/Loopmasters Deep House/bass_01.wav")
        .expect("a POSIX path yields one too");
    assert_eq!(unix.pack.as_deref(), Some("Loopmasters Deep House"));
    assert_eq!(unix.file, "bass_01.wav");

    // ⛔ A drive or share root is not a pack, and must not be reported as one.
    let bare = Need::of("D:\\kick.wav").expect("a file at a drive root still names itself");
    assert_eq!(bare.pack, None, "⛔ `D:` is not a sample pack");
    assert_eq!(bare.file, "kick.wav");

    // ⛔⛔ **A NETWORK SHARE'S NAME IS NOT A PACK NAME.** ▶ Found by the security
    // review: the first draft filtered on "contains a colon", and a UNC path has
    // none — so an internal hostname's share crossed the wire under a type whose
    // whole promise is that it carries no route to anywhere.
    let share = Need::of(r"\\studio-nas\ClientMixes\kick.wav").expect("it still names itself");
    assert_eq!(
        share.pack, None,
        "⛔⛔ A NETWORK SHARE NAME WENT OUT. `{:?}` is a host and a share, not a pack.",
        share.pack
    );
    assert_eq!(share.file, "kick.wav");

    // ⚠ But a real pack ON a share is still a pack — the refusal is the share
    // ROOT, not everything reached through one.
    let deeper =
        Need::of(r"\\studio-nas\ClientMixes\Vengeance\kick.wav").expect("a pack on a share");
    assert_eq!(deeper.pack.as_deref(), Some("Vengeance"));

    // ⛔⛔ Nothing that comes out of this is usable as a path. `..` is dropped,
    // so a `Need` can never be turned back into a walk up out of a folder.
    let climbing = Need::of("../../../../etc/passwd").expect("it still parses");
    assert_eq!(climbing.pack.as_deref(), Some("etc"));
    assert_eq!(climbing.file, "passwd");
    assert!(
        !climbing.file.contains("..") && climbing.pack.as_deref() != Some(".."),
        "⛔⛔ a `Need` must never carry a route out of anywhere"
    );
}

/// ⛔⛔ **THE SNAPSHOT IS NOT THE ONLY WAY OUT.**
///
/// ▶ **Found by reading, not by the gate above**, and it is the more likely leak
/// of the two: a producer drags a sample onto a track *while a room is open*.
/// That gesture is broadcast to everybody, and the gesture **is** the
/// `AudioSource` — absolute path, pack folder and all. A snapshot-only fix would
/// have left this wide open with every test green.
///
/// ⚠ The fix is in `Sync::publish`, which is the single door onto the wire, so
/// no caller has to remember.
#[test]
fn a_sample_dragged_in_during_a_room_does_not_broadcast_its_path() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    session.set_sharing(true);

    session
        .commit(ops::add_audio_source(bought()), 0)
        .expect("the drag lands");

    let sent = session.drain_outbox();
    assert_eq!(sent.len(), 1, "the gesture should have been queued to send");
    let text = &sent[0];

    assert!(
        !text.contains("miken"),
        "⛔⛔ A LIVE DRAG BROADCAST THE PRODUCER'S USER NAME. `Sync::publish`          must strip the operation on the way out — the snapshot gate cannot see          this path at all. Sent: {text}"
    );
    assert!(
        !text.contains("Sample Packs") && !text.contains("C:"),
        "⛔⛔ a live drag broadcast a path. Sent: {text}"
    );
    assert!(
        text.contains("Vengeance Essential House 3") && text.contains("VEC3 Kick 04.wav"),
        "⛔ the pack and file names must still travel, or a peer cannot tell          what they need. Sent: {text}"
    );
}

/// ⛔ **And the same operation still MEANS the same thing on the far side.**
///
/// ⚠ Stripping is only safe if it changes nothing a peer applies. An id, a
/// target and a hash all have to survive, or last-writer-wins resolves against a
/// source the other machine does not have.
#[test]
fn stripping_changes_nothing_a_peer_needs_to_apply_the_edit() {
    let source = bought();
    let id = source.id;

    let mut host = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    host.set_sharing(true);
    host.commit(ops::add_audio_source(source), 0)
        .expect("the drag lands");
    let sent = host.drain_outbox();

    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    guest.set_sharing(true);
    // ⚠ `Admission` since TASK-116A: the operation, plus the disk work the
    // caller must run with no lock held. There is no `AudioSource` search to do
    // here beyond what the assertions below read, and dropping the `Relinkable`
    // is deliberate — this case is about what SURVIVED the wire, not about
    // relinking.
    // ⚠ The channel is the guest's view of whoever sent it — see TASK-112A. This
    // case is about what survived the wire, not about who sent it.
    let admission = guest
        .admit(&PeerId::new("thehostchannel"), &sent[0])
        .expect("a peer's operation is admitted");
    admission.operation.expect("and applied");

    let landed = guest
        .project()
        .audio_source(id)
        .expect("⛔ the source arrived under the SAME id, or no later edit to it                  could resolve");
    assert_eq!(landed.sha256, HASH, "⛔ the content hash must survive");
    assert_eq!(landed.path, None, "⛔⛔ the path must NOT have survived");
    assert_eq!(
        landed.need.as_ref().map(|need| need.file.as_str()),
        Some("VEC3 Kick 04.wav"),
        "⛔ and the guest must be able to see what they need"
    );
}

/// ⛔⛔ **A HOSTED PLUGIN'S STATE IS SOMEBODY ELSE'S BYTES, AND IT DOES NOT
/// CROSS EITHER.**
///
/// ▶ **Found by review.** `Value::shared`'s exhaustive match was built so that a
/// new variant carrying a path could not compile until somebody decided what it
/// did — and the variants that *already* carried one, `Chain` and `Track`, were
/// answered by the catch-all arm alongside `Bool` and `Int`. `Project::shared`
/// never looked at a track's chain at all.
///
/// ⚠ `Device::state`'s own documentation calls it *"a length-prefixed blob
/// written by somebody else's code"*, *"routinely megabytes"*. A hosted sampler's
/// carries absolute sample paths and sometimes the samples themselves — exactly
/// what this whole rule exists to keep still, through a door marked *"plugin
/// settings"*.
#[test]
fn a_hosted_plugins_state_does_not_leave_this_machine() {
    const VENDOR: &[u8] = b"C:/Users/miken/Packs/Vengeance/VEC3 Kick 04.wav";

    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let device = wavelyne_project::track::Device {
        id: wavelyne_project::id::DeviceId::new(),
        kind: wavelyne_project::track::DeviceKind::Vst3 {
            identity: wavelyne_project::track::PluginIdentity {
                uid: "abcd".to_owned(),
                name: "Some Sampler".to_owned(),
                vendor: "Somebody".to_owned(),
                version: "1.0".to_owned(),
            },
        },
        domain: wavelyne_project::track::Domain::Audio,
        enabled: true,
        // ⚠ A path INSIDE the opaque blob, which is the realistic case.
        state: VENDOR.to_vec(),
        params: vec![0.5],
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    };
    let chain = wavelyne_project::track::DeviceChain {
        devices: vec![device],
    };
    let Ok(Some(_)) = session.commit(ops::set_master_chain(chain), 0) else {
        panic!("the chain goes on");
    };

    // ⛔⛔ **CHECKED ON THE PARSED BYTES, NOT ON THE TEXT.** `state` is a
    // `Vec<u8>` and serde writes it as an array of NUMBERS — so
    // `text.contains("VEC3 Kick 04.wav")` is false whether or not the blob was
    // stripped, and a gate written that way would have passed over the defect it
    // was written for. This project has that failure recorded five times in one
    // session; see `wavelyne-gates-that-match-their-own-text`.
    let sent: serde_json::Value =
        serde_json::from_str(&snapshot_text(&session)).expect("the manifest is JSON");
    let sent_state = master_state(&sent);
    eprintln!(
        "DEBUG masterChain = {}",
        sent.get("masterChain")
            .map_or_else(|| "MISSING".to_owned(), std::string::ToString::to_string)
    );
    assert_eq!(
        sent_state,
        Some(0),
        "⛔⛔ A PLUGIN'S STATE BLOB LEFT THIS MACHINE. `Device::shared` must clear \
         `state` — Wavelyne cannot read a vendor blob, so it can promise nothing \
         about the paths or the samples inside it."
    );

    // ⚠ And the identity DOES survive, or the far side cannot even name the
    // plugin it is missing.
    assert!(
        snapshot_text(&session).contains("Some Sampler"),
        "⛔ the plugin's identity must travel, or a collaborator sees an unnamed \
         gap where a device should be"
    );

    // ▶ **Watched failing.** The same assertion over the project as SAVED must
    // see the blob, or the one above proves nothing.
    let saved: serde_json::Value = serde_json::from_slice(
        &wavelyne_project::file::manifest::write(session.project(), &serde_json::Map::new()),
    )
    .expect("the manifest is JSON");
    assert_eq!(
        master_state(&saved),
        Some(VENDOR.len()),
        "⛔⛔ THE GATE IS BLIND — the saved project does not carry the state blob \
         the fixture put in it, so the assertion above would pass over anything."
    );
}

/// How many bytes of opaque state the master chain's first device carries.
fn master_state(manifest: &serde_json::Value) -> Option<usize> {
    // ⚠ `DeviceChain` is `#[serde(transparent)]` over its `devices`, so
    // `masterChain` is a bare ARRAY — not an object with a `devices` key. The
    // first draft looked for that key, got `None`, and the assertion failed for
    // the wrong reason.
    Some(
        manifest
            .get("masterChain")?
            .as_array()?
            .first()?
            .get("state")?
            .as_array()?
            .len(),
    )
}

/// ⛔⛔ **UNRECOGNISED JSON DOES NOT RIDE OUT BESIDE THE STRIPPED PROJECT.**
///
/// ▶ **Found by review, and it is the subtler half of the boundary.** The
/// stripping is enforced over the typed `Project`; the bytes that actually leave
/// were `manifest::write(&project.shared(), &unknown_keys)`, which merges
/// arbitrary keys no stripping has ever looked at into the same object.
#[test]
fn a_key_this_build_cannot_read_is_not_relayed() {
    // A project from a newer Wavelyne, carrying a key this build does not
    // understand with a path inside it.
    let mut newer = serde_json::Map::new();
    newer.insert(
        "somethingFromTheFuture".to_owned(),
        serde_json::json!({ "where": "C:/Users/miken/Secret/thing.wav" }),
    );
    let from_a_peer = {
        let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
        let Ok(Some(_)) = session.commit(ops::add_audio_source(bought()), 0) else {
            panic!("a source goes in");
        };
        wavelyne_project::file::manifest::write(session.project(), &newer)
    };

    // ⚠ Saving keeps it — FR-010's round-trip promise is about a file the
    // producer chose to open, and that must not regress.
    let saved = String::from_utf8(from_a_peer.clone()).expect("a manifest is UTF-8");
    assert!(
        saved.contains("somethingFromTheFuture"),
        "⛔ a saved file must still round-trip a newer Wavelyne's keys — FR-010"
    );

    // ⛔⛔ Adopting a peer's project and then sending it on drops it.
    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    // ⚠ **The `Relinkable` is deliberately dropped.** TASK-116A made the search
    // a second step the caller runs with no lock held; this case has no library
    // and is about what crossed the wire, not about resolving it. ⛔ Naming it
    // rather than ignoring the `#[must_use]` is the point — a production caller
    // that dropped it would be a build error.
    let _nothing_to_relink = guest
        .adopt_snapshot(&from_a_peer)
        .expect("the snapshot is read");

    let onward = snapshot_text(&guest);
    assert!(
        !onward.contains("somethingFromTheFuture") && !onward.contains("Secret"),
        "⛔⛔ UNRECOGNISED JSON WENT BACK OUT ON THE WIRE. A key this build cannot \
         read cannot be checked for a path or a sample, and relaying one turns \
         every machine in the room into a carrier for content none of them can \
         read — and writes it into this producer's own file on the next save."
    );
}

/// Every audio source in a parsed manifest.
fn sources_of(document: &serde_json::Value) -> Vec<&serde_json::Map<String, serde_json::Value>> {
    document
        .get("audioSources")
        .and_then(|sources| sources.as_object())
        .map(|sources| sources.values().filter_map(|s| s.as_object()).collect())
        .unwrap_or_default()
}

/// ⚠ Keeps the unused-import lint quiet about `PathBuf`, which the fixture path
/// constants above would otherwise be the only reason to name.
#[allow(dead_code)]
fn _unused() -> PathBuf {
    PathBuf::from(BOUGHT)
}

/// ⛔⛔ **AND ON THE WAY IN: THE FOURTH DOOR** — SEC-R1, RC review of 2026-09-24.
///
/// ▶ Every case above strips what LEAVES this machine, or a snapshot arriving.
/// ⚠ `Sync::admit` handed a peer's live operation to the project exactly as the
/// sender wrote it, so a modified client planted a `path` naming a file on THIS
/// disk and `recorded: true`. ▶ Built with `serde_json` directly, because
/// `publish` strips and the point is a sender that did not.
#[test]
fn a_peers_operation_is_stripped_on_the_way_in() {
    let mut planted = recorded();
    planted.path = Some(BOUGHT.to_owned());
    let id = planted.id;
    let (kind, edits) = ops::add_audio_source(planted);
    let hostile = wavelyne_project::op::Operation::new(AuthorId::new(), 1, kind, edits, 0);
    let raw = serde_json::to_string(&hostile).expect("an operation serialises");
    assert!(
        raw.contains("miken") && raw.contains("\"recorded\":true"),
        "the fixture lost its plant"
    );

    let mut guest = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    guest.set_sharing(true);
    let admission = guest
        .admit(&PeerId::new("thehostchannel"), &raw)
        .expect("a peer's operation is admitted");
    admission.operation.expect("and applied");

    let landed = guest
        .project()
        .audio_source(id)
        .expect("the source landed under its own id");
    assert_eq!(
        landed.path, None,
        "⛔⛔ a peer's operation planted a PATH on this machine"
    );
    assert!(
        !landed.recorded,
        "⛔⛔ a peer's source claims THIS machine recorded it"
    );
    assert!(
        !landed.embedded,
        "⛔ a peer's source promised audio no room carries"
    );
    assert_eq!(landed.sha256, [3_u8; 32], "⚠ the hash is what crosses");
}
