/**
 * ⛔⛔ **THE ASSEMBLER'S OWN GATES.**
 *
 * ▶ **Why this file exists.** The piece assembler used to live twice inside
 * `RoomRelay`, reachable only by driving whole envelopes through a relay, and
 * its ceilings are 64 MiB (a project) and ~5 MiB (a take). ⚠ **Nothing tested
 * them** — a sabotage that deleted the size check entirely left all thirty-six
 * relay tests green, because no test could afford to send that many characters.
 * ⛔ A bound nothing exercises is a bound nobody knows works.
 *
 * ▶ Pulling the mechanism out of the relay made it injectable, so the ceiling
 * can be one character here and the arithmetic is the same arithmetic.
 */

import { describe, expect, it } from 'vitest';

import { Assembly, readPiece } from './pieces';

/** The wire shape: `id\nindex\ncount\nbody`. */
function wire(id: string, index: number, count: number, body: string): string {
  return `${id}\n${index}\n${count}\n${body}`;
}

function piece(id: string, index: number, count: number, body: string) {
  const read = readPiece(wire(id, index, count, body), 64);
  expect(read, 'the fixture itself is malformed').not.toBeNull();
  return read as NonNullable<ReturnType<typeof readPiece>>;
}

describe('reading a piece', () => {
  it('reads a well-formed one', () => {
    expect(readPiece(wire('t1', 0, 3, 'hello'), 64)).toEqual({
      id: 't1',
      index: 0,
      count: 3,
      body: 'hello',
    });
  });

  it('⛔ keeps newlines in the body, because a project is full of them', () => {
    // ⚠ `String.split` would cut a project's JSON at every newline it happens to
    // contain. The last field is the rest, exactly as Rust's `splitn`.
    const read = readPiece(wire('t1', 1, 2, 'a\nb\nc'), 64);
    expect(read?.body).toBe('a\nb\nc');
  });

  it('⛔ refuses anything that does not say where it goes', () => {
    // ⚠ Each of these is a strike at the caller, so each must be `null` here.
    expect(readPiece('t1\n0\n2', 64), 'too few fields').toBeNull();
    expect(readPiece(wire('', 0, 2, 'x'), 64), 'no transfer id').toBeNull();
    expect(readPiece('t1\n\n2\nx', 64), 'no index').toBeNull();
    expect(readPiece('t1\n0\n\nx', 64), 'no count').toBeNull();
    expect(readPiece(wire('t1', 0.5, 2, 'x'), 64), 'a fractional index').toBeNull();
    expect(readPiece('t1\nnope\n2\nx', 64), 'an index that is not a number').toBeNull();
    expect(readPiece(wire('t1', 0, 0, 'x'), 64), 'a count of zero').toBeNull();
    expect(readPiece(wire('t1', 0, -1, 'x'), 64), 'a negative count').toBeNull();
    expect(readPiece(wire('t1', 2, 2, 'x'), 64), 'an index past its own count').toBeNull();
    expect(readPiece(wire('t1', -1, 2, 'x'), 64), 'a negative index').toBeNull();
    expect(readPiece(wire('t1', 0, 65, 'x'), 64), 'more pieces than the ceiling').toBeNull();
  });

  it('⚠ allows exactly the ceiling, so the bound is not off by one', () => {
    expect(readPiece(wire('t1', 63, 64, 'x'), 64)).not.toBeNull();
  });
});

describe('assembling a transfer', () => {
  it('hands the whole thing over once, when the last piece lands', () => {
    const held = new Assembly('peer', piece('t1', 0, 3, 'one '), 1_000);
    expect(held.absorb(piece('t1', 0, 3, 'one '))).toEqual({ done: false, refused: null });
    expect(held.absorb(piece('t1', 2, 3, 'three'))).toEqual({ done: false, refused: null });
    expect(held.absorb(piece('t1', 1, 3, 'two '))).toEqual({
      done: true,
      refused: null,
      text: 'one two three',
    });
  });

  it('⛔⛔ a repeated index replaces rather than adds, and refunds its own size', () => {
    // ⛔ **THE DEFENCE THIS CLASS EXISTS FOR.** A peer sending index 0 for ever
    // must never grow the total without limit — every repeat replaces, and the
    // old size comes off first. ⚠ The ceiling here is five characters, so a
    // version that added would trip on the second send.
    const held = new Assembly('peer', piece('t1', 0, 2, 'aaaa'), 5);
    for (let n = 0; n < 500; n += 1) {
      expect(held.absorb(piece('t1', 0, 2, 'aaaa')), `send ${n}`).toEqual({
        done: false,
        refused: null,
      });
    }
    // ⚠ And it is still incomplete: 500 sends of one index is one piece.
    expect(held.absorb(piece('t1', 1, 2, 'b'))).toEqual({
      done: true,
      refused: null,
      text: 'aaaab',
    });
  });

  it('⛔ refuses a transfer larger than its ceiling', () => {
    // ⛔ The sabotage that found this: deleting this check left every relay test
    // green, because a real ceiling is 64 MiB and no test can afford one.
    const held = new Assembly('peer', piece('t1', 0, 2, 'aaaa'), 5);
    expect(held.absorb(piece('t1', 0, 2, 'aaaa'))).toEqual({ done: false, refused: null });
    expect(held.absorb(piece('t1', 1, 2, 'bbbb'))).toEqual({ done: false, refused: 'tooBig' });
  });

  it('⛔ refuses a transfer that changes its own length', () => {
    // ⚠ Two transfers spliced into one thing that never existed.
    const held = new Assembly('peer', piece('t1', 0, 2, 'a'), 1_000);
    expect(held.absorb(piece('t1', 0, 2, 'a'))).toEqual({ done: false, refused: null });
    expect(held.absorb(piece('t1', 0, 7, 'a'))).toEqual({ done: false, refused: 'changedLength' });
  });

  it('⛔ knows when a piece belongs to a different transfer or a different peer', () => {
    const held = new Assembly('peer', piece('t1', 0, 2, 'a'), 1_000);
    expect(held.continues('peer', piece('t1', 1, 2, 'b'))).toBe(true);
    expect(held.continues('peer', piece('t2', 1, 2, 'b')), 'a different id').toBe(false);
    expect(held.continues('other', piece('t1', 1, 2, 'b')), 'a different peer').toBe(false);
  });

  it('⛔⛔ is never complete while a slot is still a hole', () => {
    // ⛔ **THE SPARSE-ARRAY DEFECT.** `new Array(n)` makes holes, and every
    // iteration method SKIPS them — so `pieces.some(x => x === undefined)`
    // returned false for an array with one of two pieces in it, and a project
    // was handed over as complete after its first envelope. ⚠ Completeness is
    // counted, never derived.
    const held = new Assembly('peer', piece('t1', 1, 2, 'second'), 1_000);
    expect(held.absorb(piece('t1', 1, 2, 'second'))).toEqual({ done: false, refused: null });
    expect(held.absorb(piece('t1', 0, 2, 'first '))).toEqual({
      done: true,
      refused: null,
      text: 'first second',
    });
  });
});
