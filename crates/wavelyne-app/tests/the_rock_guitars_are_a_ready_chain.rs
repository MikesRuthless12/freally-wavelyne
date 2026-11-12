//! ⛔⛔ **TASK-374A — THE ROCK GUITARS AS A READY CHAIN, RENDERED.**
//!
//! ▶ TASK-374's measurement (`wavelyne-dsp`'s `the_rock_guitars_measured.rs`)
//! found three things wrong with the factory Electric Guitar played into the
//! Wavelyne Guitar Amp as a producer would first build it: its own delay and reverb go
//! *into* the amp; the string hits the amp near 0 dBFS, so Crunch is saturated
//! flat (0.2–0.3 dB between a soft and a hard chord); and at 0 dB trims the amped
//! track is 15–19 dB quieter than the dry guitar. The browser's two factory
//! chains (`wavelyne_app::chains`) are the answer, and this holds them to it:
//!
//! - **the guitar is the factory's own Electric Guitar with its delay and reverb
//!   off**, and the delay and the reverb come after the amp;
//! - **each chain's loudness is within 3 dB of the dry guitar's** — the factory
//!   signature as a track holds it — so a chain swapped in for the guitar
//!   arrives at its level;
//! - **Crunch keeps more than 2 dB between a soft and a hard chord**: the touch
//!   the −12 dB Input is there for.
//!
//! ⚠ **Rendered the way the render graph builds a chain**: each device from its
//! type id and its saved controls, settled (`registry::build_with`), the
//! instrument struck and every device after it in order, in 128-frame blocks at
//! 48 kHz. Loudness is BS.1770's integrated LUFS (`wavelyne_studio::loudness`, the
//! one meter since TASK-411), both
//! channels, over an E5 power chord (E2 and B2) held for 3 s — the chord
//! TASK-374 measured, struck at its two velocities. It prints its table:
//! `cargo test -p wavelyne-app --test the_rock_guitars_are_a_ready_chain -- --nocapture`.

use wavelyne_app::chains::{self, ChainRow, DRY_ELECTRIC};
use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::{registry, secretarium};
use wavelyne_project::track::{DeviceChain, DeviceKind};

// ⚠ Workspace dependencies this test does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

const RATE: f64 = 48_000.0;
/// The block every rig runs in.
const BLOCK: usize = 128;
/// How hard a chord is struck, and how softly — TASK-374's two.
const HARD: f32 = 0.9;
const SOFT: f32 = 0.35;
/// The power chord: E2 and B2.
const E5: [u8; 2] = [40, 47];
/// How long it is held.
const SECONDS: f64 = 3.0;

/// ⛔ How far a chain may sit from the dry guitar's loudness (TASK-374A's Verify).
const LEVEL_WITHIN_DB: f64 = 3.0;
/// ⛔ How much louder a hard chord than a soft one Crunch must stay.
const TOUCH_DB: f64 = 2.0;

/// The factory signature, as a track holds it: what a chain is measured against.
const ELECTRIC: &str = "factory.electricguitar";

/// One rig: the instrument, then every device after it.
struct Rig {
    devices: Vec<Box<dyn StockDevice>>,
}

impl Rig {
    /// ⛔ Each device built from its type id and its saved controls, settled —
    /// `registry::build_with`, the render graph's door.
    fn of(chain: &DeviceChain) -> Self {
        let devices = chain
            .devices
            .iter()
            .map(|device| {
                let DeviceKind::Stock { type_id } = &device.kind else {
                    panic!("a factory chain holds only Wavelyne's own devices");
                };
                let saved: Vec<(usize, f64)> = device.params.iter().copied().enumerate().collect();
                registry::build_with(type_id, &saved, RATE, BLOCK)
                    .unwrap_or_else(|| panic!("{type_id} did not build"))
            })
            .collect();
        Self { devices }
    }

    /// The dry guitar: the factory signature at the controls a track adds it with.
    fn dry() -> Self {
        let saved: Vec<(usize, f64)> = wavelyne_app::panel::defaults_of(ELECTRIC)
            .into_iter()
            .enumerate()
            .collect();
        let guitar = registry::build_with(ELECTRIC, &saved, RATE, BLOCK)
            .unwrap_or_else(|| panic!("the factory has an Electric Guitar"));
        Self {
            devices: vec![guitar],
        }
    }

