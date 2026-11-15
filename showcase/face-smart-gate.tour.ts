import { filmFace, turn } from './steps';

/**
 * The feature video of Wavelyne Smart Gate's face (TASK-679B; TASK-635, faces/m12-b): silent
 * and in English, for the docs site. `npm run showcase -- face-smart-gate`. Off camera: a piano
 * figure looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-smart-gate',
  title: 'Wavelyne Smart Gate: its face',
  device: { typeId: 'smart_gate', place: 'audioEffects', search: 'Smart Gate' },
  root: 'face-smart_gate',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('smart-gate-param-threshold'), 50);
    await hand.point(page.getByTestId('smart-gate-input'), 1200);
    await turn(hand, page.getByTestId('smart-gate-param-floor'), -40);
    await hand.point(page.getByTestId('smart-gate-taking'), 900);
  },
});
