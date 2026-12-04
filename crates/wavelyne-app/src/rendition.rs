//! ⛔⛔ **A CLIP'S RENDITION: WHAT A MOVED OR STRETCHED CLIP SOUNDS LIKE** — TASK-412
//! (pitch moves, PRD FR-120) and TASK-413 (warp's pitch-preserving *Stretch*, FR-121).
//!
//! # The design, and why it is this one
//!
//! ⛔ **Non-destructive, like everything in the audio editor.** A pitch move and a stretch are
//! fields on the PLACEMENT (`ClipContent::Audio::pitch_moves`, and `stretch` with its warp
//! marks); the producer's file is never touched, undo is one press, and an operation that travels
//! to a peer carries the numbers, never the audio.
//!
//! ⚠ **What is heard is worked out once, off the audio thread, and kept on disk.** TD-PSOLA and
//! WSOLA (`wavelyne_studio::pitch`, `wavelyne_studio::stretch`) are far too much work for an
//! audio block, so a clip that needs either is read from its *rendition*: its source with every
//! move laid over it, then stretched, written as a 32-bit float WAV into Wavelyne's own
//! `Renditions` folder under a hash of everything that decides its sound ([`Key`]). The same clip
//! of the same file names the same rendition, so:
//!
//! - **undo and redo** go back to a rendition already made — at once;
//! - **save and reopen** find it where it was;
//! - **a peer** in a room holding the same samples makes the same audio from the same numbers
//!   (both processors are deterministic) — and one without them hears the clip as missing, as it
//!   would anyway;
//! - **an export** makes every rendition not made yet before its first block
//!   ([`ready_every_clip`], from `bounce::render_hosted`).
//!
//! # Who reads it
//!
//! `playback::Playback::piece_of` — live playback and every offline render — asks
//! [`Renditions::lookup`], which never touches the disk: a rendition already made is read in place
//! of the file; one not made yet is queued for the background worker and the clip plays **as it
//! did before the edit** until it lands (the unmoved file; a stretch at the material's own rate).
//! ⚠ The worker asks the session, before it starts each one, whether a clip still needs it
//! ([`Renditions::needed_by`], [`needs`]), and skips one edited past.
//! The commands that make one on purpose — *Move pitch* and choosing *Stretch* — call
//! [`Renditions::ensure`] with the bar, so the producer watches it being made and hears it the
//! moment it is.
//!
//! ⛔ **Never under the session's lock, never on the audio thread**: a rendition reads a whole
//! file and runs two offline processors over it (`tests/nothing_slow_holds_the_session.rs` holds
//! `ensure` out of every `with_session`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};

use sha2::{Digest, Sha256};
use wavelyne_project::clip::{Clip, ClipContent, PitchMove};
use wavelyne_project::Project;

use crate::clipconvert::Step;

/// ⚠ **Part of every [`Key`]**: bumped when either processor changes what it makes, or the way
/// a key is worked out does, so a rendition made by an older build is made again rather than
/// played. ⚠ 2: SHA-256 over every input, the path always (425.2, ER9).
const VERSION: u32 = 2;

/// How many frames one pass of the reader and of the writer takes — a second at 48 kHz, so the
/// bar moves and the scratch stays small.
const PASS_FRAMES: usize = 48_000;

/// ⛔ **The longest material a rendition is made of: thirty minutes at the file's own rate.**
/// Each copy of a stereo half-hour at 48 kHz is 690 MB of `f32`, and a rendition holds two or
/// three at once; a `.wavelyne` is untrusted, and a source claiming ten hours would take the
/// machine's memory with it.
const MAX_SECONDS: u64 = 30 * 60;

/// ⛔ **The most audio one clip's pitch moves may work over between them: an hour at the file's
/// own rate**, twice the longest take — a move over all of it and room to correct (425.2). Each
/// move is its own pass over its span, overlapping or not, and a `.wavelyne` or a room peer may
/// hand one clip [`wavelyne_project::clip::MAX_PITCH_MOVES`] of them over a half-hour take:
/// 128 hours of TD-PSOLA on the one worker every other rendition waits behind. See [`read`].
const MAX_MOVED_SECONDS: u64 = 2 * MAX_SECONDS;

/// ⛔ **The most the `Renditions` folder holds: 4 GiB** — sixty three-minute stereo takes. See
/// [`Renditions::prune`]. ⚠ And no ONE rendition may be bigger (see [`read`]).
const MAX_FOLDER_BYTES: u64 = 4 << 30;

/// ⛔ **The most audio one rendition's WAV can say it holds**: its `data` length is 32 bits, and
/// the `RIFF` length over it is that and 36 more. A rendition past it was written whole and its
/// header saturated (`wavelyne_audio::wav::header`), so it played cut short with no word said
/// (425.2).
const MAX_WAV_DATA: u64 = 0xFFFF_FFFF - 36;

/// A rendition's header, in bytes (`wavelyne_audio::wav::header`).
const WAV_HEADER: u64 = 44;

/// ⚠ **How long a `.part` another process left may lie untouched before it is taken for a
/// crash's** — see [`Renditions::prune`]. A maker writes its part a second of audio at a time and
/// only once the audio is worked out, so one an hour old has nobody writing it.
const STALE_PART: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// ⛔ **What names a rendition**: the first 128 bits of a SHA-256 over the source's content hash
/// and its path, its length, rate and channels, the moves, the stretch and [`VERSION`] — each
/// field of any length after its length.
///
/// ⛔⛔ **Cryptographic, because every input is what a `.wavelyne` SAYS** (425.2, ER9). The
/// folder is shared and [`Renditions::ensure`] trusts a file already there, so a name a crafted
/// project could aim — FNV-1a's, over a content hash it may borrow from another file — let it
/// plant audio another project then played. ⚠ Stable across builds and machines all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(u128);

impl Key {
    /// The file it is kept in, inside the `Renditions` folder.
    #[must_use]
    pub fn file_name(self) -> String {
        format!("{:032x}.wav", self.0)
    }

    /// ⚠ **The number the playback worker keeps for which file a stream has open** — the key
    /// itself, never zero (zero is the clip's own file).
    #[must_use]
    pub const fn handle(self) -> u128 {
        if self.0 == 0 {
            1
        } else {
            self.0
        }
    }
}

/// SHA-256, cut to a [`Key`].
struct Hasher(Sha256);

impl Hasher {
    fn new() -> Self {
        Self(Sha256::new())
    }

    fn eat(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    /// ⚠ **A field of any length, its length first**, so no two ways of cutting the same bytes
    /// into fields hash alike.
    fn field(&mut self, bytes: &[u8]) {
        self.eat(&(bytes.len() as u64).to_le_bytes());
        self.eat(bytes);
    }

    /// The digest's first sixteen bytes, read big-endian.
    fn key(self) -> Key {
        let digest = self.0.finalize();
        let mut first = [0_u8; 16];
        first.copy_from_slice(&digest[..16]);
        Key(u128::from_be_bytes(first))
    }
}

/// What names the rendition of `source` read from `path` with `moves` laid over it and
/// stretched at `rate` — see [`Key`].
fn key_of(
    source: &wavelyne_project::AudioSource,
    path: &str,
    moves: &[PitchMove],
    rate: Option<f64>,
) -> Key {
    let mut hash = Hasher::new();
    hash.eat(&VERSION.to_le_bytes());
    hash.eat(&source.sha256);
    // ⛔⛔ **The path, ALWAYS** (425.2, ER9): the content hash is what the project SAYS, and a
    // crafted one can claim a shared sample's real hash over other audio. Hashed only when the
    // hash was zero, that project named the sample's rendition — and the cache is shared. ⚠ The
    // cost is a file reached by two spellings made twice, never a wrong sound.
    hash.field(path.as_bytes());
    hash.eat(&source.frames.to_le_bytes());
    hash.eat(&source.sample_rate.to_le_bytes());
    hash.eat(&source.channels.to_le_bytes());
    // ⚠ The moves after their count, each of a fixed size.
    hash.eat(&(moves.len() as u64).to_le_bytes());
    for step in moves {
        hash.eat(&step.start_frame.to_le_bytes());
        hash.eat(&step.end_frame.to_le_bytes());
        hash.eat(&step.semitones.to_le_bytes());
        hash.eat(&step.cents.to_le_bytes());
    }
    // ⚠ Whether there is a stretch, then its rate: no stretch is never a rate of zero.
    hash.eat(&[u8::from(rate.is_some())]);
    hash.eat(&rate.map_or(0, f64::to_bits).to_le_bytes());
    hash.key()
}

/// ⛔ **Everything making one rendition needs, taken from the project in one go** — a plan
/// rather than a borrow, so the session's lock is let go of before the disk is touched.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// What names it.
    pub key: Key,
    /// ⛔ The source file — from the PROJECT, never the page, and a file on this machine.
    pub path: String,
    /// The clip's name, for a refusal.
    pub name: String,
    /// The pitch moves, in the source's frames, in order. ⚠ Empty when none moves anything.
    pub moves: Vec<PitchMove>,
    /// ⛔ **The rate a stretched clip walks its material at** (`clipwindow::stretch_rate`):
    /// source time over timeline time. The rendition is the material `1 / rate` times as long.
    pub rate: Option<f64>,
}

