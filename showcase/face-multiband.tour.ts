import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Multiband's face (TASK-679B; TASK-635, faces/m12-b): silent and
 * in English, for the docs site. `npm run showcase -- face-multiband`. Off camera: a piano
 * figure looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-multiband',
  title: 'Wavelyne Multiband: its face',
  device: { typeId: 'multiband', place: 'audioEffects', search: 'Multiband' },
  root: 'face-multiband',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await hand.point(page.getByTestId('multiband-map'), 900);
    await turn(hand, page.getByTestId('multiband-param-crossover_1'), 40);
    await tap(hand, page.getByTestId('multiband-bands-1'));
    await tap(hand, page.getByTestId('multiband-param-mode-1'));
    await hand.point(page.getByTestId('multiband-gains'), 900);
  },
});
