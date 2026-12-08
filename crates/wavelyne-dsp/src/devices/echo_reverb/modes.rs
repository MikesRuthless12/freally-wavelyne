//! ⛔⛔ **The twenty-two modes, as wirings of one network** — TASK-651.
//!
//! ▶ The reference's modes are described by behaviour (`builderNotes` in the register): how
//! fast each builds, how long it decays, how dense its echoes are, whether its patterns
//! repeat, where its filters sit. Each of ours answers one of them, in its order, with a
//! name of ours (`registry::ECHO_REVERB_MODES`). What differs between two modes is never a
//! second network — it is the same sixteen lines of `crate::fdn`, wired differently:
//!
//! | | what it sets |
//! |---|---|
//! | `stages` | how many butterfly stages mix the lines: 1 mixes pairs (low echo density), 2 fours, 4 all sixteen |
//! | `density` | where the Density control's travel sits on the butterflies' turn, 0° to 45° |
//! | `build` | the fourth stage's own, slow turn: the network is fed in one half and heard from the other, so the sound swells as it crosses (the slow and slowest attacks) |
//! | `lengths` | how Warp spreads the lines: the network's prime ratios, a table of ratios that repeat, or long echo lines kept apart |
//! | `feed`, `tap`, `topology` | which lines are fed and heard, and whether they run apart, cross sides each pass (the ping-pong) or run four in series (four times the Delay) |
//! | `cuts` | whether the low and high cuts filter the output or sit inside the loop (once, steeper, or interleaved line by line) |
//! | `decay`, `grows` | the decay against what Feedback asks for, and whether Density lengthens it too |

use crate::fdn::{polarity, Wiring, BASE_LENGTHS, LINES};

/// ⛔ How Warp spreads the lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Lengths {
    /// ⛔ **The network's own mutually prime ratios, raised to `Warp × reach`**: at Warp 0
    /// every line is the Delay; at 100 % the shortest is `(1129/3607)^reach` of it.
    Spread(f64),
    /// ⛔ **A table of ratios**, each line moving toward its own as Warp rises (geometrically,
    /// so at 100 % it is exactly the table). Rational ratios share periods, so their echoes
    /// fall into patterns that repeat.
    Table(&'static [f64; LINES]),
    /// ⛔ **Long echo lines kept apart from a spreading reverb**: the first `echoes` lines
    /// stay at `period` × the Delay, unwarped, and the rest spread as [`Self::Spread`].
    Repeats {
        /// How many lines carry the long echoes.
        echoes: usize,
        /// Their length, as a share of the Delay.
        period: f64,
        /// The reverb lines' spread.
        reach: f64,
    },
}

/// ⛔ How the lines run into each other each pass, before they are mixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Topology {
    /// Each line comes back into itself.
    Parallel,
    /// ⛔ Each pair of lines swaps sides every pass: a ping-pong at Density 0.
    PingPong,
    /// ⛔ Four lines in a ring, each feeding the next: an echo four times the Delay at Warp
    /// and Density 0.
    Ring,
}

/// ⛔ Which lines are fed, or heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lines {
    /// All sixteen.
    All,
    /// The first eight (the longest), four a side.
    Front,
    /// The last eight (the shortest), four a side.
    Back,
    /// Lines 0 and 1 — one a side, the longest two.
    Pair,
    /// The first line of each ring of four.
    RingEntries,
    /// The last line of each ring of four.
    RingExits,
}

/// ⛔ Where the low and high cuts sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cuts {
    /// On the network's output, 6 dB/oct each: the tail's colour does not change as it fades.
    Output,
    /// ⛔ Inside the loop, 6 dB/oct each: every pass round is filtered again, so the tail
    /// darkens (or thins) as it fades.
    Loop,
    /// Inside the loop, two poles each: the stronger cuts.
    LoopSteep,
    /// ⛔ Inside the loop, interleaved: the high cut on every even line, the low cut on every
    /// odd one, so the decay can be dark, bright, heavy or balanced.
    Interleaved,
}

