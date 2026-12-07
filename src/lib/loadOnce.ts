/**
 * ⛔ **A LAZY DOOR: LOADED ONCE, AND A FAILED LOAD ASKED AGAIN** — the stage's (`stage/open.ts`), the
 * engraver's (`sheets/open.ts`) and the dictionary's (`lyrics/dictionary.ts`), one rule (Phase M4's
 * `/simplify`, REUSE#21).
 *
 * `load` is called the first time the door is asked, and every later asking shares that load —
 * unless it failed (the chunk could not be read), which is not kept: the next asking tries again.
 * ⚠ Pass the `import()` written out in an arrow (`loadOnce(() => import('./x'))`): the build reads
 * its path there and gives it a chunk of its own.
 */
export function loadOnce<T>(load: () => Promise<T>): () => Promise<T> {
  let loading: Promise<T> | null = null;
  return () => {
    if (loading === null) {
      const pending = load();
      loading = pending;
      pending.catch(() => {
        if (loading === pending) loading = null;
      });
    }
    return loading;
  };
}
