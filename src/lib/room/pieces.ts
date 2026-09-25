/**
 * ⛔⛔ **PUTTING SOMETHING BACK TOGETHER FROM ENVELOPES, AND REFUSING ANYTHING
 * THAT IS NOT IT** — the mechanism behind both `snapshot` and `take`.
 *
 * ▶ **There were two copies of this and both carried the same two scars.** The
 * project relay and the take relay each parsed a four-field header, each
 * allocated the same dense array, each replaced a repeated index while
 * subtracting its old size first, and each refused a transfer that changed its
 * own length. ⚠ Those last two are not conveniences — they are the fixes for
 * *"one index sent for ever passes every bound while growing without limit"* and
 * for a spliced transfer that never existed. **A defect with two homes gets
 * fixed in one of them**, and this project has shipped that exact outcome.
 *
 * # ⛔ What lives here and what does not
 *
 * Here: the arithmetic — the header, the bounds on shape, the accumulation, the
 * completeness. ⚠ **Not here: who is allowed to send it, what a refusal is
 * called, or what happens afterwards.** Those differ between the two — a project
 * may come only from the peer whose code the producer pasted, a take only from
 * the peer whose project this machine took — and folding them together would
 * make one policy for two questions. The callers keep their own wording and
 * their own consequences; only the mechanism is shared.
 *
 * # ⚠ Everything is bounded before anything is kept
 *
 * This is the only state in the protocol that spans envelopes, which makes it
 * the only place a peer can make this machine remember something. Every limit
 * is checked on the way in, and the caller turns each one into a strike.
 */

/**
 * ⚠ **`n` fields where the last one is the rest** — the shape `splitn` has in
 * Rust, and the shape `String.split` does **not**: that would cut a project's
 * JSON at every newline it happens to contain.
 *
 * Returns `null` when there are fewer than `n` fields.
 */
export function splitAtMost(text: string, n: number): string[] | null {
  const parts: string[] = [];
  let at = 0;
  for (let field = 0; field < n - 1; field += 1) {
    const next = text.indexOf('\n', at);
    if (next < 0) return null;
    parts.push(text.slice(at, next));
    at = next + 1;
  }
  parts.push(text.slice(at));
  return parts;
}

/** How many `\n`-separated fields a piece's body carries. */
const PIECE_FIELDS = 4;

/** ⛔ A piece's header, once it has been read and found to be one. */
export interface Piece {
  /** The transfer this piece belongs to. Random per transfer at the sender. */
  readonly id: string;
  /** Where it goes, `0 <= index < count`. */
  readonly index: number;
  /** How many pieces the whole transfer has. */
  readonly count: number;
  /** The payload. */
  readonly body: string;
}

/**
 * ⛔ **Reads a piece, or answers `null` because it is not one.**
 *
 * ⚠ Every field is checked: a missing one, a non-integer, a count outside
 * `1..=maxPieces`, an index outside its own count. ▶ A caller turns `null` into
 * a strike — a peer that cannot say where a piece goes is not mid-transfer, it
 * is doing something else.
 */
export function readPiece(body: string, maxPieces: number): Piece | null {
  const parts = splitAtMost(body, PIECE_FIELDS);
  if (parts === null) return null;
  const [id = '', rawIndex = '', rawCount = '', piece = ''] = parts;
  if (id === '' || rawIndex === '' || rawCount === '') return null;
  const index = Number(rawIndex);
  const count = Number(rawCount);
  if (!Number.isInteger(index) || !Number.isInteger(count)) return null;
  if (count < 1 || count > maxPieces) return null;
  if (index < 0 || index >= count) return null;
  return { id, index, count, body: piece };
}

/**
 * ⛔ **Cuts `text` into the bodies [`readPiece`] reads back**, in order.
 *
 * ⚠ **Always at least one**, so an empty transfer still arrives and completes
 * rather than never starting. ⚠ **Yielded one at a time**, so a caller sending
 * a long take holds the text and one piece, never every piece at once.
 */
export function* writePieces(id: string, text: string, pieceChars: number): Generator<string> {
  const count = Math.max(1, Math.ceil(text.length / pieceChars));
  for (let index = 0; index < count; index += 1) {
    const piece = text.slice(index * pieceChars, (index + 1) * pieceChars);
    yield `${id}\n${index}\n${count}\n${piece}`;
  }
}

/** What absorbing one piece did. */
export type Absorbed =
  /** Kept, and more are expected. */
  | { readonly done: false; readonly refused: null }
  /** Kept, and that was the last of them. */
  | { readonly done: true; readonly refused: null; readonly text: string }
  /**
   * ⛔ Refused, and the transfer is over. `changedLength` means the sender's own
   * count moved mid-transfer; `tooBig` means the whole exceeded its ceiling.
   */
  | { readonly done: false; readonly refused: 'changedLength' | 'tooBig' };

const MORE: Absorbed = { done: false, refused: null };

/**
 * ⛔ **One transfer, being assembled.**
 *
 * ⚠ A new id, or a different sender, means the caller builds a new one: an
 * interrupted transfer is not one to keep half of.
 */
export class Assembly<Peer> {
  /** Who is sending it. The caller checks that this is somebody it will accept. */
  readonly from: Peer;
  /** Which transfer this is. */
  readonly id: string;

  readonly #count: number;
  readonly #maxChars: number;
  /**
   * ⚠ `fill` makes it dense. `#have` is what completeness is actually read
   * from, but a sparse array is a trap for the next reader too.
   */
  readonly #pieces: (string | undefined)[];
  #have = 0;
  #chars = 0;

  constructor(from: Peer, piece: Piece, maxChars: number) {
    this.from = from;
    this.id = piece.id;
    this.#count = piece.count;
    this.#maxChars = maxChars;
    this.#pieces = new Array<string | undefined>(piece.count).fill(undefined);
  }

  /** Whether this piece belongs to the transfer already in flight. */
  continues(from: Peer, piece: Piece): boolean {
    return this.from === from && this.id === piece.id;
  }

  /**
   * ⛔ **Takes one piece in.**
   *
   * ⚠ **A repeated index REPLACES rather than adds, and its old size comes off
   * the total first** — otherwise one index sent for ever would pass every bound
   * while growing without limit. That is the shape of the defect, and it is now
   * written once.
   */
  absorb(piece: Piece): Absorbed {
    if (piece.count !== this.#count) return { done: false, refused: 'changedLength' };

    const before = this.#pieces[piece.index];
    this.#chars -= before?.length ?? 0;
    if (before === undefined) this.#have += 1;
    this.#pieces[piece.index] = piece.body;
    this.#chars += piece.body.length;

    if (this.#chars > this.#maxChars) return { done: false, refused: 'tooBig' };
    if (this.#have < this.#count) return MORE;
    return { done: true, refused: null, text: this.#pieces.join('') };
  }
}