/// ⛔⛔ **One mode: how the network is wired.** See the module note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Voicing {
    /// Its name, as `registry::ECHO_REVERB_MODES` has it.
    pub name: &'static str,
    /// How many butterfly stages mix the lines, `1 ..= 4`.
    pub stages: u32,
    /// Where Density's travel sits: the share of a full (45°) turn at Density 0 % and at 100 %.
    pub density: (f64, f64),
    /// ⛔ The fourth stage's own share of a full turn — the slow build — or `None` to turn it
    /// with the others.
    pub build: Option<f64>,
    /// How Warp spreads the lines.
    pub lengths: Lengths,
    /// Which lines are fed.
    pub feed: Lines,
    /// Which lines are heard.
    pub tap: Lines,
    /// How the lines run into each other.
    pub topology: Topology,
    /// Where the cuts sit.
    pub cuts: Cuts,
    /// The decay, as a multiple of what Feedback asks for.
    pub decay: f64,
    /// ⛔ Whether Density lengthens the decay as well, whatever Feedback is.
    pub grows: bool,
    /// The modulation's depth, as a multiple of what Mod Depth asks for.
    pub modulation: f64,
    /// The lines' lengths as a share of the Delay, `≤ 1`.
    pub size: f64,
    /// ⛔ How much the input is diffused before the network, `0 ..= 0.75`; at 0 the diffusers
    /// are left out entirely, so an echo lands exactly on its time.
    pub diffusion: f64,
    /// ⛔ Its lines' fixed spread, `0 ..= 1` ([`FIXED_SPREAD`]): Warp retired.
    pub spread: f64,
    /// ⛔ Lines 0 and 1, the two an echo mode hears, stay on the delay whatever the spread (Echo
    /// Into Space, its wide twin, Ping-Pong Room, Fourfold: what Warp at 0 gave their echoes).
    pub echo_on_delay: bool,
}

/// The ratios that repeat: each a simple fraction of the Delay.
const UNEVEN: [f64; LINES] = [
    1.0,
    0.75,
    2.0 / 3.0,
    0.6,
    0.5,
    5.0 / 12.0,
    0.4,
    1.0 / 3.0,
    0.3,
    0.25,
    2.0 / 9.0,
    0.2,
    3.0 / 16.0,
    1.0 / 6.0,
    2.0 / 13.0,
    0.125,
];

/// ⛔ Sixteenths of the Delay — every line a whole number of one period, which rings at its
/// harmonics: the unusual resonances.
const SIXTEENTHS: [f64; LINES] = [
    1.0,
    15.0 / 16.0,
    14.0 / 16.0,
    13.0 / 16.0,
    12.0 / 16.0,
    11.0 / 16.0,
    10.0 / 16.0,
    9.0 / 16.0,
    8.0 / 16.0,
    7.0 / 16.0,
    6.0 / 16.0,
    5.0 / 16.0,
    4.0 / 16.0,
    3.0 / 16.0,
    2.0 / 16.0,
    1.0 / 16.0,
];

/// What every mode starts from.
const BASE: Voicing = Voicing {
    name: "",
    stages: 4,
    density: (0.6, 1.0),
    build: None,
    lengths: Lengths::Spread(2.0),
    feed: Lines::All,
    tap: Lines::All,
    topology: Topology::Parallel,
    cuts: Cuts::Output,
    decay: 1.0,
    grows: false,
    modulation: 1.0,
    size: 1.0,
    diffusion: 0.0,
    spread: FIXED_SPREAD,
    echo_on_delay: false,
};

/// A medium attack: the halves cross at 45 % of a full turn.
const MEDIUM: Option<f64> = Some(0.45);
/// A slow attack.
const SLOW: Option<f64> = Some(0.28);
/// The slowest attack.
const SLOWEST: Option<f64> = Some(0.16);

