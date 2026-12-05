/**
 * Settings → Appearance.
 *
 * Theme, the motion pair (Speed and Reduced motion), and the scale factor the
 * interface is running at — what the window looks like. ⚠ The splash's skip and
 * the interface sounds moved to General on 2026-10-10, where the switches for
 * the whole application are (`GeneralSection.tsx`). ⚠ *Meter style*
 * (§ F-23's blade meter) belongs here too and arrives with the meter it
 * switches — a toggle for a drawing that does not exist yet is a control that
 * does nothing.
 */

import { useTranslation } from 'react-i18next';

import { useViewport } from '../../state/layout';
import { applyFrameRate, applyMotion } from '../../state/motion';
import {
  DEFAULTS,
  FRAME_RATES,
  MOTION_REDUCES,
  MOTION_SPEEDS,
  PERF_FIGURES,
  usePreferences,
  type FrameRate,
  type MotionPrefs,
  type MotionReduce,
  type MotionSpeed,
} from '../../state/preferences';
import {
  stagePreference,
  useDraft,
  usePreferenceDraft,
  useRestoreDefaults,
} from '../../state/settingsDraft';
import { THEME_CHOICES, applyTheme, useThemeChoice, type ThemeChoice } from '../../state/theme';
import { scaleFor, typeScaleFor } from '../../lib/uiScale';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';

/**
 * ⛔ The three looks are shown on the page while chosen and written only by Apply; Cancel puts
 * back what is in effect (the owner, 2026-11-17: Settings saves nothing until Apply or OK).
 */
function stageTheme(choice: ThemeChoice): void {
  stagePreference('appearance', 'theme', choice, {
    preview: () => {
      applyTheme(choice);
    },
    revert: () => {
      applyTheme(usePreferences.getState().theme);
    },
  });
}

function stageMotion(motion: MotionPrefs): void {
  stagePreference('appearance', 'motion', motion, {
    preview: () => {
      applyMotion(motion);
    },
    revert: () => {
      applyMotion(usePreferences.getState().motion);
    },
  });
}

function stageFrameRate(rate: FrameRate): void {
  stagePreference('appearance', 'frameRate', rate, {
    preview: () => {
      applyFrameRate(rate);
    },
    revert: () => {
      applyFrameRate(usePreferences.getState().frameRate);
    },
  });
}

export function AppearanceSection() {
  const { t } = useTranslation();
  const theme = useDraft('pref.theme', useThemeChoice());
  const width = useViewport((state) => state.width);
  const scale = scaleFor(width);
  const motion = useDraft(
    'pref.motion',
    usePreferences((state) => state.motion),
  );
  const frameRate = useDraft(
    'pref.frameRate',
    usePreferences((state) => state.frameRate),
  );
  const [perfMeter, setPerfMeter] = usePreferenceDraft('appearance', 'perfMeter');
  useRestoreDefaults('appearance', ['perfMeter'], () => {
    stageTheme(DEFAULTS.theme);
    stageMotion(DEFAULTS.motion);
    stageFrameRate(DEFAULTS.frameRate);
  });

  return (
    <div className="wavelyne-settings-group">
      <Selector<ThemeChoice>
        label={t('settings.theme')}
        description={t('settings.themeDescription')}
        value={theme}
        testId="settings-theme"
        options={THEME_CHOICES.map((choice) => ({ value: choice, label: t(`theme.${choice}`) }))}
        onChange={stageTheme}
      />

      {/* ⛔⛔ **SPEED AND REDUCED MOTION** — the Freally family's pair, as Freally
          Flipcopy has it (owner, 2026-10-06; TASK-F01 and TASK-F02). *Quick*
          moves the stage's camera and turns a score's pages in half the time
          (the title stands still since TASK-679O); *Reduce* stops every
          animation, and wins over both speeds. *Follow the system* leaves the
          operating system's setting in charge. */}
      <Selector<MotionSpeed>
        label={t('settings.speed')}
        description={t('settings.speedDescription')}
        value={motion.speed}
        testId="settings-speed"
        options={MOTION_SPEEDS.map((speed) => ({
          value: speed,
          label: speed === 'quick' ? t('settings.speedQuick') : t('settings.speedNormal'),
        }))}
        onChange={(speed) => {
          stageMotion({ ...motion, speed });
        }}
      />

      <Selector<MotionReduce>
        label={t('settings.reduce')}
        description={t('settings.reduceDescription')}
        value={motion.reduce}
        testId="settings-reduce"
        options={MOTION_REDUCES.map((reduce) => ({
          value: reduce,
          label: reduce === 'reduce' ? t('settings.reduceOn') : t('settings.reduceFollow'),
        }))}
        onChange={(reduce) => {
          stageMotion({ ...motion, reduce });
        }}
      />

      {/* ⛔⛔ **HOW OFTEN WHAT MOVES IS DRAWN** — TASK-679D (the owner, 2026-11-16, of his
          240 Hz screen: *"60 fps everywhere"*): about sixty frames a second on any display
          (`lib/frameClock.ts`), or the display's own rate for anyone who wants it. */}
      <Selector<FrameRate>
        label={t('settings.frameRate')}
        description={t('settings.frameRateDescription')}
        value={frameRate}
        testId="settings-frame-rate"
        options={FRAME_RATES.map((rate) => ({
          value: rate,
          label: rate === 'display' ? t('settings.frameRateDisplay') : t('settings.frameRateSixty'),
        }))}
        onChange={stageFrameRate}
      />

      {/* ⛔⛔ **THE TITLEBAR'S PERFORMANCE METER** — TASK-638: hidden, or which
          of its three figures show. ⚠ Each figure's switch stays reachable
          while the meter is hidden — disabled, and saying why by being under
          the switch that hides them. */}
      <Toggle
        label={t('settings.perfMeter')}
        description={t('settings.perfMeterDescription')}
        checked={perfMeter.show}
        testId="settings-perf-meter"
        onChange={(show) => {
          setPerfMeter({ ...perfMeter, show });
        }}
      />
      {PERF_FIGURES.map((figure) => (
        <Toggle
          key={figure}
          label={t(`settings.perfFigures.${figure}`)}
          description={t(`settings.perfFigures.${figure}Description`)}
          checked={perfMeter.figures[figure]}
          disabled={!perfMeter.show}
          testId={`settings-perf-${figure}`}
          onChange={(on) => {
            setPerfMeter({ ...perfMeter, figures: { ...perfMeter.figures, [figure]: on } });
          }}
        />
      ))}

      {/* ⛔ **Reported, not set.** § F-35's factor is derived from the window's
          width and clamped; a control that let a user override it would be the
          "second scaling mechanism" the whole single-source gate exists to
          prevent. What is useful is being able to *see* it, because "everything
          is too small" and "the window is narrow" look identical otherwise. */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <span className="wavelyne-field-label">{t('settings.scale')}</span>
          <span className="wavelyne-field-description">{t('settings.scaleDescription')}</span>
        </span>
        <span className="wavelyne-readout" data-testid="settings-scale">
          {`${Math.round(scale * 100)}% · ${Math.round(typeScaleFor(scale) * 100)}%`}
        </span>
      </div>
    </div>
  );
}