    /// `E5` struck at `velocity` from empty and held: both channels, interleaved.
    fn play(&mut self, velocity: f32) -> Vec<[f64; CHANNELS]> {
        for device in &mut self.devices {
            device.reset();
        }
        let on: Vec<TimedNote> = E5
            .iter()
            .map(|&note| TimedNote {
                frame: 0,
                message: NoteMessage::on(note, velocity),
            })
            .collect();
        let context = || Context {
            sample_rate: RATE,
            ..Context::default()
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let blocks = (RATE * SECONDS) as usize / BLOCK;
        let mut out = Vec::with_capacity(blocks * BLOCK);
        let mut buf = vec![0.0; BLOCK * CHANNELS];
        for index in 0..blocks {
            buf.fill(0.0);
            let notes: &[TimedNote] = if index == 0 { &on } else { &[] };
            let (instrument, after) = self
                .devices
                .split_first_mut()
                .unwrap_or_else(|| panic!("a rig has an instrument"));
            instrument.process(&mut Block::split_with_notes(&mut buf, notes, context()));
            for device in after {
                device.process(&mut Block::split(&mut buf, context()));
            }
            out.extend((0..BLOCK).map(|at| [buf[at], buf[BLOCK + at]]));
        }
        assert!(
            out.iter().flatten().all(|x| x.is_finite()),
            "a rig played something that is not a number"
        );
        out
    }
}

/// ⛔ **Integrated loudness** (BS.1770, LUFS), both channels.
fn lufs(frames: &[[f64; CHANNELS]]) -> f64 {
    #[allow(clippy::cast_possible_truncation)]
    let (left, right): (Vec<f32>, Vec<f32>) = frames
        .iter()
        .map(|frame| (frame[0] as f32, frame[1] as f32))
        .unzip();
    #[allow(clippy::cast_possible_truncation)]
    let report = wavelyne_studio::loudness::measure(&left, &right, RATE as f32);
    f64::from(report.integrated)
}

/// The left side's level over a tenth of a second from a quarter in, past the
/// pick — TASK-374's own *dyn* window, printed beside the loudness so the two
/// tables read together (dB).
fn steady_db(frames: &[[f64; CHANNELS]]) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (start, n) = ((RATE / 4.0) as usize, (RATE / 10.0) as usize);
    let window = &frames[start..start + n];
    let power = window.iter().map(|f| f[0] * f[0]).sum::<f64>() / n as f64;
    10.0 * power.max(1e-30).log10()
}

/// The Input trim of `chain`'s Wavelyne Guitar Amp (dB), for a failure's sentence.
fn amp_input(chain: &DeviceChain) -> f64 {
    let at = registry::find("guitar_amp")
        .and_then(|spec| spec.index_of("input"))
        .unwrap_or_else(|| panic!("the Wavelyne Guitar Amp has an Input"));
    chain
        .devices
        .iter()
        .find(|device| matches!(&device.kind, DeviceKind::Stock { type_id } if type_id == "guitar_amp"))
        .and_then(|amp| amp.params.get(at).copied())
        .unwrap_or(f64::NAN)
}

/// The factory chain `id`, or the test's failure saying it is not on the shelf.
fn factory(id: &str) -> DeviceChain {
    chains::chain(id).unwrap_or_else(|| panic!("⛔ the browser has no factory chain `{id}`"))
}

#[test]
fn the_shelf_holds_the_overdriven_and_the_distortion_guitar() {
    let rows: Vec<ChainRow> = chains::rows();
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert!(
        names.contains(&"Overdriven Guitar") && names.contains(&"Distortion Guitar"),
        "⛔ the shelf holds {names:?}"
    );
}