/// ⛔⛔ **The twenty-two, in the order of `registry::ECHO_REVERB_MODES`.** Each line's note is
/// the reference behaviour it answers (the register's `builderNotes`, by number).
pub(super) const MODES: [Voicing; 22] = [
    // 1 — fast attack, shorter decay, high echo density from the first moment.
    Voicing {
        name: "Quick Cloud",
        density: (0.85, 1.0),
        lengths: Lengths::Spread(2.5),
        decay: 0.5,
        diffusion: 0.7,
        ..BASE
    },
    // 2 — fairly fast attack, shorter decay; Density sweeps it low to high.
    Voicing {
        name: "Rising Cloud",
        density: (0.05, 1.0),
        build: Some(0.7),
        feed: Lines::Back,
        tap: Lines::Front,
        decay: 0.5,
        diffusion: 0.5,
        ..BASE
    },
    // 3 — medium attack, longer decay; Density sweeps medium to high.
    Voicing {
        name: "Wide Cloud",
        density: (0.4, 1.0),
        build: MEDIUM,
        feed: Lines::Back,
        tap: Lines::Front,
        diffusion: 0.5,
        ..BASE
    },
    // 4 — slow attack, longer decay, high density: a swelling wash.
    Voicing {
        name: "Slow Wash",
        density: (0.9, 1.0),
        build: SLOW,
        feed: Lines::Back,
        tap: Lines::Front,
        diffusion: 0.7,
        ..BASE
    },
    // 5 — medium attack, very long decay; Density sweeps medium to high.
    Voicing {
        name: "Long Haze",
        density: (0.4, 1.0),
        build: MEDIUM,
        feed: Lines::Back,
        tap: Lines::Front,
        decay: 2.0,
        diffusion: 0.5,
        ..BASE
    },
    // 6 — the slowest attack, very long decay, very high density: the biggest bloom.
    Voicing {
        name: "Endless Bloom",
        density: (0.95, 1.0),
        build: SLOWEST,
        feed: Lines::Back,
        tap: Lines::Front,
        decay: 2.0,
        modulation: 1.2,
        diffusion: 0.75,
        ..BASE
    },
    // 7 — fast attack, shorter decay, LOW echo density: discrete, pointillistic echoes.
    Voicing {
        name: "Scatter",
        stages: 1,
        density: (0.0, 0.35),
        lengths: Lengths::Spread(3.0),
        decay: 0.5,
        ..BASE
    },
    // 8 — fast attack, shorter decay, MEDIUM echo density.
    Voicing {
        name: "Echo Cluster",
        stages: 2,
        density: (0.25, 0.65),
        decay: 0.5,
        diffusion: 0.2,
        ..BASE
    },
    // 9 — a long reverb carrying very long repeating echoes; medium attack, long decay.
    Voicing {
        name: "Long Repeats",
        density: (0.5, 1.0),
        lengths: Lengths::Repeats {
            echoes: 4,
            period: 0.6,
            reach: 2.5,
        },
        diffusion: 0.4,
        ..BASE
    },
    // 10 — like 9, with even longer repeating echoes and a slow attack.
    Voicing {
        name: "Longer Repeats",
        density: (0.5, 1.0),
        build: SLOW,
        feed: Lines::Back,
        tap: Lines::Front,
        lengths: Lengths::Repeats {
            echoes: 4,
            period: 1.0,
            reach: 3.0,
        },
        diffusion: 0.4,
        ..BASE
    },
    // 11 — low-to-medium density, irregular repeating patterns, fast attack.
    Voicing {
        name: "Uneven Pattern",
        stages: 2,
        density: (0.15, 0.55),
        lengths: Lengths::Table(&UNEVEN),
        ..BASE
    },
    // 12 — a smaller, sparser 11.
    Voicing {
        name: "Small Pattern",
        stages: 1,
        density: (0.05, 0.4),
        lengths: Lengths::Table(&UNEVEN),
        decay: 0.5,
        size: 0.5,
        ..BASE
    },
    // 13 — starts sparse and builds into a long, lush reverb; Density lengthens the decay too.
    Voicing {
        name: "Grow",
        density: (0.2, 1.0),
        feed: Lines::Pair,
        grows: true,
        ..BASE
    },
    // 14 — a larger 13, growing into very large reverbs with unusual resonances.
    Voicing {
        name: "Grow Large",
        density: (0.2, 1.0),
        feed: Lines::Pair,
        lengths: Lengths::Table(&SIXTEENTHS),
        grows: true,
        decay: 1.5,
        ..BASE
    },
    // 15 — an echo-reverb: eight lines, one heard a side — a clean echo until Density rises.
    Voicing {
        name: "Echo Into Space",
        echo_on_delay: true,
        stages: 3,
        density: (0.0, 1.0),
        feed: Lines::Pair,
        tap: Lines::Pair,
        ..BASE
    },
    // 16 — the larger 15, heard from several taps.
    Voicing {
        name: "Echo Into Space Wide",
        echo_on_delay: true,
        density: (0.0, 1.0),
        feed: Lines::Pair,
        tap: Lines::Front,
        ..BASE
    },
    // 17 — fast build, cross-channel feedback, the cuts in the loop: a ping-pong at low Density.
    Voicing {
        name: "Ping-Pong Room",
        echo_on_delay: true,
        density: (0.0, 1.0),
        topology: Topology::PingPong,
        cuts: Cuts::Loop,
        ..BASE
    },
    // 18 — a delay at four times the Delay at Warp and Density 0; long, the cuts in the loop.
    Voicing {
        name: "Fourfold",
        // ⛔ A ring of four on the delay: every line held there, as Warp at 0 had it.
        spread: 0.0,
        density: (0.0, 1.0),
        feed: Lines::RingEntries,
        tap: Lines::RingExits,
        topology: Topology::Ring,
        cuts: Cuts::Loop,
        decay: 2.0,
        ..BASE
    },
    // 19 — the largest and densest: very slow attack, very long decay, cuts interleaved.
    Voicing {
        name: "Deep Hall",
        density: (0.9, 1.0),
        build: Some(0.2),
        feed: Lines::Back,
        tap: Lines::Front,
        cuts: Cuts::Interleaved,
        decay: 2.0,
        diffusion: 0.75,
        ..BASE
    },
    // 20 — the smallest and sparsest: a stereo delay until Density rises, then grainy.
    Voicing {
        name: "Grain Room",
        density: (0.0, 1.0),
        lengths: Lengths::Spread(3.0),
        cuts: Cuts::Loop,
        decay: 0.4,
        size: 0.35,
        ..BASE
    },
    // 21 — fast attack, a smooth filtered decay, dense without ringing; takes modulation well.
    Voicing {
        name: "Clear Space",
        density: (0.7, 1.0),
        cuts: Cuts::Loop,
        modulation: 1.5,
        diffusion: 0.6,
        ..BASE
    },
    // 22 — fast attack, Density low to very high, the stronger cuts in the loop.
    Voicing {
        name: "Clean Hall",
        density: (0.0, 1.0),
        cuts: Cuts::LoopSteep,
        diffusion: 0.5,
        ..BASE
    },
];

