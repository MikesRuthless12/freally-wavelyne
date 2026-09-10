//! ⛔ **The NATIVE half of the maths probe** — TASK-098D.
//!
//! Prints one sweep as JSON so `web/spike/probe.mjs` can compare it against the
//! same sweep run in WebAssembly. `std` when given nothing, `libm` when given
//! `libm`.

fn main() {
    let use_libm = std::env::args().nth(1).is_some_and(|a| a == "libm");
    let values = wavelyne_web_spike::probe_native(use_libm);
    let printed: Vec<String> = values.iter().map(|v| format!("{v:?}")).collect();
    println!("[{}]", printed.join(","));
}
