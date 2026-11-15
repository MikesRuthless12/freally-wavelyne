import { filmFace, tap, turn } from './steps';

/**
 * The feature video of Wavelyne Filter's face (TASK-679B; TASK-654, faces/m13-a): silent and in
 * English, for the docs site. `npm run showcase -- face-filter`. Off camera: a piano figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-filter',
  title: 'Wavelyne Filter: its face',
  device: { typeId: 'filter', place: 'audioEffects', search: 'Filter' },
  root: 'face-filter',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('filter-param-cutoff'), -60);
    await turn(hand, page.getByTestId('filter-param-resonance'), 60);
    await tap(hand, page.getByTestId('filter-param-filter_count-1'));
    await hand.point(page.getByTestId('filter-live'), 900);
  },
});
