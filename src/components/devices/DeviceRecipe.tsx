/**
 * ⛔ **Copy recipe / Paste recipe** — TASK-084, `build-prompts-guide.md` § F-18.
 *
 * ▶ *"Preset sharing with no file, no upload and no account — how a Discord
 * community actually trades sounds."* One line out, one line in.
 *
 * ## ⛔ Why the paste is a FIELD rather than a clipboard read
 *
 * ⚠ `navigator.clipboard.readText()` asks the operating system for whatever the
 * producer last copied — a password, a message, a document — and the webview
 * raises a permission prompt to say so. **A text field asks for nothing.** The
 * producer presses `Ctrl+V` into it, which they were going to press anyway, and
 * the application never has access to a clipboard it was not handed. Writing is
 * the harmless direction and uses the clipboard API, with the line left visible
 * and selectable so a refused write is still a line somebody can take.
 *
 * ## ⛔ Nothing is applied until the preview has been read
 *
 * § F-18: *"a preview of what will change is shown before applying."* The
 * backend parses and validates the line and answers what would move; this
 * component shows it and offers *Apply*. A line that fails validation produces a
 * sentence and no button — see `wavelyne_app::recipe`, where every refusal is
 * written in words a producer can act on.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useCopyText } from '../controls/useCopyText';

import type { RecipePreview } from '../../bindings/RecipePreview';
import { IconButton } from '../kit/IconButton';

export interface DeviceRecipeProps {
  /**
   * Fetches the device's own line. ⛔ Asked only while the recipe is OPEN, and
   * again whenever it is a new function — which is how the rack says the
   * device's values moved under an open line.
   */
  readonly load: () => Promise<string | undefined>;
  /** Read a pasted line and say what it would change. */
  readonly onPreview: (text: string) => Promise<RecipePreview | string>;
  /** Put it in. ⛔ One gesture, so one undo step. */
  readonly onApply: (text: string) => Promise<void>;
  /**
   * ⛔ **What this device holds that its line does not carry**, as the panel's
   * `recipeLeavesOut` names it — `drawnEnvelope` for an instrument with an
   * envelope drawn by hand (TASK-378). ⚠ Said beside the line, because a
   * recipe that dropped a drawing in silence would paste as a different sound.
   */
  readonly leavesOut?: string | undefined;
}

