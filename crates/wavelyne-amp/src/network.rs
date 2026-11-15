//! ⛔⛔ **Passive networks solved from their parts** (TASK-648): the tone stacks, the gain pots
//! with their bright caps, the coupling caps and the grid stoppers of
//! [`crate::head`] are written down as what they are — resistors, capacitors and the stage
//! that drives them — and solved, never fitted to anything.
//!
//! ▶ **How.** Modified nodal analysis with every capacitor replaced by its trapezoidal
//! companion (a conductance `2C/T` beside a history current), the stage that drives the
//! network as a Norton source through its own output resistance (so the network loads it),
//! and the node read as the output. Solving the conductance matrix once per change of a pot
//! gives a small state-space system, one state per capacitor:
//!
//! - `h[n+1] = A·h[n] + B·u[n]` and `y[n] = C·h[n] + D·u[n]`,
//!
//! so a sample costs a handful of multiplies and the matrix is solved only when a control
//! moves ([`Network::design`], fixed-size arrays: never an allocation).
//!
//! ⛔ **The curve is the filter that runs.** [`Network::response_db`] evaluates that same
//! discrete system on the unit circle, and the tests hold it against the analogue circuit
//! solved independently at the bilinear transform's warped frequency.
//!
//! ⚠ The amp's old head (Wavelyne Amp Head's *Classic*) said of its own stack that it was
//! "three interacting sections, NOT the nodal solution". This is the nodal solution.

// ⚠ Matrix code reads as rows and columns; iterator chains over two indices at once would hide
// which element is which.
#![allow(clippy::needless_range_loop)]

use std::f64::consts::PI;

use crate::dsp::flush;

/// The most nodes a network has, ground not counted.
pub(crate) const MAX_NODES: usize = 8;
/// The most capacitors (states) a network has.
pub(crate) const MAX_CAPS: usize = 4;
/// The most parts a netlist holds.
pub(crate) const MAX_PARTS: usize = 16;
/// ⚠ A pot turned to its end is a few ohms, never zero: a zero resistor is an infinite
/// conductance.
pub(crate) const MIN_OHMS: f64 = 1.0;

/// One part, between two nodes (`0` is ground).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    /// A resistor, in ohms.
    Resistor(usize, usize, f64),
    /// A capacitor, in farads.
    Capacitor(usize, usize, f64),
}

/// ⛔ **A circuit, as its parts.** The stage driving it is a voltage source with
/// `source_ohms` of output resistance into `input`; `output` is read unloaded (put the
/// next stage's own load in as a resistor).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Netlist {
    parts: [Part; MAX_PARTS],
    count: usize,
    nodes: usize,
    input: usize,
    source_ohms: f64,
    output: usize,
}

impl Netlist {
    /// An empty circuit of `nodes` nodes, driven at `input` through `source_ohms`, read at
    /// `output`.
    pub(crate) fn new(nodes: usize, input: usize, source_ohms: f64, output: usize) -> Self {
        Self {
            parts: [Part::Resistor(0, 0, 1.0); MAX_PARTS],
            count: 0,
            nodes: nodes.min(MAX_NODES),
            input,
            source_ohms: source_ohms.max(MIN_OHMS),
            output,
        }
    }

    /// A resistor between `a` and `b`.
    #[must_use]
    pub(crate) fn r(mut self, a: usize, b: usize, ohms: f64) -> Self {
        self.push(Part::Resistor(a, b, ohms.max(MIN_OHMS)));
        self
    }

    /// A capacitor between `a` and `b`.
    #[must_use]
    pub(crate) fn c(mut self, a: usize, b: usize, farads: f64) -> Self {
        self.push(Part::Capacitor(a, b, farads.max(0.0)));
        self
    }

    fn push(&mut self, part: Part) {
        if self.count < MAX_PARTS {
            self.parts[self.count] = part;
            self.count += 1;
        }
    }

    /// Its parts.
    pub(crate) fn parts(&self) -> &[Part] {
        &self.parts[..self.count]
    }