#[test]
fn the_guitar_is_the_factory_electric_with_its_own_delay_and_reverb_off() {
    // ⛔ The first finding: the signature's own space goes INTO the amp. Pinned
    // here so that if the factory ever ships it dry, the choice of variant is
    // made again by name rather than kept for a reason that has gone.
    let signature = secretarium::find(ELECTRIC).unwrap_or_else(|| panic!("the factory's"));
    let wet = secretarium::patch_for(signature);
    assert!(
        wet.fx.delay.enabled || wet.fx.reverb.enabled,
        "the factory Electric Guitar no longer has a delay or a reverb of its own"
    );
    let dry = secretarium::find(DRY_ELECTRIC)
        .unwrap_or_else(|| panic!("⛔ {DRY_ELECTRIC} is not one of the factory's presets"));
    assert_eq!(
        dry.instrument, signature.instrument,
        "⛔ not the Electric Guitar"
    );
    let patch = secretarium::patch_for(dry);
    assert!(
        !patch.fx.delay.enabled && !patch.fx.reverb.enabled,
        "⛔ {} still has its own delay ({}) or reverb ({})",
        dry.preset_name(),
        patch.fx.delay.enabled,
        patch.fx.reverb.enabled
    );
    for id in ["overdriven-guitar", "distortion-guitar"] {
        let chain = factory(id);
        let kinds: Vec<&str> = chain
            .devices
            .iter()
            .map(|device| match &device.kind {
                DeviceKind::Stock { type_id } => type_id.as_str(),
                _ => "hosted",
            })
            .collect();
        // ⛔ The instrument first, the amp next, the delay and reverb after it.
        assert_eq!(kinds.first(), Some(&DRY_ELECTRIC), "{id}: {kinds:?}");
        assert_eq!(kinds.get(1), Some(&"guitar_amp"), "{id}: {kinds:?}");
        let after: Vec<&str> = kinds[2..].to_vec();
        let echo = after
            .iter()
            .any(|kind| ["delay", "tape_echo"].contains(kind));
        let room = after
            .iter()
            .any(|kind| ["reverb", "plate", "spring"].contains(kind));
        assert!(
            echo && room,
            "{id}: no delay and reverb after the amp: {kinds:?}"
        );
    }
}

#[test]
fn each_chain_sits_at_the_dry_guitars_level_and_crunch_keeps_its_touch() {
    let mut dry = Rig::dry();
    let dry_hard = dry.play(HARD);
    let dry_soft = dry.play(SOFT);
    let reference = lufs(&dry_hard);
    let mut table = vec![format!(
        "{:<22} {:>8.2} {:>8.2} {:>8.2} {:>8.2}",
        "Electric (dry)",
        reference,
        0.0,
        reference - lufs(&dry_soft),
        steady_db(&dry_hard) - steady_db(&dry_soft),
    )];
    let mut failures = Vec::new();
    for (id, crunch) in [("overdriven-guitar", true), ("distortion-guitar", false)] {
        let chain = factory(id);
        let mut rig = Rig::of(&chain);
        let hard = rig.play(HARD);
        let soft = rig.play(SOFT);
        let level = lufs(&hard);
        let touch = level - lufs(&soft);
        table.push(format!(
            "{:<22} {:>8.2} {:>+8.2} {:>8.2} {:>8.2}",
            id,
            level,
            level - reference,
            touch,
            steady_db(&hard) - steady_db(&soft),
        ));
        if (level - reference).abs() > LEVEL_WITHIN_DB {
            failures.push(format!(
                "{id} is {:+.1} dB from the dry guitar ({level:.1} against {reference:.1} LUFS)",
                level - reference
            ));
        }
        if crunch && touch <= TOUCH_DB {
            failures.push(format!(
                "{id} keeps only {touch:.1} dB between soft and hard (Input {} dB)",
                amp_input(&chain)
            ));
        }
    }
    println!(
        "\nE5 held {SECONDS} s, velocity {HARD} against {SOFT}: integrated LUFS, against the dry \
         guitar, hard − soft (LU), and TASK-374's steady-window hard − soft (dB)\n"
    );
    println!(
        "{:<22} {:>8} {:>8} {:>8} {:>8}",
        "", "LUFS", "vs dry", "touch", "dyn"
    );
    for line in table {
        println!("{line}");
    }
    assert!(failures.is_empty(), "⛔ {failures:#?}");
}
