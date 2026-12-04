import { filmFace, turn } from './steps';

/**
 * The feature video of Wavelyne Transient Shaper's face (TASK-679B; TASK-635, faces/m12-b):
 * silent and in English, for the docs site. `npm run showcase -- face-transient`. Off camera: a
 * piano figure looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-transient',
  title: 'Wavelyne Transient Shaper: its face',
  device: { typeId: 'transient_shaper', place: 'audioEffects', search: 'Transient' },
  root: 'face-transient_shaper',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('transient-param-attack'), 70);
    await turn(hand, page.getByTestId('transient-param-sustain'), -60);
    await hand.point(page.getByTestId('transient-readouts'), 1200);
  },
});
