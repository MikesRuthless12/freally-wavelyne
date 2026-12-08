//! ⛔⛔ **What Wavelyne Echo Reverb's face reads** — TASK-654 (the device, TASK-651).
//!
//! - **Its readings' places** ([`reading`]): the Delay and pre-delay as they play, the decay the
//!   network is asked for, how far Freeze has arrived, and — measured on the audio thread, in
//!   the loop itself — how much each four of the sixteen lines holds now.
//! - **Its network, as the face draws it** ([`network`]): the wiring of a mode at a Warp and a
//!   Density, read from the device's own table (`modes`), never a second description of it.

use super::modes::{voicing, Cuts, MODES};
use crate::fdn::LINES;

/// ⛔ **Where each of the device's readings sits** (`StockDevice::readings`, eight numbers).
pub mod reading {
    /// The Delay as it plays, in milliseconds — a synced one at the session's tempo.
    pub const DELAY_MS: usize = 0;
    /// The pre-delay as it plays, in milliseconds.
    pub const PREDELAY_MS: usize = 1;
    /// The decay the network is asked for, in seconds — infinity for an endless one.
    pub const DECAY_S: usize = 2;
    /// How far Freeze has arrived, `0 ..= 1`.
    pub const FREEZE: usize = 3;
    /// ⛔ The first of [`GROUPS`]: each four lines' energy over the last block (the RMS of what
    /// each line gave back on its way round), lines 0–3 first.
    pub const ENERGY: usize = 4;
    /// How many energy readings there are.
    pub const GROUPS: usize = 4;
    /// How many lines each covers.
    pub const GROUP: usize = super::LINES / GROUPS;
}

/// ⛔⛔ **The network of one mode, as its face draws it.**
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    /// The mode wired — the Mode control's choice, the first for one out of range.
    pub mode: usize,
    /// ⛔ Each line's length as a share of the Delay, line 0 (the longest) first.
    pub lengths: [f64; LINES],
    /// The side each line is fed from — 0 the left, 1 the right — or `None`.
    pub fed: [Option<u8>; LINES],
    /// The side each line is heard on, the same way.
    pub heard: [Option<u8>; LINES],
    /// ⛔ Where each line's state goes before the mix.
    pub order: [usize; LINES],
    /// How many butterfly stages mix the lines: 1 pairs, 2 fours, 3 eights, 4 all sixteen.
    pub stages: u32,
    /// ⛔ How far the mix turns, as a share of a whole (45°) turn.
    pub turn: f64,
    /// ⚠ The fourth stage's own slow turn, where the mode builds.
    pub build: Option<f64>,
    /// Where the cuts sit: `output`, `loop`, `loopSteep` or `interleaved`.
    pub cuts: &'static str,
    /// How much the input is diffused before the network.
    pub diffusion: f64,
    /// ⛔ Whether Density lengthens the decay too.
    pub grows: bool,
}

/// The side a line's two gains name: 0 the left, 1 the right, `None` for neither.
fn side(gains: [f64; 2]) -> Option<u8> {
    if gains[0] != 0.0 {
        Some(0)
    } else if gains[1] != 0.0 {
        Some(1)
    } else {
        None
    }
}