/// ⛔⛔ **THE RENDITION A CLIP NEEDS, OR `None`** — no move that moves anything and no stretch, a
/// clip that is not audio, or a source with no file on this machine (it plays as missing, and
/// there is nothing to make a rendition of).
///
/// ⚠ **Cheap, and touches no disk**: the playback worker asks it for every chunk it plans.
#[must_use]
pub fn plan(project: &Project, clip: &Clip) -> Option<Plan> {
    let ClipContent::Audio {
        source_id,
        ref pitch_moves,
        ..
    } = clip.content
    else {
        return None;
    };
    let moving = pitch_moves.iter().any(PitchMove::moves);
    let rate = crate::clipwindow::stretch_rate(project, clip);
    if !moving && rate.is_none() {
        return None;
    }
    let source = project.audio_source(source_id)?;
    let path = source.path.clone()?;
    // ⛔ SEC-F1: a path that is not a file on this machine is never opened.
    if !wavelyne_explorer::peaks::is_local_file(Path::new(&path)) {
        return None;
    }
    let moves = if moving {
        pitch_moves.clone()
    } else {
        Vec::new()
    };

    Some(Plan {
        key: key_of(source, &path, &moves, rate),
        path,
        name: clip.name.clone(),
        moves,
        rate,
    })
}

/// ⛔ **Whether the project still needs the rendition named by a key** — the session's answer
/// ([`Renditions::needed_by`], over [`needs`]).
type Needed = Box<dyn Fn(Key) -> bool + Send + Sync>;

/// ⚠ Tests only: told of each disk call [`Renditions::ensure`] and [`Renditions::sweep`] make —
/// `"stat"` before [`current`], `"delete"` before a rendition goes — so a test can hold one there
/// and see what waits on it.
#[cfg(test)]
type OnDisk = Box<dyn Fn(&str) + Send + Sync>;

/// ⛔ **Every rendition this machine has made or been asked for, and the worker that makes the
/// ones playback asks for.** One per process ([`shared`]); a test makes its own ([`Self::at`]).
pub struct Renditions {
    /// The `Renditions` folder, or `None` when the machine will not say where its data lives —
    /// then nothing is made, and every moved clip plays as it did before its edit.
    dir: Option<PathBuf>,
    /// ⛔ **The most the folder may hold, in bytes** ([`MAX_FOLDER_BYTES`]) — see
    /// [`Renditions::prune`].
    budget: u64,
    state: Mutex<State>,
    /// ⛔ **Told each time a sweep has deleted a file it claimed** ([`State::deleting`]) — what
    /// [`Self::ensure`] waits on before it makes a rendition a sweep is deleting.
    swept: Condvar,
    /// ⛔ **Asked before the worker starts each rendition** (425.2) — see [`Self::work`]. Unset,
    /// every one asked for is made.
    needed: OnceLock<Needed>,
    /// ⚠ Tests only — see [`OnDisk`].
    #[cfg(test)]
    on_disk: OnceLock<OnDisk>,
}

impl std::fmt::Debug for Renditions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renditions")
            .field("dir", &self.dir)
            .field("budget", &self.budget)
            .field("state", &self.state)
            .field("needed", &self.needed.get().is_some())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
struct State {
    /// Made, and where.
    ready: HashMap<Key, PathBuf>,
    /// Asked for by playback and not made yet, oldest first.
    queue: VecDeque<Plan>,
    /// ⚠ Every key queued and not dropped — so a rendition that cannot be made (an unreadable
    /// file) is tried once, not fifty times a second. ⚠ One the worker drops as no longer needed
    /// leaves it, so asked for again it is queued again.
    asked: HashSet<Key>,
    /// ⛔ **Where the renditions being made in this process right now will be**, one entry per
    /// maker (425.2) — kept from [`Renditions::prune`] from the moment a maker starts until it has
    /// marked its rendition [`Self::ready`].
    making: Vec<PathBuf>,
    /// ⛔ **The renditions a sweep has claimed and is deleting right now** — outside the lock
    /// (425.2's last batch, ER12'). Claimed only when neither ready nor being made, and
    /// [`Renditions::ensure`] waits for one to go before it takes the name: so a file is never
    /// handed out while a sweep deletes it.
    deleting: Vec<PathBuf>,
    /// Whether the background worker is running.
    working: bool,
}

impl State {
    /// ⛔ **Whether a rendition is the session's or about to be** — handed out ([`Self::ready`]) or
    /// being made ([`Self::making`]): never deleted.
    fn holds(&self, path: &Path) -> bool {
        self.ready.values().any(|held| held == path) || self.making.iter().any(|made| made == path)
    }
}

/// What the `Renditions` folder holds, as [`Renditions::prune`] found it.
struct Survey {
    /// Every byte there: the renditions and the `.part`s being written.
    total: u64,
    /// The renditions, oldest first: when each was last written, its size, where it is.
    held: Vec<(std::time::SystemTime, u64, PathBuf)>,
}

/// What a file in the `Renditions` folder is, by its name — see [`Renditions::prune`].
enum Held {
    /// A whole rendition: `<key>.wav`.
    Rendition,
    /// One being written ([`write`]'s `<key>.part-<pid>-<nanos>`), and the process writing it,
    /// when its name says.
    Part(Option<u32>),
}

impl Held {
    fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        if extension == "wav" {
            return Some(Self::Rendition);
        }
        let maker = extension.strip_prefix("part-")?;
        Some(Self::Part(
            maker.split_once('-').and_then(|(pid, _)| pid.parse().ok()),
        ))
    }
}

/// ⛔ **Whether `target` is a rendition of the source at `source` as it is now**: there, and
/// written no earlier than the source last was (425.2 — see [`Renditions::ensure`]).
///
/// ⚠ A clock either file cannot say counts for it, not against it: a cache made again for nothing
/// costs a render, never a wrong sound. ⚠ What it cannot see is a source put back with an OLDER
/// date (a copy that keeps its original's), or one changed while this session already holds its
/// rendition — [`Renditions::lookup`] never touches the disk.
fn current(target: &Path, source: &str) -> bool {
    let Ok(made) = std::fs::metadata(target) else {
        return false;
    };
    if !made.is_file() {
        return false;
    }
    let changed = std::fs::metadata(source).and_then(|meta| meta.modified());
    match (made.modified(), changed) {
        (Ok(made), Ok(changed)) => made >= changed,
        _ => true,
    }
}

/// The one per process. ⚠ Its folder is named here and made only when the first rendition is
/// written.
static SHARED: OnceLock<Arc<Renditions>> = OnceLock::new();

/// ⛔ **This process's renditions**, in `Renditions` beside the takes and the renders.
#[must_use]
pub fn shared() -> &'static Arc<Renditions> {
    SHARED
        .get_or_init(|| Renditions::at(crate::store::data_dir().map(|dir| dir.join("Renditions"))))
}

/// ⚠ **Tests only, in a binary of their own**: this process's renditions kept in `dir`, so a test
/// never writes into the producer's own data folder. Answers whether it took (the first caller
/// wins; later ones are told no).
pub fn shared_in(dir: PathBuf) -> bool {
    SHARED.set(Renditions::at(Some(dir))).is_ok()
}

impl Renditions {
    /// Renditions kept in `dir`.
    #[must_use]
    pub fn at(dir: Option<PathBuf>) -> Arc<Self> {
        Self::within(dir, MAX_FOLDER_BYTES)
    }

    /// Renditions kept in `dir`, the folder held to `budget` bytes.
    #[must_use]
    pub fn within(dir: Option<PathBuf>, budget: u64) -> Arc<Self> {
        Arc::new(Self {
            dir,
            budget,
            state: Mutex::new(State::default()),
            swept: Condvar::new(),
            needed: OnceLock::new(),
            #[cfg(test)]
            on_disk: OnceLock::new(),
        })
    }

    /// ⚠ Tests only: the disk call `what` about to be made — see [`OnDisk`].
    #[cfg(test)]
    fn disk(&self, what: &str) {
        if let Some(hook) = self.on_disk.get() {
            hook(what);
        }
    }

    /// Outside tests, nothing.
    #[cfg(not(test))]
    #[allow(clippy::unused_self)]
    #[inline]
    const fn disk(&self, _what: &str) {}

