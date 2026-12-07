import { describe, expect, it } from 'vitest';

import { STUN_SERVERS } from './peer';

/**
 * ⛔ The owner, 2026-12-03: nothing to pay for or renew, and *"not even
 * cloudflare"* (2026-11-30). The defaults are free public STUN servers that need
 * no account, more than one so a dead one does not break joining a room, and
 * never a relay (TURN), whose bandwidth would be billed.
 */
describe('the default STUN servers', () => {
  it("are free, need no account, and none is Cloudflare's", () => {
    expect(STUN_SERVERS.filter((server) => /cloudflare/i.test(server))).toEqual([]);
    expect(STUN_SERVERS.length).toBeGreaterThanOrEqual(2);
    for (const server of STUN_SERVERS) expect(server).toMatch(/^stun:/);
  });
});
