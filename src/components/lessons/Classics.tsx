/**
 * ⛔⛔ **THE CLASSICS AND THE PASSAGES** — Phase M5, TASK-408 (Handscore's PRD FR-037; its
 * `ModePicker`' Classics and Passages at `7949472`): the public-domain songs to learn, searchable by
 * title or composer, each card its own notes, its credit and year; and the passages the hands
 * play. Each opens **as lesson material or as a project** (`score/state/classics.ts`).
 *
 * ⛔ **No Re-Dream key** (owner, 2026-11-04): there is no generator in Wavelyne. ⛔ A classic's
 * melody stays with it: **only its chords may be dragged out**, and the shelf says so.
 */

import { memo, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ClassicInfo, FixtureInfo } from '../../score/lib/bridge-types';
import { invoke } from '../../score/lib/ipc';
import { openFromShelf, type Shelf } from '../../score/state/classics';
import { HardButton } from '../hardware/HardButton';
import { folded } from './said';

/**
 * A song's notes as a small piano roll: time across, pitch up — one path for all of them (a shelf
 * of sixty rolls is sixty elements, not thousands), and drawn once (its notes never change).
 */
const PianoRoll = memo(function PianoRoll({
  notes,
  loopTicks,
}: Pick<FixtureInfo, 'notes' | 'loopTicks'>) {
  const path = useMemo(() => {
    let low = Infinity;
    let high = -Infinity;
    for (const [, , pitch] of notes) {
      low = Math.min(low, pitch);
      high = Math.max(high, pitch);
    }
    const rows = Number.isFinite(low) ? high - low + 3 : 3;
    const min = loopTicks / 400;
    const d = notes
      .map(([start, length, pitch]) => {
        const y = rows - 1 - (pitch - low + 1);
        return `M${String(start)} ${String(y)}h${String(Math.max(length - min, min))}v0.8H${String(start)}z`;
      })
      .join('');
    return { d, rows };
  }, [notes, loopTicks]);
  return (
    <svg
      className="wavelyne-lessons-roll"
      viewBox={`0 0 ${String(Math.max(1, loopTicks))} ${String(path.rows)}`}
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <path d={path.d} />
    </svg>
  );
});

/**
 * A shelf's cards, asked of the bridge once as the shelf shows (`classics_list`, `fixtures_list`):
 * none until they come, and none if nothing answers.
 */
function useShelf<T>(command: string): T[] {
  const [cards, setCards] = useState<T[]>([]);
  useEffect(() => {
    let live = true;
    void invoke<T[]>(command)
      .then((list) => {
        if (live) setCards(list);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [command]);
  return cards;
}

/** A song's card: its notes, its name (and credit), marked when on stage, and how it opens. */
function SongCard({
  song,
  name,
  credit,
  id,
  shelf,
}: {
  song: Pick<FixtureInfo, 'notes' | 'loopTicks' | 'current'>;
  name: string;
  credit?: string;
  id: string;
  shelf: Shelf;
}) {
  const { t } = useTranslation();
  return (
    <li
      className="wavelyne-lessons-card"
      aria-current={song.current ? 'true' : undefined}
      data-testid={`picker-${shelf}-${id}`}
    >
      <PianoRoll notes={song.notes} loopTicks={song.loopTicks} />
      <span className="wavelyne-lessons-card-name">{name}</span>
      {credit !== undefined && <span className="wavelyne-lessons-level">{credit}</span>}
      {song.current && <span className="wavelyne-lessons-level">{t('score:picker.current')}</span>}
      <div className="wavelyne-lessons-keys">
        <HardButton
          primary
          data-testid={`picker-lesson-${id}`}
          onClick={() => void openFromShelf(shelf, id, 'lesson')}
        >
          {t('lessonsPanel.openLesson')}
        </HardButton>
        <HardButton
          data-testid={`picker-project-${id}`}
          onClick={() => void openFromShelf(shelf, id, 'project')}
        >
          {t('lessonsPanel.openProject')}
        </HardButton>
      </div>
    </li>
  );
}

/** The classics: a search, then each card its notes, its credit and year. */
function ClassicsShelf() {
  const { t } = useTranslation();
  const cards = useShelf<ClassicInfo>('classics_list');
  const [query, setQuery] = useState('');

  // Each card's title and composer, folded for search once, not each keystroke.
  const searchable = useMemo(
    () => cards.map((card) => ({ card, text: folded(`${card.title} ${card.credit}`) })),
    [cards],
  );
  const wanted = folded(query.trim());
  const shown = wanted ? searchable.filter((c) => c.text.includes(wanted)) : searchable;

  return (
    <section className="wavelyne-lessons-section" aria-label={t('score:mode.classics')}>
      <h4 className="wavelyne-lessons-heading">{t('score:mode.classics')}</h4>
      {/* ⛔ The bridge's rule, said where the classics are picked. */}
      <p className="wavelyne-lessons-note" data-testid="picker-locked">
        {t('score:drag.classic')}
      </p>
      <input
        className="wavelyne-lessons-text"
        type="search"
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
        }}
        placeholder={t('score:mode.searchClassics')}
        aria-label={t('score:mode.searchClassics')}
        data-testid="picker-search"
      />
      {cards.length > 0 && shown.length === 0 && (
        <p className="wavelyne-lessons-note" role="status">
          {t('score:mode.noClassic')}
        </p>
      )}
      <ul className="wavelyne-lessons-cards" data-testid="picker-classics">
        {shown.map(({ card }) => (
          <SongCard
            key={card.id}
            song={card}
            name={card.title}
            credit={`${card.credit} · ${String(card.year)}`}
            id={card.id}
            shelf="classic"
          />
        ))}
      </ul>
    </section>
  );
}

/** The passages: each card its own notes. */
function PassagesShelf() {
  const { t } = useTranslation();
  const cards = useShelf<FixtureInfo>('fixtures_list');
  if (cards.length === 0) return null;
  return (
    <section className="wavelyne-lessons-section" aria-label={t('score:mode.passages')}>
      <h4 className="wavelyne-lessons-heading">{t('score:mode.passages')}</h4>
      <ul className="wavelyne-lessons-cards" data-testid="picker-passages">
        {cards.map((card) => (
          <SongCard
            key={card.id}
            song={card}
            name={t(`score:passage.${card.id}`, card.name)}
            id={card.id}
            shelf="passage"
          />
        ))}
      </ul>
    </section>
  );
}

export function Classics() {
  return (
    <div className="wavelyne-lessons-page" data-testid="picker">
      <ClassicsShelf />
      <PassagesShelf />
    </div>
  );
}