export function DeviceRecipe({ load, onPreview, onApply, leavesOut }: DeviceRecipeProps) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  /** The device's own line, or `undefined` while it is being fetched. */
  const [recipe, setRecipe] = useState<string | undefined>(undefined);
  const [pasted, setPasted] = useState('');
  const [preview, setPreview] = useState<RecipePreview | undefined>(undefined);
  const [refusal, setRefusal] = useState<string | undefined>(undefined);
  // ⚠ One copy button behaviour for the whole app — see `useCopyText`.
  const { copied, copy } = useCopyText();

  // ⛔ **Nothing is fetched while the recipe is closed.** ⚠ And a closed
  // recipe forgets its line, so opening it again cannot show — or copy — a line
  // the knobs have moved on from while it was shut.
  useEffect(() => {
    if (!open) {
      setRecipe(undefined);
      return;
    }
    let current = true;
    void load().then((got) => {
      if (current) setRecipe(got);
    });
    return () => {
      current = false;
    };
  }, [open, load]);

  async function look(): Promise<void> {
    const answer = await onPreview(pasted);
    if (typeof answer === 'string') {
      setRefusal(answer);
      setPreview(undefined);
      return;
    }
    setRefusal(undefined);
    setPreview(answer);
  }

  async function apply(): Promise<void> {
    await onApply(pasted);
    setPreview(undefined);
    setPasted('');
    setOpen(false);
  }

  const moved = preview?.changes.filter((change) => change.moves) ?? [];
  // ⚠ Whole literal keys, so the catalogue gate sees them; a reason the backend
  // adds without a sentence here says nothing rather than a key. ⛔ TASK-380:
  // `drumPads` is the drum machine's shaped pads, its own data.
  const leftOut =
    leavesOut === 'drawnEnvelope'
      ? t('devices.recipeLeavesOut.drawnEnvelope')
      : leavesOut === 'drumPads'
        ? t('devices.recipeLeavesOut.drumPads')
        : // ⛔ TASK-461: Wavelyne Siren's pattern, sequence and matrix, its own block.
          leavesOut === 'sirenPattern'
          ? t('devices.recipeLeavesOut.sirenPattern')
          : // ⛔ R5-3 (488.2): Wavelyne Grain Layers' factory preset's layers (TASK-466) —
            // said nowhere until then, so the line was offered as the whole sound.
            leavesOut === 'factoryLayers'
            ? t('devices.recipeLeavesOut.factoryLayers')
            : undefined;

  return (
    <div className="wavelyne-device-recipe">
      {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): *Recipe*, *Copy* and *What would
          change* are small named icons (a link: the one line a producer
          trades); the move itself a worded text button. */}
      <IconButton
        glyph="link"
        size="sm"
        label={t('devices.recipe')}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        testId="device-recipe-open"
      />

      {open && (
        <div className="wavelyne-device-recipe-body">
          <label className="wavelyne-device-recipe-row">
            <span>{t('devices.recipeYours')}</span>
            {/* ⚠ Read-only and selectable: a producer whose webview refuses the
                clipboard can still take the line with the keyboard. */}
            <input
              type="text"
              readOnly
              value={recipe ?? ''}
              data-testid="device-recipe-line"
              onFocus={(event) => event.currentTarget.select()}
            />
            <IconButton
              glyph={copied ? 'confirm' : 'copy'}
              size="sm"
              label={copied ? t('devices.recipeCopied') : t('devices.recipeCopy')}
              onClick={() => {
                if (recipe !== undefined) copy(recipe);
              }}
              testId="device-recipe-copy"
            />
          </label>
          {leftOut !== undefined && (
            <p
              className="wavelyne-device-recipe-note"
              role="note"
              data-testid="device-recipe-leaves-out"
            >
              {leftOut}
            </p>
          )}

          <label className="wavelyne-device-recipe-row">
            <span>{t('devices.recipePaste')}</span>
            <input
              type="text"
              value={pasted}
              placeholder="wavelyne:1:…"
              onChange={(event) => {
                setPasted(event.currentTarget.value);
                // ⚠ A preview of the previous line must not survive the line
                // being edited — it would describe changes nothing would make.
                setPreview(undefined);
                setRefusal(undefined);
              }}
              data-testid="device-recipe-input"
            />
            <IconButton
              glyph="compare"
              size="sm"
              label={t('devices.recipePreview')}
              disabled={pasted.trim() === ''}
              onClick={() => void look()}
              testId="device-recipe-preview"
            />
          </label>

          {/* ⛔ The refusal is the backend's own sentence — it names what is
              wrong with the line rather than saying it is invalid. */}
          {refusal !== undefined && (
            <p
              className="wavelyne-device-recipe-refusal"
              role="alert"
              data-testid="device-recipe-refusal"
            >
              {refusal}
            </p>
          )}

          {preview !== undefined && (
            <div className="wavelyne-device-recipe-preview" data-testid="device-recipe-changes">
              {!preview.matches ? (
                <p
                  className="wavelyne-device-recipe-refusal"
                  role="alert"
                  data-testid="device-recipe-other"
                >
                  {t('devices.recipeOtherDevice', { name: preview.name })}
                </p>
              ) : moved.length === 0 ? (
                <p data-testid="device-recipe-same">{t('devices.recipeNoChange')}</p>
              ) : (
                <>
                  <ul>
                    {moved.map((change) => (
                      <li key={change.name}>
                        <span className="wavelyne-device-recipe-control">{change.name}</span>
                        <span className="wavelyne-device-recipe-from">{change.from}</span>
                        <span aria-hidden="true">→</span>
                        <span className="wavelyne-device-recipe-to">{change.to}</span>
                      </li>
                    ))}
                  </ul>
                  <button
                    type="button"
                    className="wavelyne-textbutton"
                    onClick={() => void apply()}
                    data-testid="device-recipe-apply"
                  >
                    {t('devices.recipeApply', { count: moved.length })}
                  </button>
                </>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
