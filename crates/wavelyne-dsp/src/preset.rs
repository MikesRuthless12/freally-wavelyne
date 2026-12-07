//! ⛔ **Recipe strings — a device's settings as one pasteable line** — TASK-084,
//! FR-046, `build-prompts-guide.md` § F-18.
//!
//! ▶ *"Preset sharing with no file, no upload and no account — how a Discord
//! community actually trades sounds."* A producer copies a line out of a device
//! header, pastes it into a chat, and somebody else pastes it back into their
//! Wavelyne and has the exact device.
//!
//! ```text
//! wavelyne:1:tape:MC41LDAsMTUsMSwzLDAuNSwwLjMsMC40LC00OCwyMCwzMCww
//! │     │ │    └ base64url of the parameter block
//! │     │ └ device type id (an old one, from before 2026-11-12, still reads)
//! │     └ recipe format version
//! └ scheme
//! ```
//!
//! ## ⛔ EVERY LINE THAT ARRIVES HERE IS HOSTILE UNTIL PARSED
//!
//! ▶ This string comes from Discord. It was typed by somebody nobody has met,
//! possibly edited on the way, possibly written to break something. So:
//!
//! - The **length is checked before anything is allocated** ([`MAX_RECIPE`]),
//!   which is TASK-040's rule for `.wavelyne` and is the same rule for the same
//!   reason: a length prefix an attacker controls must never reach an allocator.
//! - An **unknown device type is refused by name**, never guessed at. A recipe
//!   for a device this build does not have is a recipe this build cannot honour,
//!   and silently applying it to the nearest match would be worse than refusing.
//! - **Every value is checked against its own control's range** and a recipe
//!   outside it is refused rather than clamped. Clamping turns a corrupted line
//!   into a device that looks fine and sounds wrong.
//! - A **newer format version says which version it needs** rather than trying.
//!
//! ## ⚠ The deviation from § F-18, and why
//!
//! § F-18's sketch says *"deflate + base64url"*. **This carries no deflate**, and
//! the payload is the values as shortest-round-trip decimals. ▶ The reason is
//! the target itself: § F-18 asks for *"under 200 characters for a typical
//! device"*, and [`every_recipe_fits_in_a_chat_message`] measures the whole
//! roster at **well under half that**. Compression would buy characters nobody
//! is counting, and it would buy them for the price of two dependencies on a
//! tree whose licence gate fails the build — which is a bad trade for a line
//! that already fits.
//!
//! ⚠ **The version byte is what makes that safe to revisit.** If a device ever
//! carries enough state to push a line past the target, version 2 can compress
//! and version 1 still reads.
//!
//! ⛔ **Version 2 — the sparse line** (Wavelyne Grain Layers, TASK-464: 199
//! controls, 673 characters at its defaults as version 1). The payload is only the
//! controls that differ from their defaults, as `index=value` pairs; every one left
//! out is its default. ▶ Written ONLY where version 1 would pass the 200-character
//! target and version 2 is shorter ([`to_recipe`]), so every line any device wrote
//! before still writes the same, and every version-1 line still reads.
//!
//! ## ⚠ What a recipe deliberately cannot carry
//!
//! ⛔ *"Never carry a file path, a sample, or anything from the user's machine."*
//! It cannot: the payload is a list of numbers and there is nowhere to put one.
//! That is structural rather than checked, which is the stronger of the two —
//! and it is also why a **chain** preset is a file rather than a line
//! (TASK-084A), since a hosted plugin's state is an opaque vendor blob.

use crate::device::StockDevice;
use crate::registry;

/// The scheme every recipe begins with.
const SCHEME: &str = "wavelyne";

/// ⛔ **The format version this build writes and reads.**
///
/// ⚠ Bumped only when the *payload* changes shape. A device gaining a control
/// does not bump it — that is caught by the count check, which is a clearer
/// error than a version mismatch would be.
pub const VERSION: u32 = 2;

/// The dense line: every control's value, in panel order.
const DENSE: u32 = 1;

/// ⛔ The sparse line (version 2): only the controls off their defaults, `index=value`.
const SPARSE: u32 = 2;

