//! Reading and setting single flags in the shared preferences document.
//!
//! ⛔ **The same read-modify-write rule as everything else that touches this
//! file.** Two processes own different keys in `preferences.json`: the front end
//! owns almost all of it, Rust owns `window`, and from § F-21's amendment Rust
//! also writes `splashSeen` — because the splash lives in its own window with
//! its own document and must not become a third writer of the front end's keys.
//!
//! ⚠ Every function here takes the document as text and hands text back. None
//! of them touch the disk: the caller does that, and these can be tested without
//! one.

use serde_json::Value;

/// ⛔ **A boolean key, if the document holds one** — the one parse every flag
/// is read through (SR-4).
///
/// ⚠ `None` for a missing key, a value that is not a JSON boolean, or a
/// document that does not parse. What `None` MEANS is the caller's default, and
/// each caller says it where it reads: [`flag_in`] is off unless literally
/// `true`; `crate::uisfx::on_in` is on unless literally `false`.
#[must_use]
pub fn bool_in(document: &str, key: &str) -> Option<bool> {
    serde_json::from_str::<Value>(document)
        .ok()
        .and_then(|value| value.get(key).and_then(Value::as_bool))
}

/// Should the intro play on this launch?
///
/// ⛔⛔ **First run only, never again** (the owner, 2026-12-04, for every Freally app: *"it only
/// shows the full intro the first time … most people just want to get to their apps"*; *"it can
/// just be literally a first run splash screen and literally never show again"*). It plays while
/// `splashSeen`, which Rust records when it has played through, is not `true`: no preferences
/// file, an empty one or a damaged one is a first run. `document` is the preferences file's text,
/// `None` when there is none.
///
/// ⚠ **The retired *Skip the splash screen* (`skipSplash`) is read past**, never honoured and
/// never written back: there is nothing left to skip. Until 2026-12-04 the intro played every
/// launch unless that choice and `splashSeen` were both set.
#[must_use]
pub fn splash_plays(document: Option<&str>) -> bool {
    document.is_none_or(|text| !flag_in(text, "splashSeen"))
}

/// Reads a boolean flag. ⚠ Anything that is not literally `true` is `false` —
/// a hand-edited `"skipSplash": "yes"` is not a yes.
#[must_use]
pub fn flag_in(document: &str, key: &str) -> bool {
    bool_in(document, key).unwrap_or(false)
}

/// Sets a boolean flag, leaving every other key alone.
///
/// ⛔ Read-modify-write, never a blind replace — see the module note. Returns
/// `None` only if the result could not be serialised, which cannot happen for a
/// document that just parsed.
///
/// ⚠ A document that is not a JSON object is replaced rather than refused. A
/// truncated or hand-broken file would otherwise mean this flag could never be
/// recorded again, and the splash would be mandatory for ever with no way to
/// turn it off.
#[must_use]
pub fn merge_flag(document: Option<&str>, key: &str, value: bool) -> Option<String> {
    merge_key(document, key, value.into())
}

/// ⛔ **Puts one key into the document, leaving every other key alone** — the
/// read-modify-write both [`merge_flag`] and `window::merge_geometry` are.
///
/// ⚠ A document that is not a JSON object is replaced rather than refused, for
/// the reasons both of those give.
pub(crate) fn merge_key(document: Option<&str>, key: &str, value: Value) -> Option<String> {
    let mut root = document
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));

    root.as_object_mut()?.insert(key.to_owned(), value);
    serde_json::to_string_pretty(&root).ok()
}

