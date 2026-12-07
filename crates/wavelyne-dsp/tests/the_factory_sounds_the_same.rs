//! ⛔⛔ **EVERY FACTORY SOUND RENDERS THE SAMPLES ITS GOLDENS RECORD, AND ANY
//! CHANGE TO ONE FAILS HERE UNTIL THE GOLDENS ARE RE-BLESSED ON PURPOSE.**
//!
//! ▶ The factory's sounds are Freally MIDI Master's shared `synth` and
//! `freally-library`, pinned at a shared tag. A change there fails silently:
//! everything compiles, every other test passes, and a Cello is simply a
//! slightly different Cello. So every render is pinned to the bit, and a changed
//! factory sound fails this test, whether it came from a future shared tag or
//! from this tree, until this platform's goldens are re-blessed on purpose (see
//! the end of this note).
//!
//! ▶ **It was written as TASK-312's proof, before that move.** TASK-312 took the
//! workspace off its vendored `synth/` and `factory/` (copied from MIDI Master's
//! `v1` line at `88965f0a`) and onto the shared crates. The goldens beside this
//! file were recorded **on the vendored code, before anything moved**, the test
//! was watched failing on one deliberately changed preset before they were
//! trusted, and every render came through the swap identical.
//!
//! ## What is rendered
//!
//! - **Wavelyne Modelled Synth's catalogue, every row** — the Factory shelf's 248 and the four
//!   Factory Expansions' 1,400 — built the way a track builds it
//!   (`registry::build("factory.<id>")`, the patch `PresetId::build` makes).
//! - **Wavelyne Section Player's players on each of the thirteen engines** — the section device
//!   plays each engine's own default patch, not a factory preset, so it is a
//!   second door into the same synth.
//!
//! Each subject is built once and plays three things, in this order, each from
//! a device emptied by `reset` and hashed on its own, so a failure says which
//! one moved:
//!
//! - `note` — one note held for half a second;
//! - `chord` — a major triad on that note, held for half a second;
//! - `release` — the note let go at a quarter-second, the pedal changed at a
//!   half-second, rendered to three quarters: the ring-out the vendored copy
//!   was taken for (`synth::piano::PianoParams::repedal`) and the damping that
//!   ends it.
//!
//! ## ⚠ The goldens are per platform, and that is the libm's doing
//!
//! `f32::sin`, `exp`, `powf` and `tanh` call the platform's own maths library —
//! the UCRT on Windows, glibc on Linux — and those agree to within an ulp, not
//! to the bit. A hash of every sample is a bit-level claim, so a Windows golden
//! cannot be checked on Linux. Each platform reads
//! `the_factory_sounds_the_same/<arch>-<os>.txt`.
//!
//! ⛔⛔ **A platform with none reports the test IGNORED, with why, never `ok`.**
//! ▶ Code review, 2026-10-28: it used to `println!` "SKIPPED" and return, and
//! libtest keeps a passing test's stdout to itself, so Linux and macOS showed a
//! plain `ok` over a test that checked nothing. ▶ So the test is
//! `#[cfg_attr(not(<the recorded platforms>), ignore = "…")]`, and `cargo
//! test` says *ignored* and gives the reason. ⚠ Today only `x86_64-windows` is
//! recorded. Recording another means adding its `all(target_os, target_arch)`
//! to that list; `scripts/factory-goldens.test.mjs` fails until the list and
//! the goldens folder agree. ⚠ Reaching a missing file anyway (`--ignored`
//! without a blessing, or the recorded file deleted) fails: nothing was
//! checked.
//!
//! ⛔ **Re-recording is a decision, never a fix.** `WAVELYNE_BLESS_FACTORY_SOUNDS=1`
//! writes this platform's file and then FAILS, so a blessing run is never a
//! green one (on a platform with none yet, with `-- --ignored`). A changed sound is the owner's call (TASK-312: *"do NOT update the
//! goldens"*); the failure lists every subject that moved and by how much, so
//! the call can be made from the message.
//!
//! ## The blessings, each with its reason
//!
//! - **2026-10-30, TASK-361J** (the owner: *"Fix it now"*): 594 renders, the
//!   198 wavetable presets that carry the library's own vibrato (an LFO 1 →
//!   pitch route), three takes each. Wavelyne Modelled Synth's Pitch macro at zero had been
//!   switching that route off, so they played without the vibrato they have in
//!   MIDI Master. Nothing else moved (`a_preset_s_own_vibrato_plays_as_the_
//!   library_plays_it` holds them to the library's render, to the bit).
//! - **2026-11-04, TASK-400B** (the move to `shared-v27`, carried by the owner
//!   from M4): 3 renders, `factory.wvbrightreed`'s note, chord and release,
//!   RMS −0.11 % to −0.17 %. MIDI Master's TASK-235 opened Bright Reed's filter
//!   (`freally_library::presets::expansion::bright_reed_opens`) because it
//!   measured 1.47 dB from Reed Pipe — the owner's *no two alike* (2026-09-30),
//!   done upstream as the rule above says a sound change must be. ⚠ Blessed with
//!   the owner away, on that rule; the old hashes are in git if he wants them
//!   back. The other 4,980 renders are the same to the bit, and the wavetables
//!   built once (ask 13) took this test from about 445 s to 8 s.
//! - **2026-11-12, the move to `shared-v28`** (the owner, TASK-620's table:
//!   *"every shared crate to `shared-v28` before the closeout's CI, the copy
//!   checked and the renders unchanged"*): 546 renders, the note, chord and
//!   release of 182 Bass-family wavetable presets, RMS mostly up. MIDI Master's
//!   TASK-252 (`freally_library::presets::expansion::a_bass_plays_the_written_note`,
//!   the owner's *"yes"* of 2026-11-03): a synth bass sounded an octave under
//!   the written note, and now plays it. ▶ Attributed patch by patch: every
//!   signature built at both tags, and the 182 that moved are exactly the 182
//!   whose patch changed, each only in `osc_a`, `osc_b` and `sub` octave, raised
//!   together (176 by one octave; two for `factory.laddersubsonic`,
//!   `submolasses`, `reeseundertow`, `fmonyxfathom`, `txtectonicbass` and
//!   `txpressurepulse`). The
//!   other 4,437 renders, the Section Player's thirteen engines among them, are
//!   the same to the bit: the synth's nine fixes and the seeds from the
//!   library's own hash moved nothing here. ⚠ The 808 Sub's new spread reaches
//!   its variations only, which this file does not render.
//! - **2026-11-15, the move to `shared-v31`** (TASK-676's gates; the owner's yes to
//!   the tag, given in MIDI Master's session): 673 of 4,983 renders, at most
//!   about 0.2 % RMS (`factory.tom`'s note +0.20 %; most of them a tenth of
//!   that), peaks unmoved or nearly. MIDI Master's v31 voice fixes (a part's
//!   envelope heard on a modelled instrument, the auto-pan and LFO-rate routes,
//!   a retriggered sample-and-hold starting fresh, a reset forgetting
//!   everything). `a_midi_master_song_drag_sounds_the_same_here` holds the
//!   two apps' renders equal to the bit at that tag.
//! - **2026-12-05, the tuning constants measured again** (the legal register's
//!   flag; the owner's night queue: *"`the_factory_sounds_the_same.rs` will move
//!   with new constants: expected; re-record it"*). The constants first measured
//!   on another DAW's bundled recordings and on purchased pack one-shots were
//!   measured again on VCSL (CC0) and E-GMD (CC BY 4.0) and set to them: the
//!   acoustic grand's bass stretch, radiation and knock, the upright's
//!   stretch, knock and level, the marimba's and glockenspiel's mallets, and
//!   the drum machines' hat lengths. 36 renders moved, exactly those 12
//!   subjects (`acousticpiano`, `grandpiano`, `uprightpiano`, `glockenspiel`,
//!   `marimba`, `hat808`, `openhat808`, `openhat909`, `closedhat707`,
//!   `openhat707`, `closedhat606`, and the Section Player's `muster.modal`);
//!   the hats' RMS by −7 % to +33 % (their tails longer), peaks within 1 % but
//!   the 606 closed hat's (+5 %). Every other render is the same to the bit.
//!   Blessed with the owner away, on his queue's word.
//! - **2026-12-05, the band-limited edges rebuilt without the patented method** (the legal
//!   register's *Patents* flag; the owner's answer that night: *patents: replace and record*). The
//!   bowed, reed and impact voices' saws and pulses and the drum machines' metallic squares
//!   were drawn with a polynomial correction at each edge (PolyBLEP), a method a live patent
//!   claims (US 7,589,272 B2, to 2028-07-04). They are now differentiated polynomial waveforms
//!   (`synth::antialias`: a periodic integral of the shape, differenced back), a published
//!   method in the public domain. 103 renders moved, 35 subjects: the strings, reeds and
//!   bellows (`strings`, `violin`, `viola`, `cello`, `doublebass`, `erhu`, `fiddle`,
//!   `solostrings`, `stringpad`, `darkstrings`, `accordion`, `bandoneon`, `harmonica`,
//!   `harmonium`, `melodica`) by under 0.01 % RMS; the impacts (`braam`, `cinematicstab`,
//!   `doomsdayhit`, `glasswake`, `impactstack`, `riserimpact`) by as little; and the machines'
//!   metal (the 606, 707, 808 and 909 hats, cymbals, rides and cowbells) by up to 1.08 %
//!   (`hat909`), the aliasing their squares folded down now gone. Blessed with the owner
//!   away, on his answer.
//! - **2026-12-05, no reverb network sized by anything** (the owner, back that morning:
//!   *"anything to do with something someone patented i do not want in any of my apps from now
//!   on, including the one's that await my decision"*; he chose *no live patent*). A live patent
//!   (US 10,559,295 B1, claim 10) claims a room-size control that moves a reverberation network's
//!   lines; the shared network lost its size setter, every reverb runs its own fixed lengths, and
//!   MIDI Master's shimmer reverb, which each signature sound had set to a size of its own (0.9 to
//!   2.0), runs one fixed scale for all, 1.5. 36 renders moved, 12 subjects, all of them those
//!   signature sounds: `augury`, `drownedlyre`, `glasswake`, `heldbreath`, `loom`, `naveinhale`,
//!   `nextroom`, `oxidebloom`, `palehymnal`, `parallax`, `shatterpeal` and the Section Player's
//!   `muster.signature` — RMS within ±7 % for most, and +11.1 % (`augury`'s note), +11.6 %
//!   (`drownedlyre`'s note), +24.0 % (`naveinhale`'s release) and +29.2 % (`glasswake`'s note)
//!   where a sound's size was far from 1.5. For his ear. Blessed on his rule, with him at the
//!   machine.

