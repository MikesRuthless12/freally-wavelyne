# The web go/no-go spike — TASK-098A

⛔ **Not a product crate.** It answers two questions and ships nothing. It is
outside the workspace on purpose, so a spike cannot drift into the product's
dependency graph, its `cargo deny` surface or its release build.

## Building it

```
cargo build --release --target wasm32-unknown-unknown --manifest-path web/spike/Cargo.toml
```

⚠ The `.wasm` and `target/` are gitignored — the harness is committed, a 1.2 MB
artefact is not.

## What was measured, 2026-09-03

### 1. Does Wavelyne's DSP compile to WebAssembly?

✅ **Yes, first try, with no source changes.** `cargo build -p wavelyne-dsp
--target wasm32-unknown-unknown --release` succeeds, and that pulls in
`wavelyne-synth` (Secretarium's engines) and `wavelyne-factory` (the 248 instruments)
with it. ⚠ The DSP takes no dependency on an operating system — that was
designed in, and this is the first time it has been worth anything.

### 2. Does it sound the SAME?

⛔⛔ **NO — and this is the finding that matters.** `node parity.mjs` renders
`factory.grandpiano` through the same `render_into` natively and as WASM:

| blocks | bit-identical | worst gap |
|---|---|---|
| 1 | 90 / 256 | 2.4e-5 |
| 2 | 12 / 256 | 1.4e-4 |
| 4+ | 0 / 256 | ~1e-3 |

▶ **The divergence is present in the FIRST block**, at 2.4e-5 — six orders of
magnitude larger than an ULP. So it is not chaotic amplification of a rounding
difference; it is a **different answer from a maths function**. It then grows to
about 1e-3 (≈ −60 dBFS against a peak of 0.9) and plateaus, which is what a
stable filter does with a perturbed input.

⛔ **The cause is `libm`.** The DSP makes 551 transcendental calls: 141 `sin`,
117 `powf`, 85 `exp`, 53 `cos`, 39 `log10`, 14 `ln`, 7 `tanh`, 5 `tan`, 2 `atan`,
1 `cbrt`. On `wasm32-unknown-unknown` Rust supplies its own port; on Windows it
calls the MSVC CRT. They differ by a few ULPs each and there are hundreds per
block. (`sqrt` is exempt — it is a hardware instruction and IEEE-exact
everywhere, which is why it is in the list and not in the problem.)

▶ **The remedy is bounded and known**: depend on the `libm` crate explicitly and
call it on **both** sides, so the desktop and the web compute transcendentals the
same way. MIT/Apache-2.0, already the allowlist's shape. ⚠ It would change the
desktop's output too — every golden file moves once — so it is a decision, not a
patch.

### 2a. ✅ THE CAUSE AND THE REMEDY, MEASURED — TASK-098D

⚠ **§ 2 named `libm` as the cause and the fix from reasoning.** `node probe.mjs`
tests both directly: the same 16 inputs through eight functions, once via
`std`'s inherent `f32` methods and once via the `libm` crate, each run natively
and as WASM — compared on **raw bit patterns**, because “bit-identical” is the
claim being made.

    std   native vs wasm: 123/128 bit-identical, worst 1 ULP  ⛔ 5 differ
    libm  native vs wasm: 128/128 bit-identical               ✅ identical

▶ **Both halves of the theory hold.** `std` really does compute different
answers on the two targets — five of 128, one ULP each, which is exactly the
size that accumulates to 1e-3 over hundreds of calls per block — and `libm`
really is identical, because it is one Rust source compiled twice.

⛔ **This is a gate, not a note.** `probe.mjs` exits non-zero if the `libm`
sweep ever stops matching across targets — a `libm` version bump that broke
cross-target determinism would take TASK-098D's premise with it, and nobody
would find out from the audio.

⛔ **Until that is done, a project opened on the desktop and on the web is not
the same record.** −60 dBFS is below the noise floor of most material and a null
test would not cancel. That is the honest size of it: not "a different
instrument" to the ear, and not "the same" to a measurement.

### 3. How fast is it?

`node voices.mjs`, `factory.grandpiano`, 128-frame blocks, 48 kHz, budget
**2.667 ms**:

| voices | ms/block | of budget |
|---|---|---|
| 1 | 0.057 | 2.1% |
| 4 | 0.123 | 4.6% |
| 8 | 0.238 | 8.9% |
| 12 | 0.304 | 11.4% |
| 16+ | ~0.19–0.28 | ~7–11% |

⚠ **The cost stops rising past 12 voices** because the instrument caps its own
polyphony — more requested notes are stolen, not added. So the number that
matters is **one modelled grand piano at full polyphony costs ~11% of a block**,
and roughly **eight such instruments** fit in one thread.

⛔⛔ **THIS MEASUREMENT WAS WRONG THE FIRST TIME, AND THE WAY IT WAS WRONG IS
WORTH KEEPING.** The first draft timed 2000 blocks — 5.3 seconds of audio — and
a piano note is long gone by then. The peak came back `0.0000` at 24, 32 and 64
voices and the timings were of an instrument with nothing left to render. The
presence check said `peak <= 0`, which a decayed note passes. It now times 200
blocks and refuses any row that has fallen below −60 dBFS.

### 4. Does `simd128` help, and does it change the sound?

`RUSTFLAGS="-C target-feature=+simd128"`:

| voices | plain | simd128 | |
|---|---|---|---|
| 4 | 0.123 | 0.093 | −25% |
| 8 | 0.238 | 0.160 | −33% |
| 12 | 0.304 | 0.219 | −28% |

✅ **A quarter to a third faster, and the module is slightly smaller.**

⛔⛔ **AND IT DOES NOT CHANGE THE OUTPUT AT ALL.** The parity run against a
`simd128` build is **bit-for-bit identical to the plain one** — 90/256 exact,
worst gap 2.409e-5 at sample 73, the same sample. ▶ So SIMD is **not** a second
source of divergence: the `libm` difference above is the whole of it, which
makes the remedy a single change rather than two.

## ⛔ What is NOT measured, and it needs a browser

`index.html` + `worklet.js` + `serve.mjs` are written and ready. They compile the
module on the main thread and pass the `WebAssembly.Module` into the worklet
through `processorOptions` — you cannot `fetch` inside an `AudioWorklet`, which
is the first of the three plumbing facts § 3 of `build-web-runtime-prompts.md`
records.

```
node web/spike/serve.mjs        # then open http://127.0.0.1:8177 and click
```

⚠ **Node runs V8, the same engine Chrome does**, so the numbers above are
representative of the *compiled code*. What a browser adds is the worklet's own
constraints: one thread shared with the rest of the graph, and a hard render
quantum. ▶ **Expect the browser figure to be worse, not different in kind.**

## What is still open

- ⛔ **Safari.** Measured on V8 only.
- ⛔ **The AudioWorklet run**, above.

---

# The plugin bridge — TASK-098B

⛔⛔ **THE PLUGIN NEVER RUNS IN THE TAB, AND THAT WAS NEVER THE QUESTION.** A
`.vst3` is compiled machine code needing `LoadLibrary`/`dlopen`, which a browser
does not have by design. The question is whether the **native bridge** works: the
plugin runs natively in a helper process on the producer's own machine, and the
page sends it audio and gets audio back.

## ✅ Most of it already exists

| Piece | Where |
|---|---|
| The helper process | `crates/wavelyne-hostproc` |
| The wire format — audio **and** events, both directions | `crates/wavelyne-host/src/proto.rs` |
| An audio half that something other than the desktop app can drive | `Sandbox::take_voice` / `SandboxVoice` |

▶ **What was unproven is the TRANSPORT from a browser tab**, because a page has
no pipe. Its only routes to localhost are WebSocket, WebTransport and `fetch`,
and all three sit on a loopback socket.

## What was measured, 2026-09-03

`node bridge.mjs` — one 128-frame stereo `f32` block (1024 bytes) out and back
over a TCP loopback socket, 2000 times, against the 2.667 ms budget:

| | ms |
|---|---|
| mean | 0.0217 |
| p50 | 0.0198 |
| p95 | 0.0315 |
| **p99** | **0.0489** |
| worst | 0.2872 |

⛔ **Zero of 2000 round trips exceeded the budget.** The transport costs about
**2% of a block** at the 99th percentile, and the single worst sample in two
thousand was still under 11%.

⚠ **This is a floor and one hop.** TCP rather than WebSocket, because framing
adds bytes and not syscalls; and the full path is page → bridge → plugin →
bridge → page, where the plugin hop is `wavelyne-host`'s existing pipe. That pipe
runs **one block behind by design** — `SandboxState::total_latency` already
declares it and PDC already compensates for it — so the honest total is
**~2.67 ms + 0.05 ms**, and the bridge adds about 2% to what the desktop already
pays.

▶ **VERDICT: the transport is not the problem.** A hosted plugin can reach a
browser tab at audio rate on the machine that owns it.

⚠ **And it costs what it costs.** A producer opening a shared link on a phone has
no bridge and no plugins. The bridge is for the machine that owns them, and any
web app built on this has to say so out loud rather than appearing to lose
somebody's mix.

## What is still open

- ⛔ **A real WebSocket, from a real tab**, rather than the TCP floor.
- ⛔ **A real plugin at the far end** rather than an echo — this measured the
  transport, and `wavelyne-host`'s own gates measure the hosting.
