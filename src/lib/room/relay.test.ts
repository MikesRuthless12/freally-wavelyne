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
 * bounds and the refusals live in `crates/ronin-link/src/relay.rs` and are
 * proven there — `the_relay_does_not_loop` and `the_fourth_peer_costs_one_paste`
 * among twenty-two others, plus `the_room_sidecar_answers.rs` driving the real
 * spawned process. ▶ The fake below is a **test double for the sidecar**, doing
 * the obvious thing so that this file can be about the part Rust cannot see:
 * whether the page asks for the right things in the right order.
 */

import { describe, expect, it } from 'vitest';

import { Room, STRIKES_ALLOWED, parseRouted } from './relay';
import type { Read, RelayKind, Transport } from './relay';
import type { PeerId } from './peer';

const A: PeerId = '0000000000000a11';
const B: PeerId = '0000000000000b22';
const C: PeerId = '0000000000000c33';
const D: PeerId = '0000000000000d44';

/** ⚠ The same five-part line format `relay.rs` writes. */
function wire(from: PeerId, to: string, kind: RelayKind, body: string): string {
  return `RONINR1\n${from}\n${to}\n${kind}\n${body}`;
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
      read: () => Promise.resolve({ refusal: 'that is not a Ronin relay envelope' }),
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
    const said = `forward\n${C},${D}\nRONINR1\n${B}\n${C}\noffer\nv=0\r\na=x\r\n`;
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
    const read = parseRouted(`mine\n\nRONINR1\n${B}\n${A}\nanswer\nv=0`);
    expect('routed' in read && read.routed.onward).toEqual([]);
  });

  /** ⛔ Anything that is not that shape is a refusal, never a half-envelope. */
  it('treats a sentence as a refusal', () => {
    expect(parseRouted('that is not a Ronin relay envelope')).toEqual({
      refusal: 'that is not a Ronin relay envelope',
    });
    expect('refusal' in parseRouted('mine\n\nRONINR1\nonly-two-fields')).toBe(true);
  });
});