use std::fmt::Write as _;

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::{registry, secretarium, testing};

// ⚠ An integration test binary links the whole crate's dependency list.
use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

const RATE: f64 = 48_000.0;
/// ⚠ The block a track renders in, as `the_pianos_ring_out` uses. The hash is of
/// the device's output, so the block size is part of what is pinned.
const BLOCK: usize = 256;
const VELOCITY: f32 = 0.8;

/// The environment variable that re-records this platform's goldens.
const BLESS: &str = "WAVELYNE_BLESS_FACTORY_SOUNDS";

/// One of the three performances.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Take {
    Note,
    Chord,
    Release,
}

impl Take {
    const ALL: [Self; 3] = [Self::Note, Self::Chord, Self::Release];

    fn name(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Chord => "chord",
            Self::Release => "release",
        }
    }

    /// The events, each at the top of its block, and how many blocks to render.
    fn events(self, root: u8) -> (Vec<(usize, NoteMessage)>, usize) {
        let on = |note: u8| NoteMessage::on(note, VELOCITY);
        match self {
            Self::Note => (vec![(0, on(root))], blocks(0.5)),
            Self::Chord => (
                // ⚠ Clamped, so an instrument auditioned at the top of the
                // keyboard still gets three notes rather than an overflow.
                vec![
                    (0, on(root)),
                    (0, on(root.saturating_add(4).min(127))),
                    (0, on(root.saturating_add(7).min(127))),
                ],
                blocks(0.5),
            ),
            Self::Release => (
                vec![
                    (0, on(root)),
                    (blocks(0.25), NoteMessage::off(root)),
                    (blocks(0.5), NoteMessage::ChangePedal),
                ],
                blocks(0.75),
            ),
        }
    }
}

