import { expect, test } from '@playwright/test';

/**
 * ⛔⛔ **SWITCHING A CAMERA ON AND OFF RENEGOTIATES NOTHING** — TASK-109A.
 *
 * # ⛔⛔ THE DEFECT THIS EXISTS TO MAKE IMPOSSIBLE
 *
 * ▶ **There is no renegotiation path in this product and there never was.** A
 * search over `src/` finds `negotiationneeded` nowhere: `settle` sets a remote
 * answer **once** with no branch for a later offer, `Room.reach` returns early
 * for a peer it already holds, and `takeOffer` builds a **brand new**
 * `RTCPeerConnection`.
 *
 * ⛔ So the obvious way to write "turn the camera on" — `addTrack` when the
 * button is pressed — fires `negotiationneeded`, **nothing listens**, and not
 * one byte reaches the wire. ⚠ **The camera light comes on and the peer sees
 * nothing**, which is the worst possible symptom: the sender has positive
 * evidence it is working.
 *
 * ▶ TASK-109A's answer is to declare all three transceivers `sendrecv` in the
 * very first offer and only ever `replaceTrack` afterwards. ✅ `replaceTrack` on
 * a transceiver that already permits sending needs no renegotiation at all.
 *
 * # ⚠ WHAT THIS DRIVES, AND WHY IT IS NOT THE MODULE
 *
 * ⛔ **The room's own code cannot be reached from here.** Playwright drives the
 * built front end with no Tauri backend, so no room forms and no `Half` is ever
 * constructed — and exporting `peer.ts` onto `window` for a test would be a
 * backdoor that exists only to be measured.
 *
 * ⚠ So this runs **the exact sequence `peer.ts` runs**, in the same real
 * Chromium the rest of the suite uses, against real fake devices from the
 * project's `launchOptions`. ▶ It proves the *technique* carries a camera on and
 * off with zero renegotiations — and the second case below proves the one line
 * that is easiest to leave out actually matters, by removing it and watching the
 * answerer go mute.
 */

import { openApp } from './support';

test.describe('media needs no renegotiation', () => {
  test('⛔⛔ a camera goes on, off and on again with ZERO renegotiations', async ({ page }) => {
    await openApp(page);

    const counted = await page.evaluate(async () => {
      const host = new RTCPeerConnection();
      const guest = new RTCPeerConnection();

      // ⚠ Counted from before anything is declared, so the initial negotiation
      // is inside the number too — and then asserted to be exactly one.
      let renegotiations = 0;
      host.addEventListener('negotiationneeded', () => {
        renegotiations += 1;
      });

      // ▶ `peer.ts`'s `offerTo`, line for line: the channel, then all three
      // transceivers `sendrecv`, then the offer.
      host.createDataChannel('wavelyne');
      const voice = host.addTransceiver('audio', { direction: 'sendrecv' });
      const camera = host.addTransceiver('video', { direction: 'sendrecv' });
      host.addTransceiver('video', { direction: 'sendrecv' });

      await host.setLocalDescription(await host.createOffer());
      await guest.setRemoteDescription(host.localDescription as RTCSessionDescription);
      // ▶ `answerFor`'s `recoverMedia`: every transceiver the remote description
      // created defaults to `recvonly`, and this is the line that opens them.
      for (const transceiver of guest.getTransceivers()) transceiver.direction = 'sendrecv';
      await guest.setLocalDescription(await guest.createAnswer());
      await host.setRemoteDescription(guest.localDescription as RTCSessionDescription);

      const afterNegotiation = renegotiations;

      // ⛔ **ON, OFF, ON.** Three switches of a real camera track.
      const stream = await navigator.mediaDevices.getUserMedia({ video: true, audio: true });
      const [videoTrack] = stream.getVideoTracks();
      const [audioTrack] = stream.getAudioTracks();

      await camera.sender.replaceTrack(videoTrack ?? null);
      await voice.sender.replaceTrack(audioTrack ?? null);
      await camera.sender.replaceTrack(null);
      await camera.sender.replaceTrack(videoTrack ?? null);

      // ⚠ `negotiationneeded` is fired on a microtask, so a synchronous read
      // here would pass over a renegotiation that was already queued.
      await new Promise((resolve) => setTimeout(resolve, 500));

      const total = renegotiations;
      for (const track of stream.getTracks()) track.stop();
      host.close();
      guest.close();
      return { afterNegotiation, total, sentSomething: camera.sender.track !== null };
    });

    // ⚠ Exactly one, for the connection itself. Zero would mean the fixture
    // never negotiated at all and the number below would be meaningless.
    expect(
      counted.afterNegotiation,
      'the initial negotiation should have happened exactly once',
    ).toBe(1);

    // ⛔⛔ **THE ASSERTION.** Any increase means somebody replaced `replaceTrack`
    // with `addTrack`, and in this product that is a camera nobody receives.
    expect(
      counted.total,
      'switching tracks renegotiated — in this product nothing listens for that, so the far side would see nothing',
    ).toBe(counted.afterNegotiation);

    expect(counted.sentSomething, 'the fixture never actually sent a track').toBe(true);
  });

  test('⛔⛔ without the sendrecv line the answerer can NEVER send — the negative control', async ({
    page,
  }) => {
    await openApp(page);

    // ▶ **This is the whole reason `recoverMedia` exists.** ⚠ A transceiver
    // created by `setRemoteDescription` defaults to `recvonly`, and
    // `replaceTrack` on it **succeeds** — it just never puts anything on the
    // wire, with no error anywhere. ⛔ The joiner sees the host's camera, the
    // host sees nothing, and both sides look correct.
    const direction = await page.evaluate(async () => {
      const host = new RTCPeerConnection();
      const guest = new RTCPeerConnection();

      host.createDataChannel('wavelyne');
      host.addTransceiver('video', { direction: 'sendrecv' });
      await host.setLocalDescription(await host.createOffer());
      await guest.setRemoteDescription(host.localDescription as RTCSessionDescription);

      // ⛔ Deliberately NOT setting direction — the omission under test.
      const [received] = guest.getTransceivers();
      const before = received?.direction ?? 'none';

      await guest.setLocalDescription(await guest.createAnswer());
      const answer = guest.localDescription?.sdp ?? '';

      host.close();
      guest.close();
      return { before, answer };
    });

    expect(
      direction.before,
      'a transceiver created by setRemoteDescription should default to recvonly — if this ever changes, recoverMedia is no longer load-bearing and its comment is wrong',
    ).toBe('recvonly');

    // ⛔ And the SDP is where it becomes permanent: the answer says `recvonly`,
    // so the host will never even try to send. That is what `recoverMedia`
    // prevents, and it must happen before `createAnswer`.
    expect(
      direction.answer,
      'the answer should carry recvonly, which is exactly what makes this side permanently mute',
    ).toContain('a=recvonly');
  });
});
