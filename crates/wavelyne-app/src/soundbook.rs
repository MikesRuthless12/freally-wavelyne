//! ⛔⛔ **THE PRODUCER'S STARS AND SAVED SOUNDS** — TASK-382, FR-102.
//!
//! ▶ `docs/prd.md` § 8.13: *"all 1,648 instruments in categories, folders and
//! chips, in virtualised rows, with search and stars"*, and the roadmap's
//! *save a sound*. Two things a producer keeps about the instrument browser,
//! and they are **this machine's**, never the project's: a star is how this
//! person finds their Cello again, and a project opened on a collaborator's
//! machine must not rearrange that person's browser.
//!
//! ## ⛔ Why Wavelyne's own document, not the Freally family's shared file
//!
//! `freally-library` has a shared `instruments.json` with favourites in it
//! (`instruments::Favourite::Preset`), read by every Freally product on the
//! machine. ⚠ It is behind the crate's off-by-default `fs` feature, it names a
//! preset by MIDI Master's `format_id` rather than by the type id a project
//! holds, it has no saved sounds of the kind Wavelyne can make (a device's
//! settings), and `wavelyne-app` deliberately does not depend on
//! `freally-library` (see `wavelyne_dsp::secretarium`'s re-exports). So the
//! stars live beside `preferences.json`, written the way it is
//! ([`crate::store::update_document`]: atomic, one lock for the process).
//! Sharing them with MIDI Master is a question for the owner, not a default.
//!
//! ## ⛔ A saved sound is a RECIPE LINE, and that is the safety property
//!
//! ▶ MIDI Master's TASK-153: *"the ability to create new 'Presets' under its own
//! category and preset name, which the end user will pick."* Wavelyne already
//! has a format for *a stock device's settings*: the recipe line (TASK-084,
//! `wavelyne_dsp::preset`), whose reader is in `SECURITY.md`'s table — length
//! checked before anything is allocated, an unknown device refused by name,
//! every value checked against its own control's range and **refused rather
//! than clamped**, a `NaN` refused. A sound is that line with a name and a
//! folder, so the file this module reads back is held to every one of those
//! rules by the reader that already enforces them — and, like a recipe, it has
//! structurally nowhere to put a path.
//!
//! ⛔ **Untrusted on every read.** It is a file in the data folder that a crash,
//! a hand edit or a newer Wavelyne may have written. [`read`] bounds the file
//! and every list, re-validates every entry and drops what does not hold; a
//! newer version — and, from M3's closeout (R4-4), a copy this build cannot
//! read at all: damaged, not text, too large — is read as nothing and never
//! written over ([`crate::store::read_document_whole`]).

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

/// The document's name in Wavelyne's data folder.
pub const FILE: &str = "instrument-browser.json";

/// The format this build writes. ⚠ A file of a newer one reads as empty and is
/// never written over — see [`read`].
pub const VERSION: u64 = 1;

/// ⛔ The most bytes of the file read at all.
pub const MAX_FILE_BYTES: usize = 1 << 20;

/// ⛔ **How many stars are kept.** ⚠ More than the 1,648, so starring every
/// instrument in the library — and a few of their presets — is never refused;
/// a bound all the same, because every star read back resolves a row through
/// `secretarium::find`, which keeps a variant's row for the life of the process.
pub const MAX_STARS: usize = 4_096;

/// ⛔ How many saved sounds are kept — MIDI Master's own bound on its
/// favourites (`instruments::MAX_FAVOURITES`), for the same reason: a list a
/// person scrolls, not a database.
pub const MAX_SOUNDS: usize = 500;

/// The longest name a sound keeps, in characters.
pub const MAX_NAME_CHARS: usize = 80;

/// The longest folder name, in characters.
pub const MAX_CATEGORY_CHARS: usize = 40;

/// The longest type id a star may carry — a variant's is under fifty.
const MAX_ID_CHARS: usize = 96;

/// ⛔ **One saved sound.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    /// Stable within this file — `s1`, `s2` — so a row can be removed by it.
    pub id: String,
    /// What the producer called it.
    pub name: String,
    /// ⛔ **The folder it is filed under**, which the producer picks. Empty is
    /// no folder.
    pub category: String,
    /// ⚠ **Read off the recipe on every load, never stored** — the line names
    /// its device, and a second copy beside it is a second answer.
    pub type_id: String,
    /// The instrument's own name — *Cello* — for the row beside the
    /// producer's name. ⚠ Derived, like `type_id`.
    pub instrument: String,
    /// The settings, as a recipe line ([`crate::recipe`]).
    pub recipe: String,
}

