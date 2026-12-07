//! ⛔⛔ **The mixer and routing** (TASK-667), and the effects rack's seam ([`EffectChain`]).
//!
//! ## Per voice
//!
//! Every source (three oscillators, the sub, the noise) has its own level and pan and goes to
//! one [`Route`]: **filter 1**, **filter 2**, **both filters**, **main** (past the filters, under
//! the amp envelope) or **direct** (past the filters, under the amp envelope only if *Direct
//! Envelope* is on). The two filters run in **series** (filter 1 into filter 2, with what is
//! routed to filter 2 joining it there) or in **parallel** ([`FilterRouting`]); each filter's
//! output has its own level and pan and joins the main path. Every source and each filter also
//! sends to **bus 1** and **bus 2**.
//!
//! ## After the voices
//!
//! The voices' main sums, bus 1 and bus 2 each pass through their own [`EffectChain`]; bus 1
//! returns to the master or into bus 2, bus 2 returns to the master, and the master passes
//! through its own chain. ⚠ **The chains are the rack's seam** (TASK-671): Wavelyne's own
//! devices hosted inside, bit-identical to the same device on a track — never a second set.
//! They live in `wavelyne_dsp` (they ARE its devices), so the device installs them with
//! `Engine::set_chain`; until then each is [`EmptyChain`], a wire.

/// Where a source goes. ⚠ Order is `params::osc::ROUTES`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Into filter 1.
    Filter1,
    /// Into filter 2.
    Filter2,
    /// Into both.
    BothFilters,
    /// Past the filters, under the amp envelope.
    Main,
    /// Past the filters, the amp envelope optional.
    Direct,
}

impl Route {
    /// The route at a selector's index; past the end is filter 1.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Filter2,
            2 => Self::BothFilters,
            3 => Self::Main,
            4 => Self::Direct,
            _ => Self::Filter1,
        }
    }
}

/// How the filters are wired. ⚠ Order is `params::mixer::FILTER_ROUTINGS`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterRouting {
    /// Filter 1 into filter 2.
    Series,
    /// Side by side.
    Parallel,
}

impl FilterRouting {
    /// The routing at a selector's index.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        if index == 0 {
            Self::Series
        } else {
            Self::Parallel
        }
    }
}

/// Which chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// The master, after everything.
    Master,
    /// Effect bus 1.
    Bus1,
    /// Effect bus 2.
    Bus2,
}

impl Bus {
    /// Every bus.
    pub const ALL: [Self; 3] = [Self::Master, Self::Bus1, Self::Bus2];
}

/// ⛔⛔ **An effects chain on one bus** — the rack's seam (TASK-671).
///
/// ⛔ The audio thread: `process` allocates nothing, locks nothing, panics on nothing. Its
/// latency is reported so the device can declare it (and, for a bus, so the builder aligns the
/// bus against the dry path inside the synth — a bus returning late against the master's dry
/// signal is a comb filter).
pub trait EffectChain: Send {
    /// ⛔ Size every buffer. Off the audio thread.
    fn prepare(&mut self, rate: f64, max_block: usize);
    /// Empty every buffer.
    fn reset(&mut self);
    /// ⛔ **One block of the bus, in place.**
    fn process(&mut self, left: &mut [f64], right: &mut [f64], transport: &crate::event::Transport);
    /// ⛔ How late it makes the bus, in samples.
    fn latency(&self) -> u32 {
        0
    }
    /// Whether it is a wire — so the engine can skip a bus nothing is sent to.
    fn is_empty(&self) -> bool {
        false
    }
    /// For handing a chain its devices off the audio thread: the device downcasts. `self`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// ⛔ A chain with nothing in it: the bus passes untouched.
#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyChain;

impl EffectChain for EmptyChain {
    fn prepare(&mut self, _rate: f64, _max_block: usize) {}

    fn reset(&mut self) {}

    fn process(
        &mut self,
        _left: &mut [f64],
        _right: &mut [f64],
        _transport: &crate::event::Transport,
    ) {
    }

