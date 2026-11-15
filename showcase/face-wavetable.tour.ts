import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Wavetable's face (TASK-679B; TASK-674, faces/wavetable): silent
 * and in English, for the docs site. `npm run showcase -- face-wavetable`. Off camera: its own
 * figure, looping in the Pattern Rack.
 */
filmFace({
  name: 'face-wavetable',
  title: 'Wavelyne Wavetable: its face',
  device: { typeId: 'wavetable', place: 'instruments', search: 'Wavetable' },
  root: 'face-wavetable',
  voice: null,
  moves: async (page, hand) => {
    await hand.point(page.getByTestId('wt-view-1-stack'), 900);
    await turn(hand, page.getByTestId('wt-param-osc1_position'), 120, 1300);
    await tap(hand, page.getByTestId('wt-osc1-view-mode-2d'));
    await tap(hand, page.getByTestId('wt-osc1-view-mode-3d'));
    await tap(hand, page.getByTestId('wt-sections-motion'));
    await hand.point(page.getByTestId('wt-section-motion'), 1000);
  },
});
