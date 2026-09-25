//! ⛔ **Plugin-delay compensation, graph-wide** — TASK-072.
//!
//! ## What the problem actually is
//!
//! A device that reports latency is telling the host *"what I hand you at time
//! `t` is what you gave me at time `t − n`."* Put one on the vocal and nothing
//! else, and the vocal is late against the drums by `n` frames. Every host fixes
//! that the same way: **delay everything else by the same amount**, so the sum
//! at the bus is aligned again.
//!
//! ⛔ **It is arithmetic over the graph, not a per-track number.** A send into a
//! bus with its own latency, a group whose children have different chains, a
//! sidechain from a track that is itself delayed — each is a summing point where
//! the arriving latencies differ, and the compensation is per *edge*, not per
//! track. [`level`] is that arithmetic at one summing point and [`compensate`]
//! walks it over a whole graph; where the delays go is [`crate::graph`]'s
//! business, and `Mixer::to_graph` is what puts them there.
//!
//! ## ⛔ Latency that this host creates as well as latency a plugin reports
//!
//! A hosted plugin runs **one block behind** — see `wavelyne_host::sandbox` — so
//! `Sandbox::latency_samples` answers *the plugin's own number plus the block
//! size*. That is the number that reaches here. A host that compensated only the
//! plugin's own figure would compensate for less delay than it created, and the
//! null test below is exactly what catches it.
//!
//! ## ⛔ The null test is the only proof that counts
//!
//! The roadmap says so: *"Verified by a null test: the same signal through a
//! latency-reporting plugin and around it must cancel to silence. That test is
//! the only proof that counts."* It lives in
//! `crates/wavelyne-audio/tests/plugin_delay_cancels.rs` and it runs the **real
//! render plan**, not this module's arithmetic — because arithmetic that is
//! right and a graph that does not apply it is exactly the shape Phase Gate 5
//! kept finding.

/// ⛔ **The most compensation this host will allocate for**, in frames.
///
/// Ten seconds at 192 kHz. ⚠ A bound before an allocation on a number somebody
/// else chose: a plugin reporting four billion samples of latency is a plugin,
/// not a hypothesis, and believing it is a multi-gigabyte delay line built on
/// the thread that is trying to keep audio flowing. A device past this is
/// **reported and not compensated**, which is audibly wrong and is far better
/// than an out-of-memory abort.
pub const MAX_COMPENSATION_FRAMES: u32 = 1_920_000;

/// ⛔ **A delay line, allocated once, that allocates nothing per block.**
///
/// ⚠ A plain ring rather than anything cleverer. Compensation is a whole number
/// of samples by definition — it is undoing a whole number of samples — so
/// there is no interpolation to get wrong, and the fractional-delay machinery
/// every DSP library reaches for would only add error.
#[derive(Clone, Debug)]
pub struct DelayLine {
    buffer: Vec<f32>,
    write: usize,
    delay: usize,
}

impl DelayLine {
    /// A line that delays by `frames`.
    ///
    /// ⚠ `frames` past [`MAX_COMPENSATION_FRAMES`] is clamped rather than
    /// refused: a signal that is late is better than a signal that is missing,
    /// and the clamp is visible in [`Self::delay_frames`].
    #[must_use]
    pub fn new(frames: u32) -> Self {
        let delay = frames.min(MAX_COMPENSATION_FRAMES) as usize;
        Self {
            // ⚠ `delay + 1`, so a delay of zero is a one-sample ring that reads
            // back what was just written — an exact passthrough with no branch
            // in the loop.
            buffer: vec![0.0; delay + 1],
            write: 0,
            delay,
        }
    }

    /// How many frames it really delays by, after the clamp.
    #[must_use]
    pub fn delay_frames(&self) -> u32 {
        u32::try_from(self.delay).unwrap_or(MAX_COMPENSATION_FRAMES)
    }

    /// ⛔ **One block, in place, allocating nothing.**
    ///
    /// ⚠ Reads `input` and writes `output` for `frames` samples. They may be
    /// the same length or longer; only `frames` are touched.
    pub fn process(&mut self, input: &[f32], output: &mut [f32], frames: usize) {
        let length = self.buffer.len();
        let count = frames.min(input.len()).min(output.len());
        for index in 0..count {
            self.buffer[self.write] = input[index];
            // ⚠ `+ length` before the subtraction: `write` may be smaller than
            // `delay`, and a `usize` does not go negative — it wraps to four
            // billion and indexes out of bounds.
            let read = (self.write + length - self.delay) % length;
            output[index] = self.buffer[read];
            self.write = (self.write + 1) % length;
        }
    }

    /// Forget everything in the line.
    ///
    /// ⛔ Called when the transport relocates. Without it, a jump backwards
    /// plays the tail of wherever the playhead used to be through every
    /// compensated track.
    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
    }
}

