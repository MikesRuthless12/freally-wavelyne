//! ⛔⛔ **THE UPDATER'S POLICY — TASK-128, § F-32.**
//!
//! ▶ This is the **only** outbound connection Wavelyne's application shell makes
//! and it is the single exception to charter rule 3. Everything that decides
//! *whether* a request may happen lives here, where it can be tested without a
//! window and without a socket; `src-tauri` holds the commands that carry
//! it out.
//!
//! ## ⛔ The three rules, and where each is actually enforced
//!
//! | Rule | Enforced by |
//! |---|---|
//! | **Off by default** | [`may_check`] — an absent preference is `false`, and the default document has the key set to `false` on both sides |
//! | **Never without the user's action or opt-in** | [`may_check`] again, reading the **stored document** rather than an argument the page passes |
//! | **Never over plain HTTP** | [`endpoint_is_safe`], pinned to the shipped constant by a test, and `dangerousInsecureTransportProtocol: false` in `tauri.conf.json` |
//!
//! ⛔⛔ **`may_check` reads the flag, it is not told it.** A consent passed as
//! an argument is one somebody gets wrong — this project has three bugs of that
//! exact shape on record — so the launch check asks the preferences document
//! itself. A front end that lied about the toggle still could not open the
//! socket.
//!
//! ## ⚠ What this module deliberately does NOT do
//!
//! It does not verify a signature and it does not parse a manifest into a typed
//! release. `tauri-plugin-updater` does both, using `minisign-verify` and the
//! public key in `tauri.conf.json`, and a second implementation of either would
//! be a second answer to a question that must have exactly one.
//!
//! ⚠ The **size** is the one number this module reads out of the manifest, and
//! [`declared_size`] says in its own name that it is *declared*. `latest.json`
//! is not signed — only the artifacts it points at are — so the size is
//! somebody's claim about a file, shown so a producer on a metered connection
//! can decide, and never relied on for anything else.

use serde::Serialize;
use ts_rs::TS;

/// ⛔ **The one endpoint, and the only URL in the application shell.**
///
/// ⛔⛔ **THE REPOSITORY'S OWN RELEASES** (the owner, 2026-12-04: the updaters, like
/// freallyproducts.com's download links, point to GitHub, for his AGPL-3.0 side of the dual
/// licence). Wavelyne is free, so there is no paid store and nothing to buy: an update is the
/// next release on `MikesRuthless12/freally-wavelyne`, the account that holds the code, signed
/// with the key in `tauri.conf.json`. It replaces the `FreallyProducts` organisation (made
/// 2026-09-02, not shown as his, nothing ever published there) and the old paid plans
/// (LemonSqueezy, then Polar), retired by the free-forever rule.
///
/// ⚠ **The repository is private until its turn to go public.** A private repository's release
/// files need a sign-in, so until then this URL answers 404 and *Check for updates* finds
/// nothing, which is honest for a build nobody can download yet. Going public is what turns it
/// on: nothing here changes then.
///
/// ⚠ `releases/latest/download/latest.json` rather than a versioned path: the
/// tag moves, the URL does not, and a per-release URL would mean an installed
/// build could only ever learn about the release that existed when it shipped.
pub const MANIFEST_ENDPOINT: &str =
    "https://github.com/MikesRuthless12/freally-wavelyne/releases/latest/download/latest.json";

/// The preferences key that holds the launch opt-in.
///
/// ⚠ **Top level, and a plain boolean**, so [`crate::prefs::flag_in`] can read
/// it from the same document the front end writes. A nested key would need a
/// second reader in Rust, and the second reader is the one that goes stale.
pub const CHECK_AT_LAUNCH_KEY: &str = "updateCheckAtLaunch";

/// Why a check is being attempted.
///
/// ⛔ **Not a boolean.** `check(true)` at a call site says nothing about which
/// of the two rules applies, and the two are enforced differently: one is a
/// press, the other is a stored opt-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckReason {
    /// The producer pressed *Check for updates*. ⚠ This is the user's action,
    /// so it needs no stored permission — it **is** the permission.
    Pressed,
    /// The front end finished loading and the launch opt-in may apply.
    Launch,
}

/// ⛔ **May a request be made at all?**
///
/// ⚠ `document` is the raw preferences file, not a parsed struct and not a
/// caller's opinion. See the module note: the one thing this function must not
/// do is believe what it is told.
#[must_use]
pub fn may_check(reason: CheckReason, document: Option<&str>) -> bool {
    match reason {
        CheckReason::Pressed => true,
        // ⚠ `flag_in` answers `false` for a missing key, a missing file, a
        // broken file and anything that is not literally `true` — which is
        // exactly the "off by default" the charter needs, in the safe
        // direction, with no separate default to keep in step.
        CheckReason::Launch => {
            document.is_some_and(|text| crate::prefs::flag_in(text, CHECK_AT_LAUNCH_KEY))
        }
    }
}

