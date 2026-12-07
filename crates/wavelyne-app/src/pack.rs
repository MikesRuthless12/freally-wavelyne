//! ⛔⛔ **PACK — UP TO 25 ONE-SHOTS FROM ANY OF THE 1,648 INSTRUMENTS** —
//! TASK-382, FR-102A.
//!
//! ▶ The owner, answering TASK-370 (2026-10-30): PACK stays, **in the
//! browser** — *"up to 25 one-shots from any of the 1,648 instruments,
//! auditioned, swapped and exported"*. It is MIDI Master's rack (its TASK-149)
//! and not a generator: nothing here writes a note, and every sound in it is
//! one of the library's own presets, rendered by the library's own
//! `slot::render_slot_held` (`wavelyne_dsp::secretarium::one_shot`).
//!
//! ## What the page holds and what it does not
//!
//! ⛔ **The page never sees a sample.** Twenty-five stereo one-shots as JSON
//! would be megabytes built on the thread that answers commands — MIDI
//! Master's own reason for its `SlotRow`. The rack lives here, in Tauri state;
//! the page is told each slot's name and length ([`PackView`]) and asks for a
//! slot by its position.
//!
//! ⛔ **Auditioned through the preview voice that already plays everything
//! else in the browser** — its waveform, playhead, loop and reverse — so a slot
//! sounds the way a file or an instrument row does, and nothing on the audio
//! thread changed to make it (`wavelyne_audio::preview` takes a finished
//! buffer by an `Arc` hand-off and allocates nothing).
//!
//! ⛔ **Exported into a folder the producer picks in a native dialog** — the
//! page hands the export no path at all (`SECURITY.md`: a path from the
//! interface is accepted only when Wavelyne has a record of it, and this
//! command takes none). Each file is **created new** (`create_new`, `O_EXCL`),
//! so a link planted where a file would go is refused rather than followed,
//! and **an existing file is never written over**: a taken name gets ` (2)`,
//! ` (3)` and so on, and past the last the export stops and says so
//! ([`write_into`]; S4-1).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

/// ⛔ **The most one-shots a pack holds** — MIDI Master's number, read from its
/// crate through `wavelyne-dsp`.
pub const MAX_SLOTS: usize = wavelyne_dsp::secretarium::PACK_SLOTS;

/// ⛔ **One one-shot in the rack.**
#[derive(Clone, Debug)]
pub struct Slot {
    /// The preset it is — a factory instrument's id, or one of its presets'.
    pub type_id: String,
    /// The preset's own name, MIDI Master's words.
    pub name: String,
    /// The instrument it is a preset of — *Cello*.
    pub instrument: String,
    /// ⛔ Interleaved stereo, at the instrument's own level. ⚠ An `Arc`, so
    /// handing it to the preview voice is a pointer copy (`load_preview`).
    pub samples: Arc<[f32]>,
    /// What it was rendered at.
    pub sample_rate: f64,
}

/// ⛔ **One slot as the page sees it** — no audio.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PackSlot {
    /// The preset it holds.
    pub type_id: String,
    /// The preset's name.
    pub name: String,
    /// The instrument's name.
    pub instrument: String,
    /// How long it is, so the rack can say.
    pub seconds: f64,
}

/// ⛔ **The rack as the page sees it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PackView {
    /// The slots, in the order they were added.
    pub slots: Vec<PackSlot>,
    /// ⚠ The bound, from Rust, so the page's *n of 25* cannot drift from the
    /// rack's own refusal.
    pub max: u32,
}

/// ⛔ **Which slot a swap re-rolled** — the slot itself, never what it holds.
///
/// ⚠ S4-4, M3's closeout (2026-10-31): the swap's guard compared the preset
/// at the index, so a removal that moved a second slot of the same preset into
/// its place took the swap in its stead. Every slot that lands gets a number
/// of its own, and a swap lands only where that number still is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotTag(u64);

/// ⛔ **The rack.**
#[derive(Debug, Default)]
pub struct Rack {
    slots: Vec<Slot>,
    /// Each slot's [`SlotTag`], beside it.
    tags: Vec<u64>,
    /// The next tag a slot is given.
    next: u64,
}