/// ⛔⛔ **A WINDOW'S CHANGED KEYS, MERGED INTO THE DOCUMENT ON DISK ONE KEY AT A
/// TIME** — CRS4/CRB3, RC review of 2026-09-24.
///
/// ▶ `preferences_write` REPLACED the file with what the page sent, keeping
/// only Rust's own keys. Every window is its own webview holding its own copy,
/// so a detached panel's write carried the theme it had read at launch and put
/// it back over the one the producer had just chosen in the main window.
///
/// ⛔ **So a write is a patch now**: the keys it names are set, every key it
/// does not name is left exactly as it is on disk, and Rust's own keys
/// (`window`, `splashSeen`) are put back whatever the patch says — the rule
/// `window::merge_preferences` holds. ⚠ Run it inside
/// [`crate::store::update_document`], whose lock is what makes the read and
/// the write one step.
///
/// ⚠ A patch that is not a JSON object is refused (`None`) — it came from our
/// own page, so it is a bug, and overwriting a good file with it is worse than
/// dropping the write. A document on disk that is not one is replaced.
///
/// ⛔⛔ **AN OBJECT INTO AN OBJECT GOES ONE LEVEL DEEPER** — #15, sync/session
/// review of 2026-09-25. ▶ The splits, the panels, the shortcuts, the export
/// defaults are each ONE key holding an object, so a window that dragged one
/// split sent — and put back — its own copy of every other. The page now sends
/// only the parts that moved, and a part is merged like a key: set if named,
/// taken away if `null` (a shortcut put back to its default), left alone if not
/// named. ⚠ One level and no further, and only where both sides are objects: a
/// `null` at the top is a real value (`locale: null` follows the system), and
/// `src/state/preferences.ts`'s `patched` is this same rule on the page's side.
#[must_use]
pub fn merge_patch(patch: &str, on_disk: Option<&str>) -> Option<String> {
    let patch: Value = serde_json::from_str(patch).ok()?;
    let patch = patch.as_object()?;
    let mut root = on_disk
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let object = root.as_object_mut()?;
    for (key, value) in patch {
        let Value::Object(parts) = value else {
            object.insert(key.clone(), value.clone());
            continue;
        };
        // ⚠ A setting the file does not hold as an object yet starts empty.
        let held = object
            .entry(key.clone())
            .and_modify(|held| {
                if !held.is_object() {
                    *held = serde_json::json!({});
                }
            })
            .or_insert_with(|| serde_json::json!({}));
        let Some(held) = held.as_object_mut() else {
            continue;
        };
        for (part, next) in parts {
            if next.is_null() {
                held.remove(part);
            } else {
                held.insert(part.clone(), next.clone());
            }
        }
    }
    let merged = serde_json::to_string_pretty(&root).ok()?;
    crate::window::merge_preferences(&merged, on_disk)
}

/// ⛔⛔ **WHERE EXPORTS GO, WRITTEN BY THE NATIVE PICKER ALONE** (Gemini's review, S-8).
///
/// `export.folder` is Rust's: a page may clear it back to *ask each time*
/// (`window::merge_preferences` keeps every other value a page sends out), and
/// this writes the folder the producer chose in the operating system's own
/// picker, every other key as it was. ⚠ A document on disk that is not an
/// object is replaced, as [`merge_flag`] does.
#[must_use]
pub fn set_export_folder(on_disk: Option<&str>, folder: &str) -> Option<String> {
    let mut root = on_disk
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let object = root.as_object_mut()?;
    let export = object
        .entry("export")
        .and_modify(|held| {
            if !held.is_object() {
                *held = serde_json::json!({});
            }
        })
        .or_insert_with(|| serde_json::json!({}));
    export
        .as_object_mut()?
        .insert("folder".to_owned(), Value::String(folder.to_owned()));
    serde_json::to_string_pretty(&root).ok()
}

