import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Chorus's face (TASK-679B; TASK-654, faces/m13-a): silent and in
 * English, for the docs site. `npm run showcase -- face-chorus`. Off camera: a piano figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-chorus',
  title: 'Wavelyne Chorus: its face',
  device: { typeId: 'chorus', place: 'audioEffects', search: 'Chorus' },
  root: 'face-chorus',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await tap(hand, page.getByTestId('chorus-param-mode-2'));
    await turn(hand, page.getByTestId('chorus-param-depth'), 60);
    await tap(hand, page.getByTestId('chorus-param-mode-4'));
    await hand.point(page.getByTestId('chorus-param-width'), 900);
  },
});
