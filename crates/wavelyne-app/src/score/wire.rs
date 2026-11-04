//! ⛔ **Handscore's wire, byte for byte**: the envelope the page sends and the
//! two shapes every request is answered with.
//!
//! The page sends `{ id, command, args }`; the bridge answers `{ id, ok }` or
//! `{ id, error }`, and an error is `{ key, args }` — a sentence in the page's
//! catalogs and its placeholders. ⚠ **The same JSON as Freally Handscore's
//! `plugin/src/bridge.rs`**, so its page's `invoke` and every store behind it
//! read the answers unchanged; only the transport under them moved, from a POST
//! to `/__rpc` to one Tauri command (`src-tauri/src/score.rs`).
//!
//! ⛔ **Untrusted input.** The body is bounded before it is parsed, a body that
//! is not an envelope is refused as one, and nothing here can panic on what the
//! page sends.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// ⛔ **The largest request body the bridge reads** — Handscore's own bound.
/// Every command is a few hundred bytes.
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// The longest command name a refusal repeats back, in characters.
const MAX_SHOWN: usize = 64;

/// The catalog keys of the bridge's own refusals.
///
/// ⚠ **Handscore's keys, so its page's catalogs already say them** (TASK-354
/// brings the catalogs). [`REFUSED`] is the one new key: Handscore's plugin held
/// its own state and never had a project refuse an edit.
pub mod keys {
    /// The request was not a command envelope at all.
    pub const UNREADABLE: &str = "bridge.unreadable";
    /// ⛔ A command this build does not answer — never heard of, or one whose
    /// feature has not come in (its `fate` rides in the args).
    pub const UNKNOWN_COMMAND: &str = "bridge.unknownCommand";
    /// A known command with arguments it does not take.
    pub const BAD_ARGS: &str = "bridge.badArgs";
    /// ⛔ **The project refused the edit** — a read-only project, a track
    /// handed to a peer. `command` names what was asked, and `reason` is the
    /// session's own sentence.
    pub const REFUSED: &str = "bridge.refused";
}

/// A refusal the page can put into words: `key` names a sentence in the
/// catalogs, and `args` fills its placeholders.
///
/// ⚠ **No `report` id**, which Handscore's carried: its crash reports were its
/// own, and Wavelyne's are `crate::crash`'s. The page's type keeps the field
/// optional, so the shape it reads is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BridgeError {
    /// The catalog key.
    pub key: String,
    /// The placeholders, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<BTreeMap<String, String>>,
}

impl BridgeError {
    /// A refusal with no placeholders.
    #[must_use]
    pub fn new(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            args: None,
        }
    }

    /// The same refusal with one more placeholder.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<String>) -> Self {
        self.args
            .get_or_insert_with(BTreeMap::new)
            .insert(name.to_owned(), value.into());
        self
    }

    /// The refusal of a known command whose arguments it does not take.
    #[must_use]
    pub fn bad_args(command: &str) -> Self {
        Self::new(keys::BAD_ARGS).with("command", command)
    }

    /// The refusal of a command this build does not answer, its name cut to
    /// what a sentence can repeat.
    #[must_use]
    pub fn unknown(command: &str) -> Self {
        Self::new(keys::UNKNOWN_COMMAND).with("command", shown(command))
    }
}

/// What every request is answered with.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Response {
    /// The command answered.
    Ok {
        /// The request's own id, echoed.
        id: u32,
        /// What it answered.
        ok: Value,
    },
    /// The command was refused.
    Error {
        /// The request's own id, echoed — `0` when the body was not an envelope.
        id: u32,
        /// Why, in the catalogs' words.
        error: BridgeError,
    },
}

impl Response {
    /// ⛔ **A refusal made outside the bridge** — the session's lock poisoned
    /// by an earlier failure, say — answered to the request's own id where the
    /// body has one, so the page's promise still settles as a refusal.
    ///
    /// ⚠ **It names the command as well as the reason**, as every
    /// `bridge.refused` does (*"… could not do {{command}}: {{reason}}"*):
    /// the envelope's own, cut as a sentence repeats it, or nothing for a body
    /// that is no envelope.
    #[must_use]
    pub fn refused(body: &[u8], reason: &str) -> Self {
        // ⚠ The body read once, for both: its id, and its command as a
        // sentence repeats it — `0` and nothing for a body that is no envelope.
        let (id, command) = read(body).map_or_else(
            |_| (0, String::new()),
            |envelope| (envelope.id, shown(&envelope.command)),
        );
        Self::Error {
            id,
            error: BridgeError::new(keys::REFUSED)
                .with("command", command)
                .with("reason", reason),
        }
    }
}

