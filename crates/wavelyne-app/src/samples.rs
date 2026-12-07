//! ⛔⛔ **THE SAMPLERS GET THEIR FILES** — TASK-380D.
//!
//! ▶ Found by TASK-380's measurement (2026-10-31): no op set `Device.samples`,
//! nothing outside the tests called `StockDevice::load_sample`, and no UI
//! assigned a file — so Wavelyne Sampler, Wavelyne Multisampler, Wavelyne Drum Sampler, Wavelyne Granular Player and the drum machine's
//! own pads were counted as built and had never sounded a file in the app.
//!
//! This is the app's half of the path a file takes to a sampler:
//!
//! 1. **A file onto a slot** ([`assign_gesture`]): the file is scanned (its
//!    length, rate and content hash — the project's record of audio is an
//!    `AudioSource`, never a raw path on a device), decoded once here, and put
//!    on the slot — the source added and the slot set as ONE gesture, one undo
//!    step (`chain::set_device_samples`). On the drum machine a shaped pad is
//!    pointed at its file in the same step, so the pad plays what was put on
//!    it.
//! 2. **Decoded off the audio thread and off every lock, once**
//!    ([`SampleCache`]): the decoded audio is kept by `AudioSourceId`, so a
//!    plan rebuilt fifty times a second never reads a disk. ⛔ A project
//!    opened cold — or a file brought back by undo or by a peer — is decoded by
//!    [`SampleCache::warm`] after the plan that found it missing, never under
//!    the session's lock (R4-1), and the app plans again when it is. ⛔ An
//!    offline render — an export, an audio drag — never waits on that: it
//!    warms every file the project names itself, on its own thread, before its
//!    first block (`mixer::hear_every_file`), or it would write a sampler
//!    started in those seconds as silence.
//! 3. **Handed to the device as it is built** (`StockSlot::samples` →
//!    `StockDevice::load_sample`), beside its own data — the rack's hand-off,
//!    never the audio thread.
//!
//! ⚠ **What a path from the page may do**: [`sample_from_path`] reads only an
//! absolute local file (`wavelyne_explorer`'s own guard), and the command
//! that takes a path from the page checks it against the producer's own
//! folders first (`SECURITY.md`; `no_command_opens_a_path_from_the_page.rs`).

use std::collections::{HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::drums::{LayerJson, SampleJson};
use wavelyne_dsp::sample::SampleData;
use wavelyne_project::id::{AudioSourceId, DeviceId, TrackId};
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::project::Project;
use wavelyne_project::source::AudioSource;
use wavelyne_project::track::{Device, DeviceKind, Track};

use crate::arrangement::EditError;

/// ⛔ **The longest file a slot decodes**, in seconds at the file's own rate.
/// ⚠ A sampler plays one-shots and loops; a ninety-minute recording dropped
/// on a pad is read as its first two minutes rather than held whole in memory.
pub const MAX_SECONDS: u64 = 120;

/// ⛔ **The highest rate a file may claim** — 768 kHz, four times the highest
/// rate a recording is made at. ⚠ The header's number is somebody else's, and
/// [`MAX_SECONDS`] is counted in it.
pub const MAX_RATE: u32 = 768_000;

/// ⛔ **One slot of a sampler, as its face shows it.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DeviceSampleSlot {
    /// Its index.
    pub slot: u32,
    /// Its id in the device's spec (`sample`, `pad1`, `z1r1`).
    pub id: String,
    /// ⚠ The file on it, by the name the project keeps — `None`: empty.
    pub file: Option<String>,
}

/// ⛔ **What *Add samples…* answers** — R4-5, M3's closeout: the slots as
/// they now stand, and how many of the files picked were left off, in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SamplesAdded {
    /// The device's slots and the files on them.
    pub slots: Vec<DeviceSampleSlot>,
    /// ⚠ The files past the device's last slot, said — `None` when every file
    /// picked fitted. Only the ones that fit were read at all.
    pub note: Option<String>,
}

/// ⛔ **The sentence for `count` files left off**, or `None` for none.
#[must_use]
pub fn left_off(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 file was left off: this device has no slot after the last one.".to_owned()),
        many => Some(format!(
            "{many} files were left off: this device has no slot after the last one."
        )),
    }
}

/// ⛔⛔ **A FILE, DECODED AT ITS OWN RATE** — the read head reconciles rates.
///
/// ⚠ **Never on the audio thread**: it reads the file. Bounded by
/// [`MAX_SECONDS`]. A file this build cannot read is a sentence, never a panic.
///
/// # Errors
/// What the reader reports, in words.
pub fn sample_from_path(path: &Path) -> Result<Arc<SampleData>, String> {
    let mut source =
        wavelyne_explorer::stream::Source::open(path).map_err(|error| error.to_string())?;
    let rate = source.sample_rate();
    // ⛔ R4-10, M3's closeout: [`MAX_SECONDS`] is seconds at the file's OWN
    // rate, so a header claiming `u32::MAX` Hz turned the bound into none.
    if rate == 0 || rate > MAX_RATE {
        return Err(format!(
            "that file claims {rate} Hz; {MAX_RATE} is the most Wavelyne reads"
        ));
    }
    let channels = usize::from(source.channels().max(1));
    let frames = source
        .frames_out()
        .min(u64::from(rate).saturating_mul(MAX_SECONDS));
    let frames = usize::try_from(frames).map_err(|_| "that file is too long".to_owned())?;
    if frames == 0 {
        return Err("that file holds no audio".to_owned());
    }
    let mut interleaved = vec![0.0_f32; frames * channels];
    let read = source
        .read_at(0, &mut interleaved)
        .map_err(|error| error.to_string())?;
    interleaved.truncate(read * channels);
    Ok(Arc::new(SampleData::from_interleaved(
        &interleaved,
        channels,
        f64::from(rate),
    )))
}

/// ⛔ **A source a slot names that the cache does not hold decoded** —
/// [`SampleCache::wanted`]'s answer, for [`SampleCache::warm`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// The source.
    pub id: AudioSourceId,
    /// Where the project says its file is.
    pub path: String,
}

/// A file's length and when it was last written — what tells a file that has
/// come back, or been replaced, from one still missing or still broken.
type Stamp = (u64, Option<std::time::SystemTime>);

/// ⛔ **What the cache holds for one source.**
#[derive(Clone, Debug)]
enum Held {
    /// Decoded, for every plan after.
    Decoded(Arc<SampleData>),
    /// ⚠ **Could not be read** — remembered with where the file was and what
    /// it was then (S4-2), so it is read again when either changes and never
    /// on every plan.
    Failed {
        /// The path that was tried.
        path: String,
        /// The file as it was then — `None`: not there at all.
        stamp: Option<Stamp>,
        /// ⛔ When the file was last looked at — the worker looks again only
        /// [`RETRY_FAILED`] after (F2-4).
        looked: Instant,
    },
}

