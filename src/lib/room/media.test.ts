/**
 * ⛔⛔ **THE THREE FACTS, AND WHICH ONE EXPLAINS THE OTHERS** — PRE-9.5-PROBE.
 *
 * ⚠ **What this can and cannot answer.** It proves the *reading* is right — that
 * each fact is read independently, that a missing secure context is reported as
 * the cause rather than as its symptom, and that nothing throws when a global is
 * absent. ⛔ **It cannot answer what an installed macOS build actually says**;
 * only that build can, which is why `scripts/probe-webview.mjs` exists and why
 * two rows in `Live-To-Do.md` are still `☐`.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import { mediaGap, mediaSupport } from './media';

/** Puts the three globals into a named state and gives back the undo. */
function environment(patch: {
  secure?: boolean;
  mediaDevices?: boolean;
  webrtc?: boolean;
}): () => void {
  const undo: Array<() => void> = [];

  if (patch.secure !== undefined) {
    const had = window.isSecureContext;
    Object.defineProperty(window, 'isSecureContext', {
      value: patch.secure,
      configurable: true,
    });
    undo.push(() => {
      Object.defineProperty(window, 'isSecureContext', { value: had, configurable: true });
    });
  }

  if (patch.mediaDevices !== undefined) {
    const had = Object.getOwnPropertyDescriptor(navigator, 'mediaDevices');
    Object.defineProperty(navigator, 'mediaDevices', {
      // ⚠ `undefined` and not `null`: that is what a webview outside a secure
      // context really leaves there, and `null` would pass a `typeof` check.
      value: patch.mediaDevices ? { getUserMedia: () => Promise.resolve() } : undefined,
      configurable: true,
    });
    undo.push(() => {
      if (had) Object.defineProperty(navigator, 'mediaDevices', had);
    });
  }

  if (patch.webrtc !== undefined) {
    const had = globalThis.RTCPeerConnection;
    if (patch.webrtc) {
      globalThis.RTCPeerConnection = class {} as unknown as typeof RTCPeerConnection;
    } else {
      // @ts-expect-error — deleting a global is the state under test.
      delete globalThis.RTCPeerConnection;
    }
    undo.push(() => {
      globalThis.RTCPeerConnection = had;
    });
  }

  return () => {
    for (const step of undo.reverse()) step();
  };
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('what the webview can do', () => {
  it('⛔ reads all three facts independently', () => {
    const undo = environment({ secure: true, mediaDevices: true, webrtc: true });
    expect(mediaSupport()).toEqual({ secureContext: true, mediaDevices: true, webrtc: true });
    undo();
  });

  it('⛔⛔ reports the SCHEME, not the symptom, when there is no secure context', () => {
    // ▶ The installed-macOS shape: a custom scheme WebKit does not trust, so the
    // webview withdraws `mediaDevices`. ⚠ Reporting `noMediaDevices` here would
    // send a producer to look for a webview without media support, when what is
    // wrong is how the application was packaged.
    const undo = environment({ secure: false, mediaDevices: false, webrtc: true });
    expect(mediaGap()).toBe('insecureContext');
    undo();
  });

  it('⛔ reports no media devices only when the context IS secure', () => {
    const undo = environment({ secure: true, mediaDevices: false, webrtc: true });
    expect(mediaGap()).toBe('noMediaDevices');
    undo();
  });

  it('⛔⛔ no WebRTC outranks everything — that is a PHASE 9 report', () => {
    // ▶ WebKitGTK ships with `enable-webrtc` off in many distribution builds and
    // wry sets neither it nor `enable-media-stream`. ⚠ On such a machine the
    // room's data channel — shipped in Phase 9 — never forms, and a message
    // about cameras would be answering a question nobody reached.
    const undo = environment({ secure: false, mediaDevices: false, webrtc: false });
    expect(mediaGap()).toBe('noWebrtc');
    undo();
  });

  it('⛔ says nothing at all when everything is there', () => {
    const undo = environment({ secure: true, mediaDevices: true, webrtc: true });
    expect(mediaGap()).toBeNull();
    undo();
  });

  it('⛔ never throws when a global is simply absent', () => {
    // ⚠ The room's existing catch arms would swallow a throw into a generic
    // "problem", which is the silence this module exists to break.
    const undo = environment({ secure: false, mediaDevices: false, webrtc: false });
    expect(() => mediaSupport()).not.toThrow();
    undo();
  });
});