/// One node, for the purposes of the arithmetic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatencyNode {
    /// How much delay this node itself introduces, in frames.
    pub own: u32,
    /// Which nodes feed it, as indices into the same slice.
    ///
    /// ⛔ **Every index must be smaller than this node's own**, i.e. the slice
    /// is in topological order. That is not a convenience: a graph with a cycle
    /// has no answer to "how late is this", and [`compensate`] says so rather
    /// than looping.
    pub inputs: Vec<usize>,
}

/// What the arithmetic produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compensation {
    /// `delays[node][k]` — how much to delay node `node`'s `k`th input by.
    pub delays: Vec<Vec<u32>>,
    /// How late each node's output is, once its inputs are aligned.
    pub latency: Vec<u32>,
    /// ⛔ The latency of the whole graph — what the transport must offset a
    /// punch-in by, and what the readout shows.
    pub total: u32,
}

impl Compensation {
    /// How much to delay one input of one node.
    #[must_use]
    pub fn delay_for(&self, node: usize, input: usize) -> u32 {
        self.delays
            .get(node)
            .and_then(|inputs| inputs.get(input))
            .copied()
            .unwrap_or(0)
    }
}

/// Why the arithmetic could not be done.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PdcError {
    /// A node reads something that comes after it, or does not exist.
    #[error("node {node} reads node {input}, which is not before it")]
    NotTopological {
        /// The node that reads.
        node: usize,
        /// What it reads.
        input: usize,
    },
}

/// ⛔⛔ **THE LEVELLING RULE, ONCE.**
///
/// Everything arriving at one summing point is held back to the latest of it,
/// so the sum adds signals that left the same moment. Given how late each input
/// is, this answers how late they arrive together — the latest of them, or zero
/// for none — and rewrites each entry **in place** into how much that input must
/// be delayed to meet it.
///
/// ⚠ **One rule, two callers.** [`compensate`] applies it node by node;
/// `Mixer::to_graph` — the path the product actually runs — applies it at every
/// strip's sum, where the indices are the mixer's rather than a
/// [`LatencyNode`] slice. Written out twice, the two could come to disagree
/// about the one number compensation exists to get right.
pub fn level(latencies: &mut [u32]) -> u32 {
    let arriving = latencies.iter().copied().max().unwrap_or(0);
    for late in latencies.iter_mut() {
        *late = arriving.saturating_sub(*late);
    }
    arriving
}