    fn is_empty(&self) -> bool {
        true
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// One delay line of the [`Alignment`].
#[derive(Clone, Debug, Default)]
struct Line {
    /// The ring, a power of two long.
    buffer: Vec<f64>,
    /// Where the next sample goes.
    cursor: usize,
    /// How far back it reads.
    delay: usize,
}

impl Line {
    /// ⛔ Sized for `delay`. Off the audio thread.
    fn size(&mut self, delay: usize) {
        if delay == 0 {
            *self = Self::default();
            return;
        }
        let length = (delay + 1).next_power_of_two();
        if self.buffer.len() != length {
            self.buffer = vec![0.0; length];
        } else {
            self.buffer.fill(0.0);
        }
        self.cursor = 0;
        self.delay = delay;
    }

    /// Empty it.
    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.cursor = 0;
    }

    /// One sample in, the delayed one out.
    #[inline]
    fn tick(&mut self, sample: f64) -> f64 {
        if self.delay == 0 {
            return sample;
        }
        let mask = self.buffer.len() - 1;
        self.buffer[self.cursor] = sample;
        let out = self.buffer[(self.cursor + self.buffer.len() - self.delay) & mask];
        self.cursor = (self.cursor + 1) & mask;
        out
    }

    /// A run of samples, in place.
    fn run(&mut self, samples: &mut [f64]) {
        if self.delay == 0 {
            return;
        }
        for sample in samples {
            *sample = self.tick(*sample);
        }
    }
}

/// ⛔⛔ **The buses lined up against the dry path** (TASK-671).
///
/// ▶ A bus whose chain is late by `n` samples returns `n` samples behind the master's dry
/// signal, and a voice sent to both is a comb filter. So when either bus chain has latency, the
/// whole synth takes bus 1's and bus 2's together (`l1 + l2`, whatever the route, so the declared
/// latency never moves with a selector), and every path is delayed to arrive at once:
///
/// | path | delayed by | arrives at |
/// |---|---|---|
/// | the voices' main sum | `l1 + l2` | `l1 + l2` |
/// | the voices' sends to bus 2 | `l1`, before its chain | `l1 + l2` |
/// | bus 1 into bus 2 | nothing (it is `l1` late already) | `l1 + l2` |
/// | bus 1 to the master | `l2`, after its chain | `l1 + l2` |
/// | bus 2 to the master | nothing | `l1 + l2` |
///
/// ⚠ With no latency on either bus every line is a wire and nothing is touched — the synth
/// sounds to the bit as it did before the rack.
#[derive(Clone, Debug, Default)]
pub(crate) struct Alignment {
    /// The bus latencies the lines were sized for.
    sized: (u32, u32),
    /// The main sum's lines.
    main: [Line; 2],
    /// The voices' sends into bus 2.
    bus2_in: [Line; 2],
    /// Bus 1's return to the master.
    bus1_out: [Line; 2],
}

impl Alignment {
    /// ⛔ Sized for bus 1's latency `bus1` and bus 2's `bus2`. Off the audio thread.
    pub(crate) fn size(&mut self, bus1: u32, bus2: u32) {
        self.sized = (bus1, bus2);
        let (l1, l2) = (bus1 as usize, bus2 as usize);
        for line in &mut self.main {
            line.size(l1 + l2);
        }
        for line in &mut self.bus2_in {
            line.size(l1);
        }
        for line in &mut self.bus1_out {
            line.size(l2);
        }
    }

    /// The latency the buses add: both together.
    pub(crate) const fn latency(&self) -> u32 {
        self.sized.0.saturating_add(self.sized.1)
    }

    /// Whether every line is a wire.
    pub(crate) const fn is_wire(&self) -> bool {
        self.sized.0 == 0 && self.sized.1 == 0
    }

    /// Empty every line.
    pub(crate) fn reset(&mut self) {
        for line in self
            .main
            .iter_mut()
            .chain(self.bus2_in.iter_mut())
            .chain(self.bus1_out.iter_mut())
        {
            line.reset();
        }
    }

    /// ⛔ The voices' main sum and their sends to bus 2, delayed in place — before the chains.
    pub(crate) fn before(&mut self, main: [&mut [f64]; 2], bus2: [&mut [f64]; 2]) {
        for (line, samples) in self.main.iter_mut().zip(main) {
            line.run(samples);
        }
        for (line, samples) in self.bus2_in.iter_mut().zip(bus2) {
            line.run(samples);
        }
    }

    /// ⛔ One sample of bus 1's return to the master, delayed. ⚠ Ticked every sample, with
    /// silence while bus 1 feeds bus 2, so a route switched mid-song carries nothing stale.
    #[inline]
    pub(crate) fn bus1_return(&mut self, left: f64, right: f64) -> (f64, f64) {
        (self.bus1_out[0].tick(left), self.bus1_out[1].tick(right))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alignment_delays_each_path_by_what_the_other_bus_takes() {
        let mut alignment = Alignment::default();
        assert!(alignment.is_wire());
        alignment.size(3, 5);
        assert_eq!(alignment.latency(), 8);
        let mut main = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut other = main;
        let mut bus2 = main;
        let mut bus2_other = main;
        alignment.before([&mut main, &mut other], [&mut bus2, &mut bus2_other]);
        assert_eq!(main.iter().position(|x| *x == 1.0), Some(8));
        assert_eq!(bus2.iter().position(|x| *x == 1.0), Some(3));
        let returned: Vec<f64> = (0..10)
            .map(|n| alignment.bus1_return(if n == 0 { 1.0 } else { 0.0 }, 0.0).0)
            .collect();
        assert_eq!(returned.iter().position(|x| *x == 1.0), Some(5));
    }

    #[test]
    fn the_routes_and_routings_follow_their_selectors() {
        assert_eq!(crate::params::osc::ROUTES.len(), 5);
        assert_eq!(Route::from_index(4), Route::Direct);
        assert_eq!(Route::from_index(99), Route::Filter1);
        assert_eq!(FilterRouting::from_index(0), FilterRouting::Series);
        assert_eq!(FilterRouting::from_index(1), FilterRouting::Parallel);
        let mut chain = EmptyChain;
        let mut left = [0.5; 4];
        let mut right = [0.25; 4];
        chain.process(&mut left, &mut right, &crate::event::Transport::default());
        assert_eq!((left, right), ([0.5; 4], [0.25; 4]));
        assert!(chain.is_empty());
    }
}
