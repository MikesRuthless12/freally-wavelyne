import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Compressor's face (TASK-679B; TASK-635, faces/m12-a): silent
 * and in English, for the docs site. `npm run showcase -- face-compressor`. Off camera: a piano
 * figure looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-compressor',
  title: 'Wavelyne Compressor: its face',
  device: { typeId: 'compressor', place: 'audioEffects', search: 'Compressor' },
  root: 'face-compressor',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('compressor-threshold'), -70);
    await turn(hand, page.getByTestId('compressor-ratio'), 60);
    await hand.point(page.getByTestId('compressor-dot'), 900);
    await tap(hand, page.getByTestId('compressor-cell-2'));
    await hand.point(page.getByTestId('compressor-history'), 900);
  },
});