/// ⛔⛔ **HOW LONG THE SAMPLE WORKER LEAVES A FILE THAT FAILED BEFORE LOOKING
/// AT IT AGAIN** — F2-4, M3's closeout round two. ▶ Every plan names every
/// file that failed, and the worker looked at each on disk every time: 800
/// missing files under a five-second fader drag was some 200,000 metadata
/// calls. ⚠ A source relinked to another path is looked at at once, and an
/// offline render ([`SampleCache::warm`]) always looks: it waits for no one.
pub const RETRY_FAILED: Duration = Duration::from_secs(5);

/// ⛔ **How often the sample worker plans again while it works through a
/// batch** (F2-4): each file is heard within a quarter of a second of being
/// decoded, never only when the last of a dozen long ones is.
const REPLAN: Duration = Duration::from_millis(250);

/// ⛔ **A file's [`Stamp`]**, or `None` when there is none to read.
///
/// ⛔ The local-file guard FIRST (`SECURITY.md`): on Windows `metadata` on
/// `\\server\share\x.wav` is a network request the operating system
/// authenticates on its own, so a path from a project or a peer is never asked
/// about until it is known to be a file on this machine.
fn stamp(path: &Path) -> Option<Stamp> {
    #[cfg(test)]
    tests::LOOKS.with(|looks| looks.set(looks.get() + 1));
    if !wavelyne_explorer::peaks::is_local_file(path) {
        return None;
    }
    let found = std::fs::metadata(path).ok()?;
    Some((found.len(), found.modified().ok()))
}

/// ⛔⛔ **THE DECODED FILES, BY SOURCE** — R4-1 and S4-2, M3's closeout
/// (2026-10-31).
///
/// ▶ **Read, never decoded, where a plan is made.** The projection decoded a
/// cold file where it stood — under the session's, the mixer's and the
/// projection's locks — so a project opened with long WAVs on its samplers held
/// every command for seconds. Now [`Self::decoded_slots`] reads the cache
/// alone; [`Self::wanted`] names what is missing, under the same lock and as
/// cheaply; and [`Self::warm`] decodes it with no lock held, after which the
/// app plans again and the samplers hear their files.
///
/// ▶ **A failure is not for ever, and nothing is kept for ever.** A file that
/// could not be read was remembered as nothing for the life of the process, so
/// a file restored or relinked stayed silent until a restart; and every file
/// ever put on a slot — cleared, undone — stayed decoded (up to two minutes of
/// audio each). A failure is tried again when its path or its file changes,
/// and [`Self::keep_only`] lets go of what no device plays any more. ⚠ A plan
/// the audio thread is still rendering holds its own `Arc`s, so letting go here
/// never pulls audio from under it.
#[derive(Debug, Default)]
pub struct SampleCache {
    held: Mutex<HashMap<AudioSourceId, Held>>,
}

impl SampleCache {
    /// The map, whatever a panicking holder left it as: an entry was put in or
    /// it was not, so a poisoned lock still holds whole entries.
    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<AudioSourceId, Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// ⛔ **A file decoded for a source**, kept for every plan after.
    pub fn remember(&self, id: AudioSourceId, sample: Arc<SampleData>) {
        self.held().insert(id, Held::Decoded(sample));
    }

    /// Whether `id` is held decoded.
    #[must_use]
    pub fn holds(&self, id: AudioSourceId) -> bool {
        matches!(self.held().get(&id), Some(Held::Decoded(_)))
    }

    /// ⛔⛔ **WHAT A DEVICE'S SLOTS HOLD, DECODED — FROM THE CACHE ALONE.**
    /// What the projection hands the rack (`StockSlot::samples`), under the
    /// session's lock: ⛔ it never reads a disk. A slot whose file is not
    /// decoded yet plays nothing, as an empty one does, until
    /// [`Self::warm`] has run and the app has planned again. ⚠ Empty for a
    /// device with no files, which is every device but a loaded sampler, so
    /// nothing is asked of the cache.
    #[must_use]
    pub fn decoded_slots(
        &self,
        project: &Project,
        device: &Device,
    ) -> Vec<Option<Arc<SampleData>>> {
        if device.samples.iter().all(Option::is_none) {
            return Vec::new();
        }
        let held = self.held();
        device
            .samples
            .iter()
            .map(|slot| {
                // ⚠ A slot naming a source the project no longer has plays
                // nothing, whatever the cache still holds for it.
                let id = slot.filter(|id| project.audio_source(*id).is_some())?;
                match held.get(&id) {
                    Some(Held::Decoded(sample)) => Some(Arc::clone(sample)),
                    Some(Held::Failed { .. }) | None => None,
                }
            })
            .collect()
    }

    /// ⛔ **The files a slot names that are not decoded** — read under the
    /// session's lock, as cheaply as the projection: no disk. ⚠ A failure is
    /// named too; [`Self::warm`] decides, off the lock, whether it has changed
    /// enough to be worth reading again.
    #[must_use]
    pub fn wanted(&self, project: &Project) -> Vec<Wanted> {
        let held = self.held();
        let mut wanted: Vec<Wanted> = Vec::new();
        for track in project.tracks() {
            for device in &track.chain.devices {
                name_cold(&held, project, device, &mut wanted);
            }
        }
        wanted
    }

    /// [`Self::wanted`] of one device alone.
    #[must_use]
    pub fn wanted_of(&self, project: &Project, device: &Device) -> Vec<Wanted> {
        let held = self.held();
        let mut wanted: Vec<Wanted> = Vec::new();
        name_cold(&held, project, device, &mut wanted);
        wanted
    }

    /// ⛔⛔ **DECODE WHAT [`Self::wanted`] NAMED — WITH NO LOCK HELD.** ⛔ Never
    /// on the audio thread and never under the session's lock: the cache's
    /// own lock is taken only to look and to put the answer in, never across
    /// a read. Answers whether anything it was asked for is decoded now — the
    /// app plans again only then, so a file that is still missing costs one
    /// look, not a loop.
    ///
    /// ⛔ **Decoded by THIS pass or by another since it was asked** (R4-1's
    /// second round): an offline render warms on its own thread
    /// (`mixer::hear_every_file`), and a worker that answered "nothing new"
    /// for a file the render had just decoded never planned again — the plan
    /// that asked was built without it, and the session played that sampler
    /// silent until some unrelated edit. ⚠ Still no loop: the plan after finds
    /// the file decoded and asks for nothing.
    ///
    /// ⚠ A failure is read again only when its path or its file changed
    /// (S4-2): a restored or relinked file sounds without a restart. ⚠ Each
    /// source is looked at once, however often `wanted` names it (F2-4); the
    /// sample worker also waits [`RETRY_FAILED`] between looks at a failure
    /// ([`Self::work`]) — this, an offline render's, never waits.
    pub fn warm(&self, wanted: &[Wanted]) -> bool {
        self.warm_within(wanted, Duration::ZERO, &sample_from_path)
    }

