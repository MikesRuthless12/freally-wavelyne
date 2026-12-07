/**
 * ⛔⛔ **CAN A VST 3 OR A CLAP REACH A BROWSER TAB?** — TASK-098B.
 *
 * ▶ **THE PLUGIN NEVER RUNS IN THE TAB, AND THAT IS NOT THE QUESTION.** A
 * `.vst3` is compiled machine code needing `LoadLibrary`/`dlopen`, which a
 * browser does not have by design and never will. The question is whether the
 * **native bridge** works: the plugin runs natively in a helper process on the
 * producer's own machine, and the page sends it audio and gets audio back.
 *
 * ⚠ **Most of that already exists**, which is why this is a spike and not a
 * phase. `wavelyne-hostproc` IS that helper process; `proto.rs` IS that wire
 * format, audio *and* events, both directions; and `Sandbox` now splits into a
 * control half and an audio half, so something other than the desktop
 * application can drive the audio end. ▶ **What is unproven is the TRANSPORT
 * from a browser tab, and the round-trip latency** — not the hosting.
 *
 * # What this measures, and why it is the deciding number
 *
 * ⛔ **A browser tab cannot use a pipe.** `wavelyne-host` talks to `wavelyne-hostproc`
 * over stdio; a page has no such thing. The only transports a tab has to
 * localhost are WebSocket, WebTransport and `fetch` — and all three sit on a TCP
 * (or QUIC) loopback socket.
 *
 * ▶ **So the deciding cost is a loopback socket round trip at audio rate**, and
 * that is what this measures: one 128-frame stereo `f32` block out, the same
 * back, 2000 times, reporting percentiles against the 2.667 ms budget.
 *
 * ⚠ **Raw TCP rather than WebSocket, deliberately.** WebSocket adds 2–6 bytes of
 * framing and a client-side mask over the same socket; the cost that decides
 * this is the syscall and the scheduler, not the framing. ⛔ Measuring TCP is
 * therefore a **floor**: a real WebSocket will be this or worse, never better.
 *
 * ⛔ **And this is only ONE HOP of the two.** The full path is
 * page → bridge → plugin → bridge → page, and the plugin hop is
 * `wavelyne-host`'s existing pipe, which the sandbox already runs one block behind
 * by design. ▶ **The total is this number plus one block**, and the report says
 * so rather than quietly reporting half the journey.
 *
 * Run: `node web/spike/bridge.mjs`
 */

import { createServer, connect } from 'node:net';

/** 128 frames, stereo, `f32` — the block a worklet would send. */
const BYTES = 128 * 2 * 4;

/** ⛔ 128 frames at 48 kHz. The deadline, not a target. */
const BUDGET_MS = (128 / 48000) * 1000;

const ROUNDS = 2000;
const WARMUP = 200;

/** ⚠ The bridge, standing in for `wavelyne-hostproc`: it echoes a block back. */
const server = createServer((socket) => {
  // ⛔ **Nagle off.** A 1 kB write held back for an ACK is 40 ms, and every
  // real-time protocol on loopback turns this off first.
  socket.setNoDelay(true);
  let held = Buffer.alloc(0);
  socket.on('data', (chunk) => {
    held = held.length === 0 ? chunk : Buffer.concat([held, chunk]);
    while (held.length >= BYTES) {
      socket.write(held.subarray(0, BYTES));
      held = held.subarray(BYTES);
    }
  });
});

await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const { port } = server.address();

const socket = connect({ port, host: '127.0.0.1' });
socket.setNoDelay(true);
await new Promise((resolve) => socket.once('connect', resolve));

const block = Buffer.alloc(BYTES);
for (let i = 0; i < BYTES; i += 4) block.writeFloatLE(Math.sin(i) * 0.5, i);

const times = [];
let pending = null;
let inbox = Buffer.alloc(0);

socket.on('data', (chunk) => {
  inbox = inbox.length === 0 ? chunk : Buffer.concat([inbox, chunk]);
  while (inbox.length >= BYTES && pending) {
    inbox = inbox.subarray(BYTES);
    const done = pending;
    pending = null;
    done();
  }
});

async function roundTrip() {
  const started = process.hrtime.bigint();
  await new Promise((resolve) => {
    pending = resolve;
    socket.write(block);
  });
  return Number(process.hrtime.bigint() - started) / 1e6;
}

for (let i = 0; i < WARMUP; i += 1) await roundTrip();
for (let i = 0; i < ROUNDS; i += 1) times.push(await roundTrip());

socket.end();
server.close();

times.sort((a, b) => a - b);
const at = (p) => times[Math.min(times.length - 1, Math.floor((p / 100) * times.length))];
const mean = times.reduce((a, b) => a + b, 0) / times.length;

console.log(`block           ${BYTES} bytes (128 frames, stereo f32)`);
console.log(`budget          ${BUDGET_MS.toFixed(3)} ms per block`);
console.log(`round trips     ${ROUNDS}`);
console.log('');
console.log(`mean            ${mean.toFixed(4)} ms`);
console.log(`p50             ${at(50).toFixed(4)} ms`);
console.log(`p95             ${at(95).toFixed(4)} ms`);
console.log(`p99             ${at(99).toFixed(4)} ms`);
console.log(`worst           ${times[times.length - 1].toFixed(4)} ms`);
console.log('');

// ⛔ **The p99, not the mean.** One late block in a hundred is a click a
// producer hears; a good average over it is not an answer.
const late = times.filter((ms) => ms > BUDGET_MS).length;
console.log(`over budget     ${late} of ${ROUNDS} (${((late / ROUNDS) * 100).toFixed(2)}%)`);
console.log('');
console.log('⚠ ONE HOP. The full path is page → bridge → plugin → bridge → page,');
console.log("  and the plugin hop is wavelyne-host's pipe, which runs one block");
console.log(`  behind by design — so the total is this + ${BUDGET_MS.toFixed(2)} ms.`);
console.log('⚠ TCP, not WebSocket: framing adds bytes, not syscalls. A floor.');
console.log('');

if (at(99) < BUDGET_MS) {
  console.log('✅ The transport fits inside a block at the 99th percentile.');
} else {
  console.log('⛔ The transport does NOT fit inside a block. A bridge would need');
  console.log('  a larger buffer, which is latency the producer feels.');
}
