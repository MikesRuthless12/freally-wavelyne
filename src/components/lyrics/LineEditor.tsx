/**
 * ⛔⛔ **THE LYRIC LANE'S LINE EDITOR, WITH THE DICTIONARY** — TASK-395, FR-109
 * (Freally Handscore's lyrics box, FR-092, whose typing moved here: the lane is
 * the one place words are typed, owner 2026-11-02).
 *
 * A phone keyboard's typing (`lyrics/typing.ts`):
 *
 * - **Tab completes**: the rest of the likeliest word is shown after the caret,
 *   and Tab takes it;
 * - ⛔ **a word is corrected as it ends** (a space, punctuation, Enter), never
 *   mid-word, and ⛔ **only with the Spelling switch on** (owner, 2026-11-02:
 *   on in English, off in every other language, remembered per machine). A
 *   Backspace right after takes the correction back — and the word is then left
 *   alone for the rest of the line;
 * - **Shift+Tab or ✓ keeps a word** as typed, in this machine's `words.json`:
 *   never corrected again, known to completion. Shift+Tab is taken only while
 *   something is offered, so it still moves the focus back otherwise;
 * - a word with syllable marks (`Ma-ry`, `lamb_`) is offered completions but
 *   never corrected: its marks are the producer's syllables.
 *
 * ⚠ **The dictionary loads when an editor first opens** (`dictionary()`, an
 * `import()`): until it has, the field types as a plain one.
 *
 * ⛔ **Nothing changed, nothing sent** (CRB4, the lane's own rule): the line
 * goes to the model on blur or Enter, and only when its text moved — Rust's
 * `SetLine` drops a line's syllables, so a commit of the same words would wipe
 * its timing.
 *
 * ⛔⛔ **A change from elsewhere never takes the typing away** (398.2 T1): the
 * lane keys this editor by the line, not its words, so a peer's edit, an Undo
 * from the menu or an import reaches it as a new `initial`. ⚠ With nothing
 * typed the field simply shows the new words; with a draft, **the draft wins**
 * — it stays in the field, the notice under it says the line changed and to
 * what, and *Use the new words* takes them instead. Nothing is sent for it:
 * the draft goes on Enter or blur, as any typing does.
 */

import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import { dictionary, type Dictionary } from '../../lyrics/dictionary';
import {
  FINISHERS,
  finish,
  ghostFor,
  offersFor,
  take,
  undo,
  wordBefore,
  type Fix,
} from '../../lyrics/typing';
import { keepWord, useLyricWords, useSpelling } from '../../lyrics/words';

export interface LineEditorProps {
  /** The line's words as the sheet holds them. */
  initial: string;
  /** Sends the words, when they changed. */
  onCommit: (text: string) => void;
  /** What a screen reader calls the field. */
  label: string;
  /**
   * ⛔ TASK-408B: **unsent words this editor opens with** — a draft the lane kept
   * when its line was removed elsewhere, handed back when an Undo restores the
   * line. Sent on Enter or blur like any typing.
   */
  draft?: string | undefined;
  /** ⛔ TASK-408B: told the unsent words whenever they change (`null`: none). */
  onDraft?: ((draft: string | null) => void) | undefined;
}