/// ⛔ **What the browser keeps for this person.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Soundbook {
    /// The starred instruments, by type id, in the order they were starred.
    pub stars: Vec<String>,
    /// The saved sounds, in the order they were saved.
    pub sounds: Vec<Sound>,
    /// ⛔ **Why the copy on disk was not read** — said when the browser opens
    /// (F2-10, M3's closeout round two). `None` for a copy read whole, or none
    /// at all. ⚠ Set by [`load`] alone: a change is refused instead
    /// ([`update`]), so a book answered by one never carries it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unread: Option<Unread>,
}

/// ⛔ **Why a copy of the browser's library was not read**, by name — the
/// browser says it in the producer's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Unread {
    /// Not this format, not text, or too large.
    Damaged,
    /// Written by a newer Wavelyne.
    Newer,
    /// ⛔ **Could not be opened or read just now** — held by another program
    /// (a backup, a sync client, a virus scan), refused, or not a file: nothing
    /// says its bytes are wrong, so the browser says try again, never *"move it
    /// aside"* (F3P-8, M3's closeout round three).
    Unreadable,
}

/// ⛔ **The file read**, and whether this build may write it back.
///
/// ⚠ `false` for a file a newer Wavelyne wrote, one too large to read, and
/// one that is not this format at all: writing over any of them would destroy
/// what this build cannot see.
#[must_use]
pub fn read(text: Option<&str>) -> (Soundbook, bool) {
    let (book, why) = read_why(text);
    (book, why.is_none())
}

/// [`read`], with why a copy may not be written back — the reason the browser
/// says on open ([`Soundbook::unread`], F2-10).
fn read_why(text: Option<&str>) -> (Soundbook, Option<Unread>) {
    let mut book = Soundbook::default();
    let Some(text) = text else {
        return (book, None);
    };
    // ⛔ **The bound before the parser is handed anything.**
    if text.len() > MAX_FILE_BYTES {
        return (book, Some(Unread::Damaged));
    }
    let Ok(Value::Object(stored)) = serde_json::from_str::<Value>(text) else {
        // ⛔ R4-4, M3's closeout: **not this format at all — a truncated
        // write, a hand edit — is kept, never started again over.** ▶ This
        // said *"nothing in it can be kept, and starting again over it loses
        // nothing"*; what it lost was every saved sound a producer could have
        // got back by mending one bracket.
        return (book, Some(Unread::Damaged));
    };
    if stored.get("version").and_then(Value::as_u64).unwrap_or(0) > VERSION {
        return (book, Some(Unread::Newer));
    }
    if let Some(Value::Array(stars)) = stored.get("stars") {
        for star in stars.iter().filter_map(Value::as_str) {
            if book.stars.len() >= MAX_STARS {
                break;
            }
            if starrable(star) && !book.stars.iter().any(|kept| kept == star) {
                book.stars.push(star.to_owned());
            }
        }
    }
    if let Some(Value::Array(sounds)) = stored.get("sounds") {
        for entry in sounds {
            if book.sounds.len() >= MAX_SOUNDS {
                break;
            }
            let field = |key: &str| entry.get(key).and_then(Value::as_str);
            let (Some(id), Some(name), Some(recipe)) =
                (field("id"), field("name"), field("recipe"))
            else {
                continue;
            };
            if !valid_id(id) || book.sounds.iter().any(|kept| kept.id == id) {
                continue;
            }
            if let Ok(sound) = sound_of(id, name, field("category").unwrap_or(""), recipe) {
                book.sounds.push(sound);
            }
        }
    }
    (book, None)
}

/// [`read`]'s book alone.
#[must_use]
pub fn parse(text: Option<&str>) -> Soundbook {
    read(text).0
}