    /// ⛔ **Who says whether the project still needs a rendition** — set once, by the session
    /// (`needs` over what Play plays). Answers whether it took: the first caller wins.
    pub fn needed_by(&self, probe: impl Fn(Key) -> bool + Send + Sync + 'static) -> bool {
        self.needed.set(Box::new(probe)).is_ok()
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // ⚠ A poisoned lock is still a map of files that exist: the worker that panicked held it
        // for a lookup, never mid-write.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where the rendition named `key` is kept.
    #[must_use]
    pub fn path_of(&self, key: Key) -> Option<PathBuf> {
        self.dir.as_ref().map(|dir| dir.join(key.file_name()))
    }

    /// Whether the rendition named `key` has been made in this process.
    #[must_use]
    pub fn is_ready(&self, key: Key) -> bool {
        self.state().ready.contains_key(&key)
    }

    /// ⛔⛔ **WHERE THIS RENDITION IS, IF IT IS MADE — NEVER TOUCHING THE DISK.**
    ///
    /// The playback worker asks it under the project's lock for every chunk it plans, so it is a
    /// map lookup and nothing more. ⚠ One not made yet is handed to the background worker (once)
    /// and `None` is the answer: the clip plays as it did before the edit until it lands.
    pub fn lookup(self: &Arc<Self>, plan: &Plan) -> Option<PathBuf> {
        let mut state = self.state();
        if let Some(path) = state.ready.get(&plan.key) {
            return Some(path.clone());
        }
        if self.dir.is_some() && state.asked.insert(plan.key) {
            state.queue.push_back(plan.clone());
            if !state.working {
                let worker = Arc::clone(self);
                let started = std::thread::Builder::new()
                    .name("wavelyne-renditions".to_owned())
                    .spawn(move || worker.work());
                state.working = started.is_ok();
            }
        }
        None
    }

    /// ⛔⛔ **THE RENDITION, MADE NOW ON THIS THREAD IF IT IS NOT ALREADY** — for the commands
    /// that make one on purpose and for an export. `progress` is told each step and how far
    /// through it is (0…1).
    ///
    /// ⛔ **Never under the session's lock and never on the audio thread** — it reads a whole
    /// file and runs the processors over it.
    ///
    /// ⛔⛔ **And never asking the disk under this module's lock** — 425.2's last batch (ER12').
    /// ▶ It held the lock [`Self::lookup`] takes across two stats, and `lookup` is asked under
    /// the project's lock by the playback worker for every chunk it plans: a sleeping or network
    /// drive stalled the planner. ⛔ The rendition's name is taken under the lock
    /// (`State::making`, so no prune deletes it), asked about outside it, and marked ready
    /// under it.
    ///
    /// # Errors
    /// A sentence, in the producer's words: nowhere to keep it, the file unreadable or too long,
    /// or the disk refusing the write.
    pub fn ensure(
        &self,
        plan: &Plan,
        progress: &mut dyn FnMut(Step, f64),
    ) -> Result<PathBuf, String> {
        let target = self
            .path_of(plan.key)
            .ok_or_else(|| "there is nowhere on this machine to keep the moved audio".to_owned())?;
        {
            let mut state = self.state();
            loop {
                if let Some(path) = state.ready.get(&plan.key) {
                    return Ok(path.clone());
                }
                // ⚠ A sweep deleting this very name is waited out: the file it deletes may be
                // the one this would find current, or the one this would make.
                // ⛔ Gemini's review, B-24: and so is another maker of it (the worker, an export):
                // a second one found no current file, took the first's newly published one out of
                // the way and made it again. Waited out, the first's is `ready` above.
                if !state.deleting.contains(&target) && !state.making.contains(&target) {
                    break;
                }
                state = self
                    .swept
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            // ⛔ Kept from `prune` from here until it is marked (see `State::making`) — found
            // current below or made: a prune on another thread between the two would have
            // handed the session a path to nothing (425.2).
            state.making.push(target.clone());
        }
        // ⚠ Made before — by an earlier session, or by the worker a moment ago. A rendition is
        // only ever given its name once it is whole (see `make`), so a file there is a whole
        // one. ⛔ **But of the take AS IT WAS when it was made** (425.2): a take bounced again
        // over its own file, the same length, rate and channels, names the same rendition, and
        // a later session played the old take moved — unmoved parts and all — while every other
        // clip of it played the new one. One older than its source is made again, below.
        self.disk("stat");
        if current(&target, &plan.path) {
            let mut state = self.state();
            state.ready.insert(plan.key, target.clone());
            if let Some(at) = state.making.iter().position(|path| *path == target) {
                state.making.swap_remove(at);
            }
            drop(state);
            // ⚠ B-24: an asker waiting on this rendition takes it now.
            self.swept.notify_all();
            return Ok(target);
        }
        // ⚠ An older one is taken out of the way first: `write` leaves a file already there
        // alone, as another maker's. Only a file that IS there is taken away: one missing a
        // moment ago may be the worker's, landing now, and is the same bytes this would make.
        if target.is_file() {
            let _ = std::fs::remove_file(&target);
        }
        let made = make(plan, &target, self.budget, progress);
        {
            let mut state = self.state();
            if made.is_ok() {
                state.ready.insert(plan.key, target.clone());
            }
            if let Some(at) = state.making.iter().position(|path| *path == target) {
                state.making.swap_remove(at);
            }
        }
        // ⚠ B-24: an asker waiting on this rendition takes it, or makes it if this one failed.
        self.swept.notify_all();
        made?;
        self.prune();
        Ok(target)
    }

    /// ⛔⛔ **THE FOLDER HELD TO ITS BUDGET.** Every pitch move tried and every tempo a stretched
    /// clip has followed leaves a rendition behind — a three-minute stereo take is 69 MB each — so
    /// past [`Self::budget`] the oldest go, oldest first. ⚠ Safe because a rendition is a CACHE:
    /// any one deleted is made again from its clip the next time it is asked for. ⛔ Never one
    /// this session has made or read ([`State::ready`]): playback may have it open, and a path it
    /// was handed must stay a file — nor one being made ([`State::making`]). ⛔⛔ **Each asked
    /// under the lock** (425.2): read once before the folder was listed, one [`Self::ensure`]
    /// marked ready on another thread a moment later was deleted all the same. ⛔ **And deleted
    /// outside it** (425.2's last batch, ER12'), claimed first ([`State::deleting`]).
    ///
    /// ⛔⛔ **And the `.part`s** (425.2: they were never looked at). One a crash or a full disk
    /// left mid-write — another process's, untouched for [`STALE_PART`] — is never a rendition, so
    /// it goes whatever the budget. One being written — this process's, or another's written a
    /// moment ago — is never touched, and is counted all the same: it is on the disk.
    fn prune(&self) {
        if let Some(found) = self.survey() {
            self.sweep(found);
        }
    }

    /// What the folder holds, for [`Self::prune`] — the abandoned `.part`s swept on the way.
    fn survey(&self) -> Option<Survey> {
        let dir = self.dir.as_ref()?;
        let entries = std::fs::read_dir(dir).ok()?;
        let now = std::time::SystemTime::now();
        let mut writing: u64 = 0;
        let mut held: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Some(kind) = Held::of(&path).filter(|_| meta.is_file()) else {
                continue;
            };
            let when = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            match kind {
                Held::Rendition => held.push((when, meta.len(), path)),
                Held::Part(maker) => {
                    let abandoned = maker != Some(std::process::id())
                        && now.duration_since(when).is_ok_and(|age| age > STALE_PART);
                    if !(abandoned && std::fs::remove_file(&path).is_ok()) {
                        writing = writing.saturating_add(meta.len());
                    }
                }
            }
        }
        let total = held
            .iter()
            .fold(writing, |sum, (_, len, _)| sum.saturating_add(*len));
        held.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.2.cmp(&b.2)));
        Some(Survey { total, held })
    }

    /// The oldest renditions deleted until what [`Self::survey`] found fits the budget — each
    /// one the session holds or is making ([`State::holds`]) asked about, and claimed
    /// ([`State::deleting`]), under one hold of the lock [`Self::ensure`] marks under; ⛔ then
    /// deleted outside it, so `lookup` never waits on a delete (425.2's last batch, ER12'), and
    /// the claim let go — [`Self::ensure`] told, should it be waiting on that name.
    fn sweep(&self, found: Survey) {
        let Survey { mut total, held } = found;
        for (_, len, path) in held {
            if total <= self.budget {
                break;
            }
            {
                let mut state = self.state();
                if state.holds(&path) || state.deleting.contains(&path) {
                    continue;
                }
                state.deleting.push(path.clone());
            }
            self.disk("delete");
            let gone = std::fs::remove_file(&path).is_ok();
            {
                let mut state = self.state();
                if let Some(at) = state.deleting.iter().position(|held| *held == path) {
                    state.deleting.swap_remove(at);
                }
            }
            self.swept.notify_all();
            if gone {
                total = total.saturating_sub(len);
            }
        }
    }

    /// The background worker: every rendition playback asked for, oldest first, until the queue
    /// is empty — then it ends, and the next ask starts another.
    ///
    /// ⛔⛔ **One no clip of the project needs any more is skipped, asked before it starts**
    /// (425.2): playback hands the worker every rendition it meets, and one asked for and then
    /// edited past — a move dragged again, undone, a room peer's stream of moves, another project
    /// opened — was made all the same, in turn, each up to half an hour of audio, ahead of the one
    /// the clip plays now. ⚠ Dropped, not refused: it leaves `asked`, so playback asking for it
    /// again queues it again. ⚠ The session answers ([`Self::needed_by`]) on this thread, with no
    /// lock of this module's held.
    fn work(self: Arc<Self>) {
        loop {
            let plan = {
                let mut state = self.state();
                let Some(plan) = state.queue.pop_front() else {
                    state.working = false;
                    return;
                };
                plan
            };
            if self.needed.get().is_some_and(|needed| !needed(plan.key)) {
                self.state().asked.remove(&plan.key);
                continue;
            }
            // ⚠ A failure is left as it is: the key stays asked, so a file that cannot be read
            // is not tried again fifty times a second, and the clip goes on playing as it did.
            let _ = self.ensure(&plan, &mut |_, _| {});
        }
    }
}

