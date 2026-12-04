import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne De-Esser's face (TASK-679B; TASK-635, faces/m12-b): silent and
 * in English, for the docs site. `npm run showcase -- face-de-esser`. Off camera: a choir figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-de-esser',
  title: 'Wavelyne De-Esser: its face',
  device: { typeId: 'de_esser', place: 'audioEffects', search: 'De-Esser' },
  root: 'face-de_esser',
  voice: { search: 'choir' },
  moves: async (page, hand) => {
    await tap(hand, page.getByTestId('de-esser-param-detection-1'));
    await turn(hand, page.getByTestId('de-esser-param-threshold'), -50);
    await hand.point(page.getByTestId('de-esser-detector'), 1000);
    await hand.point(page.getByTestId('de-esser-sibilant'), 1000);
  },
});
