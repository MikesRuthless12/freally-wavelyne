/**
 * ⛔ **The ears kept small over a long run** (`probe-m12-14.mjs`' trimmer, here to be tested).
 *
 * The ears (`probe-window.mjs`' `listen`) keep every bridge call a run hears, whole. A sweep's
 * answers carry the device's whole panel (100 KB a move for Wavelyne EQ), so every call older
 * than the newest `keep` is cut: a refusal keeps 4 KB of its words, an answer 256 characters,
 * what was sent 512.
 *
 * ⛔ **An old answered poll keeps its command and its place, nothing else** (676's Wavetable
 * probe, 2026-11-23: node's 8 GB heap ran out at 2 h 54 min and the run's verdicts were lost).
 * The faces' polls answer hundreds of times a second, and what old calls are asked for is which
 * commands a control's move called (never a poll), a refusal, and the score bridge's answers.
 * Each command's name is kept once, shared by every call and every ask of it: millions of copies
 * of the same few words were most of what was left.
 *
 * @param {{ calls: { command: string, ok: boolean, body?: string, sent?: string }[], asked: string[] }} ears
 * @param {{ calls: number, asked: number }} from the places already trimmed
 * @param {{ keep?: number, isPoll?: (command: string) => boolean }} [options]
 * @returns {{ calls: number, asked: number }} the places trimmed to
 */
export function trimEars(ears, from, { keep = 400, isPoll = () => false } = {}) {
  const end = ears.calls.length - keep;
  let at = from.calls;
  for (; at < end; at += 1) {
    const call = ears.calls[at];
    call.command = shared(call.command);
    if (call.ok && isPoll(call.command)) {
      call.body = '';
      call.sent = '';
      continue;
    }
    const room = call.ok ? 256 : 4096;
    if (typeof call.body === 'string' && call.body.length > room)
      call.body = call.body.slice(0, room);
    if (typeof call.sent === 'string' && call.sent.length > 512)
      call.sent = call.sent.slice(0, 512);
  }
  const askedEnd = ears.asked.length - keep;
  let asked = from.asked;
  for (; asked < askedEnd; asked += 1) ears.asked[asked] = shared(ears.asked[asked]);
  return { calls: Math.max(at, from.calls), asked: Math.max(asked, from.asked) };
}

/** One copy of each command's name. */
const names = new Map();
function shared(name) {
  const known = names.get(name);
  if (known !== undefined) return known;
  names.set(name, name);
  return name;
}