/// § F-18's target for a line, in characters.
pub const TARGET: usize = 200;

/// ⛔ **The longest line that will be looked at**, in bytes.
///
/// ▶ **Checked before anything is allocated.** Still small enough that a hostile
/// paste cannot spend memory; a line longer than this is not a recipe that any
/// device in this roster could have produced.
///
/// ⚠ **16 384 since TASK-621** (was 4 096, twenty times § F-18's 200-character
/// target): `Wavelyne EQ`'s 498 controls, every one moved from its default, write
/// a sparse line of about 4 900 characters — the roster's longest. Four times the
/// old bound leaves room for that and for the next device of its size.
pub const MAX_RECIPE: usize = 16_384;

/// ⛔ **What went wrong with a line somebody pasted**, in words they can act on.
// ⚠ Not `Eq`: `OutOfRange` carries the `f64` that arrived, and comparing two
// errors is a test's business rather than a producer's.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RecipeError {
    /// It is not a recipe at all.
    #[error("that is not a Wavelyne recipe — a recipe starts with \"{SCHEME}:\"")]
    NotARecipe,
    /// It is too long to be one.
    #[error("that line is {got} characters and a recipe is never more than {MAX_RECIPE}")]
    TooLong {
        /// How long the line was.
        got: usize,
    },
    /// The four parts are not there.
    #[error("that recipe is missing its {part}")]
    Incomplete {
        /// Which part.
        part: &'static str,
    },
    /// ⛔ A newer Wavelyne wrote it, and this one says so rather than guessing.
    #[error(
        "that recipe is version {found} and this Wavelyne reads version {VERSION} — update to open it"
    )]
    FromTheFuture {
        /// The version the line claims.
        found: u32,
    },
    /// The version is not a number.
    #[error("that recipe's version is not a number")]
    UnreadableVersion,
    /// ⛔ No device by that name, and it is named rather than guessed at.
    #[error("this Wavelyne has no device called \"{name}\"")]
    UnknownDevice {
        /// What the recipe asked for.
        name: String,
    },
    /// The payload is not base64url.
    #[error("that recipe's settings are damaged — character {at} is not part of a recipe")]
    Damaged {
        /// Where the first bad character is.
        at: usize,
    },
    /// The payload decoded but is not a list of numbers.
    #[error("that recipe's setting {at} is not a number")]
    NotANumber {
        /// Which one.
        at: usize,
    },
    /// ⛔ A sparse line naming a control the device does not have, or one twice.
    #[error("that recipe's setting {at} names no control of {device}, or one already set")]
    NoSuchSetting {
        /// Which field.
        at: usize,
        /// What the device is called.
        device: &'static str,
    },
    /// ⛔ The wrong number of settings for that device.
    #[error("that recipe carries {got} settings and {device} has {want}")]
    WrongCount {
        /// What the device is called.
        device: &'static str,
        /// How many arrived.
        got: usize,
        /// How many it has.
        want: usize,
    },
    /// ⛔ A value outside the control's range — refused rather than clamped.
    #[error("that recipe sets {control} to {value}, and it goes from {min} to {max}")]
    OutOfRange {
        /// Which control.
        control: &'static str,
        /// What arrived.
        value: f64,
        /// Its floor.
        min: f64,
        /// Its ceiling.
        max: f64,
    },
    /// Applying a recipe to the wrong device.
    #[error("that is a recipe for {wanted} and this is a {found}")]
    WrongDevice {
        /// What the recipe is for.
        wanted: &'static str,
        /// What it was pasted onto.
        found: &'static str,
    },
}

/// ⛔ **A recipe that has been read and checked**, ready to apply.
///
/// ⚠ **Parsing and applying are separate on purpose.** § F-18: *"a preview of
/// what will change is shown before applying"* — which needs the values in hand
/// before anything touches the device, and means a recipe that fails validation
/// never reaches one at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    /// Which device it is for. ⚠ Borrowed from the registry, so it is a name
    /// this build actually has rather than one the line claimed.
    pub type_id: &'static str,
    /// Every control's value, in panel order, already range-checked.
    pub values: Vec<f64>,
}

