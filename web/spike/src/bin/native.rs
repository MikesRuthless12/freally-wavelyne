//! ⛔ **The NATIVE half of the parity check** — TASK-098A.
//!
//! Renders exactly what the WASM export renders and prints the block as JSON,
//! so `web/spike/parity.mjs` can compare the two sample for sample.
//!
//! ⚠ **Full precision.** `{:?}` on an `f64` prints the shortest string that
//! round-trips, so nothing is lost between here and the comparison — a
//! difference this finds is a difference in the DSP, never in the printing.

fn main() {
    let mut args = std::env::args().skip(1);
    let voices: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(8);
    let blocks: usize = args.next().and_then(|a| a.parse().ok()).unwrap_or(64);

    let mut out = [0.0_f64; wavelyne_web_spike::SAMPLES];
    if !wavelyne_web_spike::render_into(voices, blocks, &mut out) {
        eprintln!("{} is not in this build", wavelyne_web_spike::INSTRUMENT);
        std::process::exit(2);
    }

    let body: Vec<String> = out.iter().map(|sample| format!("{sample:?}")).collect();
    println!("[{}]", body.join(","));
}