    /// ⛔ **The analogue circuit's own answer at `hz`**, as a complex gain — the nodal
    /// equations at `s = j·2πf` with each capacitor's admittance `sC`. ⚠ For checking the
    /// discrete system against: the audio never reads this.
    #[cfg(test)]
    pub(crate) fn analogue_at(&self, omega: f64) -> (f64, f64) {
        let n = self.nodes;
        let mut y = [[(0.0, 0.0); MAX_NODES]; MAX_NODES];
        let mut rhs = [(0.0, 0.0); MAX_NODES];
        let mut stamp = |a: usize, b: usize, g: (f64, f64)| {
            for (node, other) in [(a, b), (b, a)] {
                if node == 0 {
                    continue;
                }
                y[node - 1][node - 1] = add(y[node - 1][node - 1], g);
                if other != 0 {
                    y[node - 1][other - 1] = sub(y[node - 1][other - 1], g);
                }
            }
        };
        stamp(self.input, 0, (1.0 / self.source_ohms, 0.0));
        for part in self.parts() {
            match *part {
                Part::Resistor(a, b, ohms) => stamp(a, b, (1.0 / ohms, 0.0)),
                Part::Capacitor(a, b, farads) => stamp(a, b, (0.0, omega * farads)),
            }
        }
        rhs[self.input - 1] = (1.0 / self.source_ohms, 0.0);
        let v = solve_complex(&mut y, &mut rhs, n);
        v[self.output - 1]
    }
}

/// ⛔ **A passive network, discretised and running.** One state per capacitor.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Network {
    a: [[f64; MAX_CAPS]; MAX_CAPS],
    b: [f64; MAX_CAPS],
    c: [f64; MAX_CAPS],
    d: f64,
    caps: usize,
    /// The capacitors' history currents.
    h: [f64; MAX_CAPS],
}

impl Default for Network {
    /// A wire: nothing in, everything out.
    fn default() -> Self {
        Self {
            a: [[0.0; MAX_CAPS]; MAX_CAPS],
            b: [0.0; MAX_CAPS],
            c: [0.0; MAX_CAPS],
            d: 1.0,
            caps: 0,
            h: [0.0; MAX_CAPS],
        }
    }
}

impl Network {
    /// `net` at `rate`, from rest.
    pub(crate) fn new(net: &Netlist, rate: f64) -> Self {
        let mut network = Self::default();
        network.design(net, rate);
        network
    }

    /// ⛔ **Solve `net` at `rate` and run it from here on**, keeping the capacitors'
    /// charge — a pot turned mid-note is the same capacitors with new resistors round
    /// them, not a fresh circuit. Fixed-size arrays: never allocates.
    pub(crate) fn design(&mut self, net: &Netlist, rate: f64) {
        let n = net.nodes;
        let mut g = [[0.0; MAX_NODES]; MAX_NODES];
        let stamp = |g: &mut [[f64; MAX_NODES]; MAX_NODES], a: usize, b: usize, value: f64| {
            for (node, other) in [(a, b), (b, a)] {
                if node == 0 || node > n {
                    continue;
                }
                g[node - 1][node - 1] += value;
                if other != 0 && other <= n {
                    g[node - 1][other - 1] -= value;
                }
            }
        };
        let source = 1.0 / net.source_ohms;
        stamp(&mut g, net.input, 0, source);
        let mut caps: [(usize, usize, f64); MAX_CAPS] = [(0, 0, 0.0); MAX_CAPS];
        let mut count = 0;
        for part in net.parts() {
            match *part {
                Part::Resistor(a, b, ohms) => stamp(&mut g, a, b, 1.0 / ohms),
                Part::Capacitor(a, b, farads) => {
                    // ⚠ A capacitor of nothing is no capacitor: it holds no state (a state
                    // with no conductance would flip its sign every sample for ever).
                    if count < MAX_CAPS && farads > 0.0 {
                        let conductance = 2.0 * farads * rate;
                        stamp(&mut g, a, b, conductance);
                        caps[count] = (a, b, conductance);
                        count += 1;
                    }
                }
            }
        }
        let inverse = invert(g, n);
        // The node voltages one volt of input makes, and one ampere of each history.
        let column = |injection: &dyn Fn(usize) -> f64| -> [f64; MAX_NODES] {
            let mut v = [0.0; MAX_NODES];
            for (row, out) in v.iter_mut().enumerate().take(n) {
                *out = (0..n)
                    .map(|col| inverse[row][col] * injection(col + 1))
                    .sum();
            }
            v
        };
        let at = |v: &[f64; MAX_NODES], node: usize| if node == 0 { 0.0 } else { v[node - 1] };
        let from_input = column(&|node| if node == net.input { source } else { 0.0 });
        let mut from_history = [[0.0; MAX_NODES]; MAX_CAPS];
        for (j, &(a, b, _)) in caps.iter().enumerate().take(count) {
            from_history[j] = column(&|node| {
                if node == a {
                    1.0
                } else if node == b {
                    -1.0
                } else {
                    0.0
                }
            });
        }
        for (k, &(a, b, conductance)) in caps.iter().enumerate().take(count) {
            let across = |v: &[f64; MAX_NODES]| at(v, a) - at(v, b);
            for j in 0..count {
                let identity = if j == k { 1.0 } else { 0.0 };
                self.a[k][j] = 2.0 * conductance * across(&from_history[j]) - identity;
            }
            self.b[k] = 2.0 * conductance * across(&from_input);
            self.c[k] = at(&from_history[k], net.output);
        }
        self.d = at(&from_input, net.output);
        if count < self.caps {
            for h in &mut self.h[count..self.caps] {
                *h = 0.0;
            }
        }
        self.caps = count;
    }