    /// ⛔ [`Self::warm`], looking at a file that failed on the same path no
    /// sooner than `retry` after the last look — and at each source ONCE
    /// (F2-4): every batch waiting was merged with its repeats, and each copy
    /// looked at on disk.
    fn warm_within(&self, wanted: &[Wanted], retry: Duration, decode: Decode<'_>) -> bool {
        let mut seen = HashSet::new();
        let mut any = false;
        for each in wanted {
            if seen.insert(each.id) {
                any |= self.warm_one(each, retry, decode);
            }
        }
        any
    }

    /// ⛔ **One source warmed** — see [`Self::warm`]. Answers whether it is
    /// decoded now. ⛔ A decoder that panics is a file that failed, said on
    /// the console, never the end of the thread that asked (F2-4).
    fn warm_one(&self, each: &Wanted, retry: Duration, decode: Decode<'_>) -> bool {
        let path = Path::new(&each.path);
        let tried = self.held().get(&each.id).cloned();
        let now = match tried {
            // ⚠ Warmed by another pass since it was asked for — and the
            // plan that asked was built without it, so it plans again.
            Some(Held::Decoded(_)) => return true,
            Some(Held::Failed {
                path: before,
                stamp: was,
                looked,
            }) if before == each.path => {
                if looked.elapsed() < retry {
                    return false;
                }
                let now = stamp(path);
                if now == was {
                    self.held().insert(
                        each.id,
                        Held::Failed {
                            path: before,
                            stamp: was,
                            looked: Instant::now(),
                        },
                    );
                    return false;
                }
                now
            }
            Some(Held::Failed { .. }) | None => stamp(path),
        };
        let decoded =
            std::panic::catch_unwind(AssertUnwindSafe(|| decode(path))).unwrap_or_else(|_| {
                eprintln!(
                    "⛔ decoding a sampler's file panicked; it is kept as a file that failed: {}",
                    each.path
                );
                Err("the decoder stopped".to_owned())
            });
        let answer = match decoded {
            Ok(decoded) => Held::Decoded(decoded),
            Err(_) => Held::Failed {
                path: each.path.clone(),
                stamp: now,
                looked: Instant::now(),
            },
        };
        let heard = matches!(answer, Held::Decoded(_));
        self.held().insert(each.id, answer);
        heard
    }

    /// ⛔⛔ **THE SAMPLE WORKER** — every batch of cold files `asked` names,
    /// decoded with no lock held, and `plan` called when the samplers have
    /// something new to hear. Returns when the inbox closes. ⛔ Never on the
    /// audio thread or under the session's lock: it reads files.
    ///
    /// ▶ F2-4, M3's closeout round two — what it was:
    /// - **every batch waiting merged, repeats and all**, and each copy looked
    ///   at on disk; now each source once, and a file that failed looked at
    ///   again only [`RETRY_FAILED`] later (or at once on a new path);
    /// - **every batch worked through whole**, a project switched away from
    ///   included; now ⛔ **the newest batch is the whole truth** — a plan
    ///   names everything cold — and replaces what is left of an older one
    ///   between files;
    /// - **one plan after the whole batch**, so a dozen long files were heard
    ///   only once the last was read; now a plan at most every [`REPLAN`] as
    ///   it goes, and one at the end for what is left;
    /// - **a panic killed the thread**, and every later request was dropped in
    ///   silence; now a decoder or a plan that panics is said and survived.
    pub fn work(&self, asked: &Receiver<Vec<Wanted>>, mut plan: impl FnMut()) {
        self.work_with(asked, &sample_from_path, &mut plan);
    }

    /// [`Self::work`] with its decoder named — a test's own.
    fn work_with(&self, asked: &Receiver<Vec<Wanted>>, decode: Decode<'_>, plan: &mut dyn FnMut()) {
        while let Ok(first) = asked.recv() {
            let mut batch = newest(first, asked);
            // ⚠ Kept across a newer batch: what this pass looked at is in the
            // cache now — decoded, or failed and inside its wait.
            let mut seen = HashSet::new();
            let mut owed = false;
            let mut planned = Instant::now();
            let mut at = 0;
            while let Some(each) = batch.get(at) {
                at += 1;
                if seen.insert(each.id) {
                    owed |= self.warm_one(each, RETRY_FAILED, decode);
                }
                if owed && planned.elapsed() >= REPLAN {
                    replan(plan);
                    owed = false;
                    planned = Instant::now();
                }
                if let Ok(newer) = asked.try_recv() {
                    batch = newest(newer, asked);
                    at = 0;
                }
            }
            if owed {
                replan(plan);
            }
        }
    }

    /// ⛔ **Let go of every file no device in `project` plays** (S4-2).
    /// Answers the audio let go, so the caller drops it after its own lock is
    /// given back — freeing two minutes of audio is not work for under the
    /// session's. ⚠ Undoing a clear asks for the file again, and [`Self::warm`]
    /// reads it back.
    #[must_use]
    pub fn keep_only(&self, project: &Project) -> Vec<Arc<SampleData>> {
        let named: std::collections::HashSet<AudioSourceId> = project
            .tracks()
            .into_iter()
            .flat_map(|track| &track.chain.devices)
            .flat_map(|device| device.samples.iter().flatten().copied())
            .collect();
        let mut evicted = Vec::new();
        self.held().retain(|id, held| {
            if named.contains(id) {
                return true;
            }
            if let Held::Decoded(sample) = held {
                evicted.push(Arc::clone(sample));
            }
            false
        });
        evicted
    }
}

/// ⛔ The files `device`'s slots name that `held` does not hold decoded, each
/// once, added to `wanted` — no disk.
fn name_cold(
    held: &HashMap<AudioSourceId, Held>,
    project: &Project,
    device: &Device,
    wanted: &mut Vec<Wanted>,
) {
    for id in device.samples.iter().flatten() {
        if matches!(held.get(id), Some(Held::Decoded(_)))
            || wanted.iter().any(|each| each.id == *id)
        {
            continue;
        }
        if let Some(path) = project
            .audio_source(*id)
            .and_then(|source| source.path.clone())
        {
            wanted.push(Wanted { id: *id, path });
        }
    }
}

/// A decoder — [`sample_from_path`], or a test's own.
type Decode<'a> = &'a dyn Fn(&Path) -> Result<Arc<SampleData>, String>;

