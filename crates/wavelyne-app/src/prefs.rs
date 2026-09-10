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

/// Reads a boolean flag. ⚠ Anything that is not literally `true` is `false` —
/// a hand-edited `"skipSplash": "yes"` is not a yes.
#[must_use]
pub fn flag_in(document: &str, key: &str) -> bool {
    serde_json::from_str::<Value>(document)
        .ok()
        .and_then(|value| value.get(key).and_then(Value::as_bool))
        .unwrap_or(false)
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
    let mut root = document
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));

    root.as_object_mut()?.insert(key.to_owned(), value.into());
    serde_json::to_string_pretty(&root).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_first_run_has_no_document_at_all() {
        let after = merge_flag(None, "splashSeen", true).expect("merged");
        assert!(flag_in(&after, "splashSeen"));
    }
}
