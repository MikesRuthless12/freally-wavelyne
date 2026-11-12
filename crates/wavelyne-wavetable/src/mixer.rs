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

#[cfg(test)]
mod tests {
    use super::*;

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
