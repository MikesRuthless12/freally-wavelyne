/**
 * ⛔ **Two windows agreeing** — TASK-063A, FR-008.
 *
 * ⛔ **This is the file that can fail when the feature is a lie.** A detached
 * mixer that draws faders is easy; a detached mixer that draws the faders as
 * they are *now* is the requirement, and everything between the two is invisible
 * on screen. So each case here drives ONE window and asserts on what the OTHER
 * one did about it.
 *
 * ⛔ **The channel is the METER SNAPSHOT, not a Tauri event**, and that is the
 * decision these tests are built around. An event needs
 * `core:event:allow-listen` — this product's first capability grant — and
 * `src-tauri/src/main.rs` argues at length for keeping that surface at nothing.
 * ⚠ The event version was written, wired, unit-tested and green, and did
 * **nothing at all** in the built application; found by driving the shipped
 * binary at Phase Gate 5. What crosses is three counters, and a window whose
 * copy of one differs asks the seam for the detail.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { MeterSnapshot } from '../lib/meterBridge';
import type { ChannelStrip } from '../bindings/ChannelStrip';
import type { EditorView } from '../bindings/EditorView';
import type { SeamState } from '../bindings/SeamState';
import { resetEditorForTest, useEditor } from './editor';
import { resetPluginsForTest, useRack } from './plugins';
import { absorb, resetSeamForTest, seamSerial, useArrangement, useMixer, useProject } from './seam';
import { awayFromMask, resetPanelsForTest, takePanelMask, usePanels } from './panels';
import { DETACHABLE_IDS } from './preferences';
import { publishSnapshot, resetMetersForTest } from './meters';

import { idleSignals } from '../test/snapshot';

const asked: { name: string; args: Record<string, unknown> }[] = [];
/** What `attention` answers, per test. */
let attention: unknown = { selected: null, clip: null };
/** What a re-read of the seam answers, per test. */
let reread: SeamState | undefined;

vi.mock('../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    if (name === 'attention') return Promise.resolve(attention);
    if (name === 'arrangement_state' || name === 'mixer_state') return Promise.resolve(reread);
    // ⚠ The rack, as the backend answers it: the selected track's, with the open panel's device
    // on it. The open panel follows the rack (`followRackAndPanel`, the M12–M14 probe), and a
    // backend that answered no rack would leave it nothing to follow.
    if (name === 'device_rack') return Promise.resolve(rackOf(args.track));
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

/** ⚠ `device_rack`'s answer: `track-1` carries `device-1`; any other track is gone. */
function rackOf(track: unknown): unknown {
  return track === 'track-1'
    ? { track, cards: [{ id: 'device-1' }], groups: [], drops: [] }
    : { track: null, cards: [], groups: [], drops: [] };
}

/** A seam answer with a given serial. ⚠ Only the fields `absorb` reads. */
function seam(serial: number, name = 'Kick'): SeamState {
  return {
    serial,
    summary: { name, dirty: false } as SeamState['summary'],
    arrangement: { tracks: [] } as unknown as SeamState['arrangement'],
    mixer: { strips: [] },
  };
}

/** A snapshot carrying the three counters and nothing else. */
function snapshot(signals: Partial<MeterSnapshot['signals']> = {}): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: { position: 0, state: 'stopped', xruns: 0, seconds: 0, countIn: 0 },
    signals: idleSignals({ ...signals }),
  };
}

/**
 * Lets every awaited chain in a handler settle. ⚠ Eight turns: the open panel's follow reads the
 * rack before it asks for the panel, a few turns deeper than the editor's.
 */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 8; turn += 1) await Promise.resolve();
}

/** ⚠ An editor and a device panel open, as a producer would have them — IT1. */
function openSomething(): void {
  useEditor.setState({ view: { clip: 'clip-1' } as unknown as EditorView });
  // ⚠ The rack is the selected track's, as it always is on screen.
  useMixer.setState({ selected: 'track-1' });
  useRack.setState({
    panelFor: 'device-1',
    view: { ...useRack.getState().view, track: 'track-1' },
  });
}