/// Whole blocks in `seconds`.
fn blocks(seconds: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * RATE) as usize;
    frames / BLOCK
}

/// What a render is reduced to: the hash that decides, and two numbers that
/// say how big a difference is when it does not match.
#[derive(Clone, Copy, Debug)]
struct Print {
    hash: u64,
    rms: f64,
    peak: f64,
}

/// One render of one subject.
#[derive(Clone, Debug)]
struct Heard {
    subject: String,
    take: Take,
    print: Print,
}

/// The FNV-1a 64 offset basis and prime (`wavelyne-audio`'s freeze key uses
/// the same).
const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

/// Play `take` on `device`, emptied first, and fingerprint every sample of
/// both channels.
fn hear(device: &mut dyn StockDevice, root: u8, take: Take) -> Print {
    // ⛔ **Emptied, not rebuilt** — see [`hear_everything`] for why.
    device.reset();
    let (events, count) = take.events(root);
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let mut hash = FNV_OFFSET;
    let mut sum = 0.0_f64;
    let mut peak = 0.0_f64;
    for index in 0..count {
        scratch.fill(0.0);
        let context = Context {
            sample_rate: RATE,
            rolling: false,
            ..Context::default()
        };
        let notes: Vec<TimedNote> = events
            .iter()
            .filter(|(at, _)| *at == index)
            .map(|(_, message)| TimedNote {
                frame: 0,
                message: *message,
            })
            .collect();
        let mut block = Block::split_with_notes(&mut scratch, &notes, context);
        device.process(&mut block);
        for sample in &scratch {
            // ⛔ The bits, not the value: `-0.0` and `0.0`, or two NaNs, are
            // different renders and the hash must say so.
            for byte in sample.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
            sum += sample * sample;
            peak = peak.max(sample.abs());
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let rms = (sum / (count * BLOCK * CHANNELS).max(1) as f64).sqrt();
    Print { hash, rms, peak }
}

/// Every subject, as `(name, root note, how to build it)`.
type Subject = (String, u8, Box<dyn Fn() -> Box<dyn StockDevice> + Sync>);

fn subjects() -> Vec<Subject> {
    let mut out: Vec<Subject> = Vec::new();
    for instrument in secretarium::catalogue() {
        let id = instrument.id.clone();
        out.push((
            id.clone(),
            instrument.note,
            Box::new(move || {
                registry::build(&id, RATE, BLOCK)
                    .unwrap_or_else(|| panic!("⛔ {id} could not be built"))
            }),
        ));
    }
    // ⛔ **Wavelyne Section Player's thirteen, by the selector's own labels**, so this file names
    // no engine itself and widens when the selector does.
    let section_player = registry::find("section_player")
        .unwrap_or_else(|| panic!("⛔ Wavelyne Section Player is not in the registry"));
    for (index, engine) in section_player.params[0].choices.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let at = index as f64;
        out.push((
            format!("muster.{}", engine.to_lowercase().replace(' ', "-")),
            60,
            Box::new(move || {
                registry::build_with("section_player", &[(0, at)], RATE, BLOCK).unwrap_or_else(
                    || panic!("⛔ Wavelyne Section Player could not be built on engine {index}"),
                )
            }),
        ));
    }
    out
}

/// Every subject, every take — rendered across the cores, in a stable order.
///
/// ⛔⛔ **ONE BUILD A SUBJECT, EMPTIED BEFORE EACH TAKE — NOT THREE BUILDS.**
///
/// ▶ Measured on the vendored code, 2026-10-28: building a device is about
/// **1.7 s** (two `SynthEngine`s and a primed pool of 32 voices), rendering half
/// a second of it about **8 ms**, and `reset` about **0.5 ms**. A fresh build per
/// take made this file 25.6 minutes on six lanes, all of it construction. ⚠
/// Every take still starts from `StockDevice::reset` — the producer's own
/// "empty every buffer" — in a fixed order, so the renders are as deterministic
/// as a fresh build's, and a change to what `reset` leaves behind is a change
/// this file should see.
fn hear_everything() -> Vec<Heard> {
    let all = subjects();
    let mut heard = testing::in_parallel(&all, |(name, root, build)| {
        let mut device = build();
        Some(
            Take::ALL
                .map(|take| Heard {
                    subject: name.clone(),
                    take,
                    print: hear(device.as_mut(), *root, take),
                })
                .to_vec(),
        )
    })
    .into_iter()
    .flatten()
    .collect::<Vec<Heard>>();
    // ⚠ **Sorted back into roster order**, so the file and any failure read the
    // same on every run whichever lane finished first.
    let order: std::collections::HashMap<&str, usize> = all
        .iter()
        .enumerate()
        .map(|(at, (name, _, _))| (name.as_str(), at))
        .collect();
    heard.sort_by_key(|one| {
        (
            order[one.subject.as_str()],
            Take::ALL.iter().position(|t| *t == one.take),
        )
    });
    heard
}

fn platform() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

fn golden_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("the_factory_sounds_the_same")
        .join(format!("{}.txt", platform()))
}