impl Rack {
    /// What the page is told.
    #[must_use]
    pub fn view(&self) -> PackView {
        PackView {
            slots: self
                .slots
                .iter()
                .map(|slot| PackSlot {
                    type_id: slot.type_id.clone(),
                    name: slot.name.clone(),
                    instrument: slot.instrument.clone(),
                    seconds: seconds_of(slot),
                })
                .collect(),
            max: u32::try_from(MAX_SLOTS).unwrap_or(u32::MAX),
        }
    }

    /// Whether it holds as many as it may.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.slots.len() >= MAX_SLOTS
    }

    /// ⛔ **Room for one more**, or the refusal a full rack gives — asked
    /// before a one-shot is rendered, and again as it lands.
    ///
    /// # Errors
    /// The rack is full — a sentence.
    pub fn has_room(&self) -> Result<(), String> {
        if self.is_full() {
            return Err(format!("The pack already holds {MAX_SLOTS} one-shots."));
        }
        Ok(())
    }

    /// ⛔ Add a slot at the end.
    ///
    /// # Errors
    /// The rack is full — a sentence.
    pub fn push(&mut self, slot: Slot) -> Result<(), String> {
        self.has_room()?;
        self.slots.push(slot);
        let tag = self.fresh();
        self.tags.push(tag);
        Ok(())
    }

    /// The next slot's tag.
    fn fresh(&mut self) -> u64 {
        self.next = self.next.wrapping_add(1);
        self.next
    }

    /// ⛔ Put `slot` where slot `at` was — a swap. Answers whether there was one.
    /// ⚠ What lands is a slot of its own, with a tag of its own: a second swap
    /// of the slot it replaced, still rendering, finds it gone.
    pub fn replace(&mut self, at: usize, slot: Slot) -> bool {
        if at >= self.slots.len() {
            return false;
        }
        let tag = self.fresh();
        self.slots[at] = slot;
        self.tags[at] = tag;
        true
    }

    /// ⛔ **Which slot is at `at`** — what a swap re-rolls, kept while it
    /// renders. See [`SlotTag`].
    #[must_use]
    pub fn tag(&self, at: usize) -> Option<SlotTag> {
        self.tags.get(at).copied().map(SlotTag)
    }

    /// ⛔ **Put `slot` where slot `at` was, if it is still `was`** — the swap
    /// landing, refused when the rack moved under it while it rendered.
    pub fn swap(&mut self, at: usize, was: &SlotTag, slot: Slot) -> bool {
        if self.tag(at).as_ref() != Some(was) {
            return false;
        }
        self.replace(at, slot)
    }

    /// Take slot `at` out. Answers whether there was one.
    pub fn remove(&mut self, at: usize) -> bool {
        if at >= self.slots.len() {
            return false;
        }
        self.slots.remove(at);
        self.tags.remove(at);
        true
    }

    /// Slot `at`.
    #[must_use]
    pub fn slot(&self, at: usize) -> Option<&Slot> {
        self.slots.get(at)
    }

    /// ⛔⛔ **EVERY SLOT AS A WAV FILE** — its name, numbered so two slots of
    /// one preset are two files, and its bytes through the product's one
    /// writer (`wavelyne_audio::export::encode`): 24-bit, at the rate it was
    /// rendered at, never dithered or levelled.
    ///
    /// # Errors
    /// A slot the writer refused — a sentence.
    pub fn files(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        use wavelyne_audio::export::{Depth, Format, Plan, Range};
        let total = self.slots.len();
        self.slots
            .iter()
            .enumerate()
            .map(|(at, slot)| {
                // ⚠ `numbered` and its `safe` are the companion export's rule
                // for a file name a producer's operating system will take —
                // shared, never re-spelled (three copies had already drifted).
                let name = crate::companion::numbered(at, total, &slot.name, "wav");
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let plan = Plan {
                    // ⚠ Never opened: the writer is in memory, and a plan's path
                    // only seeds the dither, which is off.
                    path: PathBuf::from(&name),
                    format: Format::Wav,
                    depth: Depth::Int24,
                    sample_rate: slot.sample_rate.round() as u32,
                    channels: 2,
                    range: Range::all(),
                    dither: false,
                };
                let bytes = wavelyne_audio::export::encode(&plan, &slot.samples)
                    .map_err(|error| format!("{name} could not be written: {error}"))?;
                Ok((name, bytes))
            })
            .collect()
    }
}

