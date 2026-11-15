import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Resonance's face (TASK-679B; TASK-635, faces/m12-a): silent and
 * in English, for the docs site. `npm run showcase -- face-resonance`. Off camera: a choir
 * figure looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-resonance',
  title: 'Wavelyne Resonance: its face',
  device: { typeId: 'resonance', place: 'audioEffects', search: 'Wavelyne Resonance' },
  root: 'face-resonance',
  voice: { search: 'choir' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('resonance-amount'), 90);
    await hand.point(page.getByTestId('resonance-cut'), 1200);
    await tap(hand, page.getByTestId('resonance-mode-1'));
    await hand.point(page.getByTestId('resonance-reduction'), 1200);
  },
});