/// ⛔ The newest batch waiting, `first` if none came after it — the sample
/// worker's whole truth (F2-4).
fn newest(first: Vec<Wanted>, asked: &Receiver<Vec<Wanted>>) -> Vec<Wanted> {
    let mut batch = first;
    while let Ok(newer) = asked.try_recv() {
        batch = newer;
    }
    batch
}

/// ⛔ The worker's `plan`, survived if it panics — said on the console, and
/// the next batch plans again.
fn replan(plan: &mut dyn FnMut()) {
    if std::panic::catch_unwind(AssertUnwindSafe(plan)).is_err() {
        eprintln!("⛔ the sample worker's plan panicked; the worker carries on");
    }
}

/// ⛔ **The one cache the app plans from.** ⚠ A test of the cache's own rules
/// makes one of its own, so letting go in one test never empties another's.
pub fn shared() -> &'static SampleCache {
    static CACHE: OnceLock<SampleCache> = OnceLock::new();
    CACHE.get_or_init(SampleCache::default)
}

/// ⛔ **A file decoded for a source**, kept in the app's cache for every plan
/// after. ⚠ Called once the gesture that put it on a slot has LANDED (S4-3) —
/// [`Prepared::kept`] is what to call it with.
pub fn remember(id: AudioSourceId, sample: Arc<SampleData>) {
    shared().remember(id, sample);
}

/// ⛔⛔ **WHAT A DEVICE'S SLOTS HOLD, DECODED NOW — ITS OWN FILES WARMED
/// FIRST** — for an offline render of one device, a MIDI clip converted to
/// audio (F2-13, M3's closeout round two), as [`crate::mixer::hear_every_file`]
/// is for a whole song. ⛔ **Never under the session's lock, on the window's
/// thread or on the audio thread**: it reads files.
#[must_use]
pub fn warmed_slots(project: &Project, device: &Device) -> Vec<Option<Arc<SampleData>>> {
    let cache = shared();
    let cold = cache.wanted_of(project, device);
    if !cold.is_empty() {
        let _ = cache.warm(&cold);
    }
    cache.decoded_slots(project, device)
}

/// ⛔ **What a device's slots hold, decoded** — [`SampleCache::decoded_slots`]
/// of the app's one cache.
#[must_use]
pub fn decoded_slots(project: &Project, device: &Device) -> Vec<Option<Arc<SampleData>>> {
    shared().decoded_slots(project, device)
}

/// ⛔ **How many files fit on `device` from `slot`** — R4-5, M3's closeout:
/// asked BEFORE *Add samples…* opens its dialog, so a device or a slot that is
/// not there is refused before the producer picks anything, and only the files
/// that fit are read.
///
/// # Errors
/// No such track, device or slot, or a device that plays no files.
pub fn room(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    slot: usize,
) -> Result<usize, EditError> {
    let (_, _, spec) = sampler(project, track, device)?;
    if slot >= spec.samples.len() {
        return Err("that device has no such slot".to_owned());
    }
    Ok(spec.samples.len() - slot)
}

/// The stock sampler `device` on `track`: the track, the device and its spec —
/// or a sentence.
fn sampler(
    project: &Project,
    track: TrackId,
    device: DeviceId,
) -> Result<(&Track, &Device, &'static wavelyne_dsp::device::DeviceSpec), EditError> {
    let held = project
        .track(track)
        .ok_or_else(|| "there is no such track".to_owned())?;
    let found = held
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .ok_or_else(|| "that device is not on this track".to_owned())?;
    let DeviceKind::Stock { type_id } = &found.kind else {
        return Err("only Wavelyne's own samplers take a file here".to_owned());
    };
    let spec = wavelyne_dsp::registry::find(type_id)
        .ok_or_else(|| "that device is not in this build".to_owned())?;
    if spec.samples.is_empty() {
        return Err("that device plays no files".to_owned());
    }
    Ok((held, found, spec))
}

/// ⛔ **The file on slot `slot` of `device`**, by the name the project keeps
/// for it — `None` for an empty slot. What a sampler's face and the drum
/// grid's pad rows both show.
#[must_use]
pub fn file_on(project: &Project, device: &Device, slot: usize) -> Option<String> {
    device
        .samples
        .get(slot)
        .copied()
        .flatten()
        .and_then(|id| project.audio_source(id))
        .map(|source| source.name.clone())
}

/// ⛔ **A device's slots, as its face shows them** — each named by its spec,
/// with the file on it.
///
/// # Errors
/// No such track or device, or a device that plays no files.
pub fn slots_view(
    project: &Project,
    track: TrackId,
    device: DeviceId,
) -> Result<Vec<DeviceSampleSlot>, EditError> {
    let (_, device, spec) = sampler(project, track, device)?;
    Ok(spec
        .samples
        .iter()
        .enumerate()
        .map(|(at, slot)| DeviceSampleSlot {
            slot: u32::try_from(at).unwrap_or(u32::MAX),
            id: slot.id.to_owned(),
            file: file_on(project, device, at),
        })
        .collect())
}

/// ⛔ **A file read and ready for a slot** — its project record and its
/// audio, made before the session is locked ([`prepare`]).
#[derive(Clone, Debug)]
pub struct Prepared {
    /// What the project keeps of it.
    pub source: AudioSource,
    /// Its audio, decoded.
    pub decoded: Arc<SampleData>,
}

impl Prepared {
    /// ⛔ **Its source and its audio, for the cache** — handed to [`remember`]
    /// once the gesture that put it on a slot has landed, never before (S4-3).
    #[must_use]
    pub fn kept(&self) -> (AudioSourceId, Arc<SampleData>) {
        (self.source.id, Arc::clone(&self.decoded))
    }
}