/// ⛔ **The file's text** — what [`read`] reads back as the same book.
///
/// ⚠ **The derived fields are not written**: `typeId` and `instrument` are
/// read off the recipe on every load, so a file cannot make a line for one
/// device say it is another.
#[must_use]
pub fn to_json(book: &Soundbook) -> String {
    let sounds: Vec<Value> = book
        .sounds
        .iter()
        .map(|sound| {
            serde_json::json!({
                "id": sound.id,
                "name": sound.name,
                "category": sound.category,
                "recipe": sound.recipe,
            })
        })
        .collect();
    let stored = serde_json::json!({
        "version": VERSION,
        "stars": book.stars,
        "sounds": sounds,
    });
    let mut text = serde_json::to_string_pretty(&stored).unwrap_or_default();
    text.push('\n');
    text
}

/// ⛔ **Star an instrument, or lift its star.**
///
/// # Errors
/// A sentence a producer can act on: not one of the 1,648 (or a preset of
/// one), or the stars at their bound.
pub fn star(book: &mut Soundbook, type_id: &str, on: bool) -> Result<(), String> {
    if !on {
        book.stars.retain(|kept| kept != type_id);
        return Ok(());
    }
    if book.stars.iter().any(|kept| kept == type_id) {
        return Ok(());
    }
    if !starrable(type_id) {
        return Err("Only one of the factory instruments can be starred.".to_owned());
    }
    if book.stars.len() >= MAX_STARS {
        return Err(format!("You already have {MAX_STARS} stars."));
    }
    book.stars.push(type_id.to_owned());
    Ok(())
}

/// ⛔ **Whether a star can hold this id** — one of the 1,648 or a preset of
/// one (`secretarium::find`, which refuses anything else by name), within a
/// length a type id has. ⚠ The bound first, so a hostile id is never parsed.
fn starrable(type_id: &str) -> bool {
    type_id.len() <= MAX_ID_CHARS && wavelyne_dsp::secretarium::find(type_id).is_some()
}

/// ⚠ A sound's id: `s` and up to nine digits — nothing a page could make
/// into anything but a key.
fn valid_id(id: &str) -> bool {
    id.strip_prefix('s').is_some_and(|digits| {
        (1..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
    })
}

/// ⚠ A name, cleaned: control characters out, at most `most` characters,
/// trimmed. `None` when nothing is left.
fn clean(text: &str, most: usize) -> Option<String> {
    let kept: String = text.chars().filter(|c| !c.is_control()).collect();
    let cut: String = kept.trim().chars().take(most).collect();
    let cut = cut.trim().to_owned();
    (!cut.is_empty()).then_some(cut)
}

/// ⛔ **What the sound's line builds, if it is an instrument** — its name.
///
/// ⚠ A factory instrument by its own name (*Cello*), and one of the roster's
/// built instruments by its spec's; an effect, a note device or anything this
/// build cannot make is `None`.
fn instrument_of(type_id: &str) -> Option<String> {
    if let Some(row) = wavelyne_dsp::secretarium::find(type_id) {
        return Some(row.name.to_owned());
    }
    let spec = wavelyne_dsp::registry::find(type_id)?;
    (spec.category == wavelyne_dsp::device::Category::Instrument
        && spec.status == wavelyne_dsp::device::Status::Built)
        .then(|| spec.name.to_owned())
}

/// ⛔ **One sound, checked** — the line through the recipe reader, the device
/// it names an instrument, the name and the folder cleaned.
fn sound_of(id: &str, name: &str, category: &str, recipe: &str) -> Result<Sound, String> {
    let name = clean(name, MAX_NAME_CHARS).ok_or_else(|| "A sound needs a name.".to_owned())?;
    let category = clean(category, MAX_CATEGORY_CHARS).unwrap_or_default();
    let recipe = recipe.trim();
    let (type_id, _) = crate::recipe::read(recipe)?;
    let instrument = instrument_of(&type_id)
        .ok_or_else(|| "Only an instrument can be saved as a sound.".to_owned())?;
    Ok(Sound {
        id: id.to_owned(),
        name,
        category,
        type_id,
        instrument,
        recipe: recipe.to_owned(),
    })
}

/// ⛔⛔ **SAVE A SOUND** — `recipe` is the device's settings, `name` and
/// `category` what the producer typed. Answers the new sound's id.
///
/// # Errors
/// No name; a line the recipe reader refuses; a line for a device that is not
/// an instrument; the sounds at their bound.
pub fn save(
    book: &mut Soundbook,
    name: &str,
    category: &str,
    recipe: &str,
) -> Result<String, String> {
    if book.sounds.len() >= MAX_SOUNDS {
        return Err(format!("You already have {MAX_SOUNDS} sounds."));
    }
    // ⚠ One past the highest id the book holds — never a reused one, so a row
    // removed in one window cannot be confused with a sound saved in another.
    let next = book
        .sounds
        .iter()
        .filter_map(|sound| sound.id.strip_prefix('s')?.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let id = format!("s{next}");
    if !valid_id(&id) {
        return Err("The browser's library has no room for another sound.".to_owned());
    }
    let sound = sound_of(&id, name, category, recipe)?;
    book.sounds.push(sound);
    Ok(id)
}

/// Remove a saved sound. Answers whether one went.
pub fn remove(book: &mut Soundbook, id: &str) -> bool {
    let before = book.sounds.len();
    book.sounds.retain(|sound| sound.id != id);
    book.sounds.len() != before
}

/// One saved sound, by its id.
#[must_use]
pub fn find<'a>(book: &'a Soundbook, id: &str) -> Option<&'a Sound> {
    book.sounds.iter().find(|sound| sound.id == id)
}