export function LineEditor({ initial, onCommit, label, draft, onDraft }: LineEditorProps) {
  const { t, i18n } = useTranslation();
  const [text, setText] = useState(draft ?? initial);
  const [caret, setCaret] = useState((draft ?? initial).length);
  const [focused, setFocused] = useState(false);
  const [words, setWords] = useState<Dictionary | null>(null);
  const [fix, setFix] = useState<Fix | null>(null);
  // ⚠ The words a Backspace took a correction back from: left alone after.
  const [declined, setDeclined] = useState<ReadonlySet<string>>(new Set());
  const kept = useLyricWords((state) => state.kept);
  const spelling = useSpelling(i18n.language);
  const field = useRef<HTMLInputElement>(null);
  const mirror = useRef<HTMLSpanElement>(null);
  // Where the caret goes once the text a key wrote is on the page.
  const place = useRef<number | null>(null);
  /**
   * ⚠ The words the sheet holds as far as this field knows — the line's own, or
   * what it last sent — so a blur after an Enter sends nothing twice, and the
   * words sent coming back are not news.
   */
  const [sheet, setSheet] = useState(initial);
  /** The `initial` last seen: a new one is the line changed from elsewhere. */
  const [seen, setSeen] = useState(initial);
  /** ⛔ What the line changed to while a draft was in the field, to say so. */
  const [changed, setChanged] = useState<string | null>(null);

  if (initial !== seen) {
    setSeen(initial);
    if (initial !== sheet) {
      setSheet(initial);
      if (text === sheet) {
        // Nothing typed: the new words, simply.
        setText(initial);
        setCaret(initial.length);
        setChanged(null);
      } else {
        // ⛔ A draft: kept, and the change said.
        setChanged(initial);
      }
    }
  }

  // ⛔ TASK-408B: the lane keeps the unsent words when the line goes from under
  // the field, so an Undo can bring the line back with them.
  useEffect(() => {
    onDraft?.(text === sheet ? null : text);
  }, [onDraft, text, sheet]);
  useEffect(() => () => onDraft?.(null), [onDraft]);

  useEffect(() => {
    let live = true;
    void dictionary().then((loaded) => {
      if (live) setWords(loaded);
    });
    return () => {
      live = false;
    };
  }, []);

  useLayoutEffect(() => {
    if (place.current === null || !field.current) return;
    field.current.setSelectionRange(place.current, place.current);
    place.current = null;
  });

  const known = useMemo(() => new Set([...kept, ...declined]), [kept, declined]);
  const ghost = words && focused ? ghostFor(words, text, caret) : '';
  const offers = words && focused ? offersFor(words, known, text, caret) : null;
  const typing = wordBefore(text, caret);

  const write = (value: string, at: number) => {
    setText(value);
    setCaret(at);
    place.current = at;
  };

  const commit = (value: string) => {
    setChanged(null);
    if (value === sheet) return;
    setSheet(value);
    onCommit(value);
  };

  /** ⛔ The words the line changed to, in place of the draft: nothing to send. */
  const takeChanged = (words: string) => {
    setChanged(null);
    write(words, words.length);
    field.current?.focus();
  };

  /** Keep the word being typed as it is: remembered, never corrected. */
  const keep = (word: string) => {
    void keepWord(word);
  };

  const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
    const el = event.currentTarget;
    const at = el.selectionStart ?? text.length;
    const collapsed = at === (el.selectionEnd ?? at);
    if (event.key === 'Tab' && !event.shiftKey && ghost && collapsed) {
      event.preventDefault();
      write(text.slice(0, at) + ghost + text.slice(at), at + ghost.length);
      return;
    }
    if (event.key === 'Tab' && event.shiftKey && offers && collapsed) {
      event.preventDefault();
      keep(offers.word);
      return;
    }
    if (event.key === 'Backspace' && fix && collapsed) {
      const back = undo(text, at, fix);
      setFix(null);
      if (back) {
        event.preventDefault();
        setDeclined((was) => new Set([...was, fix.from.toLowerCase()]));
        write(back.text, back.caret);
        return;
      }
    }
    const finisher = FINISHERS[event.key];
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    if (event.key === 'Enter') {
      event.preventDefault();
      // ⛔ The word Enter ends is corrected too, then the line goes.
      const done = spelling && words && collapsed ? finish(words, known, text, at, '') : null;
      const value = done ? done.text : text;
      if (done) write(done.text, done.caret);
      setFix(null);
      commit(value);
      return;
    }
    if (finisher !== undefined && spelling && words && collapsed && plain) {
      const done = finish(words, known, text, at, finisher);
      if (done) {
        event.preventDefault();
        setFix(done.fix);
        write(done.text, done.caret);
        return;
      }
    }
    setFix(null);
  };

  return (
    <span className="wavelyne-lyric-editor" data-testid="lyric-editor">
      <span className="wavelyne-lyric-field">
        {/* ⚠ Under the text: the rest of the likeliest word, after the caret. */}
        <span className="wavelyne-lyric-mirror" ref={mirror} aria-hidden="true">
          <span className="wavelyne-lyric-mirror-typed">{text.slice(0, caret)}</span>
          <span className="wavelyne-lyric-ghost" data-testid="lyric-ghost">
            {ghost}
          </span>
        </span>
        <input
          ref={field}
          type="text"
          className="wavelyne-lyric-input"
          value={text}
          spellCheck={false}
          autoComplete="off"
          aria-label={label}
          data-tip={t('lyrics.typingHint')}
          data-testid="lyric-line-text"
          data-spelling={spelling}
          onChange={(event) => {
            write(event.target.value, event.target.selectionStart ?? event.target.value.length);
          }}
          onSelect={(event) => {
            setCaret(event.currentTarget.selectionStart ?? 0);
          }}
          onKeyDown={onKey}
          onFocus={() => {
            setFocused(true);
          }}
          onBlur={(event) => {
            setFocused(false);
            setFix(null);
            commit(event.target.value);
          }}
          onScroll={(event) => {
            if (mirror.current) mirror.current.scrollLeft = event.currentTarget.scrollLeft;
          }}
        />
      </span>
      {changed !== null && changed !== text && (
        <span
          className="wavelyne-lyric-changed"
          role="status"
          data-tip={t('lyrics.changedUnder', { text: changed })}
          data-testid="lyric-changed"
        >
          <span className="wavelyne-lyric-changed-text">
            {t('lyrics.changedUnder', { text: changed })}
          </span>
          <button
            type="button"
            className="wavelyne-lyric-offer"
            // ⚠ Never takes the focus from the field it is typing into.
            onMouseDown={(event) => {
              event.preventDefault();
            }}
            onClick={() => {
              takeChanged(changed);
            }}
            data-testid="lyric-take-changed"
          >
            {t('lyrics.takeChanged')}
          </button>
        </span>
      )}
      <span
        className="wavelyne-lyric-offers"
        role="toolbar"
        aria-label={t('score:lyrics.offers')}
        data-testid="lyric-offers"
      >
        {offers && typing && (
          <>
            <button
              type="button"
              className="wavelyne-lyric-offer"
              data-keep="true"
              aria-label={t('score:lyrics.keep', { word: offers.word })}
              data-tip={t('score:lyrics.keep', { word: offers.word })}
              // ⚠ Never takes the focus from the field it is typing into.
              onMouseDown={(event) => {
                event.preventDefault();
              }}
              onClick={() => {
                keep(offers.word);
              }}
              data-testid="lyric-keep"
            >
              <span aria-hidden="true">✓</span> {offers.word}
            </button>
            {offers.offers.map((word) => (
              <button
                key={word}
                type="button"
                className="wavelyne-lyric-offer"
                onMouseDown={(event) => {
                  event.preventDefault();
                }}
                onClick={() => {
                  const done = take(text, caret, word);
                  write(done.text, done.caret);
                }}
                data-testid="lyric-offer"
              >
                {word}
              </button>
            ))}
          </>
        )}
      </span>
    </span>
  );
}