/// ⛔⛔ **A FILE, SCANNED AND DECODED FOR A SLOT** — off the session lock and
/// off the audio thread. ⛔ A file that ends before its header says is refused,
/// as an import is. ⚠ **Imported, never recorded**: a producer's own file is
/// as likely a bought sample as anything, and a room never sends one.
///
/// ⛔ `sample_from_path(` and `scan(` are what reach the disk; the command
/// that takes a path from the page checks it first.
///
/// # Errors
/// A sentence the face can show.
pub fn prepare(path: &Path) -> Result<Prepared, EditError> {
    let peaks = wavelyne_explorer::peaks::scan(path).map_err(|error| error.to_string())?;
    if peaks.truncated {
        return Err("that file ends before its own header says it should".to_owned());
    }
    let decoded = sample_from_path(path)?;
    let name = path.file_stem().map_or_else(
        || "Sample".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    Ok(Prepared {
        // ⚠ The drop's own record of an imported file — one record, two doors.
        source: crate::drop::imported_source(path, name, &peaks),
        decoded,
    })
}

/// ⛔⛔ **FILES ONTO SLOTS, ONE UNDO STEP** — TASK-380D.
///
/// ⛔ The files go on the slots in order from `slot`, as many as the device
/// has room for (a file past its last slot is left off); every source and the
/// device's slots are one gesture. ⚠ On the drum machine, a pad already
/// shaped is pointed at its file in the same step, its envelope and filter
/// kept.
///
/// ⛔ **Nothing is put in the cache here** (S4-3, M3's closeout): a gesture
/// planned is not a gesture landed, and a refused commit left its file in the
/// cache with nothing naming it. The caller keeps each file's audio
/// ([`Prepared::kept`] → [`remember`]) once the commit has gone through.
///
/// # Errors
/// A sentence the face can show.
pub fn assign_gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    slot: usize,
    files: Vec<Prepared>,
) -> Result<Gesture, EditError> {
    let (held, found, spec) = sampler(project, track, device)?;
    if slot >= spec.samples.len() {
        return Err("that device has no such slot".to_owned());
    }
    if files.is_empty() {
        return Err("no file was chosen".to_owned());
    }
    let mut slots = found.samples.clone();
    let mut edits = Vec::new();
    let mut shaped = Vec::new();
    for (at, file) in (slot..spec.samples.len()).zip(files) {
        if slots.len() <= at {
            slots.resize(at + 1, None);
        }
        slots[at] = Some(file.source.id);
        edits.extend(wavelyne_project::ops::add_audio_source(file.source).1);
        shaped.push(at);
    }
    let set = wavelyne_project::chain::set_device_samples(held, device, slots)
        .ok_or_else(|| "that device cannot take those files".to_owned())?;
    edits.push(set);
    edits.extend(pads_on_their_files(held, found, &shaped)?);
    Ok((OpKind::EditDeviceParam, edits))
}

/// ⛔ **A slot emptied, one undo step.** The source stays in the project, as a
/// clip's does when it is deleted — undo puts it back on the slot.
///
/// # Errors
/// No such track, device or slot.
pub fn clear_gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    slot: usize,
) -> Result<Gesture, EditError> {
    let (held, found, spec) = sampler(project, track, device)?;
    if slot >= spec.samples.len() {
        return Err("that device has no such slot".to_owned());
    }
    let mut slots = found.samples.clone();
    if let Some(each) = slots.get_mut(slot) {
        *each = None;
    }
    let set = wavelyne_project::chain::set_device_samples(held, device, slots)
        .ok_or_else(|| "that device cannot change that slot".to_owned())?;
    Ok((OpKind::EditDeviceParam, vec![set]))
}