/// `subject take hash rms peak`, one render a line.
fn write(heard: &[Heard]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# The factory sounds — `crates/wavelyne-dsp/tests/the_factory_sounds_the_same.rs`."
    );
    let _ = writeln!(
        out,
        "# {} renders on {}. subject, take, FNV-1a 64 of every sample, RMS, peak.",
        heard.len(),
        platform()
    );
    for one in heard {
        let _ = writeln!(
            out,
            "{} {} {:016x} {:.9e} {:.9e}",
            one.subject,
            one.take.name(),
            one.print.hash,
            one.print.rms,
            one.print.peak
        );
    }
    out
}

/// The goldens, keyed `(subject, take)`.
fn read(text: &str) -> std::collections::BTreeMap<(String, String), Print> {
    let mut out = std::collections::BTreeMap::new();
    // ⚠ `lines` takes a CRLF checkout as well as an LF one.
    for line in text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
    {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [subject, take, hash, rms, peak] = fields[..] else {
            panic!("⛔ a golden line is not `subject take hash rms peak`: {line:?}");
        };
        let print = Print {
            hash: u64::from_str_radix(hash, 16)
                .unwrap_or_else(|_| panic!("⛔ a golden hash does not parse: {line:?}")),
            rms: rms.parse().unwrap_or(f64::NAN),
            peak: peak.parse().unwrap_or(f64::NAN),
        };
        let previous = out.insert((subject.to_owned(), take.to_owned()), print);
        assert!(previous.is_none(), "⛔ a golden is listed twice: {line:?}");
    }
    out
}

