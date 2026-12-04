/**
 * ⛔⛔ **A FOUR-PEER ROOM, AND WHAT IT COST** — TASK-102.
 *
 * ▶ `build-prompts-guide.md` § F-07 names this test: *"`room_relay.spec.ts` — a
 * simulated four-peer room forms with one paste each."* ⚠ It lives here rather
 * than in `e2e/` because jsdom and Chromium are equally unable to answer it:
 * Playwright drives the **built** front end with no Tauri backend, so the
 * sidecar the relay talks to is not there. What *is* answerable, and is the
 * whole of TASK-102's own claim, is the choreography — hello, roster, offer,
 * answer — and the number of pastes it takes.
 *
 * ## ⚠ What the fake transport is, and what it is NOT standing in for
 *
 * ⛔ **The routing rules are not reimplemented here.** The one-hop rule, the
 * bounds and the refusals live in `crates/wavelyne-link/src/relay.rs` and are
 * proven there — `the_relay_does_not_loop` and `the_fourth_peer_costs_one_paste`
 * among twenty-two others, plus `the_room_sidecar_answers.rs` driving the real
 * spawned process. ▶ The fake below is a **test double for the sidecar**, doing
 * the obvious thing so that this file can be about the part Rust cannot see:
 * whether the page asks for the right things in the right order.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import {
  MAX_TAKES_CHARS_PER_ROOM,
  MAX_TAKES_IN_FLIGHT,
  MAX_TAKE_BYTES,
  Room,
  STRIKES_ALLOWED,
  TAKE_PIECE_CHARS,
  parseRouted,
} from './relay';
import type { Read, RelayKind, Transport } from './relay';
import type { PeerId } from './peer';

const A: PeerId = '0000000000000a11';
const B: PeerId = '0000000000000b22';
const C: PeerId = '0000000000000c33';
const D: PeerId = '0000000000000d44';

/** ⚠ The same five-part line format `relay.rs` writes. */
function wire(from: PeerId, to: string, kind: RelayKind, body: string): string {
  return `OSCILLATER1\n${from}\n${to}\n${kind}\n${body}`;
}

/**
 * A whole simulated room: every peer, every channel, and a counter for the one
 * number § F-07 makes a promise about.
 */
class World {
  readonly rooms = new Map<PeerId, Room>();

  /** ⚠ Undirected links, as `a|b` with the lower id first. */
  readonly links = new Set<string>();

  /** ⛔ How many times a human copied a string into another window. */
  pastes = 0;

  /** Every message delivered, so a flood is visible rather than merely slow. */
  deliveries = 0;

  /** ⚠ Delivered synchronously through a queue, so a test can await quiescence. */
  private readonly pending: Array<() => Promise<void>> = [];

  add(id: PeerId, handle: string): Room {
    const room = new Room(id, this.transportFor(id), handle);
    this.rooms.set(id, room);
    return room;
  }

  /** ⛔ **A paste**: the one exchange a joiner actually performs. */
  async paste(host: PeerId, joiner: PeerId): Promise<void> {
    this.pastes += 1;
    this.link(host, joiner);
    // Both ends learn of the link at the same moment, exactly as they do when
    // the host takes the joiner's answer code.
    await this.rooms.get(host)?.admit(joiner);
    await this.rooms.get(joiner)?.admit(host);
    await this.settle();
  }

  /** Runs the queue until nothing more is in flight. */
  async settle(): Promise<void> {
    let guard = 0;
    while (this.pending.length > 0) {
      guard += 1;
      expect(guard, 'the relay did not go quiet').toBeLessThan(500);
      const next = this.pending.shift();
      if (next !== undefined) await next();
    }
  }

  private key(a: PeerId, b: PeerId): string {
    return a < b ? `${a}|${b}` : `${b}|${a}`;
  }

  private link(a: PeerId, b: PeerId): void {
    this.links.add(this.key(a, b));
  }

  holds(a: PeerId, b: PeerId): boolean {
    return this.links.has(this.key(a, b));
  }

  private transportFor(me: PeerId): Transport {
    return {
      // ⚠ The double for the sidecar. See this file's header.
      read: (self, via, members, raw): Promise<Read> => {
        const read = parseRouted(`mine\n\n${raw}`);
        if (!('routed' in read)) return Promise.resolve(read);
        const { envelope } = read.routed;
        if (envelope.from === self) return Promise.resolve({ refusal: 'from myself' });
        if (envelope.to === '*') {
          const onward = via === envelope.from ? members.filter((p) => p !== envelope.from) : [];
          return Promise.resolve({ routed: { ...read.routed, verdict: 'broadcast', onward } });
        }
        if (envelope.to === self) return Promise.resolve({ routed: read.routed });
        if (members.includes(envelope.to)) {
          return Promise.resolve({
            routed: { ...read.routed, verdict: 'forward', onward: [envelope.to] },
          });
        }
        return Promise.resolve({ routed: { ...read.routed, verdict: 'unknown', onward: [] } });
      },

      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),

      send: (to, raw) => {
        // ⚠ Queued, never delivered inline: a channel that delivered
        // synchronously would hide every ordering bug this test exists for.
        this.pending.push(async () => {
          this.deliveries += 1;
          await this.rooms.get(to)?.receive(me, raw);
        });
      },

      // ⚠ An offer and an answer are opaque strings to the relay, so the double
      // needs nothing more than a distinguishable one.
      offer: (to) => Promise.resolve(`sdp-offer:${me}->${to}`),
      answer: (to) => Promise.resolve(`sdp-answer:${me}->${to}`),
      settle: (to) => {
        this.link(me, to);
        return Promise.resolve(true);
      },
      drop: () => {},
    };
  }
}