describe('two windows agreeing', () => {
  beforeEach(() => {
    asked.length = 0;
    attention = { selected: null, clip: null };
    reread = undefined;
    resetSeamForTest();
    resetPanelsForTest();
    resetMetersForTest();
    useProject.setState({ summary: undefined });
    useMixer.setState({ strips: [], selected: null, loaded: false, problem: undefined });
    useArrangement.setState({ view: undefined, problem: undefined });
    resetEditorForTest();
    resetPluginsForTest();
    useRack.setState({ panel: undefined, panelFor: undefined });
  });

  it('⛔ an edit made in another window is noticed and re-read', async () => {
    // ⛔ **The bug FR-008 would otherwise ship.** Each webview has its own
    // stores; without the counter a detached mixer shows the faders as they
    // stood when it was opened, for ever, and looks completely normal.
    const { connectWindows } = await import('./windows');
    const stop = connectWindows(undefined);
    asked.length = 0;
    reread = { ...seam(7), mixer: { strips: [{ id: 1, name: 'Kick' } as ChannelStrip] } };

    publishSnapshot(snapshot({ seam: 7 }));
    await settle();
    expect(asked.some((call) => call.name === 'arrangement_state')).toBe(true);
    // ⚠ **The rack arrives on that same answer.** `arrangement_state` and
    // `mixer_state` are one `seam_state` in Rust, so the mixer is re-read
    // without a second call — and it is the strips landing that says so.
    expect(useMixer.getState().strips).toHaveLength(1);
    stop();
  });

  it('⚠ and it is re-read ONCE per edit, not once per frame', async () => {
    // ⚠ Rust bumps the counter before it builds the reply, so several snapshots
    // can see this window behind before the first re-read lands. Each used to
    // start another full re-read — four calls a frame, in every window.
    const { connectWindows } = await import('./windows');
    const stop = connectWindows(undefined);
    asked.length = 0;

    publishSnapshot(snapshot({ seam: 7 }));
    publishSnapshot(snapshot({ seam: 7 }));
    publishSnapshot(snapshot({ seam: 7 }));
    await settle();
    expect(asked.filter((call) => call.name === 'arrangement_state')).toHaveLength(1);
    stop();
  });

  it('⚠ and the window that MADE the edit does not re-read', async () => {
    // ⚠ It absorbed the reply already. A window that re-read on its own edits
    // would ask the seam twice for every gesture a producer makes.
    const { connectWindows } = await import('./windows');
    absorb(seam(7));
    const stop = connectWindows(undefined);
    asked.length = 0;

    publishSnapshot(snapshot({ seam: 7 }));
    await settle();
    expect(asked.every((call) => call.name !== 'arrangement_state')).toBe(true);
    stop();
  });

  it('⛔ a session nobody has edited still loads', () => {
    // ⛔ **Serial ZERO is a real answer, not "nothing".** The serial counts
    // edits, so a fresh project answers with `0` — and a guard written as
    // `serial <= 0` drops it, which means the arrangement never loads at all.
    // ⚠ Found by driving the shipped binary at Phase Gate 5: every window came
    // up with six empty regions and no explanation anywhere.
    absorb(seam(0, 'Untitled'));
    expect(useProject.getState().summary?.name).toBe('Untitled');
    expect(useMixer.getState().loaded).toBe(true);
  });

  it('⛔ an answer that arrives out of order is DROPPED', () => {
    // ⛔ A reply and a prompted re-read travel on different paths with no
    // ordering between them. A window that took the older one last would draw a
    // fader back where it used to be.
    absorb(seam(2, 'Newer'));
    absorb(seam(1, 'Older'));
    expect(useProject.getState().summary?.name).toBe('Newer');
    expect(seamSerial()).toBe(2);
  });

  it('⚠ and the next genuinely newer answer is still taken', () => {
    absorb(seam(2, 'Newer'));
    absorb(seam(1, 'Older'));
    absorb(seam(3, 'Newest'));
    expect(useProject.getState().summary?.name).toBe('Newest');
  });

  it('⚠ an answer with no serial at all is refused rather than trusted', () => {
    // ⚠ Without the shape check it would compare `undefined <= newest` as
    // `false` and be absorbed every time — the ordering guard silently doing
    // nothing.
    const malformed = { summary: { name: 'X' }, arrangement: {}, mixer: { strips: [] } };
    absorb(malformed as unknown as SeamState);
    expect(useProject.getState().summary).toBeUndefined();
    expect(useMixer.getState().problem).not.toBeUndefined();
  });

  it('⛔ the panel mask says which regions are out', () => {
    // ⛔ A bit per region, in `DETACHABLE_IDS` order. The frame must not draw a
    // second copy of a panel that is already on the other display.
    const away = awayFromMask(0b0000_0100);
    DETACHABLE_IDS.forEach((id, at) => {
      expect(away[id]).toBe(at === 2);
    });

    // ⚠ **And the arrangement's own bit.** ⛔ It stopped being the last one in
    // TASK-119, when `prompter` was appended after it — and this assertion went
    // red for exactly that, which is the gate doing its job. It is read by name
    // now rather than by "the end of the list", so the next region appended
    // cannot quietly take the check away from the timeline.
    const timeline = awayFromMask(1 << DETACHABLE_IDS.indexOf('arrangement'));
    expect(timeline.arrangement).toBe(true);
    expect(timeline.mixer).toBe(false);

    // ⛔ **And the LAST bit is still read**, whichever region holds it — the
    // half of the old assertion that was actually about the mask rather than
    // about the arrangement. A `DETACHABLE_IDS` that stopped one short of
    // `window.rs`'s list would leave a region that can be detached and can never
    // be reported as out.
    const last = DETACHABLE_IDS[DETACHABLE_IDS.length - 1] ?? 'prompter';
    expect(awayFromMask(1 << (DETACHABLE_IDS.length - 1))[last]).toBe(true);
  });

  it('⛔ the mask bit order is the same on both sides', () => {
    // ⛔ **Mirrored by hand, so mirrored under test.** The bit for a region is
    // its index in `DETACHABLE` on the Rust side and in `DETACHABLE_IDS` here;
    // there is no generator holding them together, so a region inserted in one
    // order and not the other would put the mixer's bit on the editor — and the
    // symptom is a panel that vanishes from the wrong place.
    //
    // ⚠ **`DETACHABLE_IDS`, not `PANEL_IDS`, since 2026-09-02.** The arrangement
    // detaches and cannot be hidden, so the two lists are different lengths on
    // purpose — and this gate reads the one the mask is actually built from.
    const source = readFileSync(
      join(__dirname, '../../crates/wavelyne-app/src/window.rs'),
      'utf8',
    );
    const listed = /pub const DETACHABLE: \[&str; \d+\] = \[([^\]]*)\]/.exec(source);
    expect(listed, 'DETACHABLE is gone from window.rs').not.toBeNull();
    const order = (listed?.[1] ?? '')
      .split(',')
      .map((one) => one.trim().replace(/"/g, ''))
      .filter((one) => one.length > 0);
    expect(order).toEqual([...DETACHABLE_IDS]);
  });

  it('⚠ an unchanged mask does not touch the store', () => {
    // ⚠ It arrives sixty times a second and three modules subscribe to it.
    takePanelMask(0);
    const before = usePanels.getState().away;
    takePanelMask(0);
    expect(usePanels.getState().away).toBe(before);
  });

  it('⛔ selecting a track tells the other windows', async () => {
    // ⛔ Owner's rule, 2026-08-26: the track selected in the mixer is the track
    // selected in the arrangement, *"so if you go to record you don't record
    // into a track you didn't expect"*. A detached mixer is one of those
    // surfaces, so the rule has to cross the window boundary.
    const { selectStrip } = await import('./mixer');
    selectStrip('track-7');
    await settle();
    const sent = asked.find((call) => call.name === 'set_attention');
    expect(sent?.args.selected).toBe('track-7');
  });

  it('⛔ a window told about a selection does NOT tell everybody back', async () => {
    // ⛔ A window that shared what it was just told would put two windows in a
    // round with no end to it.
    const { connectWindows } = await import('./windows');
    const stop = connectWindows(undefined);
    attention = { selected: 'track-9', clip: null };

    publishSnapshot(snapshot({ attention: 1 }));
    await settle();
    expect(useMixer.getState().selected).toBe('track-9');
    expect(asked.every((call) => call.name !== 'set_attention')).toBe(true);
    stop();
  });

  it('⛔ double-clicking a clip tells the other windows which clip', async () => {
    // ⛔ If the editor is out on a second display, that is the window a
    // double-click has to reach — otherwise detaching the editor detaches it
    // from the one gesture that fills it.
    const { openEditorFor } = await import('../components/editors/routing');
    await openEditorFor({ id: 'clip-3', content: 'midi' });
    await settle();
    const sent = asked.find((call) => call.name === 'set_attention');
    expect((sent?.args.clip as { id: string } | undefined)?.id).toBe('clip-3');
  });

  it('⛔ and the window it reaches does not send it back', async () => {
    const { openEditorFor } = await import('../components/editors/routing');
    asked.length = 0;
    await openEditorFor({ id: 'clip-3', content: 'midi' }, false);
    await settle();
    expect(asked.every((call) => call.name !== 'set_attention')).toBe(true);
  });

  it('⛔ a peer’s edit re-reads the open editor and the open device panel — IT1', async () => {
    // ▶ CRA1/CRA9: the roll, the audio editor and a device's panel were read
    // when opened and after their OWN gestures, and after nothing else — so an
    // undo, a redo or a peer's edit left them drawing the project as it was.
    const { connectWindows } = await import('./windows');
    const stop = connectWindows(undefined);
    openSomething();
    asked.length = 0;

    absorb(seam(8), false);
    await settle();

    expect(asked.map((call) => call.name)).toContain('editor_view');
    expect(asked.map((call) => call.name)).toContain('device_panel');
    stop();
  });

  it('⚠ a gesture of this window’s own — a fader — re-reads neither', async () => {
    // ⚠ The knob path already carries its own panel, and a device panel read
    // per fader move is the freeze the owner reported on 2026-09-06.
    const { connectWindows } = await import('./windows');
    const stop = connectWindows(undefined);
    openSomething();
    asked.length = 0;

    absorb(seam(9));
    await settle();

    expect(asked.map((call) => call.name)).not.toContain('editor_view');
    expect(asked.map((call) => call.name)).not.toContain('device_panel');
    stop();
  });

  it('⛔ an edit made in another window re-reads them too', async () => {
    const { connectWindows } = await import('./windows');
    const stop = connectWindows(undefined);
    openSomething();
    asked.length = 0;

    publishSnapshot(snapshot({ seam: 7 }));
    await settle();

    expect(asked.map((call) => call.name)).toContain('editor_view');
    expect(asked.map((call) => call.name)).toContain('device_panel');
    stop();
  });

  it('⛔ an undo re-reads them', async () => {
    const { connectWindows } = await import('./windows');
    const { undo } = await import('./project');
    const stop = connectWindows(undefined);
    openSomething();
    const { callBackendResult } = await import('../lib/backend');
    vi.mocked(callBackendResult).mockImplementationOnce((name: string) => {
      asked.push({ name, args: {} });
      return Promise.resolve({ value: seam(11) });
    });
    asked.length = 0;

    await undo();
    await settle();

    expect(asked.map((call) => call.name)).toContain('editor_view');
    stop();
  });

  it('⚠ a window that disconnected stops following', async () => {
    const { connectWindows } = await import('./windows');
    connectWindows(undefined)();
    openSomething();
    asked.length = 0;

    absorb(seam(12), false);
    await settle();

    expect(asked.map((call) => call.name)).not.toContain('editor_view');
  });

  it('⚠ what crosses is what the routing rule needs, not just an id', async () => {
    // ⚠ The rule decides which editor opens from the clip's kind and whether its
    // track is a drum kit. A window given only an id would have to ask — a
    // second round trip, and a second chance for two windows to route the same
    // clip differently.
    const { openEditorFor } = await import('../components/editors/routing');
    await openEditorFor({ id: 'clip-4', content: 'midi', drumKit: true });
    await settle();
    const sent = asked.find((call) => call.name === 'set_attention');
    expect(sent?.args.clip).toEqual({ id: 'clip-4', content: 'midi', drumKit: true });
  });
});
