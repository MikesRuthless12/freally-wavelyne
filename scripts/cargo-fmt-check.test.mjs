import { describe, expect, it } from 'vitest';

import { packagesOf } from './cargo-fmt-check.mjs';

describe('cargo-fmt-check: one package at a time (425.4)', () => {
  it('checks every workspace member and nothing else, in a stable order', () => {
    const metadata = {
      workspace_members: ['b 0.1.0 (path+file:///b)', 'a 0.1.0 (path+file:///a)'],
      packages: [
        { id: 'a 0.1.0 (path+file:///a)', name: 'wavelyne-a' },
        {
          id: 'serde 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)',
          name: 'serde',
        },
        { id: 'b 0.1.0 (path+file:///b)', name: 'wavelyne-b' },
      ],
    };
    expect(packagesOf(metadata)).toEqual(['wavelyne-a', 'wavelyne-b']);
  });
});