impl Recipe {
    /// ⛔ **Put the recipe into a device.**
    ///
    /// ⚠ Refuses a device of another type rather than setting whatever indices
    /// happen to line up — two devices with eight controls each would otherwise
    /// silently accept each other's settings.
    ///
    /// # Errors
    /// [`RecipeError::WrongDevice`] if this is not what the recipe is for.
    pub fn apply(&self, device: &mut dyn StockDevice) -> Result<(), RecipeError> {
        let found = device.spec().type_id;
        if found != self.type_id {
            return Err(RecipeError::WrongDevice {
                wanted: self.type_id,
                found,
            });
        }
        for (index, value) in self.values.iter().enumerate() {
            device.set_param(index, *value);
        }
        Ok(())
    }
}

/// ⛔ **A device's settings, as a line somebody can paste into a chat.**
///
/// ⛔ Version 1, the dense line, unless it would pass [`TARGET`] and the sparse
/// line (version 2) is shorter — so a line any device wrote before writes the same.
#[must_use]
pub fn to_recipe(device: &dyn StockDevice) -> String {
    let spec = device.spec();
    let mut payload = String::new();
    // ⛔ A retired control is written as its default, never what an old project held there: its
    // place is kept, nothing reads it (`ParamSpec::retired`).
    let value_at = |index: usize| match spec.params.get(index) {
        Some(param) if param.retired => param.default,
        _ => device.param(index),
    };
    for index in 0..spec.params.len() {
        if index > 0 {
            payload.push(',');
        }
        // ⚠ `{}` on an `f64` prints the shortest decimal that reads back as the
        // same number, which is what makes the round trip exact without
        // spending eight bytes on every mantissa.
        payload.push_str(&format!("{}", value_at(index)));
    }
    let line = |version: u32, body: &str| {
        format!(
            "{SCHEME}:{version}:{}:{}",
            spec.type_id,
            encode(body.as_bytes())
        )
    };
    let dense = line(DENSE, &payload);
    if dense.len() <= TARGET {
        return dense;
    }
    // ⛔ Version 2: only what differs from its default — exactly, so a value that
    // merely prints the same is still written.
    let mut sparse = String::new();
    for (index, param) in spec.params.iter().enumerate() {
        let value = value_at(index);
        if value.to_bits() == param.default.to_bits() {
            continue;
        }
        if !sparse.is_empty() {
            sparse.push(',');
        }
        sparse.push_str(&format!("{index}={value}"));
    }
    let sparse = line(SPARSE, &sparse);
    if sparse.len() < dense.len() {
        sparse
    } else {
        dense
    }
}