describe('a room grows by relaying', () => {
  /**
   * ⛔⛔ **§ F-07'S ARITHMETIC, AS THE PAGE ACTUALLY PERFORMS IT.**
   *
   * *"A four-person room therefore costs one paste per joiner, not six
   * exchanges."*
   */
  it('reaches a full four-peer mesh at one paste per joiner', async () => {
    const world = new World();
    world.add(A, 'mike');
    world.add(B, 'ada');
    world.add(C, 'grace');
    world.add(D, 'alan');

    await world.paste(A, B);
    await world.paste(A, C);
    await world.paste(A, D);

    expect(world.pastes, 'one paste per joiner').toBe(3);

    // ⛔ Every pair, including the three nobody ever pasted for.
    for (const [left, right] of [
      [A, B],
      [A, C],
      [A, D],
      [B, C],
      [B, D],
      [C, D],
    ] as const) {
      expect(world.holds(left, right), `${left} and ${right} never connected`).toBe(true);
    }

    // ⚠ And each peer's own view agrees it holds the other three.
    for (const id of [A, B, C, D]) {
      expect(world.rooms.get(id)?.view().members.length, `${id}'s roster`).toBe(3);
    }
  });

  /** ⚠ Everybody learns everybody's handle, and nobody learns their own. */
  it('carries handles to every peer without a paste', async () => {
    const world = new World();
    world.add(A, 'mike');
    world.add(B, 'ada');
    world.add(C, 'grace');

    await world.paste(A, B);
    await world.paste(A, C);

    const seen = world.rooms.get(C)?.view().handles;
    expect(seen?.get(A)).toBe('mike');
    expect(seen?.get(B)).toBe('ada');
    expect(seen?.has(C)).toBe(false);
  });

  /**
   * ⛔⛔ **THE RELAY GOES QUIET.** ⚠ `settle` already fails a run that does not
   * terminate; this pins the traffic to a number so a change that merely
   * *floods* — terminating, but delivering every message to everybody — is a
   * red test rather than a slow room.
   */
  it('does not flood a four-peer room', async () => {
    const world = new World();
    for (const [id, handle] of [
      [A, 'mike'],
      [B, 'ada'],
      [C, 'grace'],
      [D, 'alan'],
    ] as const) {
      world.add(id, handle);
    }

    await world.paste(A, B);
    await world.paste(A, C);
    await world.paste(A, D);

    // ⚠ A loose ceiling on purpose: the exact count is an implementation
    // detail, but an order of magnitude is not.
    expect(world.deliveries).toBeLessThan(60);
  });

  /**
   * ⛔ **GLARE.** Two peers that learn of each other at the same instant must
   * not each open a connection to the other.
   */
  it('gives one peer the offer when both learn of each other at once', async () => {
    const world = new World();
    world.add(A, 'mike');
    world.add(B, 'ada');
    world.add(C, 'grace');

    await world.paste(A, B);
    await world.paste(A, C);

    // ⚠ B and C met over A's roster. Exactly one of them offered — the lower id
    // — so the pair is linked once and each holds the other exactly once.
    expect(world.holds(B, C)).toBe(true);
    expect(
      world.rooms
        .get(B)
        ?.view()
        .members.filter((id) => id === C).length,
    ).toBe(1);
    expect(
      world.rooms
        .get(C)
        ?.view()
        .members.filter((id) => id === B).length,
    ).toBe(1);
  });

  /** ⚠ A room of two is a room, and the roster it is sent is empty. */
  it('forms a two-peer room with nothing relayed', async () => {
    const world = new World();
    world.add(A, 'mike');
    world.add(B, 'ada');

    await world.paste(A, B);

    expect(world.pastes).toBe(1);
    expect(world.rooms.get(A)?.view().members).toEqual([B]);
    expect(world.rooms.get(B)?.view().members).toEqual([A]);
  });
});

