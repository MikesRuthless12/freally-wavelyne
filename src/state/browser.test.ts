/**
 * ⛔ **The browser's store: what it forgets, and which answer it keeps.**
 *
 * ▶ Both cases here were found by reading, 2026-09-24, and neither had a test:
 *
 * - `forgetFolder` compared paths with a bare `startsWith`, so forgetting
 *   `D:\Samples` also purged every trail entry into `D:\Samples 2` — a folder the
 *   producer had not touched.
 * - `load` took whichever reply arrived LAST, so a slow listing of the folder a
 *   producer had already clicked away from painted over the one they were in.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then(
      (value) => ({ value }),
      (error: unknown) => ({ error: String(error) }),
    ),
  hasBackend: () => true,
}));

import type { BrowseListing } from '../bindings/BrowseListing';
import type { Destination } from '../components/explorer/navigation';

import { forgetFolder, go, goBack, resetBrowserForTest, useBrowser, viewOf } from './browser';

/** A listing of `path`, with one file in it so two listings can be told apart. */
function listingOf(path: string): BrowseListing {
  return { path, parent: null, entries: [], hasRoot: true };
}

/** A promise and the hand that settles it. */
function deferred<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
  resetBrowserForTest();
});

describe('forgetting a folder', () => {
  const trail = (paths: readonly string[]): readonly Destination[] => [
    { kind: 'categories' },
    ...paths.map((path): Destination => ({ kind: 'folder', path })),
  ];

  it.each([
    ['backslashes', 'D:\\Samples', ['D:\\Samples 2', 'D:\\Samples\\Kicks', 'D:\\Samples']],
    ['forward slashes', '/home/me/Samples', ['/home/me/Samples 2', '/home/me/Samples/Kicks']],
  ])(
    '⛔ with %s, keeps a sibling whose name merely starts the same',
    async (_label, forgotten, paths) => {
      useBrowser.setState({
        history: { entries: trail(paths), cursor: paths.length },
      });

      await forgetFolder(forgotten);

      const left = useBrowser
        .getState()
        .history.entries.flatMap((entry) => (entry.kind === 'folder' ? [entry.path] : []));
      // ⛔ The sibling survives; the folder and everything under it go.
      expect(left).toEqual([paths[0]]);
    },
  );

  it('⚠ forgets everything under a root that already ends in a separator', async () => {
    useBrowser.setState({
      history: { entries: trail(['D:\\', 'D:\\Kicks']), cursor: 2 },
    });

    await forgetFolder('D:\\');

    expect(useBrowser.getState().history.entries).toEqual([{ kind: 'categories' }]);
  });
});

describe('two listings in flight', () => {
  it('⛔ the folder the producer is in wins, whichever reply lands last', async () => {
    const slow = deferred<BrowseListing>();
    callBackend.mockImplementation((command: string, args?: Record<string, unknown>) => {
      if (command !== 'preview_browse') return Promise.resolve(undefined);
      return args?.path === 'D:\\Slow'
        ? slow.promise
        : Promise.resolve(listingOf(String(args?.path)));
    });

    const first = go({ kind: 'folder', path: 'D:\\Slow' });
    await go({ kind: 'folder', path: 'D:\\Fast' });
    expect(useBrowser.getState().listing.path).toBe('D:\\Fast');

    // ⛔ The listing of the folder they left arrives now, and must not paint.
    slow.resolve(listingOf('D:\\Slow'));
    await first;

    expect(useBrowser.getState().listing.path).toBe('D:\\Fast');
  });

  it('⚠ going back to Categories is not undone by a listing still in flight', async () => {
    const slow = deferred<BrowseListing>();
    callBackend.mockImplementation((command: string) =>
      command === 'preview_browse' ? slow.promise : Promise.resolve(undefined),
    );

    const pending = go({ kind: 'folder', path: 'D:\\Slow' });
    await goBack();
    slow.resolve(listingOf('D:\\Slow'));
    await pending;

    // ⚠ Categories draws no listing, and a folder the producer has left must not
    // put one back under it.
    expect(viewOf(useBrowser.getState())).toEqual({ kind: 'categories' });
    expect(useBrowser.getState().listing.path).toBe('');
  });
});
