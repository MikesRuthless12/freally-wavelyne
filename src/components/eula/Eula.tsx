/**
 * The first-run agreement — § F-27.
 *
 * ⛔⛔ **One EULA form: Freally File Manager's look** (TASK-679N; the owner, 2026-11-17: *"i want
 * all the EULA forms to be uniform across my apps like in "Freally File Manager", not all
 * different from one app to the other"*). The form is the fleet's kit (`src/eula-kit`, synced
 * from `Freally Bugs/eula-kit` and never edited here): one panel on the window's ground, the
 * title, the line under it, the agreement's Markdown in a box of its own, the hint, and Decline
 * and I Agree. What is this app's: the text, what Agree and Decline do, the words in its
 * locales, and the focus trap.
 *
 * ⛔ **Nothing works until the user chooses Agree.** No project opens, nothing plays, nothing
 * exports, nothing saves. It is full-window, above everything, and it has **no dismiss and no
 * `Esc`**: the two things every other modal in Wavelyne has, deliberately absent here.
 *
 * ⛔ **The text is `EULA.md`'s text**, the file the repository ships. Never a second copy.
 *
 * ⚠ *Decline* is not a penalty, so it is *Decline*, not *Decline & Quit*: the application stays
 * open and inert with the agreement reopenable (the kit's notice), and accepting later makes it
 * usable at once.
 *
 * ⚠ **I Agree waits for the end of the agreement**, and is pressable at once when the text is
 * shorter than its box (the kit's `atEnd`).
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { EulaForm, EulaNotice } from '../../eula-kit/react/eula-react.js';
import { EULA_TEXT, acceptEula, declineEula } from '../../state/eula';
import { focusableIn, useModalKeys, useModalSound } from '../motion/useModal';

export function Eula({
  review = false,
  onClose,
}: {
  /**
   * Reading it again from Settings → About rather than being asked to agree.
   *
   * ⚠ The same component, because the *text* must be the same text.
   */
  review?: boolean;
  onClose?: () => void;
}) {
  const { t } = useTranslation();
  const [declined, setDeclined] = useState(false);
  // ⛔ **`onClose` only in review mode.** `Esc` closes the agreement when it is being read
  // again; § F-27's first-run gate has the focus trap and no way out.
  const keys = useModalKeys<HTMLDivElement>(true, review ? onClose : undefined);
  // ⛔ Its interface sounds: the review opens with `modal.open`; the first-run gate is there when
  // the window opens and only closes with a sound, once agreed to.
  useModalSound(true, review);

  // ⛔⛔ CRB18: **the card changes, so focus has to be put back inside it** (Decline swaps the
  // form for the notice, and Read it again swaps it back).
  const dialog = keys.ref;
  useEffect(() => {
    const element = dialog.current;
    if (element !== null) (focusableIn(element)[0] ?? element).focus();
  }, [dialog, declined]);

  if (declined && !review) {
    return (
      <EulaNotice
        title={t('eula.declinedTitle')}
        body={t('eula.declinedBody')}
        action={t('eula.readAgain')}
        onAction={() => {
          setDeclined(false);
        }}
        panelRef={keys.ref}
        onKeyDown={keys.onKeyDown}
      />
    );
  }

  return (
    <EulaForm
      words={{
        title: t('eula.title'),
        intro: t('eula.intro'),
        scrollHint: t('eula.scrollToEnd'),
        thanks: t('eula.readIt'),
        agree: t('eula.agree'),
        decline: t('eula.decline'),
        close: t('settings.close'),
      }}
      text={EULA_TEXT}
      review={review}
      onClose={onClose}
      onAgree={() => {
        acceptEula();
      }}
      onDecline={() => {
        declineEula();
        setDeclined(true);
      }}
      panelRef={keys.ref}
      onKeyDown={keys.onKeyDown}
    />
  );
}