describe('a peer is not trusted', () => {
  /** ⛔⛔ **THREE MALFORMED MESSAGES DISCONNECTS THEM** — TASK-106's rule. */
  it('drops a peer after three refusals and not before', async () => {
    const refusals: string[] = [];
    const dropped: PeerId[] = [];
    const transport: Transport = {
      read: () => Promise.resolve({ refusal: 'that is not a Wavelyne relay envelope' }),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: (to) => dropped.push(to),
    };
    const room = new Room(A, transport, 'mike', {
      onRefused: (_from, why) => refusals.push(why),
    });
    await room.admit(B);

    for (let strike = 1; strike < STRIKES_ALLOWED; strike += 1) {
      await room.receive(B, 'rubbish');
      expect(room.view().members, `dropped after ${strike}`).toContain(B);
    }
    await room.receive(B, 'rubbish');

    expect(room.view().members).not.toContain(B);
    expect(dropped).toEqual([B]);
    expect(refusals).toHaveLength(STRIKES_ALLOWED);
  });

  /**
   * ⛔⛔ **AN OPERATION REFUSED BY THE PROJECT IS A STRIKE TOO.**
   *
   * ⚠ **It was not, and nothing said so.** `SessionError::Sync` exists expressly
   * to be one — *"three malformed messages disconnects them"* — but
   * `onOperation` returned `void`, so the answer was dropped and only the
   * *envelope* layer could ever disconnect anybody. ▶ A peer could send
   * unlimited rubbish through the `op` verb for as long as each envelope around
   * it was well formed.
   */
  it('counts an operation the project refused against the peer that sent it', async () => {
    const dropped: PeerId[] = [];
    const transport: Transport = {
      // ⚠ The envelope is fine every time; only what is inside it is not.
      read: (_self, _via, _members, raw) =>
        Promise.resolve(
          parseRouted(`mine

${raw}`),
        ),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: (to) => dropped.push(to),
    };
    const room = new Room(A, transport, 'mike', {
      onOperation: () => Promise.resolve('that is not an operation'),
    });
    await room.admit(B);

    const op = wire(B, '*', 'op', '{}');
    for (let strike = 1; strike < STRIKES_ALLOWED; strike += 1) {
      await room.receive(B, op);
      expect(room.view().members, `dropped after ${strike}`).toContain(B);
    }
    await room.receive(B, op);

    expect(room.view().members).not.toContain(B);
    expect(dropped).toEqual([B]);
  });

  /** ⚠ And an operation that was TAKEN is not held against anybody. */
  it('does not strike a peer whose operation was applied', async () => {
    const dropped: PeerId[] = [];
    const transport: Transport = {
      read: (_self, _via, _members, raw) =>
        Promise.resolve(
          parseRouted(`mine

${raw}`),
        ),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: (to) => dropped.push(to),
    };
    const room = new Room(A, transport, 'mike', { onOperation: () => Promise.resolve(null) });
    await room.admit(B);

    for (let sent = 0; sent < STRIKES_ALLOWED + 2; sent += 1) {
      await room.receive(B, wire(B, '*', 'op', '{}'));
    }
    expect(room.view().members).toContain(B);
    expect(dropped).toEqual([]);
  });

  /** ⚠ A refusal is reported with its sentence, not swallowed. */
  it('says why a message was refused', async () => {
    const said: string[] = [];
    const transport: Transport = {
      read: () => Promise.resolve({ refusal: 'that envelope is empty' }),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', { onRefused: (_from, why) => said.push(why) });
    await room.receive(B, '');
    expect(said).toEqual(['that envelope is empty']);
  });
});

describe('a peer cannot speak as somebody else', () => {
  /**
   * ⛔⛔ **THE PAGE'S HALF OF THE IMPERSONATION FIX.**
   *
   * ▶ `relay.rs` decides that an envelope is forged; this is what the room does
   * about it. ⚠ **The strike is against `via`** — the peer that actually handed
   * it over — because striking the *claimed* sender is exactly the poisoning the
   * check exists to stop.
   */
  it('strikes the peer that handed a forged envelope over, not the one it names', async () => {
    const dropped: PeerId[] = [];
    const transport: Transport = {
      read: () =>
        Promise.resolve({
          routed: {
            verdict: 'forged',
            onward: [],
            envelope: { from: C, to: A, kind: 'bye', body: '' },
          },
        }),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: (to) => dropped.push(to),
    };
    const room = new Room(A, transport, 'mike');
    await room.admit(B);
    await room.admit(C);

    for (let strike = 0; strike < STRIKES_ALLOWED; strike += 1) {
      await room.receive(B, 'anything');
    }

    expect(dropped, 'the peer named on the envelope was punished').toEqual([B]);
    expect(room.view().members, 'the innocent peer was dropped').toContain(C);
  });

  /**
   * ⛔⛔ **AN OFFER CANNOT TAKE OVER A PEER THIS MACHINE ALREADY HOLDS** —
   * security review, 2026-09-24.
   *
   * ▶ C, a member with a direct link to A, relays an `offer` that says it comes
   * from B — somebody A already holds. ⚠ It used to be answered: the answer
   * went back down C's own channel, the new connection replaced B's in the
   * transport, and from then on C *was* B on A's machine — its edits credited to
   * B in the Split Sheet, inside tracks A had handed only to B, and in B's name
   * in chat. ▶ So the offer is refused, and it is **C** that is struck: C is the
   * one who handed it over, and B did nothing.
   */
  it('refuses a relayed offer that names a peer already held, and strikes the relayer', async () => {
    const answered: PeerId[] = [];
    const refusedFrom: PeerId[] = [];
    const transport: Transport = {
      read: () =>
        Promise.resolve({
          routed: {
            verdict: 'mine',
            onward: [],
            envelope: { from: B, to: A, kind: 'offer', body: 'sdp-offer:forged' },
          },
        }),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: (to) => {
        answered.push(to);
        return Promise.resolve(`sdp-answer:${A}->${to}`);
      },
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', {
      onRefused: (peer) => refusedFrom.push(peer),
    });
    await room.admit(B);
    await room.admit(C);

    await room.receive(C, 'anything');

    expect(answered, 'a peer already held was answered again').toEqual([]);
    expect(refusedFrom, 'the relayer was not the one struck').toEqual([C]);
    expect(room.view().members).toEqual([B, C]);
  });

  /**
   * ⛔ Gemini's review (2026-12-01), S-16's rest, the page's half: a roster says whom its
   * SENDER holds and only ever comes over the sender's own channel, and nothing is handed back
   * to the peer that handed it over. The sidecar answers `forged` for both (`relay.rs`); the
   * page refuses them too, rather than trusting it never sees one.
   */
  it('refuses a relayed roster and a hand-back, and strikes the peer that handed them over', async () => {
    const met: string[] = [];
    const sent: PeerId[] = [];
    const refusedFrom: PeerId[] = [];
    let routed: { verdict: 'mine' | 'forward'; onward: PeerId[]; to: PeerId; kind: RelayKind } = {
      verdict: 'mine',
      onward: [],
      to: A,
      kind: 'roster',
    };
    const transport: Transport = {
      read: () =>
        Promise.resolve({
          routed: {
            verdict: routed.verdict,
            onward: routed.onward,
            envelope: { from: B, to: routed.to, kind: routed.kind, body: D },
          },
        }),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: (to) => {
        sent.push(to);
      },
      offer: (to) => {
        met.push(to);
        return Promise.resolve(null);
      },
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', {
      onRefused: (peer) => refusedFrom.push(peer),
    });
    await room.admit(B);
    await room.admit(C);
    sent.length = 0;

    // B's roster, handed over by C.
    await room.receive(C, 'anything');
    expect(refusedFrom, 'a roster in B’s name from C was taken').toEqual([C]);
    expect(met, 'a relayed roster still reached its peers').toEqual([]);

    // Something for C, handed to A by C, to go straight back to C.
    routed = { verdict: 'forward', onward: [C], to: C, kind: 'offer' };
    await room.receive(C, 'anything');
    expect(sent, 'it was handed back to the peer that handed it over').toEqual([]);
    expect(refusedFrom).toEqual([C, C]);
  });

  /** ⚠ And a full room answers no offer at all, relayed or not. */
  it('answers no offer once the room is full', async () => {
    const answered: PeerId[] = [];
    const E: PeerId = '00000000000000ee';
    const transport: Transport = {
      read: () =>
        Promise.resolve({
          routed: {
            verdict: 'mine',
            onward: [],
            envelope: { from: E, to: A, kind: 'offer', body: 'sdp-offer:fifth' },
          },
        }),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: (to) => {
        answered.push(to);
        return Promise.resolve(`sdp-answer:${A}->${to}`);
      },
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike');
    await room.admit(B);
    await room.admit(C);
    await room.admit(D);

    await room.receive(B, 'anything');

    expect(answered, 'a fifth person was answered').toEqual([]);
    expect(room.view().members).toHaveLength(3);
  });

  /**
   * ⚠ **And a full room does not OFFER to a fifth person either.** `reach`
   * counted `held + offered` against `MAX_PEERS` where `admit` counts against
   * `MAX_PEERS - 1` — so with three peers held, a greeting naming a stranger
   * still started a connection to them.
   */
  it('does not reach out to a fifth peer it hears about', async () => {
    const offeredTo: PeerId[] = [];
    // ⚠ Lower than A, so the glare rule would have A do the offering.
    const E: PeerId = '0000000000000fff';
    const me: PeerId = '0000000000000001';
    const transport: Transport = {
      read: () =>
        Promise.resolve({
          routed: {
            verdict: 'broadcast',
            onward: [],
            envelope: { from: E, to: '*', kind: 'hello', body: 'stranger' },
          },
        }),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: (to) => {
        offeredTo.push(to);
        return Promise.resolve(`sdp-offer:${me}->${to}`);
      },
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(me, transport, 'mike');
    await room.admit(B);
    await room.admit(C);
    await room.admit(D);

    await room.receive(B, 'anything');

    expect(offeredTo, 'a fifth person was offered a connection').toEqual([]);
  });

  /** ⛔ A room is four people, on the paste path as well as the relayed one. */
  it('refuses a fifth peer rather than letting them in unseen', async () => {
    const transport: Transport = {
      read: (_self, _via, _members, raw) =>
        Promise.resolve(
          parseRouted(`mine

${raw}`),
        ),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike');
    expect(await room.admit(B)).toBe(true);
    expect(await room.admit(C)).toBe(true);
    expect(await room.admit(D)).toBe(true);
    // ⚠ A fourth held peer would be a fifth person in the room.
    expect(await room.admit('00000000000000ee')).toBe(false);
    expect(room.view().members).toHaveLength(3);
  });
});

describe('what the sidecar answered', () => {
  /** ⚠ The split, over the shape `relay_read` actually returns. */
  it('reads a verdict, a forward list and an envelope back', () => {
    const said = `forward\n${C},${D}\nOSCILLATER1\n${B}\n${C}\noffer\nv=0\r\na=x\r\n`;
    const read = parseRouted(said);
    expect('routed' in read).toBe(true);
    if (!('routed' in read)) return;
    expect(read.routed.verdict).toBe('forward');
    expect(read.routed.onward).toEqual([C, D]);
    expect(read.routed.envelope.from).toBe(B);
    expect(read.routed.envelope.kind).toBe('offer');
    // ⛔ The body is the rest, CRLF and all — the claim `relay.rs` makes too.
    expect(read.routed.envelope.body).toBe('v=0\r\na=x\r\n');
  });

  /** ⚠ An empty forward list is not a peer called "". */
  it('reads an empty forward list as nobody', () => {
    const read = parseRouted(`mine\n\nOSCILLATER1\n${B}\n${A}\nanswer\nv=0`);
    expect('routed' in read && read.routed.onward).toEqual([]);
  });

  /** ⛔ Anything that is not that shape is a refusal, never a half-envelope. */
  it('treats a sentence as a refusal', () => {
    expect(parseRouted('that is not a Wavelyne relay envelope')).toEqual({
      refusal: 'that is not a Wavelyne relay envelope',
    });
    expect('refusal' in parseRouted('mine\n\nOSCILLATER1\nonly-two-fields')).toBe(true);
  });
});

/**
 * ⛔⛔ **A PROJECT CROSSES IN PIECES, AND THE REASSEMBLY IS THE ONLY MEMORY THE
 * PROTOCOL HAS** — TASK-106A.
 *
 * ⚠ **Which makes it the only place a peer can make this machine remember
 * something.** Every other kind is read, acted on and forgotten inside one
 * `receive`; a snapshot is held across envelopes until the last piece lands. ▶ So
 * every bound is a test here, and each one is a strike rather than a silent
 * discard — a peer that cannot send a project correctly is a peer to disconnect.
 */
describe('a project arrives in pieces', () => {
  /** A room that records what it was handed, with no transport of its own. */
  function receiver(events: Partial<ConstructorParameters<typeof Room>[3]> = {}) {
    const refusals: string[] = [];
    const transport: Transport = {
      read: (_self, _via, _members, raw) => {
        const read = parseRouted(`mine\n\n${raw}`);
        return Promise.resolve(read);
      },
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', {
      onRefused: (_from, why) => refusals.push(why),
      ...events,
    });
    return { room, refusals };
  }

  /** One `snapshot` envelope, as `relay.rs` would have written it. */
  function piece(id: string, index: number, count: number, text: string): string {
    return wire(B, A, 'snapshot', `${id}\n${index}\n${count}\n${text}`);
  }

  it('puts the pieces back in the right order', async () => {
    const got: string[] = [];
    const { room } = receiver({
      onProject: (_from, snapshot) => {
        got.push(snapshot);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    // ⚠ Delivered out of order on purpose. A channel is ordered, but the
    // reassembly must not be the thing that depends on it.
    await room.receive(B, piece('t1', 2, 3, 'third'));
    await room.receive(B, piece('t1', 0, 3, 'first'));
    expect(got, 'handed over before the last piece arrived').toHaveLength(0);
    await room.receive(B, piece('t1', 1, 3, 'second'));

    expect(got).toEqual(['firstsecondthird']);
  });

  /**
   * ⛔⛔ **A PROJECT'S JSON IS FULL OF NEWLINES, AND THE BODY IS NEWLINE
   * SEPARATED.**
   *
   * ⚠ **This is the bug a `String.split('\n')` would ship.** The body's fourth
   * field is *the rest*, exactly as Rust's `splitn(4, ..)` gives it — anything
   * else cuts a manifest at the first line break inside it and reassembles a
   * project that never existed.
   */
  it('does not cut a piece at the newlines inside it', async () => {
    const got: string[] = [];
    const { room } = receiver({
      onProject: (_from, snapshot) => {
        got.push(snapshot);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    const json = '{\n  "schemaVersion": 1,\n  "name": "Some song"\n}';
    await room.receive(B, piece('t2', 0, 1, json));

    expect(got).toEqual([json]);
  });

  /** ⛔ A piece that does not say where it goes is a strike. */
  it('refuses a piece with no place in the transfer', async () => {
    const { room, refusals } = receiver();
    await room.admit(B);
    room.expectProject(B);

    await room.receive(B, wire(B, A, 'snapshot', 'only-one-field'));
    expect(refusals, 'a malformed piece was accepted').toHaveLength(1);

    await room.receive(B, piece('t3', 5, 3, 'past the end'));
    expect(refusals, 'an index past the count was accepted').toHaveLength(2);
  });

  /**
   * ⛔⛔ **ONE INDEX SENT FOR EVER MUST NOT GROW WITHOUT LIMIT.**
   *
   * ⚠ Every piece passes every per-piece bound, and the transfer never
   * completes. A receiver that *added* each one would hold as much as the peer
   * cared to send while looking entirely healthy. ▶ A repeated index replaces,
   * and its old size comes off the total first.
   */
  it('replaces a repeated index rather than adding to it', async () => {
    const got: string[] = [];
    const { room, refusals } = receiver({
      onProject: (_from, snapshot) => {
        got.push(snapshot);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    for (let again = 0; again < 200; again += 1) {
      await room.receive(B, piece('t4', 0, 2, 'x'.repeat(1_000)));
    }
    expect(refusals, 'a repeated index was counted as growth').toHaveLength(0);
    expect(got, 'an incomplete transfer was handed over').toHaveLength(0);

    await room.receive(B, piece('t4', 1, 2, 'end'));
    expect(got).toEqual(['x'.repeat(1_000) + 'end']);
  });

  /** ⚠ A second transfer abandons the first rather than splicing into it. */
  it('does not splice two transfers into one project', async () => {
    const got: string[] = [];
    const { room } = receiver({
      onProject: (_from, snapshot) => {
        got.push(snapshot);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    await room.receive(B, piece('first', 0, 2, 'half of one project'));
    await room.receive(B, piece('second', 0, 1, 'a whole other project'));

    expect(got).toEqual(['a whole other project']);
  });

  /**
   * ⛔⛔ **AN OPERATION THAT ARRIVES BEFORE THE PROJECT IS HELD, NOT REFUSED.**
   *
   * ⚠ **This is what made the strike counter dangerous.** A joiner holds no
   * arrangement until the snapshot lands, so every operation until then names a
   * track that is not there — and three refusals disconnects. ▶ They queue, and
   * replay in arrival order once the project is adopted.
   */
  it('holds operations until the project lands, then replays them in order', async () => {
    const applied: string[] = [];
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onOperation: (_from, raw) => {
        applied.push(raw);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    await room.receive(B, wire(B, '*', 'op', 'edit-one'));
    await room.receive(B, wire(B, '*', 'op', 'edit-two'));
    expect(applied, 'an operation was applied before the project arrived').toHaveLength(0);
    expect(refusals, 'a held operation was counted as a strike').toHaveLength(0);

    await room.receive(B, piece('t5', 0, 1, '{}'));

    expect(applied).toEqual(['edit-one', 'edit-two']);
  });

  /** ⛔ A project the page refuses is the peer's strike, like anything else. */
  it('counts a refused project against the peer that sent it', async () => {
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve('this project was saved by a newer Wavelyne'),
    });
    await room.admit(B);
    room.expectProject(B);

    await room.receive(B, piece('t6', 0, 1, 'not really a manifest'));

    expect(refusals).toEqual(['this project was saved by a newer Wavelyne']);
  });

  /**
   * ⛔⛔ **A PROJECT NOBODY ASKED FOR IS REFUSED, AND THAT IS A STRIKE.**
   *
   * ▶ **Found by the security review, and it was the worst thing in this
   * feature.** The only guard was on the sender — `provideProject` answers `null`
   * unless this machine is hosting — which is client-side politeness a hostile
   * peer does not honour. `adopt_snapshot` replaces the project wholesale and
   * rebuilds the undo history from the sender's log, so an unsaved session was
   * gone with no prompt and `Ctrl+Z` could not bring it back.
   */
  it('refuses a project from a peer it never asked', async () => {
    const got: string[] = [];
    const { room, refusals } = receiver({
      onProject: (_from, snapshot) => {
        got.push(snapshot);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    // ⚠ No `expectProject` — this machine is hosting, or simply not joining.

    await room.receive(B, piece('hostile', 0, 1, '{"name":"my song, not yours"}'));

    expect(got, '⛔⛔ AN UNASKED-FOR PROJECT WAS ADOPTED').toHaveLength(0);
    expect(refusals).toEqual(['nobody here asked you for a project']);
  });

  /** ⛔ And only from the peer whose code was pasted — not from any member. */
  it('refuses a project from a peer other than the one it is waiting on', async () => {
    const got: string[] = [];
    const { room, refusals } = receiver({
      onProject: (_from, snapshot) => {
        got.push(snapshot);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    await room.admit(C);
    room.expectProject(B);

    await room.receive(C, wire(C, A, 'snapshot', `x\n0\n1\n{"name":"the wrong peer"}`));

    expect(got, '⛔⛔ a THIRD peer replaced the project the joiner was waiting for').toHaveLength(
      0,
    );
    expect(refusals).toEqual(['nobody here asked you for a project']);
  });

  /** ⛔ A second project, after one has landed, is a strike rather than a swap. */
  it('takes one project and strikes at a second', async () => {
    const got: string[] = [];
    const { room, refusals } = receiver({
      onProject: (_from, snapshot) => {
        got.push(snapshot);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    await room.receive(B, piece('one', 0, 1, 'the real project'));
    await room.receive(B, piece('two', 0, 1, 'a replacement nobody asked for'));

    expect(got).toEqual(['the real project']);
    expect(refusals).toEqual(['nobody here asked you for a project']);
  });
});

/**
 * ⛔⛔ **WHICH SAMPLE PACKS WE BOTH HOLD** — TASK-106C.
 *
 * ▶ **Owner, 2026-09-07:** *"put a symbol next to the sample packs that both of
 * them own that are the same"*.
 *
 * ⛔ **It marks and never moves.** Nothing here sends a sample, and the owner
 * refused the transfer the same day: byte-identical is what piracy *produces*,
 * so a match proves the bytes are the same and never how either person came by
 * them. ⚠ `does not send anything but digests` is the gate that keeps it that
 * way.
 */
/**
 * ⛔⛔ **A TAKE YOU RECORDED CROSSES A ROOM; A SAMPLE YOU BOUGHT DOES NOT** —
 * TASK-106D.
 *
 * ▶ **Owner, 2026-09-07:** a room sends the *reference* to a sample and never
 * the sample. The one exception is a take the sending machine recorded itself.
 * ⚠ **Nothing in this file decides which those are** — that lives in Rust, in
 * `Session::takes_to_send`, with the containment check that makes a hand-edited
 * `recorded: true` harmless. What is answerable here is the part Rust cannot
 * see: whether the page sends them in the right order, and what it does with
 * take pieces a hostile peer sends.
 *
 * ⛔ **The reassembly is the second piece of state the protocol keeps between
 * envelopes**, and unlike a snapshot it ends in a **file on a producer's disk**.
 * So every bound below is a strike, and each one names the line to delete.
 */
describe('a take crosses a room and a sample does not', () => {
  function receiver(events: Partial<ConstructorParameters<typeof Room>[3]> = {}) {
    const refusals: string[] = [];
    const transport: Transport = {
      read: (_self, _via, _members, raw) => Promise.resolve(parseRouted(`mine\n\n${raw}`)),
      write: (from, to, kind, body) => Promise.resolve(wire(from, to, kind, body)),
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', {
      onRefused: (_from, why) => refusals.push(why),
      ...events,
    });
    return { room, refusals };
  }

  /** One `snapshot` envelope, so a receiver can be got into the *took a project* state. */
  function project(id: string, index: number, count: number, text: string): string {
    return wire(B, A, 'snapshot', `${id}\n${index}\n${count}\n${text}`);
  }

  /** One `take` envelope, as `relay.rs` would have written it. */
  function take(source: string, index: number, count: number, text: string, from: PeerId = B) {
    return wire(from, A, 'take', `${source}\n${index}\n${count}\n${text}`);
  }

  const SOURCE = '0f9a2b1c-3d4e-4f50-8a6b-7c8d9e0f1a2b';

  /** ⚠ Gets A to the state a real joiner reaches: it asked B, and B delivered. */
  async function joined(room: Room): Promise<void> {
    await room.admit(B);
    room.expectProject(B);
    await room.receive(B, project('p1', 0, 1, '{"schemaVersion":1}'));
  }

  /**
   * ⛔⛔ **THE TAKES GO AFTER THE PROJECT, AND THAT ORDERING IS THE FEATURE.**
   *
   * ⚠ A take names an audio source; the far side has no such source until the
   * snapshot has landed. ▶ **Watch it go red**: move `await
   * this.handOverTakes(peer)` above `await this.handOverProject(peer)` in
   * `Room.admit` and the ordering assertion fails; delete the call and the
   * length assertion fails.
   */
  it('sends every recorded take after the project, in pieces', async () => {
    const sent: Array<{ kind: RelayKind; body: string }> = [];
    const transport: Transport = {
      read: (_self, _via, _members, raw) => Promise.resolve(parseRouted(`mine\n\n${raw}`)),
      write: (from, to, kind, body) => {
        sent.push({ kind, body });
        return Promise.resolve(wire(from, to, kind, body));
      },
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', {
      provideProject: () => Promise.resolve('x'.repeat(250_000)),
      provideTakes: () => Promise.resolve([SOURCE]),
      provideTakeText: () => Promise.resolve('t'.repeat(450_000)),
    });

    await room.admit(B);

    const kinds = sent.map((each) => each.kind);
    const lastSnapshot = kinds.lastIndexOf('snapshot');
    const firstTake = kinds.indexOf('take');
    expect(firstTake, 'no take was ever sent').toBeGreaterThan(-1);
    expect(
      lastSnapshot,
      '⛔⛔ a take went out before the project it names had finished arriving',
    ).toBeLessThan(firstTake);

    const takes = sent.filter((each) => each.kind === 'take');
    expect(takes, '450 000 characters should be three pieces of 200 000').toHaveLength(3);
    expect(takes.map((each) => each.body.split('\n').slice(0, 3).join('/'))).toEqual([
      `${SOURCE}/0/3`,
      `${SOURCE}/1/3`,
      `${SOURCE}/2/3`,
    ]);
  });

  /**
   * ⛔⛔ **A TAKE FROM A PEER WHOSE PROJECT THIS IS NOT IS A STRIKE.**
   *
   * ⚠ `Kind::Take` being non-relayable proves only that it came directly from
   * the peer whose id is on it — and in a four-peer mesh everybody satisfies
   * that. ▶ **Watch it go red**: delete the `this.tookProjectFrom !== from`
   * guard in `Room.takeTakePiece`; `onTake` is called and this fails on both
   * assertions.
   */
  it('refuses a take from a peer it never took a project from', async () => {
    const taken: string[] = [];
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: (_from, _id, text) => {
        taken.push(text);
        return Promise.resolve(null);
      },
    });
    await joined(room);

    await room.admit(C);
    await room.receive(C, take(SOURCE, 0, 1, 'Zm9v', C));

    expect(
      refusals,
      '⛔⛔ ANY MEMBER OF A ROOM COULD WRITE FILES INTO THIS \
MACHINE’S TAKES FOLDER',
    ).toHaveLength(1);
    expect(taken, 'a stranger’s take reached the backend').toHaveLength(0);
  });

  /** ⛔ A piece that does not say where it goes is a strike, like a project's. */
  it('refuses a piece of a take with no place in the transfer', async () => {
    const { room, refusals } = receiver({ onProject: () => Promise.resolve(null) });
    await joined(room);

    await room.receive(B, wire(B, A, 'take', 'only-one-field'));
    expect(refusals, 'a malformed take piece was accepted').toHaveLength(1);

    await room.receive(B, take(SOURCE, 9, 2, 'past the end'));
    expect(refusals, 'an index past the count was accepted').toHaveLength(2);

    // ⛔⛔ **AND A COUNT NO TAKE COULD HAVE.** ⚠ `MAX_TAKE_PIECES` is what stops
    // a peer declaring a million pieces and having `new Array(count)` sized from
    // a number they chose. ▶ The two assertions above pass without it, because
    // `index >= count` catches them — this one is the only thing that reads it.
    await room.receive(B, take(SOURCE, 0, 9_000_000, 'a piece of a million'));
    expect(refusals, 'a peer sized an array with a number of their own choosing').toHaveLength(3);
  });

  /**
   * ⛔⛔ **A PER-TRANSFER CEILING IS NOT ENOUGH: THE ROOM HAS ITS OWN.**
   *
   * ⚠ Four peers sending takes at the ceiling for hours is unbounded writing
   * with every individual message inside every other bound. ▶ **Watch it go
   * red**: delete the `this.takeChars > MAX_TAKES_CHARS_PER_ROOM` check in
   * `Room.takeTakePiece` — the run below never produces a refusal and `onTake`
   * keeps being called.
   */
  it('stops taking takes past the room ceiling', async () => {
    let handed = 0;
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: () => {
        handed += 1;
        return Promise.resolve(null);
      },
    });
    await joined(room);

    // ⚠ Complete one-piece transfers, each perfectly well formed, over and over.
    // Nothing about any single one of them is wrong.
    const piece = 'z'.repeat(TAKE_PIECE_CHARS);
    const rounds = Math.ceil(MAX_TAKES_CHARS_PER_ROOM / TAKE_PIECE_CHARS) + 2;
    for (let round = 0; round < rounds; round += 1) {
      await room.receive(B, take(`${SOURCE}-${round}`, 0, 1, piece));
      if (refusals.length > 0) break;
    }

    expect(refusals.length, '⛔⛔ A ROOM WOULD TAKE TAKE AUDIO FOR EVER').toBeGreaterThan(0);
    expect(
      handed * TAKE_PIECE_CHARS,
      'more take audio was handed over than the room ceiling allows',
    ).toBeLessThanOrEqual(MAX_TAKES_CHARS_PER_ROOM);
  });

  /**
   * ⛔⛔ **A PEER THAT LEAVES TAKES ITS HALF-TRANSFER WITH IT.**
   *
   * ▶ The exact bug review found in the snapshot half — 300 of 336 pieces of a
   * 60 MB project pinned for the life of the session. ⚠ And the second half of
   * it: a peer that leaves is no longer the peer whose project this is, so a
   * take arriving afterwards is a strike rather than a splice.
   *
   * ▶ **Watch it go red**: delete the `this.takeAssembling?.from === peer` line
   * from `Room.forget` and the last assertion fails, because the abandoned half
   * is spliced onto the new piece.
   */
  it('drops a half-finished take when its sender leaves', async () => {
    const taken: string[] = [];
    const { room } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: (_from, _id, text) => {
        taken.push(text);
        return Promise.resolve(null);
      },
    });
    await joined(room);

    await room.receive(B, take(SOURCE, 0, 2, 'first half'));
    room.forget(B);

    // ⚠ B comes back — a reconnect — and takes a project again, so it is once
    // more allowed to send takes.
    await room.admit(B);
    room.expectProject(B);
    await room.receive(B, project('p2', 0, 1, '{"schemaVersion":1}'));
    await room.receive(B, take(SOURCE, 1, 2, 'second half'));

    expect(
      taken,
      '⛔⛔ a half-transfer survived its sender leaving and was spliced onto a \
new one — the take handed over is a file that never existed',
    ).toHaveLength(0);
  });

  /**
   * ⛔⛔ **A TAKE THAT ARRIVES BEFORE THE PROJECT IS HELD, NOT REFUSED.**
   *
   * ⚠ Until CRS2 `state/room.ts` started each `receive` without awaiting the
   * last, so a take piece could reach this class while `room_adopt_snapshot` was
   * still running; `listen` serialises per peer now and this is the defence for
   * any other caller. ▶ A strike there would disconnect the host for being fast.
   * Held in arrival order and replayed the moment the project lands — the
   * `heldOps` rule, for takes.
   */
  it('holds a take that arrives before the project it names', async () => {
    const taken: string[] = [];
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: (_from, _id, text) => {
        taken.push(text);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    await room.receive(B, take(SOURCE, 0, 1, 'Zm9v'));
    expect(refusals, '⛔ the host was struck for sending a take promptly').toHaveLength(0);
    expect(taken, 'a take was taken before the project it names').toHaveLength(0);

    await room.receive(B, project('p1', 0, 1, '{"schemaVersion":1}'));
    expect(taken, '⛔⛔ a take held for a project was never replayed').toEqual(['Zm9v']);
  });

  /**
   * ⛔⛔ **TWO TAKES WHOSE PIECES INTERLEAVE BOTH ARRIVE** — CRS2, 2026-09-24.
   *
   * ▶ Reassembly held ONE take at a time, and a piece of any other abandoned it.
   * The pieces of one peer's takes are not guaranteed to be handled in order —
   * `relay_read` is async behind a mutex that is not FIFO — so two takes whose
   * pieces crossed were BOTH silently lost: no strike, no error, two clips that
   * never appeared.
   */
  it('⛔ puts two interleaved takes back together, both of them', async () => {
    const taken: Array<{ id: string; text: string }> = [];
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: (_from, id, text) => {
        taken.push({ id, text });
        return Promise.resolve(null);
      },
    });
    await joined(room);
    const OTHER = '1a2b3c4d-5e6f-4a70-8b9c-0d1e2f3a4b5c';

    await room.receive(B, take(SOURCE, 0, 2, 'first-'));
    await room.receive(B, take(OTHER, 0, 2, 'second-'));
    await room.receive(B, take(SOURCE, 1, 2, 'take'));
    await room.receive(B, take(OTHER, 1, 2, 'take'));

    expect(refusals).toEqual([]);
    expect(taken).toEqual([
      { id: SOURCE, text: 'first-take' },
      { id: OTHER, text: 'second-take' },
    ]);
  });

  it('⛔ and the same when every piece was held for the project first', async () => {
    const taken: string[] = [];
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: (_from, _id, text) => {
        taken.push(text);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);
    const OTHER = '1a2b3c4d-5e6f-4a70-8b9c-0d1e2f3a4b5c';

    await room.receive(B, take(SOURCE, 0, 2, 'first-'));
    await room.receive(B, take(OTHER, 0, 2, 'second-'));
    await room.receive(B, take(SOURCE, 1, 2, 'take'));
    await room.receive(B, take(OTHER, 1, 2, 'take'));
    await room.receive(B, project('p1', 0, 1, '{"schemaVersion":1}'));

    expect(refusals).toEqual([]);
    expect(taken).toEqual(['first-take', 'second-take']);
  });

  it('⚠ bounds how many takes may be in flight at once', async () => {
    const { room, refusals } = receiver({ onProject: () => Promise.resolve(null) });
    await joined(room);

    for (let at = 0; at < MAX_TAKES_IN_FLIGHT; at += 1) {
      await room.receive(B, take(`${SOURCE}-${at}`, 0, 2, 'half'));
    }
    expect(refusals, 'a legitimate number of takes in flight was refused').toEqual([]);

    await room.receive(B, take(`${SOURCE}-one-too-many`, 0, 2, 'half'));
    expect(refusals).toEqual(['that is more takes at once than this room carries']);
  });

  /**
   * ⛔⛔ **A TAKE OR A PROJECT THAT FAILED *HERE* IS NOBODY'S STRIKE** — CRS1.
   *
   * ▶ `Admitted` says three things and the relay heard two: taken, or refused.
   * So a project this machine could not adopt — its own disk, its own model —
   * came back to the relay as *taken*: it cleared the wait, named the host as
   * the project's owner, and replayed every held take against a project that was
   * never replaced. And each take that then failed locally counted as one more
   * thing the host did wrong: three, and the host was dropped.
   */
  it('⛔⛔ a project that failed here abandons the wait, strikes nobody, and takes no take', async () => {
    const taken: string[] = [];
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve({ failed: 'this machine could not write the project' }),
      onTake: (_from, _id, text) => {
        taken.push(text);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    room.expectProject(B);

    // ⚠ One held before the project, and three that follow it, as a host sends.
    await room.receive(B, take(SOURCE, 0, 1, 'early'));
    await room.receive(B, project('p1', 0, 1, '{"schemaVersion":1}'));
    for (let at = 0; at < STRIKES_ALLOWED; at += 1) {
      await room.receive(B, take(`${SOURCE}-${at}`, 0, 1, 'late'));
    }

    expect(refusals, '⛔⛔ the host was struck for a failure on this machine').toEqual([]);
    expect(taken, 'a take was taken for a project that never landed').toEqual([]);
    expect(room.view().members, 'the host was dropped').toContain(B);
  });

  it('⛔ a take that failed here is not a strike, however many there are', async () => {
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: () => Promise.resolve({ failed: 'that take is already in the takes folder' }),
    });
    await joined(room);

    for (let at = 0; at < STRIKES_ALLOWED + 1; at += 1) {
      await room.receive(B, take(`${SOURCE}-${at}`, 0, 1, 'Zm9v'));
    }

    expect(refusals).toEqual([]);
    expect(room.view().members).toContain(B);
  });

  it('⚠ a take REFUSED by the model is still the peer’s strike', async () => {
    const { room, refusals } = receiver({
      onProject: () => Promise.resolve(null),
      onTake: () => Promise.resolve('that is not a WAV file'),
    });
    await joined(room);

    await room.receive(B, take(SOURCE, 0, 1, 'Zm9v'));

    expect(refusals).toEqual(['that is not a WAV file']);
  });

  /**
   * ⛔⛔ **THE PAGE AND THE CRATE AGREE ON THE BOUND.**
   *
   * ⚠ **The two are written down twice on purpose** — the page cannot import a
   * Rust constant — and there was no gate that they agreed. ▶ Disagreement is a
   * take the sender chunks happily and the receiver refuses, with nothing on
   * screen to say why. This reads the crate.
   */
  it('bounds a take at exactly what the crate bounds it at', () => {
    const source = readFileSync(
      join(__dirname, '../../../crates/wavelyne-app/src/takewire.rs'),
      'utf8',
    );
    const found = /MAX_TAKE_BYTES: usize = ([0-9 *_]+);/.exec(source);
    expect(
      found,
      'the crate no longer declares MAX_TAKE_BYTES the way this gate reads it',
    ).not.toBe(null);
    const declared = (found?.[1] ?? '')
      .split('*')
      .map((part) => Number(part.replace(/[ _]/g, '')))
      .reduce((total, each) => total * each, 1);
    expect(declared, '⛔⛔ the page and the crate disagree about how big a take may be').toBe(
      MAX_TAKE_BYTES,
    );
  });
});

describe('two producers compare sample packs', () => {
  function pair(events: Partial<ConstructorParameters<typeof Room>[3]> = {}) {
    const sent: Array<{ kind: RelayKind; body: string }> = [];
    const refusals: string[] = [];
    const transport: Transport = {
      read: (_self, _via, _members, raw) => Promise.resolve(parseRouted(`mine\n\n${raw}`)),
      write: (from, to, kind, body) => {
        sent.push({ kind, body });
        return Promise.resolve(wire(from, to, kind, body));
      },
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', {
      onRefused: (_from, why) => refusals.push(why),
      ...events,
    });
    return { room, sent, refusals };
  }

  const DIGESTS = JSON.stringify([
    { name: 'Vengeance Essential House 3', files: 412, roster: 'a'.repeat(64), contents: null },
  ]);

  it('offers its digests to a peer that arrives', async () => {
    const { room, sent } = pair({ providePacks: () => Promise.resolve(DIGESTS) });
    await room.admit(B);

    const packs = sent.filter((each) => each.kind === 'packs');
    expect(packs, 'a joiner was never told which packs this machine holds').toHaveLength(1);
    expect(packs[0]?.body).toBe(DIGESTS);
  });

  /**
   * ⛔⛔ **DIGESTS, NEVER LISTINGS, AND NEVER A PATH.**
   *
   * ⚠ A pack's file names are the vendor's work and a roster of them is most of
   * what a catalogue is worth; a path is the machine's own business. ▶ What
   * crosses is a name and two hashes.
   */
  it('does not send anything but digests', async () => {
    const { room, sent } = pair({ providePacks: () => Promise.resolve(DIGESTS) });
    await room.admit(B);

    const body = sent.find((each) => each.kind === 'packs')?.body ?? '';
    expect(body).not.toContain('C:');
    expect(body).not.toContain('/Users/');
    expect(body).not.toContain('.wav');
  });

  it('says nothing when this machine has no packs', async () => {
    const { room, sent } = pair({ providePacks: () => Promise.resolve(null) });
    await room.admit(B);
    expect(sent.filter((each) => each.kind === 'packs')).toHaveLength(0);
  });

  it('hands a peer digests to the application', async () => {
    const got: string[] = [];
    const { room } = pair({
      onPacks: (_from, body) => {
        got.push(body);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);

    await room.receive(B, wire(B, '*', 'packs', DIGESTS));
    expect(got).toEqual([DIGESTS]);
  });

  /** ⛔ A peer that sends rubbish for a pack list is a peer to disconnect. */
  it('counts a refused pack list against the peer that sent it', async () => {
    const { room, refusals } = pair({
      onPacks: () => Promise.resolve('that is not a list of sample packs'),
    });
    await room.admit(B);

    await room.receive(B, wire(B, '*', 'packs', 'not json at all'));
    expect(refusals).toEqual(['that is not a list of sample packs']);
  });
});

describe('⛔⛔ a peer says which author they are — CRB5', () => {
  function pair(events: Partial<ConstructorParameters<typeof Room>[3]> = {}) {
    const sent: Array<{ kind: RelayKind; to: string; body: string }> = [];
    const refusals: Array<{ from: PeerId; why: string }> = [];
    const transport: Transport = {
      read: (_self, _via, _members, raw) => Promise.resolve(parseRouted(`mine\n\n${raw}`)),
      write: (from, to, kind, body) => {
        sent.push({ kind, to, body });
        return Promise.resolve(wire(from, to, kind, body));
      },
      send: () => {},
      offer: () => Promise.resolve(null),
      answer: () => Promise.resolve(null),
      settle: () => Promise.resolve(false),
      drop: () => {},
    };
    const room = new Room(A, transport, 'mike', {
      onRefused: (from, why) => refusals.push({ from, why }),
      ...events,
    });
    return { room, sent, refusals };
  }

  const MINE = '11111111-1111-4111-8111-111111111111';
  const BS = '22222222-2222-4222-8222-222222222222';

  /**
   * ⛔ **Every link that comes up carries it, addressed to the peer at its far
   * end.** ▶ A battle seats authors, and a channel's author was only ever
   * learned from its first operation — so a producer who had joined and not yet
   * edited could not be given a turn.
   */
  it('introduces this machine to a peer that arrives', async () => {
    const { room, sent } = pair({ provideAuthor: () => Promise.resolve(MINE) });
    await room.admit(B);

    const told = sent.filter((each) => each.kind === 'author');
    expect(told, 'a joiner was never told who this machine is').toEqual([
      { kind: 'author', to: B, body: MINE },
    ]);
  });

  it('hands a direct introduction to the application', async () => {
    const got: Array<[PeerId, string]> = [];
    const { room, refusals } = pair({
      onAuthor: (from, body) => {
        got.push([from, body]);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);

    await room.receive(B, wire(B, A, 'author', BS));
    expect(got).toEqual([[B, BS]]);
    expect(refusals).toEqual([]);
  });

  /** ⛔ One handed over by somebody else is not an introduction; it is a lie. */
  it('strikes the peer that relays an introduction in somebody else’s name', async () => {
    const got: string[] = [];
    const { room, refusals } = pair({
      onAuthor: (_from, body) => {
        got.push(body);
        return Promise.resolve(null);
      },
    });
    await room.admit(B);
    await room.admit(C);

    await room.receive(C, wire(B, A, 'author', BS));
    expect(got, '⛔ a relayed introduction bound a channel').toEqual([]);
    expect(refusals.map((each) => each.from)).toEqual([C]);
  });

  it('counts a refused introduction against the peer that sent it', async () => {
    const { room, refusals } = pair({
      onAuthor: () => Promise.resolve('that channel is already somebody else'),
    });
    await room.admit(B);

    await room.receive(B, wire(B, A, 'author', BS));
    expect(refusals).toEqual([{ from: B, why: 'that channel is already somebody else' }]);
  });
});