/// ⛔⛔ **THE EXPORT SETTINGS OUT OF THE PREFERENCES DOCUMENT.**
///
/// ▶ Settings ▸ Export writes an `export` object here — format, depth,
/// dither, rate, writes, stem pattern, folder, normalise, tail — and until
/// 2026-09-17 **nothing read it back**. The only export in the product took no
/// settings at all and hard-coded 24-bit WAV, so ten controls changed a file on
/// disk and nothing else.
///
/// ⛔ **Defaults for anything missing, and `sanitised` over the result.** The
/// document is untrusted: it is hand-editable, it is copied between machines,
/// and it is written by a *newer* version of this application as often as by
/// this one. A rate of zero is a division and a format token nothing knows is a
/// picker with nothing selected — `ExportSettings::sanitised` owns both rules
/// and this is the one door that applies them.
///
/// ⚠ A document that will not parse, or has no `export` key, is the defaults.
/// A producer who has never opened Settings has neither, and their export must
/// work. ⛔ **And an `export` holding only some parts is those parts, each
/// other one its default** (`ExportSettings`' `#[serde(default)]`): the page
/// writes only the parts that moved, so a fresh profile that chose a folder
/// stores nothing else — and that folder was read back empty (425.5b).
#[must_use]
pub fn export_settings_in(document: Option<&str>) -> crate::exporting::ExportSettings {
    document
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|root| root.get("export").cloned())
        .and_then(|found| serde_json::from_value::<crate::exporting::ExportSettings>(found).ok())
        .unwrap_or_default()
        .sanitised()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ **First run only, never again** (the owner, 2026-12-04: *"it can just be literally a
    /// first run splash screen and literally never show again"*).
    #[test]
    fn the_intro_plays_only_until_it_has_been_seen() {
        // No preferences file at all: the very first start.
        assert!(splash_plays(None));
        assert!(splash_plays(Some("{}")));
        assert!(splash_plays(Some(r#"{"splashSeen":false}"#)));
        // A damaged file is a first run too: the intro plays, then the record is written.
        assert!(splash_plays(Some("{ not json")));
        assert!(!splash_plays(Some(r#"{"splashSeen":true}"#)));
        // ⛔ The retired *Skip the splash screen* choice is read past: it neither stops a
        // first run nor brings an intro back once seen.
        assert!(splash_plays(Some(r#"{"skipSplash":true}"#)));
        assert!(!splash_plays(Some(
            r#"{"skipSplash":false,"splashSeen":true}"#
        )));
    }

    #[test]
    fn a_flag_is_read_only_when_it_is_really_true() {
        assert!(flag_in(r#"{"skipSplash":true}"#, "skipSplash"));
        assert!(!flag_in(r#"{"skipSplash":false}"#, "skipSplash"));
        // ⚠ Every other shape is `false`, which is the safe direction here: the
        // splash plays.
        assert!(!flag_in(r#"{"skipSplash":"yes"}"#, "skipSplash"));
        assert!(!flag_in(r#"{"skipSplash":1}"#, "skipSplash"));
        assert!(!flag_in("{}", "skipSplash"));
        assert!(!flag_in("not json", "skipSplash"));
        assert!(!flag_in("", "skipSplash"));
    }

    /// ⚠ SR-4: the one read under both defaults — a boolean when it is one,
    /// and `None` for everything else, so each caller's default is its own.
    #[test]
    fn a_boolean_is_read_as_itself_and_anything_else_as_nothing() {
        assert_eq!(bool_in(r#"{"k":true}"#, "k"), Some(true));
        assert_eq!(bool_in(r#"{"k":false}"#, "k"), Some(false));
        for document in [r#"{"k":"no"}"#, r#"{"k":0}"#, "{}", "not json", ""] {
            assert_eq!(bool_in(document, "k"), None, "for {document:?}");
        }
    }

    #[test]
    fn setting_a_flag_keeps_every_other_key() {
        // ⛔ THE test. The splash window is a second document in a second
        // window; if recording that it played rewrote the file, it would drop
        // the theme, the layout, the window geometry and the user's acceptance
        // of the agreement — from a page whose only job is to show a picture.
        let before =
            r#"{"theme":"dark","window":{"x":1,"y":2,"width":3,"height":4,"maximized":false}}"#;
        let after = merge_flag(Some(before), "splashSeen", true).expect("merged");
        let value: Value = serde_json::from_str(&after).expect("valid json");

        assert_eq!(value["theme"], "dark");
        assert_eq!(value["window"]["width"], 3);
        assert_eq!(value["splashSeen"], true);
    }

    #[test]
    fn setting_a_flag_replaces_an_existing_one() {
        let after =
            merge_flag(Some(r#"{"splashSeen":false}"#), "splashSeen", true).expect("merged");
        assert!(flag_in(&after, "splashSeen"));
    }

    #[test]
    fn a_broken_document_is_replaced_rather_than_refused() {
        // ⚠ Otherwise the flag could never be recorded again and the splash
        // would be mandatory for ever, with the setting to turn it off
        // permanently disabled.
        for broken in ["", "not json", "null", "[1,2,3]"] {
            let after = merge_flag(Some(broken), "splashSeen", true).expect("merged anyway");
            assert!(flag_in(&after, "splashSeen"), "for {broken:?}");
        }
    }

    /// ⛔⛔ **CRS4 — A WINDOW'S WRITE LEAVES EVERY KEY IT DID NOT CHANGE.** ▶ The
    /// write used to replace the file, so a detached panel's copy of the theme
    /// went back over the one just chosen in another window.
    #[test]
    fn a_patch_changes_only_the_keys_it_names() {
        let on_disk = r#"{"theme":"dark","locale":"fr","window":{"x":1,"y":2,"width":3,"height":4,"maximized":false},"splashSeen":true}"#;
        let merged = merge_patch(r#"{"splits":{"mixer":300}}"#, Some(on_disk)).expect("merged");
        let value: Value = serde_json::from_str(&merged).expect("json");
        assert_eq!(value["splits"]["mixer"], 300);
        assert_eq!(
            value["theme"], "dark",
            "⛔ another window's theme was reverted"
        );
        assert_eq!(value["locale"], "fr");
        assert_eq!(value["window"]["width"], 3);
        assert_eq!(value["splashSeen"], true);
    }

    /// ⛔ Rust's own keys are Rust's, whatever a patch says about them.
    #[test]
    fn a_patch_cannot_overwrite_rusts_own_keys() {
        let on_disk =
            r#"{"window":{"x":1,"y":2,"width":3,"height":4,"maximized":false},"splashSeen":true}"#;
        let merged = merge_patch(
            r#"{"window":null,"splashSeen":false,"theme":"light"}"#,
            Some(on_disk),
        )
        .expect("merged");
        let value: Value = serde_json::from_str(&merged).expect("json");
        assert_eq!(value["window"]["width"], 3);
        assert_eq!(value["splashSeen"], true);
        assert_eq!(value["theme"], "light");
    }

    /// ⛔⛔ **S-8 (Gemini's review, 2026-12-01): a page cannot say where exports go.**
    /// ▶ `export.folder` was any page's to write, so a script could point every
    /// export at a folder nobody chose, or at a network share whose asking hands
    /// over the producer's NetNTLMv2 hash. Only the native picker sets it now
    /// ([`set_export_folder`]); a page may only clear it back to *ask each time*.
    #[test]
    fn a_page_cannot_set_the_export_folder_only_clear_it() {
        let on_disk = r#"{"export":{"folder":"C:\\Exports","format":"wav"}}"#;
        let read = |text: &str| -> Value { serde_json::from_str(text).expect("json") };

        // A page naming another folder: the stored one stands, its other parts merge.
        let merged = merge_patch(
            r#"{"export":{"folder":"\\\\attacker\\share","format":"flac"}}"#,
            Some(on_disk),
        )
        .expect("merged");
        assert_eq!(read(&merged)["export"]["folder"], "C:\\Exports");
        assert_eq!(read(&merged)["export"]["format"], "flac");

        // With none stored, a page's folder is not taken either.
        for disk in [Some("{}"), Some(r#"{"export":{"format":"wav"}}"#), None] {
            let merged =
                merge_patch(r#"{"export":{"folder":"D:\\Anywhere"}}"#, disk).expect("merged");
            assert_eq!(
                read(&merged)["export"].get("folder"),
                None,
                "a page set the folder over {disk:?}"
            );
        }
        // A whole document from the page is held to the same rule.
        let whole = crate::window::merge_preferences(
            r#"{"export":{"folder":"D:\\Anywhere"}}"#,
            Some(on_disk),
        )
        .expect("merged");
        assert_eq!(read(&whole)["export"]["folder"], "C:\\Exports");

        // Clearing it (ask each time; Restore Defaults) is the page's to do.
        let cleared = merge_patch(r#"{"export":{"folder":""}}"#, Some(on_disk)).expect("merged");
        assert_eq!(read(&cleared)["export"]["folder"], "");
        let removed = merge_patch(r#"{"export":{"folder":null}}"#, Some(on_disk)).expect("merged");
        assert_eq!(read(&removed)["export"].get("folder"), None);

        // Only the picker's writer sets it, keeping every other key.
        let chosen = set_export_folder(Some(on_disk), "E:\\Bounces").expect("set");
        assert_eq!(read(&chosen)["export"]["folder"], "E:\\Bounces");
        assert_eq!(read(&chosen)["export"]["format"], "wav");
        let first = set_export_folder(None, "E:\\Bounces").expect("set");
        assert_eq!(read(&first)["export"]["folder"], "E:\\Bounces");
        // …and a page's next write keeps what it chose.
        let kept = merge_patch(r#"{"export":{"depth":24}}"#, Some(&chosen)).expect("merged");
        assert_eq!(read(&kept)["export"]["folder"], "E:\\Bounces");
    }

    /// ⚠ A patch that is not an object is a bug in our own page: refused, so the
    /// good file stays.
    #[test]
    fn a_patch_that_is_not_an_object_is_refused() {
        for broken in ["", "not json", "null", "[1,2]", "3"] {
            assert_eq!(merge_patch(broken, Some("{}")), None, "for {broken:?}");
        }
        // ⚠ And a broken file under a good patch is replaced, not refused.
        let merged = merge_patch(r#"{"theme":"dark"}"#, Some("not json")).expect("merged");
        assert!(merged.contains("dark"));
    }

    /// ⛔⛔ **#15 — TWO WINDOWS CHANGING DIFFERENT PARTS OF ONE SETTING BOTH
    /// KEEP THEIRS.** ▶ The splits, the panels, the shortcuts and the export
    /// defaults are objects, and a patch naming one replaced the whole object:
    /// a detached mixer dragging its own split put back the explorer's width
    /// it had read at launch over the one the main window had just set.
    #[test]
    fn a_patch_to_one_part_of_a_setting_keeps_the_other_parts() {
        let on_disk = r#"{
            "panelSizes": {"explorer": 300, "mixer": 200},
            "panels": {"mixer": true, "room": true},
            "shortcuts": {"undo": "Mod+U", "redo": "Mod+R"},
            "export": {"format": "wav", "depth": 24}
        }"#;
        // ⚠ The window changed ONE split, ONE panel, reset ONE shortcut (a
        // `null` is a sub-key taken away) and changed ONE export default.
        let patch = r#"{
            "panelSizes": {"mixer": 420},
            "panels": {"room": false},
            "shortcuts": {"undo": null},
            "export": {"depth": 16}
        }"#;
        let merged = merge_patch(patch, Some(on_disk)).expect("merged");
        let value: Value = serde_json::from_str(&merged).expect("json");
        assert_eq!(value["panelSizes"]["mixer"], 420);
        assert_eq!(
            value["panelSizes"]["explorer"], 300,
            "⛔ another window's split was reverted"
        );
        assert_eq!(value["panels"]["room"], false);
        assert_eq!(
            value["panels"]["mixer"], true,
            "⛔ another window's panel was reverted"
        );
        assert!(
            value["shortcuts"].get("undo").is_none(),
            "⛔ a shortcut put back to its default is still remapped"
        );
        assert_eq!(
            value["shortcuts"]["redo"], "Mod+R",
            "⛔ another window's shortcut was lost"
        );
        assert_eq!(value["export"]["depth"], 16);
        assert_eq!(
            value["export"]["format"], "wav",
            "⛔ another window's export default was lost"
        );
    }

    /// ⚠ One level, not all the way down, and a value that is not an object
    /// still replaces: a `null` at the top is a real value (`locale: null`
    /// means "follow the system"), and a setting the file does not have yet
    /// arrives whole.
    #[test]
    fn a_nested_patch_goes_one_level_deep_and_no_further() {
        let on_disk = r#"{"locale":"fr","export":{"writes":{"stems":true,"mix":true}}}"#;
        let merged = merge_patch(
            r#"{"locale":null,"export":{"writes":{"stems":false}},"prompter":{"size":64}}"#,
            Some(on_disk),
        )
        .expect("merged");
        let value: Value = serde_json::from_str(&merged).expect("json");
        assert!(value["locale"].is_null());
        assert!(value
            .as_object()
            .is_some_and(|root| root.contains_key("locale")));
        // ⚠ `writes` is one value of `export`, and it is replaced whole.
        assert_eq!(
            value["export"]["writes"],
            serde_json::json!({"stems": false})
        );
        assert_eq!(value["prompter"]["size"], 64);
    }

    #[test]
    fn a_first_run_has_no_document_at_all() {
        let after = merge_flag(None, "splashSeen", true).expect("merged");
        assert!(flag_in(&after, "splashSeen"));
    }

    /// ⛔⛔ **TASK-408A — WHICH PANEL WINDOWS WERE OPEN, KEPT WINDOW BY WINDOW.**
    /// `openWindows` is the page's record of the windows open when Wavelyne
    /// last ran, written as each opens and hides. ⚠ A document from before it
    /// has none — every window opens hidden, as it always did — and the first
    /// window to open or hide puts in its own part and nothing else: never a
    /// stale copy of another window's, never Rust's own keys.
    #[test]
    fn the_open_windows_are_written_one_window_at_a_time() {
        let old = r#"{"theme":"dark","poppedOut":{"mixer":true,"room":true},"window":{"x":1,"y":2,"width":3,"height":4,"maximized":false},"splashSeen":true}"#;
        let read: Value = serde_json::from_str(old).expect("json");
        assert!(read.get("openWindows").is_none());

        let mixer = merge_patch(r#"{"openWindows":{"mixer":true}}"#, Some(old)).expect("merged");
        let room = merge_patch(r#"{"openWindows":{"room":true}}"#, Some(&mixer)).expect("merged");
        // ⚠ The mixer's own ✕: its part goes false, the room's stays.
        let closed =
            merge_patch(r#"{"openWindows":{"mixer":false}}"#, Some(&room)).expect("merged");
        let value: Value = serde_json::from_str(&closed).expect("json");
        assert_eq!(
            value["openWindows"],
            serde_json::json!({"mixer": false, "room": true}),
            "⛔ one window's change put back another's"
        );
        assert_eq!(value["theme"], "dark");
        assert_eq!(value["poppedOut"]["room"], true);
        assert_eq!(value["window"]["width"], 3);
        assert_eq!(value["splashSeen"], true);
    }

    /// ⛔⛔ **A PART OF THE EXPORT SETTINGS IS READ AS ITSELF, THE REST AS THE
    /// DEFAULTS** — the closeout's release-window probe (425.5b).
    ///
    /// ▶ On a fresh profile, choosing Settings ▸ Export's folder wrote
    /// `"export": {"folder": "…"}` and nothing else: the page writes only the
    /// parts that moved (`partsChanged`, #15), and [`merge_patch`] merges them
    /// into a document that held no `export` yet. ⛔ `ExportSettings` parsed
    /// strictly, so the whole object failed, the folder read back empty — and
    /// the Final check's *Export the masters* asked for a folder with a dialog
    /// the producer had already answered; the companion export and the audio
    /// drags read the same empty folder.
    #[test]
    fn a_partial_export_object_reads_each_missing_part_as_its_default() {
        use crate::exporting::{ExportSettings, Writes};

        // ⚠ Exactly the probe's document. Since S-8 (2026-12-04) the folder is
        // written by the native picker's writer, not the page's patch.
        let stored = set_export_folder(None, "x").expect("set");
        assert_eq!(
            export_settings_in(Some(&stored)),
            ExportSettings {
                folder: "x".to_owned(),
                ..ExportSettings::default()
            },
            "⛔ the folder chosen is lost, or a part not written is not its default"
        );

        // ⚠ One level further: a `writes` holding one switch keeps the other two.
        let one_switch = r#"{"export":{"writes":{"stems":false},"depth":16}}"#;
        assert_eq!(
            export_settings_in(Some(one_switch)),
            ExportSettings {
                depth: 16,
                writes: Writes {
                    stems: false,
                    ..Writes::default()
                },
                ..ExportSettings::default()
            }
        );

        // ⚠ The defaults themselves, unchanged: `{}` and no `export` at all.
        assert_eq!(
            export_settings_in(Some(r#"{"export":{}}"#)),
            ExportSettings::default()
        );
        assert_eq!(export_settings_in(Some("{}")), ExportSettings::default());
    }

    /// ⛔⛔ **ONE WRONG-TYPED FIELD FALLS BACK ALONE** — TASK-430A (carried
    /// from 425.5b). ▶ A number where a string goes (`"folder": 7`) failed the
    /// whole `ExportSettings` to its defaults, so one bad field lost the folder,
    /// the format, the rate and every switch the producer had chosen. Each
    /// field falls back on its own; the rest are read as written.
    #[test]
    fn one_wrong_typed_field_resets_only_itself() {
        use crate::exporting::{ExportSettings, Writes};

        let one_bad = r#"{"export":{"folder":7,"depth":16,"format":"flac","normalise":true}}"#;
        assert_eq!(
            export_settings_in(Some(one_bad)),
            ExportSettings {
                depth: 16,
                format: "flac".to_owned(),
                normalise: true,
                ..ExportSettings::default()
            },
            "⛔ one wrong-typed field reset every export setting"
        );

        // ⚠ One level further: a wrong-typed switch inside `writes` keeps the others.
        let bad_switch = r#"{"export":{"folder":"x","writes":{"stems":"no","midi":false}}}"#;
        assert_eq!(
            export_settings_in(Some(bad_switch)),
            ExportSettings {
                folder: "x".to_owned(),
                writes: Writes {
                    midi: false,
                    ..Writes::default()
                },
                ..ExportSettings::default()
            }
        );

        // ⚠ `writes` itself the wrong shape: its default, the rest kept.
        let bad_writes = r#"{"export":{"folder":"x","writes":[1,2]}}"#;
        assert_eq!(
            export_settings_in(Some(bad_writes)),
            ExportSettings {
                folder: "x".to_owned(),
                ..ExportSettings::default()
            }
        );

        // ⛔ The hand-written reader's keys are `Serialize`'s: every part, moved
        // off its default, comes back as itself.
        let every = ExportSettings {
            format: "flac".to_owned(),
            sample_rate: 96_000,
            depth: 16,
            dither: true,
            writes: Writes {
                master: false,
                stems: true,
                midi: false,
            },
            stem_pattern: "{track}".to_owned(),
            folder: "y".to_owned(),
            normalise: true,
            tail_seconds: 5.5,
        };
        let text = serde_json::json!({ "export": every }).to_string();
        assert_eq!(
            export_settings_in(Some(&text)),
            every,
            "⛔ a key read is not the key written"
        );

        // ⚠ And `export` not an object at all is every default, as before.
        assert_eq!(
            export_settings_in(Some(r#"{"export":"x"}"#)),
            ExportSettings::default()
        );
    }
}