/// ⛔ HTTPS, or nothing.
///
/// ⚠ Checked as a property of the string rather than trusted from the config,
/// because the config is also where somebody would set
/// `dangerousInsecureTransportProtocol` and the two would then disagree with
/// nothing to notice.
#[must_use]
pub fn endpoint_is_safe(url: &str) -> bool {
    url.starts_with("https://")
}

/// What the producer is shown before they choose.
///
/// ⛔ Version, changelog, date and size — § F-32's list, and all four are
/// facts about the *release*. ⚠ Nothing about this machine crosses in either
/// direction; the request is a GET for a static file and carries no query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct UpdateOffer {
    /// The version being offered, as the manifest spells it.
    pub version: String,
    /// The release date, as the manifest spells it, or empty when it carries none.
    pub date: String,
    /// The changelog. ⚠ Rendered as **text**, never as markup — it comes off
    /// the network, and a release note that can inject into the page is a
    /// release note that can do anything the page can.
    pub notes: String,
    /// ⚠ What the manifest **claims** the download weighs, in bytes, or `None`
    /// when it does not say. See the module note on why this is never trusted.
    ///
    /// ⚠ **`number` on the wire, not `bigint`** — the same reason
    /// `Grant::revoked_at` carries: Tauri IPC is JSON, so a `u64` arrives as a
    /// JavaScript number whatever the binding says, and a `bigint` annotation
    /// would make the page compare against a type it can never hold. An
    /// installer past 2^53 bytes is nine petabytes.
    #[ts(type = "number | null")]
    pub declared_bytes: Option<u64>,
}

/// The answer to a check, and the only thing the command returns.
///
/// ⛔ **`Refused` is a state, not an error.** A check that was not permitted
/// must be distinguishable from one that failed, or "you have the toggle off"
/// reads to a user as "the update server is down".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
// ⚠ **Adjacently tagged, not internally tagged.** An internal tag would splice
// `UpdateOffer`'s four fields into the same object as `kind`, so the page would
// read `result.version` for one variant and nothing for the others — and a
// missing field in TypeScript is `undefined`, not an error. The offer keeps its
// own name.
#[serde(tag = "kind", content = "offer", rename_all = "camelCase")]
pub enum UpdateCheck {
    /// The launch opt-in is off and nothing was contacted.
    Refused,
    /// A request was made and this build is current.
    UpToDate,
    /// A request was made and there is a newer build.
    Found(UpdateOffer),
}

/// The size `latest.json` **claims** for this platform's artifact.
///
/// ⚠ Returns `None` for every shape that is not a plain number — a missing
/// field, a string, a zero, a platform that is not in the manifest. A missing
/// size is drawn as "the download size is not declared", which is honest; a
/// wrong one shown as a fact is not.
///
/// ⛔ **Takes the parsed manifest, not its text.** `tauri-plugin-updater` hands
/// over `Update::raw_json`, which is *already* a `serde_json::Value` — so the
/// first version of this serialised it back to a string and parsed it again,
/// twice, for two fields. Three representations of one document in one
/// function, and a reader had to check that all three were the same document.
#[must_use]
pub fn declared_size(manifest: &serde_json::Value, platform: &str) -> Option<u64> {
    manifest
        .get("platforms")?
        .get(platform)?
        .get("size")?
        .as_u64()
        .filter(|bytes| *bytes > 0)
}