/// ⛔ The mode at `index`, the first for one out of range.
pub(super) fn voicing(index: usize) -> &'static Voicing {
    MODES.get(index).unwrap_or(&MODES[0])
}

/// ⛔⛔ **Every mode's lines at one fixed spread** (the owner, 2026-12-07: Warp retired, a
/// room-size control under US 10,559,295 B1 claim 10, and *"as close as possible to the real
/// deal"*): 0.4, Warp's own default and the setting the modes were voiced at. ⚠ The four modes
/// whose names promise a timed echo keep their two heard lines on the delay
/// ([`Voicing::echo_on_delay`]), as Warp at 0 put them, while the rest of their network spreads.
pub(crate) const FIXED_SPREAD: f64 = 0.4;

/// The longest base length, which the spread ratios are of.
const LONGEST_BASE: f64 = BASE_LENGTHS[LINES - 1];

impl Voicing {
    /// ⛔⛔ **Every line's length as a share of the Delay, at `warp` (`0 ..= 1`).** ⚠ Line 0
    /// is the longest, and lines 0 and 1 (one a side) are the two an echo mode hears.
    pub(super) fn ratios(&self, warp: f64) -> [f64; LINES] {
        let mut ratios = self.spread_at(warp);
        if self.echo_on_delay {
            let on_delay = self.spread_at(0.0);
            ratios[0] = on_delay[0];
            ratios[1] = on_delay[1];
        }
        ratios
    }