/// One request, as the page sends it.
#[derive(Debug, Deserialize)]
pub(crate) struct Envelope {
    pub(crate) id: u32,
    pub(crate) command: String,
    /// ⚠ Absent and `null` are both "no arguments" (Handscore's rule): the
    /// page sends a command that takes none without `args`.
    #[serde(default)]
    pub(crate) args: Option<Value>,
}

/// ⛔ **The body as an envelope, or the refusal that it is not one** — too
/// large, not JSON, or JSON of another shape.
pub(crate) fn read(body: &[u8]) -> Result<Envelope, BridgeError> {
    if body.len() > MAX_BODY_BYTES {
        return Err(BridgeError::new(keys::UNREADABLE));
    }
    serde_json::from_slice(body).map_err(|_| BridgeError::new(keys::UNREADABLE))
}

/// The command a body names — read alone, nothing allocated for the rest.
#[derive(Deserialize)]
struct Named<'a> {
    #[serde(borrow)]
    command: std::borrow::Cow<'a, str>,
}

/// ⛔ **The command `body` names, if it is an envelope within the bound** —
/// for a caller that must act before the bridge answers (`Bridge::enters_a_lesson`).
pub(crate) fn command_of(body: &[u8]) -> Option<std::borrow::Cow<'_, str>> {
    if body.len() > MAX_BODY_BYTES {
        return None;
    }
    serde_json::from_slice::<Named<'_>>(body)
        .ok()
        .map(|named| named.command)
}

/// `command` cut to [`MAX_SHOWN`] characters — never in the middle of one.
fn shown(command: &str) -> String {
    command.chars().take(MAX_SHOWN).collect()
}

/// ⛔ **A command that takes no arguments, refusing any.** ⚠ An empty object
/// is arguments it does not take, as in Handscore; only absent or `null` is
/// none (and `null` never reaches here — see [`Envelope::args`]).
pub(crate) fn no_args(command: &str, args: Option<&Value>) -> Result<(), BridgeError> {
    match args {
        None => Ok(()),
        Some(_) => Err(BridgeError::bad_args(command)),
    }
}

/// ⛔ **A command's arguments as `T`, or the refusal of arguments it does not
/// take** — absent ones among them. ⚠ One reader for the lessons' and
/// listening's commands (425.1's `/simplify`: each had its own copy).
pub(crate) fn parse_args<T: serde::de::DeserializeOwned>(
    command: &str,
    args: Option<&Value>,
) -> Result<T, BridgeError> {
    args.and_then(|args| T::deserialize(args).ok())
        .ok_or_else(|| BridgeError::bad_args(command))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_the_catalog_key_and_its_placeholders() {
        let error = BridgeError::bad_args("transport_get");
        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            serde_json::json!({ "key": "bridge.badArgs", "args": { "command": "transport_get" } })
        );
        assert_eq!(
            serde_json::to_value(BridgeError::new(keys::UNREADABLE)).unwrap(),
            serde_json::json!({ "key": "bridge.unreadable" })
        );
    }

    #[test]
    fn a_long_name_is_cut_to_what_a_sentence_repeats() {
        let long = "é".repeat(500);
        let error = BridgeError::unknown(&long);
        let args = error.args.unwrap();
        assert_eq!(args["command"].chars().count(), MAX_SHOWN);
    }

    #[test]
    fn a_body_too_large_is_unreadable_before_it_is_parsed() {
        let body = vec![b' '; MAX_BODY_BYTES + 1];
        assert_eq!(read(&body).unwrap_err().key, keys::UNREADABLE);
        // ⚠ And refused from outside, it answers no request's id.
        let Response::Error { id, .. } = Response::refused(&body, "wedged") else {
            panic!("a refusal is an error");
        };
        assert_eq!(id, 0);
    }

    #[test]
    fn a_refusal_from_outside_keeps_the_requests_id() {
        let Response::Error { id, error } =
            Response::refused(br#"{"id":7,"command":"app_info"}"#, "wedged")
        else {
            panic!("a refusal is an error");
        };
        assert_eq!(id, 7);
        assert_eq!(error.key, keys::REFUSED);
        // ⛔ And the command and the reason, as the page's sentence names them
        // (`bridge.refused`: *"… could not do {{command}}: {{reason}}"*).
        let args = error.args.unwrap_or_default();
        assert_eq!(args.get("command").map(String::as_str), Some("app_info"));
        assert_eq!(args.get("reason").map(String::as_str), Some("wedged"));
        // A body that is no envelope names no command, and refuses all the same.
        let Response::Error { id, error } = Response::refused(b"not json", "wedged") else {
            panic!("a refusal is an error");
        };
        assert_eq!(id, 0);
        assert_eq!(
            error
                .args
                .unwrap_or_default()
                .get("command")
                .map(String::as_str),
            Some("")
        );
    }
}