/// ⛔ **What this machine has kept**, read from the data folder.
#[must_use]
pub fn load() -> Soundbook {
    crate::store::data_dir().map_or_else(Soundbook::default, |dir| load_in(&dir))
}

/// [`load`] in a given folder — so a test can read without this machine's
/// data directory.
///
/// ⛔⛔ **A COPY THAT CANNOT BE READ SAYS WHY** (F2-10, M3's closeout round
/// two): an empty book, with [`Soundbook::unread`] naming the reason, and
/// [`update`] refuses to write over it (R4-4). ▶ The browser opened on an
/// empty library in silence — every star and saved sound gone, as far as the
/// producer could tell, until a star was refused. ⚠ Bounded before it is read.
///
/// ⛔ **Damaged only for bytes that are not this format** — F3P-8, round
/// three. ▶ Every error reading it was called damaged, so a copy another
/// program held for a moment opened the browser on *"move it aside to start a
/// new library"*: advice that loses every star and saved sound for nothing.
/// ⚠ `InvalidData` is the reader's own word for *not text* and *over the
/// bound*; any other error is [`Unread::Unreadable`] — try again.
fn load_in(dir: &std::path::Path) -> Soundbook {
    let why = match crate::store::read_document_whole_in(dir, FILE, MAX_FILE_BYTES) {
        Ok(text) => {
            let (mut book, why) = read_why(text.as_deref());
            book.unread = why;
            return book;
        }
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => Unread::Damaged,
        Err(_) => Unread::Unreadable,
    };
    Soundbook {
        unread: Some(why),
        ..Soundbook::default()
    }
}

/// ⛔⛔ **READ, CHANGE AND WRITE THE BOOK AS ONE STEP** — through
/// [`crate::store::update_document`], so two windows starring at once lose
/// neither star. Answers the book as written.
///
/// # Errors
/// `change`'s own refusal, a file this build may not write over, or a write
/// that failed — each a sentence.
pub fn update(
    change: impl FnOnce(&mut Soundbook) -> Result<(), String>,
) -> Result<Soundbook, String> {
    let dir = crate::store::data_dir().ok_or_else(|| {
        "The browser's library could not be written: this machine has no application data \
         directory."
            .to_owned()
    })?;
    update_in(&dir, change)
}

