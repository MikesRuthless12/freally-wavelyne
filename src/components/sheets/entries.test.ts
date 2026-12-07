/**
 * ⛔ The Sheets panel's sheets, in the tray's order (TASK-393/394, owner 2026-11-02): the full
 * score first, then every MIDI track that holds a note in the arrangement's order — one past the
 * bound among them, saying why — and a track's lead sheet (TASK-395): its own chords, or the first
 * other track's that strikes them, or none; a track with no notes says so.
 */
import { describe, expect, it } from 'vitest';

import type { SongMaps, TrackSheet } from '../../score/lib/bridge-types';
import type { SheetsData } from '../../sheets/data';
import { leadEntry, leadId, leadTrackOf, trayEntries } from './entries';

const MAPS: SongMaps = {
  ppq: 960,
  title: 'Song',
  tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
  metres: [{ tick: 0, numerator: 4, denominator: 4 }],
  keys: [{ tick: 0, root: 0, scale: 'major' }],
  markers: [],
};

const sheet = (name: string, symbols: [number, string][] = []): TrackSheet => ({
  name,
  family: 'keys',
  plays: 'melody',
  strings: 0,
  notes: [{ id: 0, startTick: 0, lenTicks: 960, pitch: 60, vel: 90, slideTo: null, slideMs: null }],
  fretted: null,
  frets: [],
  strokes: [],
  kit: null,
  symbols,
  lyrics: null,
});

const DATA: SheetsData = {
  song: { revision: 's1', maps: MAPS },
  tracks: [
    { trackId: 'vox', revision: 'r1', sheet: sheet('Vox'), tooMany: null },
    { trackId: 'keys', revision: 'r2', sheet: sheet('Keys', [[0, 'C']]), tooMany: null },
    { trackId: 'big', revision: 'r3', sheet: null, tooMany: { notes: 9000, most: 4096 } },
  ],
};

describe('the tray’s sheets (TASK-393)', () => {
  it('is the full score, then every track in the arrangement’s order', () => {
    const entries = trayEntries(DATA);
    expect(entries.map((e) => e.id)).toEqual(['score', 'vox', 'keys', 'big']);
    expect(entries[0]!.tracks.map((t) => t.trackId)).toEqual(['vox', 'keys']);
    expect(entries[3]!.tooMany).toEqual({ notes: 9000, most: 4096 });
    expect(entries[3]!.tracks).toEqual([]);
  });

  it('engraves again only what changed: a revision per sheet', () => {
    const before = trayEntries(DATA);
    const after = trayEntries({
      ...DATA,
      tracks: DATA.tracks.map((t) => (t.trackId === 'keys' ? { ...t, revision: 'r9' } : t)),
    });
    expect(after[1]!.revision).toBe(before[1]!.revision);
    expect(after[2]!.revision).not.toBe(before[2]!.revision);
    expect(after[0]!.revision).not.toBe(before[0]!.revision);
  });

  it('has nothing for a project with no MIDI track that holds a note', () => {
    expect(trayEntries({ song: DATA.song, tracks: [] })).toEqual([]);
  });
});

describe('a lead sheet (TASK-395)', () => {
  it('names its track by its id', () => {
    expect(leadTrackOf(leadId('vox'))).toBe('vox');
    expect(leadTrackOf('vox')).toBeNull();
  });

  it('takes the first other track’s chords where the melody strikes none', () => {
    const lead = leadEntry(DATA, 'vox');
    expect(lead.tracks.map((t) => t.trackId)).toEqual(['vox']);
    expect(lead.chords?.trackId).toBe('keys');
  });

  it('keeps a track’s own chords', () => {
    expect(leadEntry(DATA, 'keys').chords).toBeNull();
  });

  it('says a track with no notes has none to set — but not before anything is known', () => {
    expect(leadEntry(DATA, 'audio-vocal').noNotes).toBe(true);
    expect(leadEntry({ song: null, tracks: [] }, 'audio-vocal').noNotes).toBeUndefined();
    expect(leadEntry(DATA, 'big').tooMany).toEqual({ notes: 9000, most: 4096 });
  });
});
