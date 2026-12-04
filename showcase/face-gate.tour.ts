import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Gate's face (TASK-679B; TASK-635, faces/m12-b): silent and in
 * English, for the docs site. `npm run showcase -- face-gate`. Off camera: a piano figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-gate',
  title: 'Wavelyne Gate: its face',
  device: { typeId: 'gate', place: 'audioEffects', search: 'Gate' },
  root: 'face-gate',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('gate-param-threshold'), 50);
    await hand.point(page.getByTestId('gate-open'), 1500);
    await tap(hand, page.getByTestId('gate-tabs-key'));
    await turn(hand, page.getByTestId('gate-param-sidechain_hpf'), 50);
    await hand.point(page.getByTestId('gate-key-band'), 900);
  },
});
