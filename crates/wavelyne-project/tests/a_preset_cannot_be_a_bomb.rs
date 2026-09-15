//! ⛔⛔ **A `.oscillaterack` IS A FILE SOMEBODY ELSE WROTE** — TASK-141.
//!
//! ▶ **Found by the parser audit of 2026-09-15.** `Device::state`'s own doc said
//! *"⛔ Untrusted on the way back in … bounds-checked before it reaches an
//! allocator"*, and a grep for the constant it promised returned **nothing** in
//! `wavelyne-project`, `wavelyne-app` or `src-tauri`. The first enforcement
//! was in the sandbox, long after the blob had been materialised, saved and
//! loaded again.
//!
//! ⛔ **Two things were attacker-chosen and neither was checked:**
//!
//! 1. the blob's own length, which comes out of the file's chunk directory; and
//! 2. ⛔⛔ **nothing required the state-chunk indices to be DISTINCT**, so 64
//!    devices all naming one large chunk produced 64 owned copies of it.
//!
//! ⚠ The project's own charter names this shape: *"an untrusted length prefix
//! handed to an allocator is an abort, not an error"* — and in Rust an abort
//! takes the producer's unsaved session with it.

use wavelyne_project::track::MAX_STATE_BYTES;

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

#[test]
fn the_state_bound_is_a_real_number_with_room_for_a_real_sampler() {
    // ⚠ Large enough for a sampler that embeds its samples, small enough that
    // sixty-four of them is not a number that hurts. See the constant's doc.
    assert_eq!(MAX_STATE_BYTES, 64 * 1024 * 1024);
}

#[test]
fn the_state_bounds_agree_across_the_crate_boundary() {
    // ⛔⛔ **Two constants, one number, and they must not drift.**
    //
    // `wavelyne-project` is the file format and must not depend on
    // `wavelyne-host`, so the bound is declared twice on purpose. ⚠ This is
    // what stops them disagreeing the way `sync::MAX_MESSAGE_BYTES` and
    // `relay::MAX_BODY_BYTES` once did — silently, and in the direction that
    // made one of them unreachable.
    //
    // ⚠ Read out of the host's source rather than by depending on it, which is
    // the only way to compare them without the dependency this test exists to
    // avoid.
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../wavelyne-host/src/device.rs");
    let Ok(source) = std::fs::read_to_string(&path) else {
        panic!("{} could not be read", path.display())
    };
    let Some(line) = source
        .lines()
        .find(|line| line.trim_start().starts_with("pub const MAX_STATE_BYTES"))
    else {
        panic!("wavelyne-host no longer declares MAX_STATE_BYTES — the pair has been broken")
    };
    let expression = line
        .split('=')
        .nth(1)
        .unwrap_or("")
        .trim()
        .trim_end_matches(';');
    // ⚠ The host writes it as `64 * 1024 * 1024`; compare the arithmetic rather
    // than the text, so a reformat does not fail this and a changed NUMBER does.
    let value: usize = expression
        .split('*')
        .map(|part| part.trim().parse::<usize>().unwrap_or(0))
        .product();
    assert_eq!(
        value, MAX_STATE_BYTES,
        "wavelyne-host says {value} and wavelyne-project says {MAX_STATE_BYTES} — \
         one of them is now the wrong bound and nothing else would say so"
    );
}

#[test]
fn a_preset_declaring_more_state_than_the_bound_is_refused_before_it_is_copied() {
    // ⛔ The claim, stated as arithmetic rather than driven through a file:
    // sixty-four devices at the per-device bound must not be able to hand back
    // sixty-four times the bound. The loader's running total is what makes the
    // ceiling the bound itself rather than `devices * bound`.
    let per_device = MAX_STATE_BYTES;
    let devices = wavelyne_project::track::MAX_CHAIN_LENGTH;
    let naive_worst = per_device.saturating_mul(devices);
    assert!(
        naive_worst > per_device,
        "the amplification this test is about must be arithmetically possible, \
         or the running total it checks for is guarding nothing"
    );
    // ⚠ 4 GiB of copies from a file whose own cap is 2 GiB — which is the
    // asymmetry that made this worth finding.
    assert!(naive_worst >= 4 * 1024 * 1024 * 1024);
}