/// ⛔ **A drum machine's shaped pads, pointed at the files put on them** —
/// each one's layers become its one file, its envelope, tune, filter and pan
/// kept. ⚠ An unshaped pad plays its file already, and another device needs
/// nothing.
fn pads_on_their_files(
    track: &Track,
    device: &Device,
    slots: &[usize],
) -> Result<Vec<wavelyne_project::op::Edit>, EditError> {
    let Some(mut pads) = crate::drumpads::pads_of(device) else {
        return Ok(Vec::new());
    };
    let mut changed = false;
    for pad in pads
        .pads
        .iter_mut()
        .filter(|pad| slots.contains(&usize::from(pad.pad)))
    {
        if pad.layers.len() == 1 && pad.layers[0].sample == SampleJson::Slot {
            continue;
        }
        pad.layers = vec![LayerJson {
            sample: SampleJson::Slot,
            gain_db: 0.0,
            pan: 0.0,
            tune: 0.0,
            start_ms: 0.0,
            vel_lo: 1,
            vel_hi: 127,
            edits: wavelyne_dsp::devices::drums::EditsJson::default(),
        }];
        changed = true;
    }
    if !changed {
        return Ok(Vec::new());
    }
    Ok(crate::drumpads::set_pads(track, device.id, &pads)?.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::device::{Block, Context, NoteMessage, TimedNote};
    use wavelyne_project::track::{DeviceChain, TrackKind};
    use wavelyne_project::{ops, AuthorId};

    const RATE: f64 = 48_000.0;
    const BLOCK: usize = 128;

    thread_local! {
        /// How many times [`stamp`] looked at a file, on this thread — F2-4's
        /// measure of a flood.
        pub(super) static LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// Looks counted from here.
    fn looks_from_now() {
        LOOKS.with(|looks| looks.set(0));
    }

    /// Looks since [`looks_from_now`].
    fn looks() -> usize {
        LOOKS.with(std::cell::Cell::get)
    }

    /// A source whose file is not there.
    fn missing(name: &str) -> Wanted {
        Wanted {
            id: AudioSourceId::new(),
            path: std::env::temp_dir()
                .join(format!("wavelyne-f24-{name}-{}.wav", std::process::id()))
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// ⛔⛔ **F2-4 — A MISSING FILE ASKED FOR TEN THOUSAND TIMES IS LOOKED AT
    /// ONCE.** ▶ Every plan names every file that failed, the worker merged
    /// every batch waiting without taking out the repeats, and each copy was
    /// looked at on disk: 800 missing files under a five-second fader drag was
    /// some 200,000 metadata calls.
    #[test]
    fn a_missing_file_asked_for_ten_thousand_times_is_looked_at_once() {
        let cache = SampleCache::default();
        let asked = vec![missing("flood"); 10_000];
        looks_from_now();
        assert!(!cache.warm(&asked), "a missing file decoded");
        let looked = looks();
        assert_eq!(
            looked, 1,
            "⛔ one missing file asked for 10,000 times was looked at {looked} times"
        );
    }

    /// ⛔⛔ **F2-4 — THE WORKER LOOKS AT A FAILURE AGAIN ONLY AFTER A WHILE —
    /// OR AT ONCE WHEN ITS PATH CHANGES.** ▶ Each plan's batch looked at every
    /// failed file again.
    #[test]
    fn the_worker_looks_at_a_failure_again_only_after_a_while() {
        let cache = SampleCache::default();
        let gone = missing("again");
        let wait = std::time::Duration::from_secs(60);
        looks_from_now();
        assert!(!cache.warm_within(std::slice::from_ref(&gone), wait, &sample_from_path));
        assert!(!cache.warm_within(std::slice::from_ref(&gone), wait, &sample_from_path));
        let looked = looks();
        assert_eq!(
            looked,
            1,
            "⛔ a failure was looked at again {} time(s) inside its wait",
            looked - 1
        );
        let relinked = Wanted {
            id: gone.id,
            path: missing("relinked").path,
        };
        assert!(!cache.warm_within(&[relinked], wait, &sample_from_path));
        assert_eq!(
            looks(),
            2,
            "⛔ a source relinked elsewhere was not tried at once"
        );
    }

    /// A decoder that records what it was asked, plays every path but the
    /// ones it is told are gone, and takes `slow` over each.
    fn recording(
        log: &Arc<Mutex<Vec<String>>>,
        gone: &'static [&'static str],
        slow: std::time::Duration,
    ) -> impl Fn(&Path) -> Result<Arc<SampleData>, String> {
        let log = Arc::clone(log);
        move |path: &Path| {
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            std::thread::sleep(slow);
            if name == "panics" {
                panic!("a decoder that panics");
            }
            log.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("decoded {name}"));
            if gone.contains(&name.as_str()) {
                Err("gone".to_owned())
            } else {
                Ok(Arc::new(SampleData::silent(16, RATE)))
            }
        }
    }

    /// A source at a path named `name`, there or not.
    fn named(name: &str) -> Wanted {
        Wanted {
            id: AudioSourceId::new(),
            path: format!("{name}.wav"),
        }
    }

    /// ⛔⛔ **F2-4 — THE NEWEST BATCH IS THE WHOLE TRUTH.** ▶ Every batch
    /// waiting was merged and worked through whole: a project switched away
    /// from waited behind the old one's decodes, files nothing named any more
    /// among them.
    #[test]
    fn the_worker_works_only_the_newest_batch() {
        let cache = SampleCache::default();
        let log = Arc::new(Mutex::new(Vec::new()));
        let decode = recording(&log, &["a", "b"], std::time::Duration::ZERO);
        let (inbox, asked) = std::sync::mpsc::channel();
        let _ = inbox.send(vec![named("a"), named("b")]);
        let _ = inbox.send(vec![named("c")]);
        drop(inbox);
        let mut plans = 0;
        cache.work_with(&asked, &decode, &mut || plans += 1);
        let decoded = log.lock().unwrap_or_else(PoisonError::into_inner).clone();
        assert_eq!(
            decoded,
            ["decoded c"],
            "⛔ the worker decoded files only an older batch named"
        );
        assert_eq!(plans, 1);
    }

    /// ⛔⛔ **F2-4 — A DECODE THAT PANICS DOES NOT STOP THE WORKER.** ▶ A
    /// panic killed the thread, and every later request was dropped in silence
    /// (`warm_soon` ignores a send that fails): no sampler on any project
    /// heard a cold file again until a restart.
    #[test]
    fn a_decode_that_panics_does_not_stop_the_worker() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let worked = {
            let log = Arc::clone(&log);
            std::thread::spawn(move || {
                let cache = SampleCache::default();
                let decode = recording(&log, &[], std::time::Duration::ZERO);
                let (inbox, asked) = std::sync::mpsc::channel();
                let _ = inbox.send(vec![named("panics"), named("after")]);
                drop(inbox);
                let mut plans = 0;
                cache.work_with(&asked, &decode, &mut || plans += 1);
                plans
            })
            .join()
        };
        assert!(
            worked.is_ok(),
            "⛔ a decode that panicked took the worker with it"
        );
        assert_eq!(
            log.lock().unwrap_or_else(PoisonError::into_inner).clone(),
            ["decoded after"],
            "⛔ the file after the panic was never decoded"
        );
        assert_eq!(worked.ok(), Some(1), "the decoded file asked for no plan");
    }

    /// ⛔⛔ **F2-4 — THE WORKER PLANS AGAIN AS IT GOES, NOT ONLY AT THE END.**
    /// ▶ A batch was decoded whole before one plan, so a project opening with
    /// a dozen long files heard none of them until the last was read.
    #[test]
    fn the_worker_plans_again_while_it_works() {
        let cache = SampleCache::default();
        let log = Arc::new(Mutex::new(Vec::new()));
        let decode = recording(&log, &[], std::time::Duration::from_millis(300));
        let (inbox, asked) = std::sync::mpsc::channel();
        let _ = inbox.send(vec![named("first"), named("second")]);
        drop(inbox);
        let planned = Arc::clone(&log);
        cache.work_with(&asked, &decode, &mut || {
            planned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push("plan".to_owned());
        });
        let order = log.lock().unwrap_or_else(PoisonError::into_inner).clone();
        assert_eq!(
            order.get(..2),
            Some(&["decoded first".to_owned(), "plan".to_owned()][..]),
            "⛔ the first file was not heard until the whole batch was read: {order:?}"
        );
    }

    /// A mono float `.wav` of a 440 Hz tone at half scale, `frames` long.
    fn tone(name: &str, frames: u32) -> std::path::PathBuf {
        tone_at(name, frames, 48_000)
    }

    /// [`tone`] with a header that claims `rate`.
    fn tone_at(name: &str, frames: u32, rate: u32) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("wavelyne-380d-{name}.wav"));
        let data = frames * 4;
        let mut bytes = Vec::with_capacity(44 + data as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&3_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&rate.wrapping_mul(4).to_le_bytes());
        bytes.extend_from_slice(&4_u16.to_le_bytes());
        bytes.extend_from_slice(&32_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        for frame in 0..frames {
            #[allow(clippy::cast_possible_truncation)]
            let sample =
                (0.5 * (std::f64::consts::TAU * 440.0 * f64::from(frame) / RATE).sin()) as f32;
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        if let Err(error) = std::fs::write(&path, bytes) {
            panic!("the fixture did not write: {error}");
        }
        path
    }

    /// A project with one MIDI track holding `type_id`.
    fn with(type_id: &str) -> (Project, TrackId, DeviceId) {
        let mut project = Project::new(AuthorId::nil(), "Samplers", 0);
        let mut track = Track::new(TrackKind::Midi, "Sampler");
        let device = crate::plugins::device_from(
            crate::plugins::stock_descriptor(type_id)
                .unwrap_or_else(|| panic!("{type_id} is not on the roster")),
        );
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        let track_id = track.id;
        if project.commit(ops::add_track(track), 1).is_err() {
            panic!("the track did not land");
        }
        (project, track_id, id)
    }

    /// The device as the project holds it.
    fn held(project: &Project, track: TrackId, device: DeviceId) -> Device {
        project
            .track(track)
            .and_then(|found| found.chain.devices.iter().find(|each| each.id == device))
            .cloned()
            .unwrap_or_else(|| panic!("the device went away"))
    }

    /// The peak of what `type_id` plays for `note` over a tenth of a second,
    /// built and handed its slots as the rack hands them: `decoded_slots`, the
    /// app's own decode of the project's files.
    fn heard(type_id: &str, slots: &[Option<Arc<SampleData>>], note: u8) -> f64 {
        let Some(mut device) = wavelyne_dsp::registry::build(type_id, RATE, BLOCK) else {
            panic!("{type_id} did not build");
        };
        for (slot, sample) in slots.iter().enumerate() {
            device.load_sample(slot, sample.clone());
        }
        let mut peak = 0.0_f64;
        let mut buffer = vec![0.0_f64; 2 * BLOCK];
        for block_at in 0..40 {
            let notes = if block_at == 0 {
                vec![TimedNote {
                    frame: 0,
                    message: NoteMessage::on(note, 1.0),
                }]
            } else {
                Vec::new()
            };
            buffer.fill(0.0);
            let mut block = Block::split_with_notes(
                &mut buffer,
                &notes,
                Context {
                    sample_rate: RATE,
                    ..Context::default()
                },
            );
            device.process(&mut block);
            peak = buffer
                .iter()
                .fold(peak, |most, sample| most.max(sample.abs()));
        }
        peak
    }

    /// ⛔⛔ **A FILE ASSIGNED IN THE APP REACHES EACH SAMPLER AND SOUNDS**:
    /// Wavelyne Sampler, Wavelyne Multisampler, Wavelyne Drum Sampler and Wavelyne Granular Player, each silent before. The file goes
    /// through the app's own door (`prepare`, `assign_gesture`, the project's
    /// op) and comes back through the decode the projection hands the rack.
    #[test]
    fn a_file_assigned_in_the_app_sounds_in_every_sampler() {
        let path = tone("tone", 24_000);
        // ⚠ Wavelyne Multisampler's first slot is its lowest zone's first alternate (eight key
        // bands across the keyboard by default), so it is struck there.
        for (type_id, note) in [
            ("sampler", 60),
            ("multisampler", 8),
            ("drum_sampler", 60),
            ("granular_player", 60),
        ] {
            let (mut project, track, device) = with(type_id);
            let silent = heard(type_id, &[], note);
            assert!(silent < 1e-6, "{type_id} sounded with no file: {silent}");
            let file = prepare(&path).unwrap_or_else(|error| panic!("{error}"));
            let (id, decoded) = file.kept();
            let gesture = assign_gesture(&project, track, device, 0, vec![file])
                .unwrap_or_else(|error| panic!("{type_id}: {error}"));
            if project.commit(gesture, 2).is_err() {
                panic!("{type_id}: the file did not land");
            }
            // ⚠ Kept once the gesture has landed, as the app keeps it (S4-3).
            remember(id, decoded);
            let slots = decoded_slots(&project, &held(&project, track, device));
            assert!(
                slots.first().is_some_and(Option::is_some),
                "{type_id}: the slot holds nothing after the file was put on it"
            );
            let loud = heard(type_id, &slots, note);
            assert!(
                loud > 0.01,
                "⛔ {type_id} is silent with the app's file on it: {loud}"
            );
        }
    }

    /// ⛔ **The drum machine's pad plays the file put on it**: a shaped pad is
    /// pointed at its file in the same step, so the kit's own sound gives way.
    #[test]
    fn a_file_on_a_drum_machine_pad_is_what_the_pad_plays() {
        let path = tone("pad", 24_000);
        let (mut project, track, device) = with("drum_machine");
        let file = prepare(&path).unwrap_or_else(|error| panic!("{error}"));
        let (id, decoded) = file.kept();
        let gesture = assign_gesture(&project, track, device, 0, vec![file])
            .unwrap_or_else(|error| panic!("{error}"));
        if project.commit(gesture, 2).is_err() {
            panic!("the file did not land");
        }
        remember(id, decoded);
        let machine = held(&project, track, device);
        let slots = decoded_slots(&project, &machine);
        let kit = heard("drum_machine", &[], 36);
        let filed = heard("drum_machine", &slots, 36);
        assert!(filed > 0.01, "the pad is silent with its file");
        assert!(
            (filed - kit).abs() > 1e-3,
            "⛔ the pad still plays the kit kick ({kit}) with a file on it ({filed})"
        );
        let view = slots_view(&project, track, device).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(view[0].file.as_deref(), Some("wavelyne-380d-pad"));
    }

    /// An Wavelyne Sampler with the file at `path` on its slot, committed. ⚠ The tests
    /// that use it hold a cache of their own, cold — as a project opened from
    /// disk finds the app's.
    fn sampler_with(path: &Path) -> (Project, TrackId, DeviceId, AudioSourceId) {
        let (mut project, track, device) = with("sampler");
        let file = prepare(path).unwrap_or_else(|error| panic!("{error}"));
        let id = file.source.id;
        let gesture = assign_gesture(&project, track, device, 0, vec![file])
            .unwrap_or_else(|error| panic!("{error}"));
        if project.commit(gesture, 2).is_err() {
            panic!("the file did not land");
        }
        (project, track, device, id)
    }

    /// ⛔⛔ **R4-1 — NO FILE IS DECODED UNDER THE SESSION'S LOCK.** ▶ The
    /// projection decoded a cold file where it stood — under the session's,
    /// the mixer's and the projection's locks — so a project opened with long
    /// WAVs on its samplers held every session user for seconds. The
    /// projection reads the cache only; [`SampleCache::warm`] decodes, off
    /// every lock, and the plan after it hears the file.
    #[test]
    fn a_cold_file_is_silent_until_it_is_warmed_off_the_lock() {
        let path = tone("cold", 4_800);
        let (project, track, device, _) = sampler_with(&path);
        let cache = SampleCache::default();
        let sampler = held(&project, track, device);
        assert!(
            cache
                .decoded_slots(&project, &sampler)
                .first()
                .is_some_and(Option::is_none),
            "⛔ the projection decoded a file — under the session's, the mixer's and \
             the projection's locks"
        );
        let wanted = cache.wanted(&project);
        assert_eq!(wanted.len(), 1, "the cold file is not asked for");
        assert!(cache.warm(&wanted), "the file did not decode");
        assert!(
            cache
                .decoded_slots(&project, &sampler)
                .first()
                .is_some_and(Option::is_some),
            "⛔ warmed, and still silent"
        );
        assert!(
            cache.wanted(&project).is_empty(),
            "a warm file is asked for again"
        );
    }

    /// ⛔⛔ **R4-1's SECOND ROUND — A FILE ANOTHER PASS WARMED STILL ASKS FOR
    /// A PLAN.** ▶ An offline render warms the cache on its own thread
    /// (`mixer::hear_every_file`). The worker, handed the same cold file a
    /// moment before by the plan that missed it, found it decoded, answered
    /// "nothing new" and never planned again — so the session went on playing
    /// that sampler silent until some unrelated edit reprojected.
    #[test]
    fn a_file_another_pass_warmed_still_asks_for_a_plan() {
        let path = tone("raced", 4_800);
        let (project, ..) = sampler_with(&path);
        let cache = SampleCache::default();
        // ⚠ What the plan that found it cold handed the worker.
        let asked = cache.wanted(&project);
        assert_eq!(asked.len(), 1, "the cold file is not asked for");
        // ⚠ An export's own warm, on its own thread, first.
        assert!(
            cache.warm(&cache.wanted(&project)),
            "the export's warm did not decode"
        );
        assert!(
            cache.warm(&asked),
            "⛔ the worker's batch, warmed by another pass meanwhile, answered nothing to \
             plan — the session's mixer keeps the sampler silent"
        );
    }

    /// ⛔ **S4-2 — A FILE THAT COULD NOT BE READ IS TRIED AGAIN WHEN IT
    /// CHANGES.** ▶ A failure was kept for the life of the process, so a file
    /// restored or relinked stayed silent until Wavelyne restarted.
    #[test]
    fn a_file_that_could_not_be_read_is_tried_again_when_it_comes_back() {
        let path = tone("back", 4_800);
        let (project, ..) = sampler_with(&path);
        let cache = SampleCache::default();
        if let Err(error) = std::fs::remove_file(&path) {
            panic!("the fixture did not go: {error}");
        }
        let wanted = cache.wanted(&project);
        assert!(!cache.warm(&wanted), "a missing file decoded");
        let _ = tone("back", 9_600);
        let again = cache.wanted(&project);
        assert_eq!(
            again.len(),
            1,
            "⛔ a file that could not be read once is never tried again"
        );
        assert!(cache.warm(&again), "⛔ the restored file did not decode");
    }

    /// ⛔ **S4-2 — A FILE NO DEVICE PLAYS IS LET GO.** ▶ The cache never let
    /// go of anything: every file ever put on a slot — cleared, undone — stayed
    /// decoded for the life of the process (up to two minutes of audio each).
    #[test]
    fn a_file_no_device_plays_is_let_go() {
        let path = tone("gone", 4_800);
        let (mut project, track, device, id) = sampler_with(&path);
        let cache = SampleCache::default();
        assert!(
            cache.warm(&cache.wanted(&project)),
            "the file did not decode"
        );
        assert!(
            cache.keep_only(&project).is_empty(),
            "⛔ a file its slot still plays was let go"
        );
        assert!(cache.holds(id));
        let gesture =
            clear_gesture(&project, track, device, 0).unwrap_or_else(|error| panic!("{error}"));
        if project.commit(gesture, 3).is_err() {
            panic!("the slot did not clear");
        }
        let evicted = cache.keep_only(&project);
        assert_eq!(
            evicted.len(),
            1,
            "⛔ a file no device plays is held for the life of the process"
        );
        assert!(!cache.holds(id));
    }

    /// ⛔ **S4-3 — A FILE IS KEPT ONLY ONCE ITS GESTURE HAS LANDED.** ▶ The
    /// plan put the file in the app's cache before the commit, so a refused
    /// commit left it there with nothing naming it.
    #[test]
    fn a_gesture_that_never_landed_leaves_nothing_in_the_cache() {
        let path = tone("refused", 4_800);
        let (project, track, device) = with("sampler");
        let file = prepare(&path).unwrap_or_else(|error| panic!("{error}"));
        let id = file.source.id;
        let _never_committed = assign_gesture(&project, track, device, 0, vec![file])
            .unwrap_or_else(|error| panic!("{error}"));
        assert!(
            !shared().holds(id),
            "⛔ a gesture that never landed left its file in the cache"
        );
    }

    /// ⛔ **R4-5 — *ADD SAMPLES…* PREPARES ONLY WHAT FITS.** ▶ Every picked
    /// file was scanned and decoded before the ones past the last slot were
    /// dropped, and a bad device or slot was found only after the dialog.
    #[test]
    fn add_samples_knows_its_room_before_the_dialog() {
        let (project, track, device) = with("sampler");
        assert_eq!(
            room(&project, track, device, 0),
            Ok(1),
            "⛔ Wavelyne Sampler has one slot"
        );
        let (bench, kit, machine) = with("drum_machine");
        assert_eq!(
            room(&bench, kit, machine, 14),
            Ok(2),
            "⛔ two pads from the fifteenth"
        );
        assert!(
            room(&bench, kit, machine, 16).is_err(),
            "⛔ a slot past the last"
        );
        let (effect, track, compressor) = with("compressor");
        assert!(
            room(&effect, track, compressor, 0).is_err(),
            "⛔ a device that plays no files"
        );
        assert_eq!(left_off(0), None);
        assert!(left_off(3).is_some_and(|said| said.starts_with("3 files")));
    }

    /// ⛔ **R4-10 — A HEADER'S RATE IS BOUNDED.** ▶ `MAX_SECONDS` is seconds
    /// at the file's own rate, so a header claiming `u32::MAX` Hz turned the
    /// two-minute bound into none.
    #[test]
    fn a_header_claiming_a_rate_past_768_khz_is_refused() {
        let path = tone_at("rate", 480, u32::MAX);
        assert!(
            sample_from_path(&path).is_err(),
            "⛔ a {} Hz header was read",
            u32::MAX
        );
        let fine = tone_at("rate-fine", 480, 768_000);
        assert!(sample_from_path(&fine).is_ok(), "768 kHz is a real rate");
    }

    /// ⛔ **One undo step each way**: the file and its source land together,
    /// and a cleared slot is empty while the source stays for undo.
    #[test]
    fn a_file_on_a_slot_is_one_step_and_clears_in_one() {
        let path = tone("step", 4_800);
        let (mut project, track, device) = with("sampler");
        let file = prepare(&path).unwrap_or_else(|error| panic!("{error}"));
        let (_, edits) = assign_gesture(&project, track, device, 0, vec![file])
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(edits.len(), 2, "the source and the slot, one gesture");
        if project.commit((OpKind::EditDeviceParam, edits), 2).is_err() {
            panic!("the file did not land");
        }
        assert!(
            held(&project, track, device).samples[0].is_some(),
            "the slot was not set"
        );
        let gesture =
            clear_gesture(&project, track, device, 0).unwrap_or_else(|error| panic!("{error}"));
        if project.commit(gesture, 3).is_err() {
            panic!("the slot did not clear");
        }
        assert_eq!(held(&project, track, device).samples, vec![None]);
        let again = prepare(&path).unwrap_or_else(|error| panic!("{error}"));
        assert!(
            assign_gesture(&project, track, device, 9, vec![again]).is_err(),
            "a slot past the one Wavelyne Sampler has"
        );
    }
}
