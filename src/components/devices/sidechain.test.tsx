/**
 * ⛔⛔ **SIDECHAIN FROM, ON THE CARD OF A PLUGIN THAT CAN HEAR ONE** —
 * TASK-361H.
 *
 * ▶ Freally Takelight, Wavelyne's stock vocal chain, hears the key for its
 * *Auto Key* from the beat on its side-chain input, and nothing on the page
 * could name the beat. The card now can — but only where it means something:
 * a picker on a reverb with no side-chain input would be a control that can
 * only fail, which this project refuses everywhere.
 *
 * ⚠ **The plugin's own answer decides**: `card.sidechain` is filled from the
 * running plugin's layout, never guessed from its name.
 */

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Profiler } from 'react';
import { describe, expect, it, vi } from 'vitest';

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { DeviceCard } from '../../bindings/DeviceCard';
import '../../i18n';
import { PLUGIN_DRAG_GROUP } from '../../lib/pointerDrag';
import { useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { DeviceCardView, type SidechainChoice } from './DeviceCard';
import { DeviceRack } from './DeviceRack';

vi.mock('../../lib/backend', () => ({
  callBackend: () => Promise.resolve(undefined),
  callBackendResult: () => Promise.resolve({}),
  hasBackend: () => true,
}));

const ID = '33333333-3333-4333-8333-333333333333';
const BEAT = '44444444-4444-4444-8444-444444444444';
const BASS = '55555555-5555-4555-8555-555555555555';

/** A running hosted plugin with a side-chain input — Takelight's card. */
function card(over: Partial<DeviceCard> = {}): DeviceCard {
  return {
    id: ID,
    name: 'Freally Takelight',
    vendor: 'Freally',
    badge: 'CLAP',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    group: null,
    face: { visual: 'none', width: 'normal', headline: 0 },
    knobs: [],
    sidechain: true,
    ...over,
  };
}

/** The card, with a key picker reading `from` and offering the beat and the bass. */
function show(over: Partial<DeviceCard> = {}, from: string | null = null) {
  const onChange = vi.fn();
  const sidechain: SidechainChoice = {
    from,
    sources: [
      { trackId: BEAT, name: 'Beat' },
      { trackId: BASS, name: 'Bass' },
    ],
    onChange,
  };
  render(
    <DeviceCardView
      card={card(over)}
      index={0}
      reorder={{ group: PLUGIN_DRAG_GROUP }}
      dragging={false}
      onBypass={vi.fn()}
      onRemove={vi.fn()}
      onOpenEditor={vi.fn()}
      onReload={vi.fn()}
      onLocate={vi.fn()}
      onParam={vi.fn()}
      sidechain={sidechain}
    />,
  );
  return onChange;
}

describe('⛔ Sidechain from', () => {
  it('⛔ is on a running plugin that has a side-chain input, naming every other track', () => {
    show();
    const picker = screen.getByTestId(`device-sidechain-${ID}`);
    expect(picker).toHaveAccessibleName('Sidechain source for Freally Takelight');
    const options = Array.from(picker.querySelectorAll('option')).map((option) => option.text);
    expect(options).toEqual(['None', 'Beat', 'Bass']);
    expect(screen.getByText('Sidechain from')).toBeInTheDocument();
  });

  it('⛔ picking a track keys the plugin from it, and None stops', async () => {
    const user = userEvent.setup();
    const onChange = show({}, BEAT);
    const picker = screen.getByTestId(`device-sidechain-${ID}`);
    expect(picker).toHaveValue(BEAT);
    await user.selectOptions(picker, BASS);
    expect(onChange).toHaveBeenLastCalledWith(BASS);
    await user.selectOptions(picker, '');
    expect(onChange).toHaveBeenLastCalledWith(null);
  });

  // ⚠ As Rust sends each one (`DeviceCard.sidechain`): a missing plugin and a
  // stock device are not running plugins, so neither carries the flag at all.
  it.each([
    ['a plugin with no side-chain input', { sidechain: false }],
    ['a plugin not running here, whose layout nobody has read', { sidechain: undefined }],
    ['a missing plugin', { missing: true, sidechain: undefined }],
    ['one of Wavelyne’s own devices', { badge: 'STOCK', sidechain: undefined }],
  ])('⚠ is not on %s', (_name, over) => {
    show(over as Partial<DeviceCard>);
    expect(screen.queryByTestId(`device-sidechain-${ID}`)).toBeNull();
  });

  it('⚠ says what it hears and why a muted track still keys it', () => {
    show();
    const label = screen.getByTestId(`device-sidechain-${ID}`).closest('label');
    expect(label?.getAttribute('title')).toMatch(/before its fader/);
  });

  // ⛔ TASK-416: Wavelyne Ducker is the first of Wavelyne's own devices with a
  // side-chain input, and Rust says so on its card (`sidechain: true`).
  it('⛔ is on Wavelyne Ducker, one of Wavelyne’s own with a side-chain input', () => {
    show({ badge: 'STOCK', name: 'Wavelyne Ducker', vendor: '', sidechain: true }, BEAT);
    const picker = screen.getByTestId(`device-sidechain-${ID}`);
    expect(picker).toHaveAccessibleName('Sidechain source for Wavelyne Ducker');
    expect(picker).toHaveValue(BEAT);
  });
});

/** The card with its key's track deleted (`RackView.keyGone`), or not. */
function showGone(gone: boolean, over: Partial<DeviceCard> = {}, sources = [BASS_SOURCE]) {
  const onChange = vi.fn();
  render(
    <DeviceCardView
      card={card({ badge: 'STOCK', name: 'Wavelyne Ducker', vendor: '', ...over })}
      index={0}
      reorder={{ group: PLUGIN_DRAG_GROUP }}
      dragging={false}
      onBypass={vi.fn()}
      onRemove={vi.fn()}
      onOpenEditor={vi.fn()}
      onReload={vi.fn()}
      onLocate={vi.fn()}
      onParam={vi.fn()}
      sidechain={{
        from: null,
        sources,
        onChange,
        gone,
      }}
    />,
  );
  return onChange;
}

const BASS_SOURCE = { trackId: BASS, name: 'Bass' };

describe('⛔ a key whose track was deleted (TASK-416)', () => {
  it('⛔ is said on the card, beside a picker to choose again', () => {
    showGone(true);
    const note = screen.getByTestId(`device-key-gone-${ID}`);
    expect(note).toHaveTextContent(/has been deleted/);
    expect(note).toHaveTextContent(/passes untouched/);
    expect(note).toHaveAttribute('role', 'status');
    // The picker stays, so the producer can choose another track.
    expect(screen.getByTestId(`device-sidechain-${ID}`)).toBeInTheDocument();
  });

  it('⛔⛔ the picker says the key is a deleted track, and None clears it (425.2, F2R9)', async () => {
    // ▶ Rust sends no `keyFrom` for a key whose track is gone, so the picker showed *None* — and
    // choosing *None*, already shown, changed nothing: no change event, nothing sent, the track
    // still naming a track the project no longer has, with no way to clear it but another track.
    const user = userEvent.setup();
    const onChange = showGone(true);
    const picker = screen.getByTestId<HTMLSelectElement>(`device-sidechain-${ID}`);
    expect(picker.value, '⛔ None shown, as though nobody had chosen a key').not.toBe('');
    expect(picker.selectedOptions[0]?.text).toBe('A deleted track');
    const options = Array.from(picker.querySelectorAll('option')).map((option) => option.text);
    expect(options).toEqual(['None', 'A deleted track', 'Bass']);
    await user.selectOptions(picker, '');
    expect(onChange).toHaveBeenLastCalledWith(null);
    // ⚠ Another track still keys it from that one.
    await user.selectOptions(picker, BASS);
    expect(onChange).toHaveBeenLastCalledWith(BASS);
  });

  it('⛔ with no other track left, the picker is still there to clear the key', async () => {
    const user = userEvent.setup();
    const onChange = showGone(true, {}, []);
    const picker = screen.getByTestId(`device-sidechain-${ID}`);
    await user.selectOptions(picker, '');
    expect(onChange).toHaveBeenLastCalledWith(null);
  });

  it('⚠ the deleted track is no choice: picking it sends nothing', async () => {
    const user = userEvent.setup();
    const onChange = showGone(true);
    const picker = screen.getByTestId<HTMLSelectElement>(`device-sidechain-${ID}`);
    await user.selectOptions(picker, BASS);
    onChange.mockClear();
    await user.selectOptions(picker, picker.querySelectorAll('option')[1]!);
    expect(onChange).not.toHaveBeenCalled();
  });

  it('⚠ a key that is there offers no deleted track', () => {
    showGone(false);
    const picker = screen.getByTestId(`device-sidechain-${ID}`);
    const options = Array.from(picker.querySelectorAll('option')).map((option) => option.text);
    expect(options).toEqual(['None', 'Bass']);
  });

  it('⚠ is not said while the key is there', () => {
    showGone(false);
    expect(screen.queryByTestId(`device-key-gone-${ID}`)).toBeNull();
  });

  it('⚠ is not said on a device that cannot hear a key', () => {
    showGone(true, { sidechain: false });
    expect(screen.queryByTestId(`device-key-gone-${ID}`)).toBeNull();
  });
});

/** A mixer strip for track `trackId`, at gain `gainDb`. */
function strip(id: number, trackId: string | null, name: string, gainDb = 0): ChannelStrip {
  return {
    id,
    trackId,
    parentId: null,
    name,
    kind: 'audio',
    gainDb,
    pan: 0,
    mute: false,
    solo: false,
    audible: true,
    meter: null,
    input: null,
    monitor: false,
    armed: false,
    notesFrom: null,
  };
}

describe('⛔⛔ the rack, beside a mixer that moves (M2’s /simplify, 2026-10-30)', () => {
  it('⛔⛔ a fader move anywhere does not re-render the rack; a renamed track does', () => {
    // ▶ The rack read every strip to name the tracks a key can come from, and
    // the strips are replaced on every gain, pan or mute — so every card and
    // knob in the rack re-rendered on every fader frame, a peer's included.
    const VOCAL = '66666666-6666-4666-8666-666666666666';
    useMixer.setState({
      selected: VOCAL,
      strips: [strip(0, null, 'Master'), strip(1, VOCAL, 'Vocal'), strip(2, BEAT, 'Beat')],
    });
    useRack.setState({
      view: {
        track: VOCAL,
        cards: [card()],
        totalLatencySamples: 0,
        totalLatencyMs: 0,
        collapsed: false,
        groups: [],
        drops: [],
      },
      collapsed: false,
      refusal: undefined,
    });
    const commits = vi.fn();
    render(
      <Profiler id="rack" onRender={commits}>
        <DeviceRack />
      </Profiler>,
    );
    const options = () =>
      Array.from(screen.getByTestId(`device-sidechain-${ID}`).querySelectorAll('option')).map(
        (option) => option.text,
      );
    expect(options()).toEqual(['None', 'Beat']);
    commits.mockClear();

    act(() => {
      useMixer.setState({
        strips: [
          strip(0, null, 'Master'),
          strip(1, VOCAL, 'Vocal', -6),
          strip(2, BEAT, 'Beat', -3),
        ],
      });
    });
    expect(commits, 'a fader move re-rendered the rack').not.toHaveBeenCalled();

    act(() => {
      useMixer.setState({
        strips: [
          strip(0, null, 'Master'),
          strip(1, VOCAL, 'Vocal', -6),
          strip(2, BEAT, 'Drums', -3),
        ],
      });
    });
    expect(options()).toEqual(['None', 'Drums']);
  });
});