    /// One sample through.
    #[inline]
    pub(crate) fn tick(&mut self, u: f64) -> f64 {
        let n = self.caps;
        let mut y = self.d * u;
        for j in 0..n {
            y += self.c[j] * self.h[j];
        }
        let mut next = [0.0; MAX_CAPS];
        for (k, slot) in next.iter_mut().enumerate().take(n) {
            let mut sum = self.b[k] * u;
            for j in 0..n {
                sum += self.a[k][j] * self.h[j];
            }
            *slot = sum;
        }
        self.h = next;
        y
    }

    /// A buffer through, in place.
    pub(crate) fn run(&mut self, buf: &mut [f64]) {
        for v in buf {
            *v = self.tick(*v);
        }
    }

    /// ⛔ **What it does to `hz` at `rate`**, as a complex gain: `D + C·(zI − A)⁻¹·B` at
    /// `z = e^{jω}` — its own matrices, so the curve is the network that runs.
    pub(crate) fn response(&self, rate: f64, hz: f64) -> (f64, f64) {
        let n = self.caps;
        if n == 0 {
            return (self.d, 0.0);
        }
        let w = 2.0 * PI * hz / rate;
        let z = (w.cos(), w.sin());
        let mut m = [[(0.0, 0.0); MAX_NODES]; MAX_NODES];
        let mut rhs = [(0.0, 0.0); MAX_NODES];
        for k in 0..n {
            for j in 0..n {
                m[k][j] = (-self.a[k][j], 0.0);
            }
            m[k][k] = add(m[k][k], z);
            rhs[k] = (self.b[k], 0.0);
        }
        let x = solve_complex(&mut m, &mut rhs, n);
        let mut y = (self.d, 0.0);
        for (j, value) in x.iter().enumerate().take(n) {
            y = add(y, scale(*value, self.c[j]));
        }
        y
    }

    /// [`Self::response`] in decibels.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn response_db(&self, rate: f64, hz: f64) -> f64 {
        let (re, im) = self.response(rate, hz);
        20.0 * re.hypot(im).max(1e-30).log10()
    }

    /// Discharged.
    pub(crate) fn reset(&mut self) {
        self.h = [0.0; MAX_CAPS];
    }

    /// Every state under the floor to exact zero.
    pub(crate) fn flush(&mut self) {
        for h in &mut self.h {
            flush(h);
        }
    }
}

/// `g`'s inverse over its first `n` rows and columns (Gauss–Jordan, partial pivoting). A
/// singular matrix answers zeros, which is a network that passes nothing.
fn invert(mut g: [[f64; MAX_NODES]; MAX_NODES], n: usize) -> [[f64; MAX_NODES]; MAX_NODES] {
    let mut inv = [[0.0; MAX_NODES]; MAX_NODES];
    for (i, row) in inv.iter_mut().enumerate().take(n) {
        row[i] = 1.0;
    }
    for col in 0..n {
        let mut pivot = col;
        for row in col + 1..n {
            if g[row][col].abs() > g[pivot][col].abs() {
                pivot = row;
            }
        }
        if g[pivot][col].abs() < 1e-300 {
            return [[0.0; MAX_NODES]; MAX_NODES];
        }
        g.swap(col, pivot);
        inv.swap(col, pivot);
        let scale = 1.0 / g[col][col];
        for k in 0..n {
            g[col][k] *= scale;
            inv[col][k] *= scale;
        }
        for row in 0..n {
            if row != col {
                let factor = g[row][col];
                if factor != 0.0 {
                    for k in 0..n {
                        g[row][k] -= factor * g[col][k];
                        inv[row][k] -= factor * inv[col][k];
                    }
                }
            }
        }
    }
    inv
}