// ⛔ The platforms with a goldens file, and only those, run it: see the note at
// the top. `scripts/factory-goldens.test.mjs` holds this list to the folder.
#[test]
#[cfg_attr(
    not(all(target_os = "windows", target_arch = "x86_64")),
    ignore = "no goldens recorded for this platform yet: the synth's maths library is the \
              platform's, so another platform's hashes cannot be checked here. Record them with \
              WAVELYNE_BLESS_FACTORY_SOUNDS=1 cargo test -p wavelyne-dsp --test \
              the_factory_sounds_the_same -- --ignored, on a tree whose sound is known good"
)]
fn every_factory_sound_renders_the_samples_it_did_before_the_move() {
    let heard = hear_everything();

    if std::env::var_os(BLESS).is_some() {
        let path = golden_path();
        std::fs::create_dir_all(path.parent().expect("the goldens have a folder"))
            .expect("⛔ the goldens' folder could not be made");
        std::fs::write(&path, write(&heard)).expect("⛔ the goldens could not be written");
        panic!(
            "▶ {} goldens written to {}. A blessing run proves nothing: re-run without {BLESS}.",
            heard.len(),
            path.display()
        );
    }

    let path = golden_path();
    // ⛔ Not a skip: a platform without goldens is ignored above, so reaching
    // this is `--ignored` without a blessing or the recorded file deleted, and
    // either way nothing would be checked.
    let Ok(text) = std::fs::read_to_string(&path) else {
        panic!(
            "⛔ no goldens for {} at {}. The synth's maths library is the platform's, so \
             another platform's hashes cannot be checked here; record this platform's with {BLESS}=1 \
             on a tree whose sound is known good.",
            platform(),
            path.display()
        );
    };
    let mut golden = read(&text);
    let goldens = golden.len();

    // ⛔ **The roster as well as the hashes.** A subject gained or lost is a
    // change too, and a hash comparison over only the subjects both sides have
    // would hide it. ⚠ One pass: each render takes its golden out, so whatever
    // is left over is a golden no render matched.
    let mut gained = Vec::new();
    let mut moved = Vec::new();
    for one in &heard {
        let Some(was) = golden.remove(&(one.subject.clone(), one.take.name().to_owned())) else {
            gained.push(format!("{} {}", one.subject, one.take.name()));
            continue;
        };
        if was.hash != one.print.hash {
            let rms_change = if was.rms > 0.0 {
                (one.print.rms - was.rms) / was.rms * 100.0
            } else {
                f64::INFINITY
            };
            moved.push(format!(
                "{} {}: RMS {:.6e} -> {:.6e} ({rms_change:+.4} %), peak {:.6e} -> {:.6e}",
                one.subject,
                one.take.name(),
                was.rms,
                one.print.rms,
                was.peak,
                one.print.peak
            ));
        }
    }
    let lost: Vec<String> = golden.keys().map(|(s, t)| format!("{s} {t}")).collect();

    assert!(
        gained.is_empty() && lost.is_empty() && moved.is_empty(),
        "⛔ the factory does not sound the same ({} renders checked, {} goldens):\n\
         {} moved:\n  {}\n{} new (no golden):\n  {}\n{} gone (golden, no render):\n  {}",
        heard.len(),
        goldens,
        moved.len(),
        moved.join("\n  "),
        gained.len(),
        gained.join("\n  "),
        lost.len(),
        lost.join("\n  ")
    );
    println!(
        "▶ {} renders, every one identical to the goldens for {}.",
        heard.len(),
        platform()
    );
}