/// [`update`] in a given folder — the whole of it, so a test can drive it
/// without this machine's data directory.
fn update_in(
    dir: &std::path::Path,
    change: impl FnOnce(&mut Soundbook) -> Result<(), String>,
) -> Result<Soundbook, String> {
    let mut outcome: Result<Soundbook, String> =
        Err("The browser's library was not changed.".to_owned());
    // ⛔ R4-4: read WHOLE or not at all — a copy that cannot be opened, is not
    // text or is over the bound is an error, never "no file", so it is never
    // written over.
    crate::store::update_document_whole_in(dir, FILE, MAX_FILE_BYTES, |before| {
        let (mut book, writable) = read(before);
        if !writable {
            outcome = Err(format!(
                "The browser's library ({FILE} in Wavelyne's data folder) is damaged or from a \
                 newer Wavelyne, so it was left as it is. Move it aside to start a new one."
            ));
            return None;
        }
        match change(&mut book) {
            Ok(()) => {
                let text = to_json(&book);
                outcome = Ok(book);
                Some(text)
            }
            Err(refusal) => {
                outcome = Err(refusal);
                None
            }
        }
    })
    .map_err(|error| {
        format!(
            "The browser's library ({FILE} in Wavelyne's data folder) was left as it is: {error}"
        )
    })?;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::id::DeviceId;
    use wavelyne_project::track::{Device, DeviceKind, Domain};

    fn stock(type_id: &str, params: Vec<f64>) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            domain: Domain::Instrument,
            enabled: true,
            state: Vec::new(),
            params,
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    /// A Cello's settings, as the rack's *Copy recipe* would write them.
    fn cello_line() -> String {
        let values = crate::panel::defaults_of("factory.cello");
        crate::recipe::of(&stock("factory.cello", values)).expect("a factory instrument has a line")
    }

    #[test]
    fn a_star_is_kept_once_and_lifted() {
        let mut book = Soundbook::default();
        star(&mut book, "factory.cello", true).expect("⛔ the Cello could not be starred");
        star(&mut book, "factory.cello", true).expect("starring twice is not an error");
        assert_eq!(
            book.stars,
            vec!["factory.cello".to_owned()],
            "⛔ a star kept twice"
        );
        star(&mut book, "factory.flute", true).expect("a second star");
        star(&mut book, "factory.cello", false).expect("lifting a star");
        assert_eq!(book.stars, vec!["factory.flute".to_owned()]);
    }

    #[test]
    fn only_an_instrument_this_build_has_can_be_starred() {
        let mut book = Soundbook::default();
        // ⚠ A compressor is not in the instrument browser, and a name nothing
        // knows is not guessed at.
        assert!(
            star(&mut book, "compressor", true).is_err(),
            "⛔ an effect was starred"
        );
        assert!(star(&mut book, "factory.nothing-at-all", true).is_err());
        assert!(
            star(&mut book, &"x".repeat(500), true).is_err(),
            "⛔ an unbounded id"
        );
        // ⛔ A preset of one is an instrument too — a swapped PACK slot is one.
        star(&mut book, "factory.cello@3.5.0.0", true).expect("⛔ a preset could not be starred");
        assert_eq!(book.stars.len(), 1);
    }

    #[test]
    fn a_saved_sound_is_its_recipe_its_name_and_its_folder() {
        let mut book = Soundbook::default();
        let line = cello_line();
        let id = save(&mut book, "  Warm Cello\u{7}  ", " Strings ", &line)
            .expect("⛔ the sound was not saved");
        let sound = find(&book, &id).expect("⛔ the saved sound is not in the book");
        assert_eq!(
            sound.name, "Warm Cello",
            "the name is trimmed and has no control characters"
        );
        assert_eq!(sound.category, "Strings");
        assert_eq!(
            sound.type_id, "factory.cello",
            "⛔ the sound forgot what it is"
        );
        assert_eq!(sound.instrument, "Cello");
        assert_eq!(sound.recipe, line);

        let second = save(&mut book, "Dry Cello", "", &line).expect("a second sound");
        assert_ne!(second, id, "⛔ two sounds share an id");
        assert!(remove(&mut book, &id), "the first could not be removed");
        assert!(find(&book, &id).is_none());
        assert!(!remove(&mut book, &id), "removed twice");
        assert_eq!(book.sounds.len(), 1);
    }

    #[test]
    fn a_sound_needs_a_name_and_an_instrument_s_line() {
        let mut book = Soundbook::default();
        let line = cello_line();
        assert!(
            save(&mut book, "   ", "", &line).is_err(),
            "⛔ a sound with no name"
        );
        assert!(
            save(&mut book, "x", "", "not a recipe").is_err(),
            "⛔ a line nothing reads"
        );
        // ⛔ A compressor's settings are a recipe, and not a sound.
        let effect = crate::recipe::of(&stock("compressor", Vec::new())).expect("vise has a line");
        assert!(
            save(&mut book, "Squash", "", &effect).is_err(),
            "⛔ an effect saved as a sound"
        );
        assert!(book.sounds.is_empty());
    }

    #[test]
    fn the_book_reads_back_what_it_wrote() {
        let mut book = Soundbook::default();
        star(&mut book, "factory.cello", true).expect("a star");
        star(&mut book, "factory.cello@3.5.0.0", true).expect("a preset's star");
        save(&mut book, "Warm Cello", "Strings", &cello_line()).expect("a sound");
        let text = to_json(&book);
        assert_eq!(
            parse(Some(&text)),
            book,
            "⛔ the file does not read back as the book"
        );
        let (_, writable) = read(Some(&text));
        assert!(writable);
    }

    #[test]
    fn a_hostile_file_reads_as_what_holds() {
        // ⛔ Untrusted on every read: what does not hold is dropped, and the
        // rest survives it.
        let line = cello_line();
        let text = serde_json::json!({
            "version": 1,
            "stars": ["factory.cello", "factory.cello", 7, "compressor", "factory.nothing", "factory.flute"],
            "sounds": [
                { "id": "s1", "name": "Warm\u{0} Cello", "category": "Strings", "recipe": line },
                { "id": "s1", "name": "Twice", "category": "", "recipe": line },
                { "id": "../../x", "name": "Bad id", "category": "", "recipe": line },
                { "id": "s2", "name": "Bad line", "category": "", "recipe": "wavelyne:1:modelled_synth:!!" },
                { "id": "s3", "name": "", "category": "", "recipe": line },
                { "id": "s4", "name": 12, "recipe": line },
            ],
        })
        .to_string();
        let book = parse(Some(&text));
        assert_eq!(
            book.stars,
            vec!["factory.cello".to_owned(), "factory.flute".to_owned()]
        );
        assert_eq!(book.sounds.len(), 1, "⛔ {:?}", book.sounds);
        assert_eq!(book.sounds[0].name, "Warm Cello");

        for broken in ["", "not json", "[]", "{\"stars\": 3}"] {
            assert_eq!(parse(Some(broken)), Soundbook::default(), "{broken:?}");
        }
        assert_eq!(parse(None), Soundbook::default());

        // ⛔ A newer Wavelyne's file is read as nothing AND never written over.
        let (newer, writable) = read(Some(r#"{"version": 99, "stars": ["factory.cello"]}"#));
        assert_eq!(newer, Soundbook::default());
        assert!(!writable, "⛔ a newer file would be written over");
        let huge = format!("{{\"stars\": [\"{}\"]}}", "a".repeat(MAX_FILE_BYTES));
        assert!(
            !read(Some(&huge)).1,
            "⛔ a file over the bound would be written over"
        );
    }

    #[test]
    fn the_bounds_hold() {
        let mut book = Soundbook::default();
        let line = cello_line();
        for at in 0..MAX_SOUNDS {
            save(&mut book, &format!("Cello {at}"), "", &line).expect("under the bound");
        }
        assert!(
            save(&mut book, "One more", "", &line).is_err(),
            "⛔ past the bound"
        );
        let long = "n".repeat(MAX_NAME_CHARS * 2);
        let mut fresh = Soundbook::default();
        let id = save(&mut fresh, &long, &long, &line).expect("a long name is cut, not refused");
        let sound = find(&fresh, &id).expect("saved");
        assert_eq!(sound.name.chars().count(), MAX_NAME_CHARS);
        assert_eq!(sound.category.chars().count(), MAX_CATEGORY_CHARS);
    }

    /// ⛔⛔ **R4-4 — A LIBRARY THIS BUILD CANNOT READ IS NEVER WRITTEN OVER.**
    /// ▶ A file that did not parse read as *"nothing in it can be kept"*, and
    /// one that was not text read as no file at all — so the next star wrote
    /// an empty book over every saved sound the producer had.
    #[test]
    fn a_library_this_build_cannot_read_is_never_written_over() {
        assert!(
            !read(Some("{ not json")).1,
            "⛔ a library that does not parse would be written over"
        );
        let dir = std::env::temp_dir().join(format!("wavelyne-soundbook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let path = dir.join(FILE);
        let damaged: [&[u8]; 3] = [
            b"\xFF\xFE not text at all",
            br#"{ "version": 1, "stars": ["factory.cello""#,
            &[b' '; MAX_FILE_BYTES + 1],
        ];
        for bytes in damaged {
            std::fs::write(&path, bytes).expect("the damaged library");
            let answer = update_in(&dir, |book| star(book, "factory.flute", true));
            assert!(
                answer.as_ref().is_err_and(|refusal| refusal.contains(FILE)),
                "⛔ a library this build cannot read answered {answer:?}"
            );
            assert_eq!(
                std::fs::read(&path).ok().as_deref(),
                Some(bytes),
                "⛔ the damaged library was written over"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔⛔ **F2-10 — A COPY THAT CANNOT BE READ SAYS SO WHEN THE BROWSER
    /// OPENS.** ▶ R4-4 stopped a damaged library being written over, and the
    /// browser still opened on an empty one in silence: every star and saved
    /// sound gone, as far as the producer could tell, until a star was refused.
    #[test]
    fn a_library_this_build_cannot_read_says_why_on_open() {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-soundbook-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        let path = dir.join(FILE);
        assert_eq!(load_in(&dir).unread, None, "no library is nothing to say");
        let cases: [(&[u8], Option<Unread>); 5] = [
            (
                br#"{ "version": 1, "stars": ["factory.cello""#,
                Some(Unread::Damaged),
            ),
            (b"\xFF\xFE not text at all", Some(Unread::Damaged)),
            (&[b' '; MAX_FILE_BYTES + 1], Some(Unread::Damaged)),
            (
                br#"{"version": 99, "stars": ["factory.cello"]}"#,
                Some(Unread::Newer),
            ),
            (br#"{"version": 1, "stars": ["factory.cello"]}"#, None),
        ];
        for (bytes, said) in cases {
            std::fs::write(&path, bytes).expect("the library");
            let book = load_in(&dir);
            assert_eq!(
                book.unread,
                said,
                "⛔ {:?} opened saying {:?}",
                String::from_utf8_lossy(&bytes[..bytes.len().min(40)]),
                book.unread
            );
        }
        assert_eq!(load_in(&dir).stars, ["factory.cello"]);
        let wire = serde_json::to_string(&load_in(&dir)).unwrap_or_default();
        assert!(
            !wire.contains("unread"),
            "a library read whole says nothing: {wire}"
        );
        std::fs::write(&path, b"{ not json").expect("the library");
        let wire = serde_json::to_string(&load_in(&dir)).unwrap_or_default();
        assert!(
            wire.contains(r#""unread":"damaged""#),
            "⛔ the page is not told: {wire}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⛔⛔ **F3P-8 — A COPY THAT COULD NOT BE OPENED JUST NOW IS NOT
    /// DAMAGED.** ▶ Every error reading it was called damaged, so a copy
    /// another program held for a moment — a backup, a sync client, a virus
    /// scan — opened the browser on *"damaged … move it aside to start a new
    /// library"*: advice that loses every star and saved sound for nothing.
    /// ⚠ Only bytes that are not this format are damaged; anything else says
    /// try again.
    #[test]
    fn a_library_that_could_not_be_opened_just_now_says_try_again() {
        let dir =
            std::env::temp_dir().join(format!("wavelyne-soundbook-busy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // ⚠ A folder where the file goes: nothing in it is the wrong format,
        // and it cannot be opened as a file on any system.
        std::fs::create_dir_all(dir.join(FILE)).expect("a folder in the file's place");
        let book = load_in(&dir);
        assert_eq!(book.unread, Some(Unread::Unreadable));
        let wire = serde_json::to_string(&book).unwrap_or_default();
        assert!(
            wire.contains(r#""unread":"unreadable""#),
            "⛔ a copy that could not be opened was called {wire}"
        );
        let _ = std::fs::remove_dir_all(&dir);
        // ⛔ Held by another program with no sharing — Windows' own lock, the
        // case this is for: unreadable while held, read whole once let go.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::create_dir_all(&dir).expect("a scratch folder");
            let path = dir.join(FILE);
            std::fs::write(&path, br#"{"version": 1, "stars": ["factory.cello"]}"#)
                .expect("the library");
            let held = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .expect("the library, held");
            let wire = serde_json::to_string(&load_in(&dir)).unwrap_or_default();
            assert!(
                wire.contains(r#""unread":"unreadable""#),
                "⛔ a copy another program held was called {wire}"
            );
            drop(held);
            let book = load_in(&dir);
            assert_eq!(book.unread, None, "let go, it reads whole");
            assert_eq!(book.stars, ["factory.cello"]);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
