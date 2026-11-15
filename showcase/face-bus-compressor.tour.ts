import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Bus Compressor's face (TASK-679B; TASK-635, faces/m12-a):
 * silent and in English, for the docs site. `npm run showcase -- face-bus-compressor`. Off
 * camera: a piano figure looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-bus-compressor',
  title: 'Wavelyne Bus Compressor: its face',
  device: { typeId: 'bus_compressor', place: 'audioEffects', search: 'Bus Compressor' },
  root: 'face-bus_compressor',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('bus-compressor-threshold'), -60);
    await hand.point(page.getByTestId('bus-compressor-needle'), 1200);
    await tap(hand, page.getByTestId('bus-compressor-mode-1'));
    await hand.point(page.getByTestId('bus-compressor-history'), 900);
  },
});