fn add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

fn sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

fn mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn scale(a: (f64, f64), k: f64) -> (f64, f64) {
    (a.0 * k, a.1 * k)
}

fn div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let den = b.0 * b.0 + b.1 * b.1;
    if den < 1e-300 {
        return (0.0, 0.0);
    }
    ((a.0 * b.0 + a.1 * b.1) / den, (a.1 * b.0 - a.0 * b.1) / den)
}

/// `m·x = rhs` over the first `n` unknowns, complex (Gaussian elimination, partial pivoting).
fn solve_complex(
    m: &mut [[(f64, f64); MAX_NODES]; MAX_NODES],
    rhs: &mut [(f64, f64); MAX_NODES],
    n: usize,
) -> [(f64, f64); MAX_NODES] {
    let size = |c: (f64, f64)| c.0.hypot(c.1);
    for col in 0..n {
        let mut pivot = col;
        for row in col + 1..n {
            if size(m[row][col]) > size(m[pivot][col]) {
                pivot = row;
            }
        }
        m.swap(col, pivot);
        rhs.swap(col, pivot);
        let p = m[col][col];
        for row in col + 1..n {
            let factor = div(m[row][col], p);
            for k in col..n {
                m[row][k] = sub(m[row][k], mul(factor, m[col][k]));
            }
            rhs[row] = sub(rhs[row], mul(factor, rhs[col]));
        }
    }
    let mut x = [(0.0, 0.0); MAX_NODES];
    for row in (0..n).rev() {
        let mut sum = rhs[row];
        for k in row + 1..n {
            sum = sub(sum, mul(m[row][k], x[k]));
        }
        x[row] = div(sum, m[row][row]);
    }
    x
}

