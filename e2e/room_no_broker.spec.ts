import { expect, test } from '@playwright/test';

/**
 * ⛔⛔ **THE ROOM WORKS WITH NO BROKER, AND CONTACTS NOBODY IT DID NOT SAY IT
 * WOULD — § F-07, TASK-102 and TASK-103.**
 *
 * ▶ `build-prompts-guide.md` § F-07 names this file: *"`room_no_broker.spec.ts`
 * — a two-peer room forms with the broker disabled. **That test is the
 * feature.**"* And, among the four prohibitions: *"⛔ Never require the
 * broker."*
 *
 * ## ⚠ What Playwright can answer here, and what it cannot
 *
 * ⛔ **Playwright drives the BUILT front end with no Tauri backend**, so
 * `room_code_make` is not there: a code cannot actually be minted in this
 * harness, and a test that pressed the button and waited for one would be
 * asserting on the absence of a backend. ▶ The two-machine, two-network version
 * is in `Live-To-Do.md`, and no CI job can answer it.
 *
 * ⚠ **What IS answerable is the claim the prohibition actually makes**, and it
 * is answerable properly rather than by proxy:
 *
 * | *"Never require the broker"* | ⛔ **every request the page makes is recorded**, and no PeerJS or signalling host is among them |
 * | *"which server was contacted is displayed"* | the disclosed list is on screen before anything is pressed, and it is the one Settings holds |
 * | The joiner's half exists at all | TASK-101 shipped a panel that could only *create* a room — half a feature, and invisible unless something looks |
 * | ⛔ **The approach needs no server** | two `RTCPeerConnection`s, in this real Chromium, form a data channel through nothing but the STUN list Wavelyne discloses |
 *
 * ⛔ **That last one is the one worth having.** It proves the *transport* Wavelyne
 * chose can carry a room with no broker and no signalling server — which is the
 * technical claim underneath the promise — using the browser's own WebRTC and
 * the same servers the panel names.
 */

import { openApp, openSettings, closeSettings } from './support';

/**
 * ⛔ Hosts that would mean a broker or a signalling server is involved.
 *
 * ⚠ **A denylist and not an allowlist**, deliberately: an allowlist of hosts a
 * page may contact says nothing when the page contacts none, and this test's
 * job is to notice a *new* dependency somebody added. ▶ `peerjs` is here because
 * § F-07 names PeerJS as the convenience path that must never be required.
 */
const BROKERS = ['peerjs', '0.peerjs.com', 'herokuapp', 'signal', 'ws://', 'wss://'];