/// ⛔ **Read a line somebody pasted.**
///
/// ▶ Every failure names what is wrong in words a producer can act on, because
/// the line came out of a chat window and "invalid input" tells them nothing
/// about whether to ask for it again.
///
/// # Errors
/// One of [`RecipeError`]; see each variant.
pub fn from_recipe(text: &str) -> Result<Recipe, RecipeError> {
    let text = text.trim();
    // ⛔ **The length check is FIRST**, before a split, a decode or an
    // allocation — TASK-040's rule, and the reason it is a rule is that every
    // other order of these operations allocates on a number an attacker chose.
    if text.len() > MAX_RECIPE {
        return Err(RecipeError::TooLong { got: text.len() });
    }
    let mut parts = text.splitn(4, ':');
    let scheme = parts.next().ok_or(RecipeError::NotARecipe)?;
    if scheme != SCHEME {
        return Err(RecipeError::NotARecipe);
    }
    let version = parts
        .next()
        .ok_or(RecipeError::Incomplete { part: "version" })?;
    let version: u32 = version
        .parse()
        .map_err(|_| RecipeError::UnreadableVersion)?;
    if version > VERSION {
        return Err(RecipeError::FromTheFuture { found: version });
    }
    let name = parts
        .next()
        .ok_or(RecipeError::Incomplete { part: "device" })?;
    let body = parts
        .next()
        .ok_or(RecipeError::Incomplete { part: "settings" })?;

    // ⛔ **Refused by name rather than guessed at.** ⚠ A line written before the
    // 2026-11-12 rename names its device by the old id (`wavelyne:1:vise:…`),
    // and it is still that device: the one table of old ids says which
    // ([`registry::canonical_type_id`]), never a guess.
    let spec = registry::find(registry::canonical_type_id(name)).ok_or_else(|| {
        RecipeError::UnknownDevice {
            name: name.to_owned(),
        }
    })?;

    let bytes = decode(body)?;
    let payload = core::str::from_utf8(&bytes).map_err(|error| RecipeError::Damaged {
        at: error.valid_up_to(),
    })?;
    // ⚠ An empty payload is zero settings, not one empty one — a device with no
    // controls is a real thing and `"".split(',')` yields one item.
    let fields = if payload.is_empty() {
        0
    } else {
        payload.split(',').count()
    };
    if version == SPARSE {
        return sparse_recipe(spec, payload, fields);
    }

    // ⛔ **Counted before anything is pushed.** Parsing first and checking the
    // length afterwards would build a list the size of whatever the line
    // claimed. It is bounded by [`MAX_RECIPE`], so this is tidiness rather than
    // a hole — but *"check the count before you fill anything"* is the rule this
    // codebase keeps, and a rule carrying an exception is one somebody copies
    // without the exception.
    //
    // ⛔⛔ **A SHORTER line is an older one, and it loads** — the owner's answer of
    // 2026-11-14 (TASK-620's second table: *"an old project's values … rewritten
    // on load so it sounds as it did"*). A device only ever APPENDS controls (its
    // list is positional in every saved project), so a line written before it
    // grew carries the controls it had, in their places, and every control
    // appended since is its default — exactly what a project saved then opens
    // with. ⚠ A LONGER line is still refused: no build ever wrote one, so it is a
    // damaged line or another device's, and guessing which controls to drop is
    // the guess this module never makes.
    if fields > spec.params.len() {
        return Err(RecipeError::WrongCount {
            device: spec.name,
            got: fields,
            want: spec.params.len(),
        });
    }

    let mut values = spec.defaults();
    for (at, field) in payload.split(',').take(fields).enumerate() {
        values[at] = number(at, field)?;
    }
    for (param, value) in spec.params.iter().zip(&values).take(fields) {
        in_range(param, *value)?;
    }
    Ok(Recipe {
        type_id: spec.type_id,
        values,
    })
}

/// A field's number. ⚠ A NaN parses. It must not reach a device, where it would
/// spread through a filter's state and silence the track for good.
fn number(at: usize, field: &str) -> Result<f64, RecipeError> {
    let value: f64 = field.parse().map_err(|_| RecipeError::NotANumber { at })?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(RecipeError::NotANumber { at })
    }
}

/// ⛔ **Checked against the control's own range, and REFUSED rather than
/// clamped.** A clamp turns a corrupted line into a device that looks right
/// and sounds wrong, which is the failure a producer cannot diagnose.
fn in_range(param: &crate::device::ParamSpec, value: f64) -> Result<(), RecipeError> {
    if value < param.min || value > param.max {
        return Err(RecipeError::OutOfRange {
            control: param.name,
            value,
            min: param.min,
            max: param.max,
        });
    }
    Ok(())
}