    /// Every line's length at `warp`, with nothing held on the delay.
    fn spread_at(&self, warp: f64) -> [f64; LINES] {
        let warp = warp.clamp(0.0, 1.0);
        let spread = |index: usize, reach: f64| -> f64 {
            // ⚠ Descending, so line 0 is the longest.
            (BASE_LENGTHS[LINES - 1 - index] / LONGEST_BASE).powf(reach * warp)
        };
        let ratios: [f64; LINES] = core::array::from_fn(|index| match self.lengths {
            Lengths::Spread(reach) => spread(index, reach),
            Lengths::Table(table) => table[index].powf(warp),
            Lengths::Repeats {
                echoes,
                period,
                reach,
            } => {
                if index < echoes {
                    period
                } else {
                    spread(index, reach)
                }
            }
        });
        ratios.map(|ratio| ratio * self.size)
    }

    /// ⛔⛔ **The wiring, at a Density of `density` (`0 ..= 1`).**
    ///
    /// ⚠ Every fed line is fed at unity — so a line never carries more than the input, and
    /// the limiter in the loop has the same headroom in every mode — and every heard one is
    /// heard at `1 / √(fed a side × heard a side)`, each with its line's sign: the network's own
    /// levels when all sixteen are fed and heard ([`Wiring::every_line`]), a first echo at
    /// unity when one line a side is, and the same reverberant level in every mode.
    pub(super) fn wiring(&self, density: f64) -> Wiring {
        let fed = mask(self.feed);
        let heard = mask(self.tap);
        let per_side = |mask: &[bool; LINES]| -> f64 {
            let count = mask.iter().filter(|on| **on).count();
            #[allow(clippy::cast_precision_loss)]
            let count = (count as f64 / 2.0).max(1.0);
            count
        };
        let feed_gain = 1.0;
        let tap_gain = 1.0 / (per_side(&fed) * per_side(&heard)).sqrt();
        let mut feed = [[0.0; 2]; LINES];
        let mut tap = [[0.0; 2]; LINES];
        for index in 0..LINES {
            let (side, sign) = self.side_and_sign(index);
            if fed[index] {
                feed[index][side] = sign * feed_gain;
            }
            if heard[index] {
                tap[index][side] = sign * tap_gain;
            }
        }
        let quarter = core::f64::consts::FRAC_PI_4;
        let density = density.clamp(0.0, 1.0);
        let share = (self.density.1 - self.density.0).mul_add(density, self.density.0);
        let turn = Wiring::turn(quarter * share);
        let top_turn = self
            .build
            .map_or(turn, |build| Wiring::turn(quarter * build));
        Wiring {
            feed,
            tap,
            order: self.order(),
            stages: self.stages,
            turn,
            top_turn,
        }
    }

    /// Which side line `index` is on, and the sign it is fed and heard with.
    const fn side_and_sign(&self, index: usize) -> (usize, f64) {
        match self.topology {
            Topology::Parallel => (index % 2, polarity(index)),
            // ⚠ No sign: an echo crossing sides keeps its polarity.
            Topology::PingPong => (index % 2, 1.0),
            // ⚠ A ring of four is one side's: rings 0 and 2 the left, 1 and 3 the right.
            Topology::Ring => ((index / 4) % 2, 1.0),
        }
    }

    /// Where each line's state goes before the mix.
    fn order(&self) -> [usize; LINES] {
        match self.topology {
            Topology::Parallel => Wiring::IN_PLACE,
            Topology::PingPong => core::array::from_fn(|index| index ^ 1),
            Topology::Ring => core::array::from_fn(|index| (index & !3) | ((index + 1) & 3)),
        }
    }
}

