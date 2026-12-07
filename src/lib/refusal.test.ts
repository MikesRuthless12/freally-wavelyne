/**
 * ⛔⛔ **A REFUSAL SAID IN THE PRODUCER'S LANGUAGE** — Phase M4's code review (398.2 T6, R6's TS
 * half).
 *
 * ▶ The lock's refusal (`ApplyError::Locked`) was an English sentence shown untranslated in 17
 * languages. It now reaches the page as the score bridge's `BridgeError` shape, compact JSON
 * (`{"key":"trackLock.refused","args":{"name":"Bass"}}`), and **one place** says it: the door every
 * shown refusal comes through (`callBackendResult`), so every editing command's refusal — a
 * commit, Undo/Redo, the Record press, a file dropped on a locked track — is said in the
 * producer's language. A plain sentence is shown as it is.
 *
 * ⚠ Watched failing: the refusal came out as the raw JSON.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../i18n';
import { commitSeam } from '../state/commit';
import { callBackendResult } from './backend';
import { refusalText } from './refusal';

const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: unknown) => Promise<unknown>>(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const LOCKED = '{"key":"trackLock.refused","args":{"name":"Bass"}}';

beforeEach(async () => {
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  invoke.mockReset();
  await i18n.changeLanguage('en');
});
afterEach(async () => {
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  await i18n.changeLanguage('en');
});

describe('⛔⛔ a keyed refusal, said', () => {
  it('⛔ comes out of the one door as the sentence, in the producer’s language', async () => {
    invoke.mockRejectedValue(LOCKED);
    expect((await callBackendResult('arrangement_edit', {})).error).toBe(
      'Bass is locked — unlock it to change its notes or clips',
    );
    await i18n.changeLanguage('de');
    expect((await callBackendResult('arrangement_edit', {})).error).toBe(
      'Bass ist gesperrt – entsperre die Spur, um ihre Noten oder Clips zu ändern',
    );
  });

  it('⛔ reaches the surface a refused commit is shown on', async () => {
    invoke.mockRejectedValue(LOCKED);
    const refuse = vi.fn();
    expect(await commitSeam('arrangement_edit', {}, refuse)).toBe(false);
    expect(refuse).toHaveBeenCalledWith('Bass is locked — unlock it to change its notes or clips');
  });

  it('a plain sentence is shown as it is', async () => {
    invoke.mockRejectedValue('nothing is armed');
    expect((await callBackendResult('transport_toggle_record')).error).toBe('nothing is armed');
    expect(refusalText('nothing is armed')).toBe('nothing is armed');
  });

  it('⚠ anything not quite the shape is shown as it is, never half said', () => {
    for (const raw of [
      '{not json',
      '{"key":"trackLock.refused"}',
      '{"key":"trackLock.refused","args":["Bass"]}',
      '{"key":7,"args":{}}',
      // ⚠ A key the catalogues do not have: its raw words beat a bare key.
      '{"key":"nobody.knows","args":{"name":"Bass"}}',
      '[1,2]',
      'null',
    ]) {
      expect(refusalText(raw), raw).toBe(raw);
    }
  });

  it('⚠ a name is a value, never more of the sentence', () => {
    // i18next's own options and nesting have no way in through a name a peer gave a track.
    const name = '$t(trackLock.lock) {{name}}';
    expect(
      refusalText(JSON.stringify({ key: 'trackLock.refused', args: { name, lng: 'de' } })),
    ).toBe(`${name} is locked — unlock it to change its notes or clips`);
  });
});