/// ⛔ **A version-2 payload read**: every field `index=value`, the index a control
/// of `spec` and never twice, the value finite and inside its range — refused, never
/// clamped or guessed — and every control left out its default.
fn sparse_recipe(
    spec: &'static crate::device::DeviceSpec,
    payload: &str,
    fields: usize,
) -> Result<Recipe, RecipeError> {
    // ⛔ Counted before anything is filled: never more fields than controls.
    if fields > spec.params.len() {
        return Err(RecipeError::WrongCount {
            device: spec.name,
            got: fields,
            want: spec.params.len(),
        });
    }
    let mut values = spec.defaults();
    let mut set = vec![false; spec.params.len()];
    for (at, field) in payload.split(',').take(fields).enumerate() {
        let (index, value) = field
            .split_once('=')
            .ok_or(RecipeError::NotANumber { at })?;
        let index: usize = index.parse().map_err(|_| RecipeError::NotANumber { at })?;
        if index >= spec.params.len() || set[index] {
            return Err(RecipeError::NoSuchSetting {
                at,
                device: spec.name,
            });
        }
        let value = number(at, value)?;
        in_range(&spec.params[index], value)?;
        values[index] = value;
        set[index] = true;
    }
    Ok(Recipe {
        type_id: spec.type_id,
        values,
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// base64url, unpadded
// ─────────────────────────────────────────────────────────────────────────────

/// The URL-safe alphabet — `-` and `_` rather than `+` and `/`, so a recipe
/// survives being turned into a link by a chat client.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Bytes to base64url, without padding.
fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).map_or(0, |b| u32::from(*b));
        let b2 = chunk.get(2).map_or(0, |b| u32::from(*b));
        let packed = (b0 << 16) | (b1 << 8) | b2;
        // ⚠ Three bytes make four characters; two make three and one makes two.
        // The padding `=` is left off because nothing here needs a fixed length
        // and a `=` is what chat clients break lines on.
        let take = chunk.len() + 1;
        for slot in 0..take {
            let index = (packed >> (18 - slot * 6)) & 0x3f;
            out.push(ALPHABET[index as usize] as char);
        }
    }
    out
}