/// ⛔ **Makes the rendition every clip of `project` needs, before an export's first block** —
/// called from `bounce::render_hosted`, on the render's own thread with no lock of the session's
/// held. ⚠ One that cannot be made is left: that clip plays as it did before its edit, the way
/// playback hears it, rather than the export failing over one unreadable file.
pub fn ready_every_clip(project: &Project) {
    for track in project.tracks() {
        for clip in project.clips_on(track.id) {
            // ⚠ `shared` only when a clip needs one: a project with nothing moved
            // never names the folder.
            if let Some(plan) = plan(project, clip) {
                let _ = shared().ensure(&plan, &mut |_, _| {});
            }
        }
    }
}

/// ⛔ **Whether any clip of `project` needs the rendition named `key`** — what the session answers
/// the worker with ([`Renditions::needed_by`]) before it starts one. ⚠ A [`plan`] per clip: a
/// moved or stretched one looks its file up, so once per rendition, never per block.
#[must_use]
pub fn needs(project: &Project, key: Key) -> bool {
    project.tracks().into_iter().any(|track| {
        project
            .clips_on(track.id)
            .into_iter()
            .any(|clip| plan(project, clip).is_some_and(|wanted| wanted.key == key))
    })
}

/// ⛔⛔ **READ, MOVE, STRETCH, WRITE** — one rendition, into `target`.
///
/// ⚠ **Written under another name and then renamed**, so a file with a rendition's name is always
/// a whole one: a crash or a full disk mid-write leaves a stray `.part` ([`Renditions::prune`]
/// sweeps it), never a half rendition that a later session would play as finished.
///
/// ⛔ `budget` is the folder's: no rendition bigger than it is made (see [`read`]).
fn make(
    plan: &Plan,
    target: &Path,
    budget: u64,
    progress: &mut dyn FnMut(Step, f64),
) -> Result<(), String> {
    let (lanes, rate) = read(plan, budget, progress)?;
    #[allow(clippy::cast_precision_loss)]
    let rate_f = rate as f32;

    let lanes = if plan.moves.is_empty() {
        lanes
    } else {
        let moves: Vec<wavelyne_studio::pitch::PitchMove> = plan
            .moves
            .iter()
            .map(|step| wavelyne_studio::pitch::PitchMove {
                start: usize::try_from(step.start_frame).unwrap_or(usize::MAX),
                end: usize::try_from(step.end_frame).unwrap_or(usize::MAX),
                semitones: f32::from(step.semitones),
                cents: f32::from(step.cents),
            })
            .collect();
        progress(Step::Shifting, 0.0);
        wavelyne_studio::pitch::apply_moves_channels(&lent(&lanes), rate_f, &moves, &mut |done| {
            progress(Step::Shifting, done);
        })
    };
    let lanes = match plan.rate {
        Some(walk) => {
            progress(Step::Stretching, 0.0);
            let views = lent(&lanes);
            wavelyne_studio::stretch::stretch_reporting(&views, rate_f, 1.0 / walk, &mut |done| {
                progress(Step::Stretching, done);
            })
        }
        None => lanes,
    };
    write(plan, &lanes, rate, target, progress)
}

/// ⛔ **How much of a take of `frames` frames its moves work over between them**, each move's span
/// held to the take and counted on its own — what TD-PSOLA is run over (each move its own pass,
/// overlapping or not). ⚠ A move of nothing is a copy, and costs nothing here.
fn moved_frames(moves: &[PitchMove], frames: u64) -> u64 {
    moves
        .iter()
        .filter(|step| step.moves())
        .map(|step| {
            let end = step.end_frame.min(frames);
            end - step.start_frame.min(end)
        })
        .fold(0, u64::saturating_add)
}

/// The lanes as the studio's processors take them: one slice per channel.
fn lent(lanes: &[Vec<f32>]) -> Vec<&[f32]> {
    lanes.iter().map(Vec::as_slice).collect()
}

/// The source, one `Vec` per channel, at its own rate — refused, before a lane is made, when its
/// rendition would not fit in `budget` bytes or in a WAV.
fn read(
    plan: &Plan,
    budget: u64,
    progress: &mut dyn FnMut(Step, f64),
) -> Result<(Vec<Vec<f32>>, u32), String> {
    let unreadable = || format!("{} could not be read", plan.name);
    progress(Step::Reading, 0.0);
    let mut source =
        wavelyne_explorer::stream::Source::open(&plan.path).map_err(|_| unreadable())?;
    let channels = usize::from(source.channels().max(1));
    let rate = source.sample_rate();
    let frames = source.frames();
    if frames > u64::from(rate.max(1)) * MAX_SECONDS {
        return Err(format!(
            "{} is longer than {} minutes, the most a moved or stretched clip may be",
            plan.name,
            MAX_SECONDS / 60
        ));
    }
    // ⛔⛔ **NO MORE MOVED THAN AN HOUR OF IT** (425.2), from the moves and the header alone.
    let moved = moved_frames(&plan.moves, frames);
    let minute = u64::from(rate.max(1)) * 60;
    if moved > minute * (MAX_MOVED_SECONDS / 60) {
        return Err(format!(
            "{}'s pitch moves cover {} minutes of audio between them, and {} minutes is the most \
             one clip's moves may cover",
            plan.name,
            moved.div_ceil(minute),
            MAX_MOVED_SECONDS / 60
        ));
    }
    let held = usize::try_from(frames).map_err(|_| unreadable())?;
    // ⛔⛔ **NO BIGGER THAN THE FOLDER HOLDS, NOR THAN A WAV CAN SAY IT HOLDS** (425.2), at its
    // NEW length, from the header alone. ▶ One past the budget emptied the folder of every other
    // rendition and still did not fit; one past 4 GiB (half an hour at 96 kHz stretched ×4) was
    // worked out, written whole and played cut short, its header's length saturated.
    let out = plan.rate.map_or(held, |walk| {
        wavelyne_studio::stretch::stretched_len(held, 1.0 / walk)
    });
    let bytes = (out as u64)
        .saturating_mul(channels as u64)
        .saturating_mul(4);
    let most = budget.min(MAX_WAV_DATA + WAV_HEADER);
    if bytes.saturating_add(WAV_HEADER) > most {
        #[allow(clippy::cast_precision_loss)]
        let gigabytes = |bytes: u64| bytes as f64 / 1e9;
        return Err(format!(
            "{} is too long to move or stretch: its moved audio would be {:.1} GB, and {:.1} GB \
             is the most Wavelyne keeps for it",
            plan.name,
            gigabytes(bytes.saturating_add(WAV_HEADER)),
            gigabytes(most)
        ));
    }
    // ⚠ Each lane made with its own room: `vec![Vec::with_capacity(held); channels]` clones the
    // first, and a clone keeps the length, not the room — every lane but the last grew by
    // doubling through half an hour of samples.
    let mut lanes: Vec<Vec<f32>> = (0..channels).map(|_| Vec::with_capacity(held)).collect();
    let mut scratch = vec![0.0_f32; PASS_FRAMES * channels];
    let mut at = 0_u64;
    while at < frames {
        let want = PASS_FRAMES.min(usize::try_from(frames - at).unwrap_or(PASS_FRAMES));
        let got = source
            .read_at(at, &mut scratch[..want * channels])
            .map_err(|_| unreadable())?;
        if got == 0 {
            break;
        }
        for frame in scratch[..got * channels].chunks_exact(channels) {
            for (lane, sample) in lanes.iter_mut().zip(frame) {
                lane.push(*sample);
            }
        }
        at += got as u64;
        #[allow(clippy::cast_precision_loss)]
        progress(Step::Reading, at as f64 / frames as f64);
    }
    Ok((lanes, rate))
}