/// The publication date `latest.json` carries, or an empty string.
///
/// ⛔ **Read out of the manifest rather than off the plugin's parsed
/// `OffsetDateTime`.** ⚠ Not for convenience: formatting that value would make
/// `time`'s formatting API a dependency of the seam, and the string the page
/// wants is the one the release actually published. An empty answer is drawn as
/// "no date given", which is honest; a fabricated one is not.
#[must_use]
pub fn declared_date(manifest: &serde_json::Value) -> String {
    manifest
        .get("pub_date")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_endpoint_is_https_and_points_at_this_repository() {
        // ⛔ The charter's exception is bounded by *which* URL, not only by
        // *how many*. A second endpoint, or this one moved to a host nobody
        // reviewed, is the finding this assertion exists for.
        assert!(endpoint_is_safe(MANIFEST_ENDPOINT));
        // ⛔ The repository's own releases (owner, 2026-12-04): the AGPL side's downloads are
        // on GitHub, under the account that holds the code.
        assert!(
            MANIFEST_ENDPOINT.starts_with("https://github.com/MikesRuthless12/freally-wavelyne/")
        );
        assert!(MANIFEST_ENDPOINT.ends_with("/latest.json"));
    }

    #[test]
    fn plain_http_is_not_safe() {
        assert!(!endpoint_is_safe("http://github.com/x/latest.json"));
        // ⚠ And not by prefix accident either: a host that merely *starts*
        // with the right letters is not the scheme.
        assert!(!endpoint_is_safe("httpsx://github.com/x/latest.json"));
        assert!(!endpoint_is_safe("//github.com/x/latest.json"));
    }

    #[test]
    fn a_press_is_its_own_permission() {
        // ⚠ Including with no preferences document at all — a first run, where
        // pressing the button is unambiguously the user's action.
        assert!(may_check(CheckReason::Pressed, None));
        assert!(may_check(CheckReason::Pressed, Some("{}")));
        assert!(may_check(
            CheckReason::Pressed,
            Some(r#"{"updateCheckAtLaunch":false}"#)
        ));
    }

    #[test]
    fn the_launch_check_is_off_until_it_is_switched_on() {
        // ⛔⛔ THE test for charter rule 3's one exception. Every shape that is
        // not literally `true` must refuse.
        for document in [
            None,
            Some("{}"),
            Some(""),
            Some("not json"),
            Some(r#"{"updateCheckAtLaunch":false}"#),
            // ⚠ A hand-edited "yes" is not a yes, the same rule `prefs::flag_in`
            // has — and here it is the difference between a socket that opens
            // and one that does not.
            Some(r#"{"updateCheckAtLaunch":"yes"}"#),
            Some(r#"{"updateCheckAtLaunch":1}"#),
            // ⚠ Nested under a section is NOT the key. If the front end ever
            // moves it, this fails rather than silently always refusing —
            // which would look like the feature working.
            Some(r#"{"updates":{"checkAtLaunch":true}}"#),
        ] {
            assert!(
                !may_check(CheckReason::Launch, document),
                "a launch check was permitted by {document:?}"
            );
        }

        assert!(may_check(
            CheckReason::Launch,
            Some(r#"{"updateCheckAtLaunch":true}"#)
        ));
    }

    #[test]
    fn the_opt_in_key_is_the_one_the_document_carries() {
        // ⚠ Pins the constant to the string, so renaming the key in one place
        // fails here rather than turning the toggle into a decoration.
        let document = format!(r#"{{"{CHECK_AT_LAUNCH_KEY}":true}}"#);
        assert!(may_check(CheckReason::Launch, Some(&document)));
    }

    #[test]
    fn a_declared_size_is_read_only_when_it_is_a_real_number() {
        let found = manifest(
            r#"{
            "version": "1.0.0",
            "platforms": {
                "windows-x86_64": { "url": "https://x/a.msi", "signature": "s", "size": 84123456 },
                "linux-x86_64":   { "url": "https://x/a.deb", "signature": "s", "size": "84123456" },
                "darwin-aarch64": { "url": "https://x/a.dmg", "signature": "s", "size": 0 },
                "darwin-x86_64":  { "url": "https://x/a.dmg", "signature": "s" }
            }
        }"#,
        );
        assert_eq!(declared_size(&found, "windows-x86_64"), Some(84_123_456));
        // ⚠ Four ways of not being a size, all of them `None`: a string, a
        // zero, an absent field, and a platform the manifest never mentions.
        assert_eq!(declared_size(&found, "linux-x86_64"), None);
        assert_eq!(declared_size(&found, "darwin-aarch64"), None);
        assert_eq!(declared_size(&found, "darwin-x86_64"), None);
        assert_eq!(declared_size(&found, "windows-aarch64"), None);
        // ⚠ And a manifest with no `platforms` at all — the shape a hand-edited
        // or truncated release would leave.
        assert_eq!(
            declared_size(&manifest(r#"{"version":"1.0.0"}"#), "linux-x86_64"),
            None
        );
    }

    /// ⚠ The fixtures are written as text and parsed here, because that is what
    /// they are in a release — but the functions under test take the parsed
    /// value, which is what the plugin actually hands over.
    fn manifest(text: &str) -> serde_json::Value {
        serde_json::from_str(text).expect("the fixture is valid JSON")
    }

    #[test]
    fn a_date_is_taken_from_the_manifest_or_left_empty() {
        assert_eq!(
            declared_date(&manifest(
                r#"{"version":"1.0.0","pub_date":"2026-09-11T20:00:00Z"}"#
            )),
            "2026-09-11T20:00:00Z"
        );
        // ⚠ Both ways of not having one are the empty string, never a stand-in
        // date: a manifest with no date, and a non-string date.
        //
        // ⛔ There is no "not json" case any more, and its absence is the
        // point: the argument is a parsed `Value`, so a manifest that did not
        // parse is a state this function cannot be given. That used to be a
        // test of a branch the caller could not reach.
        assert_eq!(declared_date(&manifest(r#"{"version":"1.0.0"}"#)), "");
        assert_eq!(declared_date(&manifest(r#"{"pub_date":1789174836}"#)), "");
    }

    #[test]
    fn a_refusal_and_an_up_to_date_are_different_answers() {
        // ⛔ They serialise differently, so the page cannot draw "you are up to
        // date" over a check that never happened. That sentence would be a
        // lie told by omission, about the one behaviour the EULA describes.
        let refused = serde_json::to_string(&UpdateCheck::Refused).expect("serialised");
        let current = serde_json::to_string(&UpdateCheck::UpToDate).expect("serialised");
        assert_ne!(refused, current);
        assert!(refused.contains("refused"));
        assert!(current.contains("upToDate"));
    }
}