/// ⛔ **Work out what to delay, and by how much.**
///
/// At every node the arriving latencies are levelled to the largest of them —
/// see [`level`] — so a summing node sums signals that left the same moment. A
/// node's own latency is then added on the way out.
///
/// # Errors
/// [`PdcError::NotTopological`] for a slice that is not in dependency order,
/// which is a bug in whatever assembled it and never a project file's fault —
/// `GraphBuilder` sorts before this is ever reached.
pub fn compensate(nodes: &[LatencyNode]) -> Result<Compensation, PdcError> {
    let mut latency = vec![0_u32; nodes.len()];
    let mut delays: Vec<Vec<u32>> = Vec::with_capacity(nodes.len());

    for (index, node) in nodes.iter().enumerate() {
        for &input in &node.inputs {
            if input >= index {
                return Err(PdcError::NotTopological { node: index, input });
            }
        }
        let mut owed: Vec<u32> = node.inputs.iter().map(|&input| latency[input]).collect();
        let arriving = level(&mut owed);
        delays.push(owed);
        latency[index] = arriving.saturating_add(node.own);
    }

    let total = latency.iter().copied().max().unwrap_or(0);
    Ok(Compensation {
        delays,
        latency,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(own: u32, inputs: &[usize]) -> LatencyNode {
        LatencyNode {
            own,
            inputs: inputs.to_vec(),
        }
    }

    #[test]
    fn a_line_of_zero_is_an_exact_passthrough() {
        let mut line = DelayLine::new(0);
        let input = [1.0_f32, -0.5, 0.25, 0.0];
        let mut output = [9.0_f32; 4];
        line.process(&input, &mut output, 4);
        assert_eq!(output, input);
    }

    #[test]
    fn a_line_delays_by_exactly_what_it_was_asked_for() {
        let mut line = DelayLine::new(3);
        let input = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0];
        let mut output = [0.0_f32; 6];
        line.process(&input, &mut output, 6);
        assert_eq!(output, [0.0, 0.0, 0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn a_line_is_continuous_across_block_boundaries() {
        // ⛔ The bug this catches: a ring whose write index resets per block
        // plays the same three samples for ever.
        let mut line = DelayLine::new(2);
        let mut output = [0.0_f32; 3];
        line.process(&[1.0, 2.0, 3.0], &mut output, 3);
        assert_eq!(output, [0.0, 0.0, 1.0]);
        line.process(&[4.0, 5.0, 6.0], &mut output, 3);
        assert_eq!(output, [2.0, 3.0, 4.0]);
    }

    #[test]
    fn a_line_whose_write_index_has_not_passed_the_delay_does_not_wrap_backwards() {
        // ⚠ `write - delay` on a `usize` wraps to four billion. The `+ length`
        // is what stops that, and this is the block where it would happen.
        let mut line = DelayLine::new(8);
        let mut output = [0.0_f32; 4];
        line.process(&[1.0, 2.0, 3.0, 4.0], &mut output, 4);
        assert_eq!(output, [0.0; 4]);
    }

    #[test]
    fn an_absurd_latency_is_clamped_rather_than_allocated_for() {
        let line = DelayLine::new(u32::MAX);
        assert_eq!(line.delay_frames(), MAX_COMPENSATION_FRAMES);
    }

    #[test]
    fn resetting_clears_the_tail_so_a_relocate_does_not_play_the_old_place() {
        let mut line = DelayLine::new(2);
        let mut output = [0.0_f32; 4];
        line.process(&[1.0, 2.0, 3.0, 4.0], &mut output, 4);
        line.reset();
        line.process(&[0.0; 4], &mut output, 4);
        assert_eq!(output, [0.0; 4], "nothing from before the relocate");
    }

    #[test]
    fn levelling_holds_every_input_back_to_the_latest_one() {
        // ⛔ The rule `to_graph` runs at every strip's sum.
        let mut owed = [0_u32, 512, 64];
        assert_eq!(level(&mut owed), 512);
        assert_eq!(owed, [512, 0, 448]);
        // ⚠ Nothing arriving is not late — and is not a panic.
        assert_eq!(level(&mut []), 0);
    }

    #[test]
    fn a_graph_with_no_latency_needs_no_delay() {
        let graph = [node(0, &[]), node(0, &[]), node(0, &[0, 1])];
        let answer = compensate(&graph).expect("topological");
        assert_eq!(answer.total, 0);
        assert_eq!(answer.delays[2], vec![0, 0]);
    }

    #[test]
    fn a_bus_levels_its_inputs_to_the_latest_of_them() {
        // ⛔ **The whole feature.** Track 0 has a 512-frame plugin on it and
        // track 1 has nothing; the bus must delay track 1 by 512.
        let graph = [
            node(512, &[]), // vocal, through a linear-phase EQ
            node(0, &[]),   // drums, through nothing
            node(0, &[0, 1]),
        ];
        let answer = compensate(&graph).expect("topological");
        assert_eq!(answer.delays[2], vec![0, 512]);
        assert_eq!(answer.total, 512);
    }

    #[test]
    fn a_chain_adds_up_along_its_length() {
        let graph = [node(64, &[]), node(128, &[0]), node(32, &[1])];
        let answer = compensate(&graph).expect("topological");
        assert_eq!(answer.latency, vec![64, 192, 224]);
        assert_eq!(answer.total, 224);
    }

    #[test]
    fn a_group_inside_a_group_still_lands_together() {
        // ⚠ A send into a bus with its own latency, into a master. Every
        // summing point levels what arrives at it, and the arithmetic composes.
        let graph = [
            node(100, &[]),    // 0: track A
            node(0, &[]),      // 1: track B
            node(50, &[0, 1]), // 2: group, with a plugin of its own
            node(0, &[]),      // 3: track C, straight to the master
            node(0, &[2, 3]),  // 4: master
        ];
        let answer = compensate(&graph).expect("topological");
        assert_eq!(answer.delays[2], vec![0, 100], "the group levels A and B");
        assert_eq!(answer.latency[2], 150);
        assert_eq!(
            answer.delays[4],
            vec![0, 150],
            "and the master levels the group against the track beside it"
        );
        assert_eq!(answer.total, 150);
    }

    #[test]
    fn the_same_source_read_twice_is_levelled_twice_and_identically() {
        // ⚠ A track feeding both the master and a sidechain. Both edges are
        // compensated against their own summing point, not against each other.
        let graph = [
            node(256, &[]),
            node(0, &[]),
            node(0, &[0, 1]),
            node(0, &[0, 1]),
        ];
        let answer = compensate(&graph).expect("topological");
        assert_eq!(answer.delays[2], answer.delays[3]);
        assert_eq!(answer.delay_for(3, 1), 256);
    }

    #[test]
    fn a_slice_that_is_not_in_dependency_order_is_refused_by_name() {
        let graph = [node(0, &[1]), node(0, &[])];
        assert_eq!(
            compensate(&graph),
            Err(PdcError::NotTopological { node: 0, input: 1 })
        );
    }

    #[test]
    fn an_input_that_does_not_exist_is_refused_rather_than_indexed() {
        let graph = [node(0, &[]), node(0, &[9])];
        assert!(compensate(&graph).is_err());
    }

    #[test]
    fn an_absurd_reported_latency_does_not_overflow_the_arithmetic() {
        let graph = [node(u32::MAX, &[]), node(u32::MAX, &[0])];
        let answer = compensate(&graph).expect("topological");
        assert_eq!(answer.total, u32::MAX, "saturating, not wrapping");
    }

    #[test]
    fn delay_for_is_zero_for_a_node_or_an_input_that_does_not_exist() {
        let answer = compensate(&[node(0, &[])]).expect("topological");
        assert_eq!(answer.delay_for(99, 0), 0);
        assert_eq!(answer.delay_for(0, 99), 0);
    }
}