/// ⛔⛔ **Mode `mode` at `density` (`0 ..= 1`), wired** — the very wiring the device runs
/// (`Voicing::ratios` at the fixed spread, `Voicing::wiring`).
#[must_use]
pub fn network(mode: usize, density: f64) -> Network {
    let voicing = voicing(mode);
    let wiring = voicing.wiring(density);
    let density = if density.is_finite() {
        density.clamp(0.0, 1.0)
    } else {
        0.0
    };
    Network {
        mode: if mode < MODES.len() { mode } else { 0 },
        lengths: voicing.ratios(voicing.spread),
        fed: core::array::from_fn(|line| side(wiring.feed[line])),
        heard: core::array::from_fn(|line| side(wiring.tap[line])),
        order: wiring.order,
        stages: wiring.stages,
        turn: (voicing.density.1 - voicing.density.0).mul_add(density, voicing.density.0),
        build: voicing.build,
        cuts: match voicing.cuts {
            Cuts::Output => "output",
            Cuts::Loop => "loop",
            Cuts::LoopSteep => "loopSteep",
            Cuts::Interleaved => "interleaved",
        },
        diffusion: voicing.diffusion,
        grows: voicing.grows,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DENSITY, FEEDBACK, FREEZE, MIX, MODE, MOD_DEPTH, WARP};
    use super::*;
    use crate::device::{Block, Context, StockDevice, CHANNELS, READINGS};
    use crate::registry;
    use crate::testing::GATE_RATE;

    /// Where the mode called `name` sits in the Mode control's list.
    fn place(name: &str) -> usize {
        MODES
            .iter()
            .position(|mode| mode.name == name)
            .unwrap_or_else(|| panic!("no mode called {name}"))
    }

    /// The Mode control's value for the mode called `name`.
    fn mode(name: &str) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let at = place(name) as f64;
        at
    }

    /// `seconds` of `signal(frame)` through `device` on both sides, in 480-frame blocks.
    fn play(device: &mut dyn StockDevice, seconds: f64, signal: impl Fn(usize) -> f64) {
        const BLOCK: usize = 480;
        let context = Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            ..Context::default()
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let total = (seconds * GATE_RATE) as usize;
        let mut lanes = vec![0.0_f64; BLOCK * CHANNELS];
        let mut at = 0;
        while at < total {
            let take = BLOCK.min(total - at);
            for frame in 0..take {
                let sample = signal(at + frame);
                lanes[frame] = sample;
                lanes[BLOCK + frame] = sample;
            }
            let (head, rest) = lanes.split_at_mut(BLOCK);
            let mut block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            device.process(&mut block);
            at += take;
        }
    }

    /// The device's energy readings now.
    fn energies(device: &dyn StockDevice) -> [f32; reading::GROUPS] {
        let mut out = [0.0_f32; READINGS];
        assert!(device.readings(&mut out));
        core::array::from_fn(|group| out[reading::ENERGY + group])
    }

    /// Seeded noise, frame by frame.
    fn noise(frame: usize) -> f64 {
        let mut seed = u32::try_from(frame % 1_000_003).unwrap_or(0) ^ 0x9e37_79b9;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) * 0.6 - 0.3
    }

    /// ⛔ The picture is the device's own table: every mode's lengths, sides and order are what
    /// it runs, and a Density moves the turn within the mode's range.
    #[test]
    fn the_network_drawn_is_the_wiring_the_device_runs() {
        for (at, voicing) in MODES.iter().enumerate() {
            for density in [0.0, 0.7, 1.0] {
                let drawn = network(at, density);
                let wiring = voicing.wiring(density);
                assert_eq!(drawn.mode, at);
                assert_eq!(
                    drawn.lengths,
                    voicing.ratios(voicing.spread),
                    "{}",
                    voicing.name
                );
                assert_eq!(drawn.order, wiring.order, "{}", voicing.name);
                assert_eq!(drawn.stages, wiring.stages, "{}", voicing.name);
                for line in 0..LINES {
                    let fed = wiring.feed[line].iter().any(|gain| gain.abs() > 0.0);
                    let heard = wiring.tap[line].iter().any(|gain| gain.abs() > 0.0);
                    assert_eq!(
                        drawn.fed[line].is_some(),
                        fed,
                        "{} line {line}",
                        voicing.name
                    );
                    assert_eq!(
                        drawn.heard[line].is_some(),
                        heard,
                        "{} line {line}",
                        voicing.name
                    );
                }
                assert!(
                    (0.0..=1.0).contains(&drawn.turn),
                    "{}: {}",
                    voicing.name,
                    drawn.turn
                );
            }
        }
        let echo = network(place("Echo Into Space"), 0.0);
        assert_eq!(echo.fed[..2], [Some(0), Some(1)]);
        assert!(echo.fed[2..].iter().all(Option::is_none));
        assert!(echo.turn.abs() < 1e-12, "apart at Density 0");
        assert_eq!(
            network(99, 0.7),
            network(0, 0.7),
            "out of range is the first"
        );
        let ring = network(place("Fourfold"), 0.0);
        assert_eq!(&ring.order[..4], &[1, 2, 3, 0]);
        assert_eq!(network(place("Deep Hall"), 0.5).cuts, "interleaved");
    }

    /// ⛔ The energy readings are what the loop holds: nothing before a sound, each four lines'
    /// own while it rings, only the fed lines' while the mode keeps them apart, and held while
    /// frozen.
    #[test]
    fn the_energy_readings_say_what_each_four_lines_hold() {
        let fresh = registry::build_with("echo_reverb", &[], GATE_RATE, 512).expect("it builds");
        assert_eq!(
            energies(fresh.as_ref()),
            [0.0; reading::GROUPS],
            "silence holds nothing"
        );

        // Every line fed and mixed: all four groups ring.
        let mut cloud = registry::build_with(
            "echo_reverb",
            &[(MIX, 100.0), (FEEDBACK, 80.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        play(cloud.as_mut(), 1.0, noise);
        let rang = energies(cloud.as_ref());
        assert!(rang.iter().all(|level| *level > 1e-4), "{rang:?}");

        // ⛔ One line a side, nothing mixing them: lines 0 and 1 ring, the other twelve hold nothing.
        let mut echo = registry::build_with(
            "echo_reverb",
            &[
                (MODE, mode("Echo Into Space")),
                (WARP, 0.0),
                (DENSITY, 0.0),
                (MOD_DEPTH, 0.0),
                (FEEDBACK, 60.0),
            ],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        play(echo.as_mut(), 0.5, noise);
        let apart = energies(echo.as_ref());
        assert!(apart[0] > 1e-4, "{apart:?}");
        assert!(apart[1..].iter().all(|level| *level == 0.0), "{apart:?}");

        // ⛔ Frozen, the loop keeps what it holds — the whole network's, averaged over whole
        // seconds (a block sees a tenth of a line), two seconds apart, within a decibel: the mix
        // moves energy between the groups, never out of them. Frozen from a steady tail, with the
        // sound still playing (Freeze shuts it out).
        let mut frozen = registry::build_with(
            "echo_reverb",
            &[(MIX, 100.0), (FEEDBACK, 50.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        play(frozen.as_mut(), 2.0, noise);
        frozen.set_param(FREEZE, 1.0);
        play(frozen.as_mut(), 0.5, noise);
        let held = heard(frozen.as_mut(), 1.0);
        play(frozen.as_mut(), 1.0, noise);
        let later = heard(frozen.as_mut(), 1.0);
        assert!(held > 1e-4, "{held}");
        let db = 20.0 * (later / held).log10();
        assert!(
            db.abs() < 1.0,
            "frozen energy moved {db} dB: {held} → {later}"
        );

        // Not frozen and fed nothing, it falls.
        let mut falling = registry::build_with(
            "echo_reverb",
            &[(MIX, 100.0), (FEEDBACK, 40.0)],
            GATE_RATE,
            512,
        )
        .expect("it builds");
        play(falling.as_mut(), 0.5, noise);
        let ringing = total(energies(falling.as_ref()));
        play(falling.as_mut(), 1.0, |_| 0.0);
        assert!(total(energies(falling.as_ref())) < ringing * 0.1);
    }

    /// ⛔ The whole network's energy over `seconds` of noise, read after every block: the RMS of
    /// the block RMSs.
    fn heard(device: &mut dyn StockDevice, seconds: f64) -> f64 {
        const BLOCK_S: f64 = 0.01;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let blocks = (seconds / BLOCK_S).round() as usize;
        let mut sum = 0.0;
        for _ in 0..blocks {
            play(device, BLOCK_S, noise);
            sum = total(energies(device)).mul_add(total(energies(device)), sum);
        }
        #[allow(clippy::cast_precision_loss)]
        let count = blocks.max(1) as f64;
        (sum / count).sqrt()
    }

    /// The whole network's energy, from its four groups' (each an RMS over four lines).
    fn total(groups: [f32; reading::GROUPS]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let count = reading::GROUPS as f64;
        (groups
            .iter()
            .map(|level| f64::from(*level) * f64::from(*level))
            .sum::<f64>()
            / count)
            .sqrt()
    }
}