/// Which lines `lines` names.
fn mask(lines: Lines) -> [bool; LINES] {
    core::array::from_fn(|index| match lines {
        Lines::All => true,
        Lines::Front => index < LINES / 2,
        Lines::Back => index >= LINES / 2,
        Lines::Pair => index < 2,
        Lines::RingEntries => index % 4 == 0,
        Lines::RingExits => index % 4 == 3,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    #[test]
    fn there_are_as_many_modes_as_the_reference_has_and_each_is_named_where_the_panel_names_it() {
        // ⛔ TASK-640's answer: the reference's count — its current version's twenty-two.
        let spec = registry::find("echo_reverb").expect("on the roster");
        let choices = spec.params[super::super::MODE].choices;
        assert_eq!(MODES.len(), 22);
        assert_eq!(choices.len(), MODES.len());
        for (mode, name) in MODES.iter().zip(choices) {
            assert_eq!(mode.name, *name);
        }
    }

    #[test]
    fn every_wiring_feeds_and_hears_both_sides_and_its_order_is_a_permutation() {
        for mode in &MODES {
            for density in [0.0, 0.5, 1.0] {
                let wiring = mode.wiring(density);
                let mut seen = [false; LINES];
                for to in wiring.order {
                    assert!(!seen[to], "{} moves two lines onto {to}", mode.name);
                    seen[to] = true;
                }
                for side in 0..2 {
                    assert!(
                        wiring.feed.iter().any(|feed| feed[side] != 0.0),
                        "{} feeds nothing on side {side}",
                        mode.name
                    );
                    assert!(
                        wiring.tap.iter().any(|tap| tap[side] != 0.0),
                        "{} hears nothing on side {side}",
                        mode.name
                    );
                }
            }
        }
    }

    #[test]
    fn no_line_is_fed_more_than_the_input_and_all_sixteen_are_the_networks_own_levels() {
        // ⚠ A line fed above unity would reach the limiter in the loop sooner in one mode
        // than another — a clean echo soft-clipped at −9 dBFS (found: a mode feeding one line
        // a side at √8). Every line is fed at unity; the taps carry the level.
        for mode in &MODES {
            let wiring = mode.wiring(1.0);
            for feed in wiring.feed.iter().flatten() {
                assert!(feed.abs() <= 1.0, "{} feeds a line at {feed}", mode.name);
            }
        }
        let all = voicing(0).wiring(1.0);
        let own = Wiring::every_line();
        assert_eq!((all.feed, all.tap), (own.feed, own.tap));
    }

    #[test]
    fn warp_at_zero_puts_every_line_on_the_delay() {
        // ⛔ The reference's Warp: at 0 % every line equals the Delay (its size), so the
        // network is one echo.
        for mode in &MODES {
            let ratios = mode.ratios(0.0);
            for (index, ratio) in ratios.iter().enumerate() {
                let expected = match mode.lengths {
                    Lengths::Repeats { echoes, period, .. } if index < echoes => period * mode.size,
                    _ => mode.size,
                };
                assert!(
                    (ratio - expected).abs() < 1e-12,
                    "{} line {index} is {ratio} of the Delay at Warp 0",
                    mode.name
                );
            }
        }
    }

    #[test]
    fn warp_spreads_the_lines_shorter_and_line_zero_stays_the_longest() {
        // ⚠ Line 0 is the longest wherever the lines spread from the Delay — the line an echo
        // mode hears is the Delay itself. A mode with long echo lines kept apart sets those
        // lines at its own period, and its spreading lines may pass them.
        for mode in &MODES {
            let ratios = mode.ratios(1.0);
            let longest = ratios.iter().copied().fold(0.0_f64, f64::max);
            if !matches!(mode.lengths, Lengths::Repeats { .. }) {
                assert!(
                    (ratios[0] - longest).abs() < 1e-12,
                    "{}: line 0 is not the longest",
                    mode.name
                );
            }
            assert!(
                longest <= 1.0 + 1e-12,
                "{} reaches past the Delay",
                mode.name
            );
            let shortest = ratios.iter().copied().fold(f64::INFINITY, f64::min);
            assert!(
                shortest < longest * 0.5,
                "{}: Warp at 100 % left the lines within {shortest} of {longest}",
                mode.name
            );
        }
    }
}