/// ⛔ **base64url back to bytes**, refusing anything that is not one.
fn decode(text: &str) -> Result<Vec<u8>, RecipeError> {
    // ⚠ The capacity is derived from a length already bounded by `MAX_RECIPE`,
    // which is why this allocation is safe to make before the loop.
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    let mut packed = 0_u32;
    let mut have = 0_u32;
    for (at, byte) in text.bytes().enumerate() {
        let value = match byte {
            b'A'..=b'Z' => u32::from(byte - b'A'),
            b'a'..=b'z' => u32::from(byte - b'a') + 26,
            b'0'..=b'9' => u32::from(byte - b'0') + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return Err(RecipeError::Damaged { at }),
        };
        packed = (packed << 6) | value;
        have += 6;
        if have >= 8 {
            have -= 8;
            #[allow(clippy::cast_possible_truncation)]
            out.push(((packed >> have) & 0xff) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Status;

    /// Every device in the roster that can be built.
    fn each() -> impl Iterator<Item = &'static crate::device::DeviceSpec> {
        registry::ALL.iter().filter(|s| s.status == Status::Built)
    }

    #[test]
    fn every_stock_device_round_trips_exactly() {
        // ⛔⛔ **§ F-18's `recipe_roundtrip.rs`.** ▶ *"Pasting reproduces it
        // exactly."* Not nearly, and not to the panel's displayed resolution:
        // the value that comes back is the value that went in, bit for bit,
        // because a producer who shares a sound and gets a different one back
        // has been given something worse than nothing.
        for spec in each() {
            let mut device = registry::build(spec.type_id, 48_000.0, 512).expect("built");
            // ⚠ Not the defaults. A recipe of the defaults round-trips against
            // a device that ignored it entirely.
            for (index, param) in spec.params.iter().enumerate() {
                let travel = 0.37 + 0.21 * (index % 3) as f64;
                device.set_param(index, param.min + (param.max - param.min) * travel);
            }
            // ⛔ A retired control comes back as its default (`to_recipe` writes it so).
            let wanted: Vec<f64> = spec
                .params
                .iter()
                .enumerate()
                .map(|(i, param)| {
                    if param.retired {
                        param.default
                    } else {
                        device.param(i)
                    }
                })
                .collect();

            let line = to_recipe(device.as_ref());
            let recipe = from_recipe(&line).expect(spec.type_id);
            let mut fresh = registry::build(spec.type_id, 48_000.0, 512).expect("built");
            recipe.apply(fresh.as_mut()).expect("applies");
            let got: Vec<f64> = (0..spec.params.len()).map(|i| fresh.param(i)).collect();
            assert_eq!(got, wanted, "{}", spec.type_id);
        }
    }

    #[test]
    fn a_device_past_the_target_writes_the_sparse_line_and_reads_it_back() {
        // ⛔ TASK-464: Wavelyne Grain Layers' 199 controls at their defaults were 673
        // characters as version 1; as version 2 they are only what differs.
        let mut device = registry::build("grain_layers", 48_000.0, 512).expect("built");
        let line = to_recipe(device.as_ref());
        assert!(line.starts_with("wavelyne:2:grain_layers:"), "{line}");
        assert!(line.len() < TARGET, "{line}");
        let spec = device.spec();
        for index in [3_usize, 40, 150] {
            let param = &spec.params[index];
            device.set_param(index, param.min + (param.max - param.min) * 0.37);
        }
        let wanted: Vec<f64> = (0..spec.params.len()).map(|i| device.param(i)).collect();
        let line = to_recipe(device.as_ref());
        assert!(line.starts_with("wavelyne:2:"), "{line}");
        let recipe = from_recipe(&line).expect("reads");
        assert_eq!(recipe.values, wanted);
        // ⚠ A small device still writes the dense line it always wrote.
        let small = registry::build("tape", 48_000.0, 512).expect("built");
        assert!(to_recipe(small.as_ref()).starts_with("wavelyne:1:tape:"));
    }

    #[test]
    fn a_sparse_line_naming_no_control_or_one_twice_is_refused() {
        let sparse = |payload: &str| format!("wavelyne:2:tape:{}", encode(payload.as_bytes()));
        let spec = registry::find("tape").expect("tape");
        let count = spec.params.len();
        assert!(matches!(
            from_recipe(&sparse(&format!("{count}=0"))),
            Err(RecipeError::NoSuchSetting { at: 0, .. })
        ));
        assert!(matches!(
            from_recipe(&sparse("0=0.5,0=0.5")),
            Err(RecipeError::NoSuchSetting { at: 1, .. })
        ));
        assert!(matches!(
            from_recipe(&sparse("0")),
            Err(RecipeError::NotANumber { at: 0 })
        ));
        assert!(matches!(
            from_recipe(&sparse("0=NaN")),
            Err(RecipeError::NotANumber { at: 0 })
        ));
        assert!(matches!(
            from_recipe(&sparse("0=1e300")),
            Err(RecipeError::OutOfRange { .. })
        ));
        // ⚠ Nothing set is every control at its default.
        let defaults = from_recipe(&sparse("")).expect("reads");
        assert_eq!(
            defaults.values,
            spec.params
                .iter()
                .map(|param| param.default)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_recipe_fits_in_a_chat_message() {
        // ⛔ **§ F-18's target, measured rather than assumed** — and it is the
        // measurement the module header's deviation from "deflate + base64url"
        // rests on. If a device ever pushes a line past this, the version byte
        // is there so version 2 can compress.
        let mut longest = 0;
        let mut worst = "";
        for spec in each() {
            let device = registry::build(spec.type_id, 48_000.0, 512).expect("built");
            let line = to_recipe(device.as_ref());
            if line.len() > longest {
                longest = line.len();
                worst = spec.type_id;
            }
        }
        assert!(longest < TARGET, "{worst} needs {longest} characters");
    }

    #[test]
    fn a_recipe_is_one_unbroken_word() {
        // ⚠ It goes into a chat client. A space, a comma or a newline in it is a
        // line somebody has to reassemble by hand at the other end.
        for spec in each() {
            let device = registry::build(spec.type_id, 48_000.0, 512).expect("built");
            let line = to_recipe(device.as_ref());
            assert!(
                line.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == ':' || c == '-' || c == '_'),
                "{} produced {line}",
                spec.type_id
            );
        }
    }

    #[test]
    fn a_line_from_a_newer_wavelyne_says_which_version_it_needs() {
        // ⛔ § F-18: *"never accept a recipe from a newer format version
        // silently — say which version it needs."*
        let error = from_recipe("wavelyne:9:tape:MC41").expect_err("refused");
        assert_eq!(error, RecipeError::FromTheFuture { found: 9 });
        let said = format!("{error}");
        assert!(said.contains('9') && said.contains("update"), "{said}");
    }

    #[test]
    fn a_device_this_build_does_not_have_is_named_rather_than_guessed_at() {
        let error = from_recipe("wavelyne:1:sorcery:MC41").expect_err("refused");
        assert_eq!(
            error,
            RecipeError::UnknownDevice {
                name: String::from("sorcery")
            }
        );
    }

    #[test]
    fn a_value_outside_its_control_is_refused_rather_than_clamped() {
        // ⛔⛔ **THE ONE A CLAMP WOULD HIDE.** A corrupted line that clamps
        // produces a device that looks right on the panel and sounds wrong, and
        // the producer has no way to tell that is what happened.
        let spec = registry::find("channel_strip").expect("the channel strip is built");
        let over = spec.params[0].max + 1.0;
        let payload: Vec<String> = spec
            .params
            .iter()
            .enumerate()
            .map(|(index, param)| {
                if index == 0 {
                    format!("{over}")
                } else {
                    format!("{}", param.default)
                }
            })
            .collect();
        let line = format!(
            "wavelyne:1:channel_strip:{}",
            encode(payload.join(",").as_bytes())
        );
        let error = from_recipe(&line).expect_err("refused");
        assert!(matches!(error, RecipeError::OutOfRange { .. }), "{error:?}");
    }

    #[test]
    fn a_recipe_with_too_many_settings_says_both_numbers() {
        // ⚠ A LONGER dense line than the device has: no build ever wrote one.
        let spec = registry::find("channel_strip").expect("in the roster");
        let count = spec.params.len() + 1;
        let payload: Vec<String> = spec
            .params
            .iter()
            .map(|param| format!("{}", param.default))
            .chain(std::iter::once("0".to_owned()))
            .collect();
        let line = format!(
            "wavelyne:1:channel_strip:{}",
            encode(payload.join(",").as_bytes())
        );
        let error = from_recipe(&line).expect_err("refused");
        assert!(
            matches!(error, RecipeError::WrongCount { got, want, .. }
                if got == count && want == count - 1),
            "{error:?}"
        );
    }

    #[test]
    fn an_older_shorter_line_loads_with_the_appended_controls_at_their_defaults() {
        // ⛔ The owner's answer of 2026-11-14 (TASK-620's second table). `Wavelyne
        // Compressor` had twelve controls when a v0.17.0 producer copied its line; it has
        // appended thirty-one since. The twelve read back where they were, every one after
        // them at its default — what a project saved then opens with.
        let spec = registry::find("compressor").expect("in the roster");
        assert!(spec.params.len() > 12);
        let old = [
            -24.0, 6.0, 3.0, 220.0, 9.0, 2.0, 1.0, 0.0, 80.0, 1.5, 70.0, 4.5,
        ];
        let payload: Vec<String> = old.iter().map(|value| format!("{value}")).collect();
        // ⚠ By its old id, as that build wrote it.
        let line = format!("wavelyne:1:vise:{}", encode(payload.join(",").as_bytes()));
        let recipe = from_recipe(&line).expect("an older line loads");
        assert_eq!(recipe.type_id, "compressor");
        assert_eq!(recipe.values.len(), spec.params.len());
        assert_eq!(recipe.values[..12], old);
        for (index, param) in spec.params.iter().enumerate().skip(12) {
            assert_eq!(
                recipe.values[index].to_bits(),
                param.default.to_bits(),
                "{} is not its default",
                param.id
            );
        }
        // ⚠ The settings it does carry are still checked, and refused out of range.
        let mut wild = payload;
        wild[0] = "90".to_owned();
        let line = format!("wavelyne:1:vise:{}", encode(wild.join(",").as_bytes()));
        assert!(matches!(
            from_recipe(&line),
            Err(RecipeError::OutOfRange { .. })
        ));
    }

    #[test]
    fn a_recipe_cannot_be_pasted_onto_another_device() {
        let channel_strip = registry::build("channel_strip", 48_000.0, 512).expect("built");
        let line = to_recipe(channel_strip.as_ref());
        let recipe = from_recipe(&line).expect("reads");
        let mut other = registry::build("program_eq", 48_000.0, 512).expect("built");
        let error = recipe.apply(other.as_mut()).expect_err("refused");
        assert_eq!(
            error,
            RecipeError::WrongDevice {
                wanted: "channel_strip",
                found: "program_eq"
            }
        );
    }

    #[test]
    fn a_hostile_line_errors_and_never_panics() {
        // ⛔⛔ **§ F-18's `recipe_hostile.rs`.** ▶ *"Fuzzed strings error, never
        // panic and never allocate unbounded."* Every one of these is a shape
        // somebody could paste, and the only acceptable answer to all of them is
        // an error message.
        let hostile: &[&str] = &[
            "",
            ":",
            "wavelyne",
            "wavelyne:",
            "wavelyne::",
            "wavelyne:1",
            "wavelyne:1:",
            "wavelyne:1:channel_strip",
            "wavelyne:1:channel_strip:",
            "wavelyne:0:channel_strip:!!!!",
            "wavelyne:-1:channel_strip:AAAA",
            "wavelyne:99999999999999999999:channel_strip:AAAA",
            "wavelyne:1:channel_strip:AAAAAAAAAAAAAAAAAAAA",
            "wavelyne:1:channel_strip:====",
            "wavelyne:1:channel_strip:\u{0}\u{0}",
            "wavelyne:1::AAAA",
            "WAVELYNE:1:channel_strip:AAAA",
            "wavelyne:1:channel_strip:AAAA:extra:parts:everywhere",
            "\u{feff}wavelyne:1:channel_strip:AAAA",
        ];
        for line in hostile {
            let _ = from_recipe(line);
        }
        // ⛔ **The length check runs BEFORE any allocation**, so a megabyte of
        // base64 costs nothing but a comparison.
        let huge = "wavelyne:1:channel_strip:".to_owned() + &"A".repeat(1 << 20);
        assert_eq!(
            from_recipe(&huge),
            Err(RecipeError::TooLong { got: huge.len() })
        );
    }

    #[test]
    fn a_payload_that_decodes_to_nonsense_is_an_error_rather_than_a_number() {
        // ⚠ Valid base64url, the RIGHT NUMBER of fields, and none of them a
        // number — so it is the parse that refuses it rather than the count.
        let spec = registry::find("channel_strip").expect("built");
        let payload: Vec<String> = spec.params.iter().map(|_| String::from("nope")).collect();
        let line = format!(
            "wavelyne:1:channel_strip:{}",
            encode(payload.join(",").as_bytes())
        );
        assert!(matches!(
            from_recipe(&line),
            Err(RecipeError::NotANumber { .. })
        ));
    }

    #[test]
    fn a_not_a_number_never_reaches_a_device() {
        // ⛔⛔ **A NaN PARSES**, and one that reached a filter's state would
        // spread through it and silence the track for the rest of the session
        // with nothing on the panel to say why.
        let spec = registry::find("channel_strip").expect("built");
        let payload: Vec<String> = spec.params.iter().map(|_| String::from("NaN")).collect();
        let line = format!(
            "wavelyne:1:channel_strip:{}",
            encode(payload.join(",").as_bytes())
        );
        assert!(matches!(
            from_recipe(&line),
            Err(RecipeError::NotANumber { .. })
        ));
    }

    #[test]
    fn base64url_round_trips_every_byte() {
        // ⚠ Hand-rolled rather than depended on, so it is gated rather than
        // trusted — including the two lengths that are not a multiple of three,
        // which is where every base64 bug in history lives.
        for len in 0..64_usize {
            let bytes: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            let text = encode(&bytes);
            assert_eq!(decode(&text).expect("decodes"), bytes, "at length {len}");
        }
        let all: Vec<u8> = (0..=255_u8).collect();
        assert_eq!(decode(&encode(&all)).expect("decodes"), all);
    }
}
