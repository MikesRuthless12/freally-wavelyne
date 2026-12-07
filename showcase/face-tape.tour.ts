import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Tape's face (TASK-679B; TASK-654, faces/m13-a): silent and in
 * English, for the docs site. `npm run showcase -- face-tape`. Off camera: a piano figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-tape',
  title: 'Wavelyne Tape: its face',
  device: { typeId: 'tape', place: 'audioEffects', search: 'Tape' },
  root: 'face-tape',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('tape-param-saturation'), 70);
    await hand.point(page.getByTestId('tape-live'), 900);
    await tap(hand, page.getByTestId('tape-param-speed-2'));
    await hand.point(page.getByTestId('tape-reels'), 1200);
  },
});