/// How long a slot is, in seconds.
fn seconds_of(slot: &Slot) -> f64 {
    if slot.sample_rate <= 0.0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let frames = (slot.samples.len() / 2) as f64;
    frames / slot.sample_rate
}

impl From<wavelyne_dsp::secretarium::OneShot> for Slot {
    fn from(shot: wavelyne_dsp::secretarium::OneShot) -> Self {
        let instrument = wavelyne_dsp::secretarium::find(&shot.type_id)
            .map(|row| row.name.to_owned())
            .unwrap_or_default();
        Self {
            type_id: shot.type_id,
            name: shot.name,
            instrument,
            samples: Arc::from(shot.samples),
            sample_rate: shot.sample_rate,
        }
    }
}

/// ⛔ **A one-shot of a factory instrument, as a slot** — `None` for anything
/// that is not one of the 1,648, or a render under the silence floor.
#[must_use]
pub fn render(type_id: &str, sample_rate: f64) -> Option<Slot> {
    wavelyne_dsp::secretarium::one_shot(type_id, sample_rate).map(Slot::from)
}

/// ⛔ **Swap: another take of the slot's own instrument** — see
/// `wavelyne_dsp::secretarium::another_take`.
#[must_use]
pub fn swapped(slot: &Slot, sample_rate: f64) -> Option<Slot> {
    wavelyne_dsp::secretarium::another_take(&slot.type_id, sample_rate).map(Slot::from)
}

/// ⛔⛔ **WRITE THE FILES INTO A FOLDER THE PRODUCER CHOSE**, never over one
/// that is there. Answers how many were written.
///
/// # Errors
/// The first file that could not be written — a sentence. ⚠ The ones before it
/// stay: they are whole files a producer asked for.
pub fn write_into(folder: &Path, files: &[(String, Vec<u8>)]) -> Result<u32, String> {
    let mut written = 0_u32;
    for (name, bytes) in files {
        write_new(folder, name, bytes)?;
        written = written.saturating_add(1);
    }
    Ok(written)
}

/// ⛔ **How many names a file is tried under** — `name`, then ` (2)` up to
/// ` (1000)`. ⚠ A bound, and past it the export stops and says so: it never
/// falls back on a name that is taken.
const MAX_TRIES: u32 = 1_000;

