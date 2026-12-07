//! `app_info`: the build's own facts, as Handscore's page reads them.
//!
//! ⚠ **Four of Handscore's nine fields, and the other five are not lost.**
//! `dataset` was MIDI Master's style dataset compiled in, and `edition` the
//! Trial's, both generation's (⛔ no generator in Wavelyne); `sessionRefused`
//! and `sessionMissingStyle` were a host's project restoring a plugin's session,
//! which Wavelyne's own *Open* answers in its own words; `sharedTag` is
//! Wavelyne's own *About*. ⛔ A field always answered `null` would read to the
//! page as a fact.

use serde_json::{json, Value};

use super::registry::Reading;
use super::wire::{no_args, BridgeError};

/// What Handscore's page calls the product it is talking to.
const PRODUCT: &str = "Freally Wavelyne";

/// ⛔ **`standalone`, always**: Wavelyne is the DAW, never inside one — the
/// page's `plugin` surface was a window parented into a host.
const SURFACE: &str = "standalone";

/// The answer.
pub(super) fn answer(_: &Reading<'_>, args: Option<&Value>) -> Result<Value, BridgeError> {
    no_args("app_info", args)?;
    Ok(json!({
        "product": PRODUCT,
        "version": crate::BuildInfo::current().version,
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "surface": SURFACE,
    }))
}
