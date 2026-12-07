/**
 * ⛔ **A refusal a store kept, said — one helper for the Lessons panel and the Listen dialog**
 * (425.2). There were two (`LessonsPanel`' `useSaid` and `listen/keys.ts`' `problemOf`), and for
 * a key no catalogue held they said two different things: the panel that the bridge refused, the
 * dialog that *nothing answered* — which is untrue of a refusal, an answer the bridge did send.
 *
 * - the bridge's own sentence (the `score` namespace), else Wavelyne's own (`translation`), its
 *   placeholders filled — and one the refusal does not carry read as nothing, never `{{reason}}`;
 * - ⛔ a key neither holds: that the bridge refused it (`score:bridge.refused`), never the key;
 * - ⛔ its `args` are values only, handed to the sentence and never as `t`'s options — the rule
 *   `lib/refusal.ts` keeps (Phase M4's review, 398.2 T6): no value switches the language.
 */

import { beforeAll, describe, expect, it } from 'vitest';

import i18n from '../../i18n';
import { problemOf } from './said';

describe('a refusal, said (Handscore’s toast; 425.2: one helper)', () => {
  beforeAll(async () => {
    await i18n.changeLanguage('en');
  });

  it('says the bridge’s own sentence, its placeholders filled or emptied', () => {
    expect(problemOf({ key: 'listen.failed', args: { reason: 'no device' } }, i18n)).toBe(
      'The input could not be opened: no device',
    );
    expect(problemOf({ key: 'bridge.badArgs', args: { command: 'listen_set' } }, i18n)).toBe(
      'Freally Wavelyne could not understand how it was asked to do listen_set.',
    );
    expect(problemOf({ key: 'bridge.unavailable', args: { command: 'lessons_enter' } }, i18n)).toBe(
      'Freally Wavelyne could not be asked to do lessons_enter: nothing answered.',
    );
    // ⚠ A placeholder the refusal does not carry reads as nothing, never as `{{reason}}`.
    expect(problemOf({ key: 'listen.failed' }, i18n)).toBe('The input could not be opened: ');
  });

  it('says a refusal only Wavelyne’s own catalogue holds', () => {
    expect(problemOf({ key: 'trackLock.refused', args: { name: 'Bass' } }, i18n)).toBe(
      'Bass is locked — unlock it to change its notes or clips',
    );
  });

  it('⛔ says the bridge refused a key no catalogue holds — never that nothing answered', () => {
    expect(problemOf({ key: 'listen.somethingNew', args: { command: 'listen_open' } }, i18n)).toBe(
      'Freally Wavelyne could not do listen_open: ',
    );
  });

  it('⛔ hands the refusal’s values to the sentence, never as options', () => {
    expect(
      problemOf(
        { key: 'bridge.refused', args: { command: 'lessons_exit', reason: 'busy', lng: 'ar' } },
        i18n,
      ),
    ).toBe('Freally Wavelyne could not do lessons_exit: busy');
  });
});