/// The lanes, interleaved into a 32-bit float WAV at `rate`, given `target`'s name once whole.
fn write(
    plan: &Plan,
    lanes: &[Vec<f32>],
    rate: u32,
    target: &Path,
    progress: &mut dyn FnMut(Step, f64),
) -> Result<(), String> {
    let refused = |why: &dyn std::fmt::Display| {
        format!(
            "the moved audio of {} could not be written: {why}",
            plan.name
        )
    };
    progress(Step::Writing, 0.0);
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|error| refused(&error))?;
    }
    // ⚠ Unique to this process and this moment, so the worker and a command making the same
    // rendition at once never write into one file.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let part = target.with_extension(format!("part-{}-{stamp}", std::process::id()));
    let outcome = write_part(lanes, rate, &part, progress).map_err(|error| refused(&error));
    let outcome = outcome.and_then(|()| {
        // ⚠ Another maker may have finished first; theirs is the same bytes.
        if target.is_file() {
            Ok(())
        } else {
            std::fs::rename(&part, target).map_err(|error| refused(&error))
        }
    });
    // ⚠ Gone whatever happened: renamed, it is no longer there; refused, it is a stray.
    let _ = std::fs::remove_file(&part);
    progress(Step::Writing, 1.0);
    outcome
}

/// The lanes, interleaved, written whole into `part`.
fn write_part(
    lanes: &[Vec<f32>],
    rate: u32,
    part: &Path,
    progress: &mut dyn FnMut(Step, f64),
) -> std::io::Result<()> {
    let channels = u16::try_from(lanes.len().max(1)).map_err(std::io::Error::other)?;
    let frames = lanes.iter().map(Vec::len).min().unwrap_or(0);
    let mut writer = wavelyne_audio::wav::TakeWriter::create(part, channels, rate)?;
    let mut chunk = Vec::with_capacity(PASS_FRAMES * lanes.len());
    let mut at = 0;
    while at < frames {
        let run = PASS_FRAMES.min(frames - at);
        chunk.clear();
        for frame in at..at + run {
            chunk.extend(lanes.iter().map(|lane| lane[frame]));
        }
        writer.write(&chunk)?;
        at += run;
        #[allow(clippy::cast_precision_loss)]
        progress(Step::Writing, at as f64 / frames.max(1) as f64);
    }
    let take = writer.finish()?;
    match take.truncated_by {
        Some(why) => Err(std::io::Error::other(why)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;
    use wavelyne_project::clip::{StretchMode, WarpMarker};
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId};

    const RATE: u32 = 48_000;

    /// A scratch folder of this test's own.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-rendition-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("makes the folder");
        dir
    }

    /// A stereo float WAV of a sine at `hz` (the right at half the left), `seconds` long.
    fn sine_file(path: &Path, hz: f64, seconds: f64) -> u64 {
        let mut writer =
            wavelyne_audio::wav::TakeWriter::create(path, 2, RATE).expect("creates the file");
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * f64::from(RATE)) as u64;
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let samples: Vec<f32> = (0..frames)
            .flat_map(|i| {
                let v = (0.4 * (TAU * hz * i as f64 / f64::from(RATE)).sin()) as f32;
                [v, v * 0.5]
            })
            .collect();
        writer.write(&samples).expect("writes");
        writer.finish().expect("finishes");
        frames
    }

    /// A project with one audio clip of `path`, `frames` long, covering it at 120 BPM.
    fn session(path: &Path, frames: u64) -> (Project, ClipId) {
        session_hashed(path, frames, [0; 32])
    }

    /// [`session`], its source claiming the content hash `sha256`.
    fn session_hashed(path: &Path, frames: u64, sha256: [u8; 32]) -> (Project, ClipId) {
        let mut project = Project::new(AuthorId::nil(), "Rendition", 0);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("commits")
            .expect("applies");
        let source = AudioSource {
            id: AudioSourceId::new(),
            name: "take".to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 2,
            sample_rate: RATE,
            frames,
            peaks_chunk: None,
            sha256,
            need: None,
            recorded: false,
        };
        // ⚠ 120 BPM at 960 PPQ: 1 920 ticks a second.
        let ticks = frames * 1_920 / u64::from(RATE);
        let op = project
            .commit(ops::import_audio(source, id, 0, ticks, "take"), 2)
            .expect("commits")
            .expect("applies");
        let clip = op
            .edits
            .iter()
            .find_map(|edit| match &edit.target {
                wavelyne_project::op::Target::Clip { id } => Some(*id),
                _ => None,
            })
            .expect("names a clip");
        (project, clip)
    }

    fn edit(project: &mut Project, clip: ClipId, change: ops::AudioClipEdit) {
        let gesture = ops::edit_audio_clip(project, clip, change).expect("an audio clip");
        project
            .commit(gesture, 3)
            .expect("commits")
            .expect("applies");
    }

    fn the_clip(project: &Project, clip: ClipId) -> &Clip {
        project.clip(clip).expect("the clip is there")
    }

    /// The pitch YIN reads in 2048 frames of `x` from `at`.
    fn pitch_at(x: &[f32], at: usize) -> f32 {
        wavelyne_studio::yin::Yin::new(48_000.0, 2048)
            .detect(&x[at..at + 2048])
            .unwrap_or_else(|| panic!("no pitch at {at}"))
            .0
    }

    /// A rendition read back, one `Vec` per channel.
    fn read_back(path: &Path) -> Vec<Vec<f32>> {
        let mut source = wavelyne_explorer::stream::Source::open(path).expect("opens");
        let channels = usize::from(source.channels());
        let frames = usize::try_from(source.frames()).expect("fits");
        let mut all = vec![0.0; frames * channels];
        let got = source.read_at(0, &mut all).expect("reads");
        assert_eq!(got, frames);
        (0..channels)
            .map(|lane| all.iter().skip(lane).step_by(channels).copied().collect())
            .collect()
    }

    fn a_move(start_frame: u64, end_frame: u64, semitones: i8, cents: i8) -> PitchMove {
        PitchMove {
            start_frame,
            end_frame,
            semitones,
            cents,
        }
    }

    #[test]
    fn a_plain_clip_needs_no_rendition_and_each_edit_names_its_own() {
        let dir = scratch("plan");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 2.0);
        let (mut project, clip) = session(&path, frames);
        assert!(plan(&project, the_clip(&project, clip)).is_none());

        // ⚠ A move of nothing over a span is no rendition either.
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 1_000, 0, 0)]),
        );
        assert!(plan(&project, the_clip(&project, clip)).is_none());

        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(4_800, 48_000, 3, 0)]),
        );
        let up = plan(&project, the_clip(&project, clip)).expect("a move needs a rendition");
        assert_eq!(up.rate, None);
        // The same numbers are the same name, every time; other numbers another.
        assert_eq!(
            plan(&project, the_clip(&project, clip)).map(|p| p.key),
            Some(up.key)
        );
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(4_800, 48_000, 3, 1)]),
        );
        let other = plan(&project, the_clip(&project, clip)).expect("still moved");
        assert_ne!(other.key, up.key);

        // ⛔ A stretch with marks that ask for a change names a rendition of its own.
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(Vec::new()),
        );
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::Stretch(StretchMode::Stretch),
        );
        // Two seconds of material tied to three seconds of grid (5 760 ticks at 120 BPM).
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::WarpMarkers(vec![
                WarpMarker {
                    source_frame: 0,
                    tick: 0,
                },
                WarpMarker {
                    source_frame: frames,
                    tick: 5_760,
                },
            ]),
        );
        let stretched = plan(&project, the_clip(&project, clip)).expect("a stretch needs one");
        assert!(stretched.moves.is_empty());
        let rate = stretched.rate.expect("a rate");
        assert!((rate - 2.0 / 3.0).abs() < 1e-6, "{rate}");
        // ⚠ Repitch is a resampled READ, never a rendition.
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::Stretch(StretchMode::Repitch),
        );
        assert!(plan(&project, the_clip(&project, clip)).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔⛔ **ER9 (425.2, security): a project that CLAIMS another file's content hash never names
    /// that file's rendition.** ▶ The key was FNV-1a over what a `.wavelyne` says, and the path
    /// was hashed only for a source whose `sha256` was zero — so a crafted project that copied a
    /// shared sample's real hash and pointed its path at other audio, with the same moves, named
    /// exactly that sample's rendition; whichever was made first was what both played (the cache
    /// is shared, and `ensure` trusts a file already there).
    #[test]
    fn a_borrowed_content_hash_never_names_another_files_rendition() {
        let dir = scratch("borrowed");
        let real = dir.join("sample.wav");
        let other = dir.join("other.wav");
        let frames = sine_file(&real, 220.0, 1.0);
        assert_eq!(sine_file(&other, 330.0, 1.0), frames);
        let claimed = [0x5a; 32];
        let moved = |path: &Path| {
            let (mut project, clip) = session_hashed(path, frames, claimed);
            edit(
                &mut project,
                clip,
                ops::AudioClipEdit::PitchMoves(vec![a_move(0, 24_000, 2, 0)]),
            );
            plan(&project, the_clip(&project, clip)).expect("a move needs a rendition")
        };
        let honest = moved(&real);
        let crafted = moved(&other);
        assert_ne!(
            honest.key, crafted.key,
            "⛔ two files claiming one content hash named one rendition"
        );
        // ⚠ And the same file with the same numbers is still the same name.
        assert_eq!(moved(&real).key, honest.key);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔ **Every input that decides a rendition's sound decides its name** (ER9) — each changed
    /// on its own names another, and no two of them the same.
    #[test]
    fn every_input_names_its_own_rendition() {
        let source = AudioSource {
            id: AudioSourceId::new(),
            name: "take".to_owned(),
            path: None,
            embedded: false,
            channels: 2,
            sample_rate: RATE,
            frames: 96_000,
            peaks_chunk: None,
            sha256: [0x11; 32],
            need: None,
            recorded: false,
        };
        let path = "C:/takes/vocal.wav";
        let moves = vec![a_move(4_800, 48_000, 3, 7)];
        let rate = Some(0.75);
        let base = key_of(&source, path, &moves, rate);
        assert_eq!(
            key_of(&source, path, &moves, rate),
            base,
            "the same inputs, the same name"
        );

        let changed = |change: &dyn Fn(&mut AudioSource)| {
            let mut other = source.clone();
            change(&mut other);
            key_of(&other, path, &moves, rate)
        };
        let moved = |change: &dyn Fn(&mut PitchMove)| {
            let mut other = moves.clone();
            change(&mut other[0]);
            key_of(&source, path, &other, rate)
        };
        let seen = [
            ("all as given", base),
            ("the content hash", changed(&|s| s.sha256[31] ^= 1)),
            ("no content hash", changed(&|s| s.sha256 = [0; 32])),
            ("the frames", changed(&|s| s.frames += 1)),
            ("the sample rate", changed(&|s| s.sample_rate = 44_100)),
            ("the channels", changed(&|s| s.channels = 1)),
            (
                "the path",
                key_of(&source, "C:/takes/vocal2.wav", &moves, rate),
            ),
            (
                "a path's case",
                key_of(&source, "C:/Takes/vocal.wav", &moves, rate),
            ),
            ("a move's start", moved(&|m| m.start_frame += 1)),
            ("a move's end", moved(&|m| m.end_frame += 1)),
            ("a move's semitones", moved(&|m| m.semitones = -3)),
            ("a move's cents", moved(&|m| m.cents = 8)),
            ("another move", {
                let mut more = moves.clone();
                more.push(a_move(60_000, 70_000, 1, 0));
                key_of(&source, path, &more, rate)
            }),
            ("no moves", key_of(&source, path, &[], rate)),
            ("the rate", key_of(&source, path, &moves, Some(0.8))),
            ("no stretch", key_of(&source, path, &moves, None)),
            ("a rate of zero", key_of(&source, path, &moves, Some(0.0))),
        ];
        for (at, (what, key)) in seen.iter().enumerate() {
            for (other, earlier) in &seen[..at] {
                assert_ne!(key, earlier, "⛔ {what} and {other} name one rendition");
            }
        }
    }

    /// ⛔ **The name is SHA-256, its first sixteen bytes read big-endian** (ER9): the known
    /// vector, over `"abc"`.
    #[test]
    fn the_name_is_sha256_cut_to_its_first_sixteen_bytes() {
        let mut hash = Hasher::new();
        hash.eat(b"abc");
        assert_eq!(hash.key(), Key(0xba78_16bf_8f01_cfea_4141_40de_5dae_2223));
    }

    #[test]
    fn a_rendition_moves_its_span_and_leaves_the_rest_bit_for_bit() {
        let dir = scratch("moved");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 2.0);
        let (mut project, clip) = session(&path, frames);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(24_000, 72_000, 5, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let renditions = Renditions::at(Some(dir.join("Renditions")));
        let mut steps = Vec::new();
        let at = renditions
            .ensure(&made, &mut |step, _| {
                if steps.last() != Some(&step) {
                    steps.push(step);
                }
            })
            .expect("made");
        assert_eq!(at, dir.join("Renditions").join(made.key.file_name()));
        assert_eq!(
            steps,
            vec![Step::Reading, Step::Shifting, Step::Writing],
            "the bar's steps"
        );
        assert!(renditions.is_ready(made.key));

        let source = read_back(&path);
        let moved = read_back(&at);
        assert_eq!(moved.len(), 2);
        assert_eq!(moved[0].len(), source[0].len(), "a move keeps the length");
        // ⛔ Outside the span, the file itself, bit for bit, both channels.
        for lane in 0..2 {
            for range in [0..24_000, 72_000..source[0].len()] {
                assert!(
                    moved[lane][range.clone()]
                        .iter()
                        .zip(&source[lane][range.clone()])
                        .all(|(a, b)| a.to_bits() == b.to_bits()),
                    "lane {lane} changed in {range:?}"
                );
            }
        }
        // Inside it, five semitones up: 220 · 2^(5/12) = 293.66 Hz, on both sides.
        let want = 220.0 * 2f32.powf(5.0 / 12.0);
        for lane in &moved {
            let hz = pitch_at(lane, 40_000);
            assert!((hz - want).abs() < want * 0.01, "{hz} Hz, {want} wanted");
        }
        // ⚠ And a second ask is the same file, not a second render.
        let again = renditions
            .ensure(&made, &mut |_, _| panic!("made twice"))
            .expect("there");
        assert_eq!(again, at);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stretched_rendition_is_the_new_length_at_the_old_pitch() {
        let dir = scratch("stretched");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 440.0, 2.0);
        let (mut project, clip) = session(&path, frames);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::Stretch(StretchMode::Stretch),
        );
        // Two seconds of material over three of grid: the clip slowed from its own tempo.
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::WarpMarkers(vec![
                WarpMarker {
                    source_frame: 0,
                    tick: 0,
                },
                WarpMarker {
                    source_frame: frames,
                    tick: 5_760,
                },
            ]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("stretched");
        let renditions = Renditions::at(Some(dir.join("Renditions")));
        let at = renditions.ensure(&made, &mut |_, _| {}).expect("made");
        let out = read_back(&at);
        assert_eq!(out[0].len(), 144_000, "the length is not ×1.5");
        for lane in &out {
            let hz = pitch_at(lane, 60_000);
            assert!((hz - 440.0).abs() < 440.0 * 0.005, "{hz} Hz for 440");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔ Gemini's review (2026-12-01), B-24: two makers of one rendition at once (the worker and
    /// an export): the second found no current file, took the first's newly published one out of
    /// the way and made it again, under playback that may have opened it. A second asker now waits
    /// for the first and takes what it made.
    #[test]
    fn a_second_asker_waits_for_the_rendition_being_made_and_takes_it() {
        let dir = scratch("second-asker");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 1.0);
        let (mut project, clip) = session(&path, frames);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(4_800, 20_000, -3, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let renditions = std::sync::Arc::new(Renditions::at(Some(dir.join("Renditions"))));
        let target = renditions.path_of(made.key).expect("a folder");
        // ⚠ Another maker is under way, as the worker would be.
        renditions.state().making.push(target.clone());
        let made_again = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let second = {
            let (renditions, made, made_again) = (
                std::sync::Arc::clone(&renditions),
                made.clone(),
                std::sync::Arc::clone(&made_again),
            );
            std::thread::spawn(move || {
                renditions.ensure(&made, &mut |_, _| {
                    made_again.store(true, std::sync::atomic::Ordering::Relaxed);
                })
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(
            !made_again.load(std::sync::atomic::Ordering::Relaxed),
            "the second asker made the rendition while the first was making it"
        );
        // ⚠ The first maker finishes.
        {
            let mut state = renditions.state();
            state.making.retain(|each| *each != target);
            state.ready.insert(made.key, target.clone());
        }
        renditions.swept.notify_all();
        let answered = second
            .join()
            .expect("the second asker")
            .expect("a rendition");
        assert_eq!(answered, target);
        assert!(!made_again.load(std::sync::atomic::Ordering::Relaxed));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn playback_asks_once_and_the_worker_makes_it_in_the_background() {
        let dir = scratch("worker");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 1.0);
        let (mut project, clip) = session(&path, frames);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(4_800, 20_000, -3, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let renditions = Renditions::at(Some(dir.join("Renditions")));
        assert_eq!(
            renditions.lookup(&made),
            None,
            "made before it was asked for"
        );
        // ⚠ Asked again while it is being made: still once.
        let _ = renditions.lookup(&made);
        let mut waited = 0;
        while renditions.lookup(&made).is_none() {
            assert!(waited < 200, "the worker never made it");
            std::thread::sleep(std::time::Duration::from_millis(50));
            waited += 1;
        }
        assert!(renditions.path_of(made.key).is_some_and(|p| p.is_file()));
        // ⚠ No folder, nothing made, nothing queued — and no panic.
        let nowhere = Renditions::at(None);
        assert_eq!(nowhere.lookup(&made), None);
        assert!(nowhere.ensure(&made, &mut |_, _| {}).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_folder_is_held_to_its_budget_and_never_loses_what_this_session_plays() {
        let dir = scratch("budget");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 0.5);
        let (mut project, clip) = session(&path, frames);
        let folder = dir.join("Renditions");
        std::fs::create_dir_all(&folder).expect("makes the folder");
        // Two renditions an earlier session left, older than anything made now.
        for (name, age) in [("old.wav", 7_200), ("older.wav", 9_000)] {
            let file = folder.join(name);
            std::fs::write(&file, vec![0_u8; 1_000_000]).expect("writes");
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            std::fs::File::options()
                .write(true)
                .open(&file)
                .and_then(|handle| handle.set_modified(then))
                .expect("dates it");
        }
        // ⚠ A budget the made rendition and ONE of the old ones fit in.
        let renditions = Renditions::within(Some(folder.clone()), 1_500_000 + 200_000);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 12_000, 2, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let at = renditions.ensure(&made, &mut |_, _| {}).expect("made");
        // 24 000 stereo frames of f32 and a header: 192 044 bytes.
        assert!(
            at.is_file(),
            "⛔ the rendition this session made was pruned"
        );
        assert!(!folder.join("older.wav").exists(), "the oldest stayed");
        assert!(folder.join("old.wav").exists(), "more went than had to");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file of `bytes` zeros in `folder`, last written `age` seconds ago.
    fn dated(folder: &Path, name: &str, bytes: usize, age: u64) -> PathBuf {
        let file = folder.join(name);
        std::fs::write(&file, vec![0_u8; bytes]).expect("writes");
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .and_then(|handle| handle.set_modified(then))
            .expect("dates it");
        file
    }

    #[test]
    fn a_part_a_crash_left_is_pruned_and_one_being_written_is_counted_and_kept() {
        // ⛔ 425.2 (E12 of 425.1): `prune` looked only at `.wav`s, so the `.part` a crash or a
        // full disk left mid-write was never removed and never counted against the budget.
        let dir = scratch("parts");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 0.5);
        let (mut project, clip) = session(&path, frames);
        let folder = dir.join("Renditions");
        std::fs::create_dir_all(&folder).expect("makes the folder");
        let me = std::process::id();
        // What a crash two hours ago left: another process's number, untouched since.
        let crashed = dated(
            &folder,
            &format!("{:032x}.part-{}-1", 7, me.wrapping_add(1)),
            1_000_000,
            7_200,
        );
        // ⚠ What this process is writing now, and what another wrote a moment ago: in flight.
        let writing = dated(&folder, &format!("{:032x}.part-{me}-2", 8), 1_000_000, 0);
        let elsewhere = dated(
            &folder,
            &format!("{:032x}.part-{}-3", 9, me.wrapping_add(2)),
            100_000,
            5,
        );
        // A rendition an earlier session left.
        let old = dated(&folder, "old.wav", 300_000, 3_600);
        // ⚠ The made rendition (192 044 bytes), the two parts being written and the old
        // rendition come to 1 592 044: with the crash's part gone the old one still has to go,
        // because a part in flight is on the disk all the same.
        let renditions = Renditions::within(Some(folder.clone()), 1_400_000);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 12_000, 2, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let at = renditions.ensure(&made, &mut |_, _| {}).expect("made");
        assert!(at.is_file(), "the rendition this session made was pruned");
        assert!(
            !crashed.exists(),
            "⛔ the part a crash left was never pruned"
        );
        assert!(
            writing.exists(),
            "⛔ a part this process is writing was pruned"
        );
        assert!(
            elsewhere.exists(),
            "a part another process wrote a moment ago was pruned"
        );
        assert!(
            !old.exists(),
            "⛔ the parts being written were not counted against the budget"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rendition_bigger_than_the_folder_holds_is_refused_before_it_is_worked_out() {
        // ⛔ 425.2: a rendition past the budget emptied the folder of every other and still did
        // not fit — and one past 4 GiB was written whole and played cut short, a WAV's length
        // saturating at its 32 bits. Measured at its NEW length, before a sample is read.
        let dir = scratch("too-big");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 0.5);
        let (mut project, clip) = session(&path, frames);
        let folder = dir.join("Renditions");
        // ⚠ Room for the half-second moved (192 044 bytes), not for it half again as long.
        let renditions = Renditions::within(Some(folder.clone()), 250_000);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 12_000, 2, 0)]),
        );
        let moved = plan(&project, the_clip(&project, clip)).expect("moved");
        assert!(renditions.ensure(&moved, &mut |_, _| {}).is_ok());
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::Stretch(StretchMode::Stretch),
        );
        // Half a second of take over three quarters of a second of grid: ×1.5, 288 044 bytes.
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::WarpMarkers(vec![
                WarpMarker {
                    source_frame: 0,
                    tick: 0,
                },
                WarpMarker {
                    source_frame: frames,
                    tick: 1_440,
                },
            ]),
        );
        let stretched = plan(&project, the_clip(&project, clip)).expect("stretched");
        let mut worked = Vec::new();
        let refused = renditions
            .ensure(&stretched, &mut |step, _| worked.push(step))
            .expect_err("⛔ a rendition bigger than the whole folder was made");
        assert!(refused.contains("too long"), "{refused}");
        assert!(
            !worked.contains(&Step::Stretching) && !worked.contains(&Step::Writing),
            "it was worked out before it was refused: {worked:?}"
        );
        assert!(renditions
            .path_of(stretched.key)
            .is_some_and(|file| !file.exists()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rendition_older_than_its_source_is_made_again() {
        // ⛔ 425.2: a take bounced again over the same file — the same length, rate and
        // channels — names the same rendition, and a later session played the moved take AS IT
        // WAS, unmoved parts and all, while every other clip of it played the take as it is.
        let dir = scratch("changed");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 1.0);
        let (mut project, clip) = session(&path, frames);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 12_000, 3, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let folder = dir.join("Renditions");
        let first = Renditions::at(Some(folder.clone()))
            .ensure(&made, &mut |_, _| {})
            .expect("made");
        // ⚠ Dated an hour back, so the take written now is plainly newer at any clock's grain.
        std::fs::File::options()
            .write(true)
            .open(&first)
            .and_then(|handle| {
                handle.set_modified(
                    std::time::SystemTime::now() - std::time::Duration::from_secs(3_600),
                )
            })
            .expect("dates it");
        std::fs::remove_file(&path).expect("removes the take");
        assert_eq!(sine_file(&path, 330.0, 1.0), frames);
        // A later session.
        let later = Renditions::at(Some(folder));
        let mut worked = false;
        let again = later
            .ensure(&made, &mut |_, _| worked = true)
            .expect("there");
        assert!(
            worked,
            "⛔ the rendition of the take as it was is played over the take as it is"
        );
        // Outside the move, the take as it is now, bit for bit.
        let (source, moved) = (read_back(&path), read_back(&again));
        assert!(moved[0][24_000..]
            .iter()
            .zip(&source[0][24_000..])
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_clip_whose_moves_cover_more_than_an_hour_is_refused_before_it_is_worked_out() {
        // ⛔ 425.2 (ER10): each move is worked out over its own span, overlapping or not, and a
        // `.wavelyne` or a room peer may hand one clip 256 moves over a half-hour take — 128
        // hours of TD-PSOLA on the one worker every other rendition waits behind.
        let dir = scratch("moved-too-much");
        let path = dir.join("take.wav");
        // ⚠ Fifteen seconds: 256 moves over all of it cover 64 minutes between them.
        let frames = sine_file(&path, 220.0, 15.0);
        let (mut project, clip) = session(&path, frames);
        let most = wavelyne_project::clip::MAX_PITCH_MOVES;
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, frames, 1, 0); most]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        assert_eq!(made.moves.len(), most);
        let renditions = Renditions::at(Some(dir.join("Renditions")));
        let refused = renditions
            .ensure(&made, &mut |step, _| {
                // ⚠ A panic rather than a list: un-refused, what it starts is an hour of work.
                assert!(
                    !matches!(step, Step::Shifting | Step::Writing),
                    "⛔ 64 minutes of moves were worked out rather than refused"
                );
            })
            .expect_err("⛔ 64 minutes of moves were made");
        assert!(refused.contains("64 minutes"), "{refused}");
        assert!(!renditions.is_ready(made.key));
        assert!(renditions
            .path_of(made.key)
            .is_some_and(|file| !file.exists()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_moved_audio_counts_each_move_on_its_own_held_to_the_take() {
        // Two overlapping moves both count; a span past the end is held to the take; a move of
        // nothing, or one wholly past the end, costs nothing.
        let moves = [
            a_move(0, 1_000, 2, 0),
            a_move(500, 1_500, -1, 0),
            a_move(900, 5_000, 1, 0),
            a_move(0, 1_000, 0, 0),
            a_move(4_000, 6_000, 3, 0),
        ];
        assert_eq!(moved_frames(&moves, 2_000), 1_000 + 1_000 + 1_100);
        assert_eq!(moved_frames(&[], 2_000), 0);
    }

    #[test]
    fn the_worker_skips_a_rendition_no_clip_needs_any_more() {
        // ⛔ 425.2 (ER10): playback hands the worker every rendition it meets, and one asked for
        // and then edited past — a move dragged again, undone, a peer's stream of moves, another
        // project opened — was made all the same, in turn, ahead of the one the clip plays now.
        let dir = scratch("outdated");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 0.25);
        let (mut project, clip) = session(&path, frames);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 6_000, 2, 0)]),
        );
        let old = plan(&project, the_clip(&project, clip)).expect("moved");
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 6_000, -2, 0)]),
        );
        let now = plan(&project, the_clip(&project, clip)).expect("moved");
        assert!(
            !needs(&project, old.key),
            "the edited-past move is still needed"
        );
        assert!(
            needs(&project, now.key),
            "the move the clip plays is not needed"
        );

        let renditions = Renditions::at(Some(dir.join("Renditions")));
        // ⚠ The session's project, as the probe the app sets reads it.
        let open = Mutex::new(project);
        let probe = move |key| open.lock().is_ok_and(|project| needs(&project, key));
        assert!(renditions.needed_by(probe));
        // ⚠ Both asked for while the worker is busy elsewhere; then it reaches them — here.
        renditions.state().working = true;
        for wanted in [&old, &now] {
            assert_eq!(renditions.lookup(wanted), None);
        }
        Arc::clone(&renditions).work();
        assert!(
            renditions.is_ready(now.key),
            "the rendition the clip plays was not made"
        );
        assert!(
            !renditions.is_ready(old.key)
                && renditions
                    .path_of(old.key)
                    .is_some_and(|file| !file.exists()),
            "⛔ the worker made a rendition no clip needs any more"
        );
        // ⚠ Dropped, not refused for good: asked for again, it is queued again.
        renditions.state().working = true;
        let _ = renditions.lookup(&old);
        assert!(
            renditions
                .state()
                .queue
                .iter()
                .any(|queued| queued.key == old.key),
            "a rendition the worker dropped can never be asked for again"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_never_deletes_a_rendition_marked_ready_while_it_looked() {
        // ⛔ 425.2 (ER12): `prune` read which renditions were in use once, before it listed the
        // folder, and deleted by that — so one `ensure` found and marked ready a moment later,
        // on another thread, was deleted under the session it had just been handed to.
        let dir = scratch("marked");
        let folder = dir.join("Renditions");
        std::fs::create_dir_all(&folder).expect("makes the folder");
        let old = dated(&folder, "old.wav", 1_000_000, 3_600);
        // ⚠ A budget the old rendition is over: by size alone, it goes.
        let renditions = Renditions::within(Some(folder), 500_000);
        let found = renditions.survey().expect("the folder is there");
        // `ensure`, on another thread, finds it current and hands it to the session — now.
        renditions.state().ready.insert(Key(7), old.clone());
        renditions.sweep(found);
        assert!(
            old.is_file(),
            "⛔ a rendition marked ready while prune looked was deleted"
        );
        // ⚠ The control: held by nobody, it goes.
        renditions.state().ready.clear();
        renditions.prune();
        assert!(
            !old.exists(),
            "a rendition nobody holds stayed over the budget"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rendition_just_made_is_never_pruned_before_it_is_marked_ready() {
        // ⛔ 425.2 (ER12): between a rendition taking its name and `ensure` marking it ready, a
        // prune on another thread — the worker's, after a rendition of its own — took it, and
        // the session was handed a path to nothing.
        let dir = scratch("just-made");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 0.5);
        let (mut project, clip) = session(&path, frames);
        let folder = dir.join("Renditions");
        std::fs::create_dir_all(&folder).expect("makes the folder");
        // ⚠ Another rendition this process is writing: 100 000 bytes, counted, never touched.
        // With the one made here (192 044) the folder is past its budget, and the one file prune
        // may take is the one made here.
        let me = std::process::id();
        let _writing = dated(&folder, &format!("{:032x}.part-{me}-1", 8), 100_000, 0);
        let renditions = Renditions::within(Some(folder), 250_000);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 12_000, 2, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let at = renditions
            .ensure(&made, &mut |step, done| {
                // The moment it has its name: another thread's prune.
                if step == Step::Writing && done >= 1.0 {
                    renditions.prune();
                }
            })
            .expect("made");
        assert!(
            at.is_file(),
            "⛔ the session was handed a rendition prune had taken"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `renditions`' first disk call of kind `what` held until the answer's sender is used or
    /// dropped: told on the receiver when it is reached.
    fn held_at(
        renditions: &Renditions,
        what: &'static str,
    ) -> (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
        let (reached, told) = std::sync::mpsc::channel();
        let (release, held) = std::sync::mpsc::channel::<()>();
        let held = Mutex::new(held);
        let first = std::sync::atomic::AtomicBool::new(true);
        let hooked = renditions.on_disk.set(Box::new(move |call| {
            if call == what && first.swap(false, std::sync::atomic::Ordering::SeqCst) {
                let _ = reached.send(());
                let _ = held
                    .lock()
                    .map(|held| held.recv_timeout(std::time::Duration::from_secs(20)));
            }
        }));
        assert!(hooked.is_ok(), "one hook a test");
        (told, release)
    }

    /// Whether `lookup` of `plan` answers within two seconds, on a thread of its own.
    fn lookup_answers(renditions: &Arc<Renditions>, plan: &Plan) -> bool {
        let (answered, answer) = std::sync::mpsc::channel();
        let (renditions, plan) = (Arc::clone(renditions), plan.clone());
        std::thread::spawn(move || {
            let _ = answered.send(renditions.lookup(&plan));
        });
        answer
            .recv_timeout(std::time::Duration::from_secs(2))
            .is_ok()
    }

    #[test]
    fn lookup_never_waits_on_the_disk() {
        // ⛔ 425.2's last batch (ER12'): `ensure` held the lock `lookup` takes across two stats,
        // and `sweep` across each delete — and `lookup` is asked under the project's lock by the
        // playback worker for every chunk it plans, so a sleeping or network drive stalled the
        // planner. ⚠ `lookup` is asked of a key already asked for: a map lookup, nothing queued.
        let dir = scratch("never-waits");
        let path = dir.join("take.wav");
        let frames = sine_file(&path, 220.0, 0.5);
        let (mut project, clip) = session(&path, frames);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 12_000, 2, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");

        // While `ensure` asks the disk whether a rendition is there and current.
        let renditions = Renditions::at(Some(dir.join("Renditions")));
        renditions.state().asked.insert(made.key);
        let (reached, release) = held_at(&renditions, "stat");
        let making = {
            let (renditions, made) = (Arc::clone(&renditions), made.clone());
            std::thread::spawn(move || renditions.ensure(&made, &mut |_, _| {}))
        };
        reached
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("ensure reached its stat");
        let answered = lookup_answers(&renditions, &made);
        drop(release);
        let made_now = making.join().expect("ensure finished");
        assert!(answered, "⛔ lookup waited on `ensure`'s stat");
        assert!(made_now.is_ok_and(|at| at.is_file()), "and it was made");

        // While `sweep` deletes a rendition over the budget.
        let folder = dir.join("Swept");
        std::fs::create_dir_all(&folder).expect("makes the folder");
        let old = dated(&folder, "old.wav", 1_000_000, 3_600);
        let renditions = Renditions::within(Some(folder), 500_000);
        renditions.state().asked.insert(made.key);
        let (reached, release) = held_at(&renditions, "delete");
        let pruning = {
            let renditions = Arc::clone(&renditions);
            std::thread::spawn(move || renditions.prune())
        };
        reached
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("sweep reached its delete");
        let answered = lookup_answers(&renditions, &made);
        drop(release);
        pruning.join().expect("prune finished");
        assert!(answered, "⛔ lookup waited on `sweep`'s delete");
        assert!(!old.exists(), "and the rendition over the budget went");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_source_is_a_sentence_not_a_panic() {
        let dir = scratch("unreadable");
        let path = dir.join("missing.wav");
        let (mut project, clip) = session(&path, 48_000);
        edit(
            &mut project,
            clip,
            ops::AudioClipEdit::PitchMoves(vec![a_move(0, 1_000, 2, 0)]),
        );
        let made = plan(&project, the_clip(&project, clip)).expect("moved");
        let renditions = Renditions::at(Some(dir.join("Renditions")));
        let refused = renditions
            .ensure(&made, &mut |_, _| {})
            .expect_err("refused");
        assert!(refused.contains("could not be read"), "{refused}");
        assert!(!renditions.is_ready(made.key));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