/// ⛔ **A pot's audio taper**: the fraction of its track below the wiper at `position`
/// (0..1). An "A" pot is about a tenth at half travel — `(10^(2p) − 1) / 99`.
#[must_use]
pub(crate) fn audio_taper(position: f64) -> f64 {
    let p = position.clamp(0.0, 1.0);
    (10f64.powf(2.0 * p) - 1.0) / 99.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 384_000.0;

    /// The analogue answer at the frequency the bilinear transform maps `hz` to.
    fn warped(net: &Netlist, rate: f64, hz: f64) -> (f64, f64) {
        let omega = 2.0 * rate * (PI * hz / rate).tan();
        net.analogue_at(omega)
    }

    fn db(c: (f64, f64)) -> f64 {
        20.0 * c.0.hypot(c.1).log10()
    }

    #[test]
    fn a_resistor_and_a_capacitor_are_the_textbook_low_pass() {
        // ⛔ 10 kΩ into 10 nF: −3 dB at 1/(2πRC) = 1591.5 Hz, and −20 dB a decade above.
        let net = Netlist::new(1, 1, 10_000.0, 1).c(1, 0, 10e-9);
        let network = Network::new(&net, RATE);
        let corner = 1.0 / (2.0 * PI * 10_000.0 * 10e-9);
        for (hz, want) in [(corner, -3.0103), (corner * 10.0, -20.04), (50.0, 0.0)] {
            let analogue = db(net.analogue_at(2.0 * PI * hz));
            assert!((analogue - want).abs() < 0.05, "{hz} Hz: {analogue}");
            let discrete = network.response_db(RATE, hz);
            assert!((discrete - db(warped(&net, RATE, hz))).abs() < 1e-9);
        }
    }

    /// A three-knob passive stack, as `crate::head` builds it.
    fn stack(t: f64, m: f64, l: f64) -> Netlist {
        let (rt, rb, rm, slope) = (250e3, 1e6, 25e3, 56e3);
        Netlist::new(6, 1, 38e3, 3)
            .c(1, 2, 250e-12)
            .r(2, 3, (1.0 - t) * rt)
            .r(3, 4, t * rt)
            .r(1, 5, slope)
            .c(5, 4, 22e-9)
            .c(5, 6, 22e-9)
            .r(4, 6, audio_taper(l) * rb)
            .r(6, 0, m * rm)
            .r(3, 0, 1e6)
    }

    #[test]
    fn the_discrete_network_is_the_analogue_circuit_at_the_warped_frequency() {
        // ⛔⛔ Two different computations of one circuit: the state-space system the audio
        // runs, on the unit circle, against the nodal equations solved with `sC` at the
        // frequency the trapezoidal rule maps there. They agree to a millionth of a decibel.
        for (t, m, l) in [(0.5, 0.5, 0.5), (0.1, 0.9, 0.3), (1.0, 0.0, 1.0)] {
            let net = stack(t, m, l);
            let network = Network::new(&net, RATE);
            for hz in [40.0, 120.0, 500.0, 1_500.0, 5_000.0, 15_000.0] {
                let a = network.response_db(RATE, hz);
                let b = db(warped(&net, RATE, hz));
                assert!(
                    (a - b).abs() < 1e-6,
                    "({t},{m},{l}) at {hz} Hz: {a} against {b}"
                );
            }
        }
    }

    #[test]
    fn the_stack_scoops_at_noon_and_its_controls_interact() {
        // ⛔ A passive stack with every knob at noon is not flat: its middle sits under its
        // ends (the scoop), and the bass knob moves the low middle too.
        let noon = Network::new(&stack(0.5, 0.5, 0.5), RATE);
        let (low, middle, high) = (
            noon.response_db(RATE, 80.0),
            noon.response_db(RATE, 500.0),
            noon.response_db(RATE, 5_000.0),
        );
        assert!(
            middle < low - 2.0 && middle < high - 2.0,
            "{low} {middle} {high}"
        );
        let more_bass = Network::new(&stack(0.5, 0.5, 0.9), RATE);
        assert!(more_bass.response_db(RATE, 80.0) > low + 3.0);
        assert!((more_bass.response_db(RATE, 500.0) - middle).abs() > 0.3);
        let more_treble = Network::new(&stack(0.9, 0.5, 0.5), RATE);
        assert!(more_treble.response_db(RATE, 5_000.0) > high + 1.5);
        let more_mid = Network::new(&stack(0.5, 1.0, 0.5), RATE);
        assert!(more_mid.response_db(RATE, 500.0) > middle + 2.0);
    }

    #[test]
    fn a_sine_through_it_comes_out_where_the_curve_says() {
        // ⛔ The state-space recursion, heard: a 700 Hz sine's level after it settles is
        // the response's, to a hundredth of a decibel.
        let mut network = Network::new(&stack(0.3, 0.7, 0.6), RATE);
        let hz = 700.0;
        let n = (RATE * 0.2) as usize;
        let mut buf: Vec<f64> = (0..n)
            .map(|i| (2.0 * PI * hz * i as f64 / RATE).sin())
            .collect();
        network.run(&mut buf);
        let tail = &buf[n / 2..];
        let (mut s, mut c) = (0.0, 0.0);
        for (i, y) in tail.iter().enumerate() {
            let phase = 2.0 * PI * hz * (i + n / 2) as f64 / RATE;
            s += y * phase.sin();
            c += y * phase.cos();
        }
        let level = 20.0
            * (2.0 * s / tail.len() as f64)
                .hypot(2.0 * c / tail.len() as f64)
                .log10();
        let said = network.response_db(RATE, hz);
        assert!((level - said).abs() < 0.01, "heard {level}, said {said}");
    }

    #[test]
    fn turning_a_pot_keeps_the_charge_and_never_allocates_a_state() {
        let mut network = Network::new(&stack(0.5, 0.5, 0.5), RATE);
        for i in 0..1000 {
            let _ = network.tick((i as f64 * 0.01).sin());
        }
        let before = network.h;
        network.design(&stack(0.8, 0.5, 0.5), RATE);
        assert_eq!(
            before, network.h,
            "a pot moved and the capacitors forgot their charge"
        );
        // And silence from rest is exact silence.
        let mut quiet = Network::new(&stack(0.5, 0.5, 0.5), RATE);
        assert!((0..100).all(|_| quiet.tick(0.0) == 0.0));
    }

    #[test]
    fn the_audio_taper_is_a_tenth_at_half_travel() {
        assert!((audio_taper(0.0)).abs() < 1e-12);
        assert!((audio_taper(1.0) - 1.0).abs() < 1e-12);
        assert!((audio_taper(0.5) - 9.0 / 99.0).abs() < 1e-12);
    }
}
