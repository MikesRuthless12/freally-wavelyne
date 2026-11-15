import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Limiter's face (TASK-679B; TASK-635, faces/m12-a): silent and
 * in English, for the docs site. `npm run showcase -- face-limiter`. Off camera: a piano figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-limiter',
  title: 'Wavelyne Limiter: its face',
  device: { typeId: 'limiter', place: 'audioEffects', search: 'Limiter' },
  root: 'face-limiter',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('limiter-gain'), 80);
    await hand.point(page.getByTestId('limiter-loudness'), 1000);
    await tap(hand, page.getByTestId('limiter-tabs-loudness'));
    await hand.point(page.getByTestId('limiter-integrated'), 1200);
  },
});
