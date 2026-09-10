/**
 * ⛔⛔ **WHAT THIS PROJECT NEEDS AND YOU HAVE NOT GOT** — TASK-106B.
 *
 * ▶ **Owner's rule, 2026-09-07:** *"they can use their own sample packs from
 * their own cpu, but they cannot cross the network and download each other's
 * samples"*. Wavelyne is not a way to move sample packs between machines, so a
 * collaborator who does not own a pack has clips that cannot play.
 *
 * ⚠ **This list is the whole reason that is acceptable.** A silent clip with no
 * explanation is the only way the rule can actually hurt somebody: the producer
 * would think the app was broken. Told the pack and the file, they can get it
 * the way they would have anyway — from the other producer over Discord, or by
 * buying it.
 *
 * ⛔ It says nothing about samples that resolved. Those simply play, and a list
 * of them would be noise over the short list that needs action.
 */

import { useTranslation } from 'react-i18next';

import type { Wanted } from '../../bindings/Wanted';

/** ⚠ Bounded. A project can want hundreds; a panel cannot show hundreds. */
export const MOST_SHOWN = 20;

export function Needed({ wanted }: { readonly wanted: readonly Wanted[] }) {
  const { t } = useTranslation();
  if (wanted.length === 0) return null;

  const shown = wanted.slice(0, MOST_SHOWN);
  const more = wanted.length - shown.length;

  return (
    <section className="wavelyne-room-needed" data-testid="room-needed">
      {/*
        ⚠ **The number is rendered beside the sentence, not inside it.** A
        `{{count}}` would put every catalogue on i18next's plural rules, and
        Arabic alone has six categories — six strings, in eighteen languages, for
        a number that reads perfectly well on its own.
      */}
      <h3 className="wavelyne-room-needed-title">
        {t('room.needsSamples')}{' '}
        <span className="wavelyne-room-needed-count">{wanted.length}</span>
      </h3>
      {/*
        ⚠ **Said once, at the top, rather than per row.** A producer needs to
        know that this is a licence boundary and not a failure — otherwise the
        obvious reading is that the transfer went wrong.
      */}
      <p className="wavelyne-room-needed-why">{t('room.needsWhy')}</p>
      <ul className="wavelyne-room-needed-list">
        {shown.map((each, at) => (
          <li
            // ⚠ The index, because a `Wanted` has no id and two host recordings
            // both called "Take 1" produce the same pack/file pair. ▶ Found by
            // review: React silently keeps one of a duplicate key's rows.
            key={`${at}:${each.pack ?? ''}/${each.file}`}
            className="wavelyne-room-needed-row"
            data-state={each.nearby === null ? 'absent' : 'different'}
          >
            <span className="wavelyne-room-needed-file">{each.file}</span>
            {each.pack === null ? null : (
              <span className="wavelyne-room-needed-pack">{each.pack}</span>
            )}
            {/*
              ⛔ **A near miss is worth its own sentence.** A file of that name
              IS here and its audio is not the same — a different release, or a
              different bit depth. ⚠ Wavelyne does not substitute it, because that
              would change the record without saying so; but a producer who is
              not told it exists will hunt for a file they already have.
            */}
            {each.nearby === null ? null : (
              <span className="wavelyne-room-needed-near" title={each.nearby}>
                {t('room.needsDifferent')}
              </span>
            )}
          </li>
        ))}
      </ul>
      {more > 0 ? (
        <p className="wavelyne-room-needed-more">{t('room.needsMore', { more })}</p>
      ) : null}
    </section>
  );
}