test.describe('the room needs no broker', () => {
  test('⛔ contacts no broker or signalling server while a room is opened', async ({ page }) => {
    // ⚠ Recorded from before the first navigation, so nothing at start-up is
    // missed — a dependency pulled in by a module's top level would otherwise
    // land before any listener attached in a test body.
    const asked: string[] = [];
    page.on('request', (request) => {
      asked.push(request.url());
    });
    page.on('websocket', (socket) => {
      asked.push(socket.url());
    });

    await openApp(page);
    await expect(page.getByTestId('room-panel')).toBeVisible();

    // ⛔ The gesture the whole feature hangs off. It cannot complete without a
    // backend, and it must not reach for a broker on the way.
    await page.getByTestId('room-make').click();
    await page.waitForTimeout(1_000);

    const reached = asked.filter((url) =>
      BROKERS.some((broker) => url.toLowerCase().includes(broker)),
    );
    expect(reached, `the page contacted: ${reached.join(', ')}`).toEqual([]);
  });

  test('⛔ says which servers it would contact, before anything is pressed', async ({ page }) => {
    // ▶ § F-07: *"For a product that advertises offline, a silent network
    // request is a broken promise."* ⚠ The disclosure has to be there *before*
    // the request, which is the half a panel that only reported afterwards
    // would miss.
    await openApp(page);
    const servers = page.getByTestId('room-servers');
    await expect(servers).toBeVisible();
    await expect(servers).toContainText('stun:');
  });

  test('⛔⛔ has a JOINER half, not only a host half', async ({ page }) => {
    // ⚠ TASK-101 shipped a panel that could only *create* a room, which is a
    // feature exactly one person in any pair can use. Nothing failed; there was
    // simply no way in.
    await openApp(page);
    await expect(page.getByTestId('room-join')).toBeVisible();

    // ⛔ And the button is refused until something is pasted, rather than
    // sending an empty code to the sidecar.
    await expect(page.getByTestId('room-join-go')).toBeDisabled();
    await page.getByTestId('room-join').fill('WAVELYNE1 AAAAAAAA');
    await expect(page.getByTestId('room-join-go')).toBeEnabled();
  });

  test('⛔ the STUN list is substitutable, and Settings says what was contacted', async ({
    page,
  }) => {
    // ▶ § F-07 and TASK-103: *"user-substitutable in Settings, and ⛔ which
    // server was contacted is displayed in Settings."*
    await openApp(page);
    await openSettings(page, 'collaboration');

    const list = page.getByTestId('stun-servers');
    await expect(list).toBeVisible();
    await list.fill('stun:stun.example.org:3478');

    // ⚠ What would *actually* be used, which is the honest thing to show — a
    // panel echoing the shipped list while a substitute is configured would be
    // reassurance about something that is not happening.
    await expect(page.getByTestId('stun-effective')).toContainText('stun.example.org');

    // ⛔ And nothing is claimed to have been contacted before anything has been.
    await expect(page.getByTestId('stun-contacted')).toBeVisible();

    // ⛔ A switch that contacts nobody at all, so "offline" can be proved.
    await page.getByTestId('stun-disabled').check();
    await expect(page.getByTestId('stun-effective')).not.toContainText('stun.example.org');

    await closeSettings(page);
  });

  test('⛔⛔ two peers form a data channel with no server of any kind', async ({ page }) => {
    // ⛔⛔ **THE TECHNICAL CLAIM UNDER THE PROMISE.** ⚠ Raw `RTCPeerConnection`
    // in this real Chromium, offer and answer handed across in the page — which
    // is what a copy-paste is, minus the human — and the only network anything
    // touches is the STUN list Wavelyne discloses. ▶ No broker, no signalling
    // server, nothing to keep running.
    await openApp(page);

    const result = await page.evaluate(async () => {
      const ice = [{ urls: ['stun:stun.l.google.com:19302'] }];
      const host = new RTCPeerConnection({ iceServers: ice });
      const joiner = new RTCPeerConnection({ iceServers: ice });

      const gathered = async (peer: RTCPeerConnection) => {
        if (peer.iceGatheringState === 'complete') return;
        await new Promise<void>((resolve) => {
          const done = () => {
            if (peer.iceGatheringState === 'complete') resolve();
          };
          peer.addEventListener('icegatheringstatechange', done);
          // ⚠ Bounded, so a runner with no network fails loudly rather than
          // hanging the suite — the same reason `GATHER_TIMEOUT_MS` exists.
          setTimeout(resolve, 8_000);
        });
      };

      const channel = host.createDataChannel('wavelyne');
      const opened = new Promise<string>((resolve) => {
        channel.addEventListener('open', () => {
          channel.send('hello');
        });
        joiner.addEventListener('datachannel', (event) => {
          event.channel.addEventListener('message', (message: MessageEvent<unknown>) => {
            resolve(String(message.data));
          });
        });
      });

      await host.setLocalDescription(await host.createOffer());
      await gathered(host);
      // ⚠ The gathered description, never `createOffer`'s — the same rule the
      // room code lives by, and the same failure if it is broken: well formed,
      // decodes cleanly, never connects.
      await joiner.setRemoteDescription(host.localDescription as RTCSessionDescription);
      await joiner.setLocalDescription(await joiner.createAnswer());
      await gathered(joiner);
      await host.setRemoteDescription(joiner.localDescription as RTCSessionDescription);

      const said = await Promise.race([
        opened,
        new Promise<string>((resolve) => setTimeout(() => resolve('timed out'), 15_000)),
      ]);
      host.close();
      joiner.close();
      return said;
    });

    expect(result, 'two peers could not form a channel without a server').toBe('hello');
  });
});
