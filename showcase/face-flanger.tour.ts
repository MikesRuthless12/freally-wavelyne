import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Flanger's face (TASK-679B; TASK-654, faces/m13-a): silent and
 * in English, for the docs site. `npm run showcase -- face-flanger`. Off camera: a piano figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-flanger',
  title: 'Wavelyne Flanger: its face',
  device: { typeId: 'flanger', place: 'audioEffects', search: 'Flanger' },
  root: 'face-flanger',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await tap(hand, page.getByTestId('flanger-param-through_zero'));
    await turn(hand, page.getByTestId('flanger-param-feedback'), 60);
    await turn(hand, page.getByTestId('flanger-param-rate'), 40);
  },
});