/// ⛔⛔ **ONE FILE, CREATED NEW UNDER THE FIRST FREE NAME** — S4-1, M3's
/// closeout (2026-10-31).
///
/// ▶ This looked for a free name with `exists()` and then wrote with
/// `write_atomic`, which RENAMES over its target — so after 999 taken names it
/// wrote over the thousandth, and a name taken between the look and the write
/// was written over too. `SECURITY.md` promises *never over a file that is
/// already there*.
///
/// ⛔ **`create_new` (`O_EXCL`) is the check and the claim in one step**: the
/// operating system refuses it when anything holds the name — a file, a
/// directory, a link planted where a file would go, which is refused rather
/// than followed — and that refusal moves on to the next name. ⚠ Not renamed
/// into place: no rename every platform has refuses an existing target, so a
/// crash mid-write can leave this one new file short — never one of the
/// producer's own changed. A write that fails takes away the file it made.
///
/// ⚠ `name` is a bare file name ([`crate::companion::numbered`] makes every
/// one), so `join` cannot leave the folder: no separator, no root, no prefix.
fn write_new(folder: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let dotted = if extension.is_empty() {
        String::new()
    } else {
        format!(".{extension}")
    };
    for n in 1..=MAX_TRIES {
        let path = if n == 1 {
            folder.join(name)
        } else {
            folder.join(format!("{stem} ({n}){dotted}"))
        };
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            // ⛔ F2-7 (M3's closeout, round two): **Windows answers a name a
            // directory or a junction holds with "Access is denied"**, not
            // "already exists" — so the export stopped there rather than
            // taking ` (2)`. Anything at all at the name, by a look that
            // follows no link, makes it a taken name; nothing is opened or
            // written through it either way.
            Err(_) if std::fs::symlink_metadata(&path).is_ok() => continue,
            Err(error) => return Err(format!("{name} could not be written: {error}")),
        };
        let written = file
            .write_all(bytes)
            .and_then(|()| file.flush())
            .and_then(|()| file.sync_all());
        if let Err(error) = written {
            drop(file);
            // ⚠ Ours — made a moment ago by `create_new` — so it may go.
            let _ = std::fs::remove_file(&path);
            return Err(format!("{name} could not be written: {error}"));
        }
        return Ok(path);
    }
    Err(format!(
        "{name} could not be written: that folder already holds it and {} numbered \
         copies of it, so nothing was written over.",
        MAX_TRIES - 1
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slot that was never rendered — a ramp, so its bytes are its own.
    fn slot(name: &str, frames: usize) -> Slot {
        #[allow(clippy::cast_precision_loss)]
        let samples: Vec<f32> = (0..frames * 2)
            .map(|at| (at as f32 / 1_000.0).sin() * 0.5)
            .collect();
        Slot {
            type_id: format!("factory.{}", name.to_lowercase()),
            name: name.to_owned(),
            instrument: name.to_owned(),
            samples: Arc::from(samples),
            sample_rate: 48_000.0,
        }
    }

    /// A folder of its own, removed afterwards.
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("wavelyne-pack-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("a scratch folder");
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_rack_holds_twenty_five_and_refuses_the_twenty_sixth() {
        let mut rack = Rack::default();
        for at in 0..MAX_SLOTS {
            rack.push(slot(&format!("Cello{at}"), 480))
                .expect("⛔ under the bound");
        }
        assert!(rack.is_full(), "⛔ twenty-five is full");
        assert!(
            rack.push(slot("One more", 480)).is_err(),
            "⛔ a twenty-sixth one-shot"
        );
        let view = rack.view();
        assert_eq!(view.slots.len(), MAX_SLOTS);
        assert_eq!(view.max, 25, "⛔ the page is told the bound");
    }

    #[test]
    fn a_swap_and_a_removal_touch_only_their_own_slot() {
        let mut rack = Rack::default();
        for name in ["Cello", "Flute", "Tuba"] {
            rack.push(slot(name, 480)).expect("room");
        }
        assert!(
            rack.replace(1, slot("Oboe", 960)),
            "⛔ the swap found no slot"
        );
        assert!(!rack.replace(9, slot("Nothing", 1)), "a swap past the end");
        let names: Vec<String> = rack.view().slots.into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["Cello", "Oboe", "Tuba"]);
        assert!(rack.remove(0));
        assert!(!rack.remove(5));
        assert_eq!(rack.slot(0).map(|s| s.name.as_str()), Some("Oboe"));
        let view = rack.view();
        assert!(
            (view.slots[0].seconds - 0.02).abs() < 1e-9,
            "⛔ 960 frames at 48 kHz"
        );
    }

    #[test]
    fn the_files_are_numbered_wavs_of_every_frame() {
        let mut rack = Rack::default();
        rack.push(slot("Cello", 480)).expect("room");
        rack.push(slot("Cello", 240)).expect("room");
        rack.push(slot("Bad/Name:*", 100)).expect("room");
        let files = rack.files().expect("⛔ the rack would not write");
        let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names.len(), 3);
        assert_eq!(names[0], "01-Cello.wav");
        assert_eq!(
            names[1], "02-Cello.wav",
            "⛔ two slots of one preset are two files"
        );
        assert!(
            !names[2].contains(['/', ':', '*']),
            "⛔ a name the file system refuses: {}",
            names[2]
        );
        let (_, bytes) = &files[0];
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        // ⚠ 24-bit stereo: six bytes a frame, and every frame is there.
        assert!(bytes.len() >= 480 * 6, "⛔ frames were lost on the way out");
    }

    #[test]
    fn an_export_never_writes_over_a_file_that_is_there() {
        let folder = Folder::new("export");
        let mut rack = Rack::default();
        rack.push(slot("Cello", 480)).expect("room");
        let files = rack.files().expect("files");
        assert_eq!(
            write_into(&folder.0, &files),
            Ok(1),
            "⛔ the file was not written"
        );
        assert_eq!(write_into(&folder.0, &files), Ok(1), "a second export");
        assert!(folder.0.join("01-Cello.wav").is_file());
        assert!(
            folder.0.join("01-Cello (2).wav").is_file(),
            "⛔ the second export did not take a free name"
        );
        assert_eq!(
            write_new(&folder.0, "01-Cello.wav", b"third"),
            Ok(folder.0.join("01-Cello (3).wav"))
        );
    }

    /// ⛔⛔ **F2-7 — A NAME HELD BY A FOLDER IS A TAKEN NAME.** ▶ Windows
    /// answers `create_new` over a directory (or a junction) with *Access is
    /// denied*, not *already exists*, so the export stopped there instead of
    /// taking ` (2)`. ⚠ Everywhere else it is *already exists*; the test holds
    /// on every platform.
    #[test]
    fn a_name_held_by_a_folder_takes_the_next_name() {
        let folder = Folder::new("dir-held");
        std::fs::create_dir(folder.0.join("01-Cello.wav")).expect("a folder with that name");
        let mut rack = Rack::default();
        rack.push(slot("Cello", 480)).expect("room");
        let files = rack.files().expect("files");
        assert_eq!(
            write_into(&folder.0, &files),
            Ok(1),
            "⛔ a folder holding the name stopped the export"
        );
        assert!(
            folder.0.join("01-Cello (2).wav").is_file(),
            "⛔ the next free name was not taken"
        );
        assert!(
            folder.0.join("01-Cello.wav").is_dir(),
            "⛔ the folder holding the name was touched"
        );
    }

    /// ⛔⛔ **S4-1 — "NEVER WRITES OVER A FILE" HOLDS PAST THE LAST FREE NAME.**
    /// ▶ With `name` and `name (2)`…`name (1000)` all taken, the export
    /// renamed over the thousandth — a producer's own file, gone.
    #[test]
    fn an_export_with_every_name_taken_refuses_and_writes_over_nothing() {
        let folder = Folder::new("full");
        let mut taken = vec![folder.0.join("01-Cello.wav")];
        taken.extend((2..=MAX_TRIES).map(|n| folder.0.join(format!("01-Cello ({n}).wav"))));
        for path in &taken {
            std::fs::write(path, b"mine").expect("a producer's own file");
        }
        let mut rack = Rack::default();
        rack.push(slot("Cello", 480)).expect("room");
        let files = rack.files().expect("files");
        let answer = write_into(&folder.0, &files);
        assert!(
            answer
                .as_ref()
                .is_err_and(|refusal| refusal.contains("01-Cello")),
            "⛔ an export with no free name answered {answer:?}"
        );
        for path in &taken {
            assert_eq!(
                std::fs::read(path).ok().as_deref(),
                Some(&b"mine"[..]),
                "⛔ {} was written over",
                path.display()
            );
        }
    }

    /// ⛔ **S4-4 — A SWAP LANDS ONLY ON THE SLOT IT RE-ROLLED.** ▶ The guard
    /// compared the preset at the index, so a removal that moved a second slot
    /// of the same preset into its place took the swap in its stead.
    #[test]
    fn a_swap_lands_only_on_the_slot_it_rerolled() {
        let mut rack = Rack::default();
        for name in ["Flute", "Cello", "Cello"] {
            rack.push(slot(name, 480)).expect("room");
        }
        let rerolled = rack.tag(1).expect("the first Cello");
        // ⚠ While it renders, the slot is taken out and the other Cello moves
        // up into its place.
        assert!(rack.remove(1));
        assert!(
            !rack.swap(1, &rerolled, slot("Oboe", 960)),
            "⛔ the swap landed on the other Cello"
        );
        let names: Vec<String> = rack.view().slots.into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["Flute", "Cello"]);
        let flute = rack.tag(0).expect("the Flute");
        assert!(
            rack.swap(0, &flute, slot("Piccolo", 480)),
            "a swap whose slot is still there"
        );
    }

    #[test]
    fn a_rendered_slot_is_its_instrument_and_a_swap_is_another_take() {
        let first = render("factory.cello", 48_000.0).expect("⛔ the Cello did not render");
        assert_eq!(first.instrument, "Cello");
        assert!(!first.samples.is_empty());
        let other = swapped(&first, 48_000.0).expect("⛔ the swap rendered nothing");
        assert_ne!(other.type_id, first.type_id);
        assert_eq!(
            other.instrument, "Cello",
            "⛔ a swap changed the instrument"
        );
        assert!(
            render("compressor", 48_000.0).is_none(),
            "an effect has no one-shot"
        );
    }
}
