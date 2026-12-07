import { filmFace, spot, tap } from './steps';

/**
 * The feature video of Wavelyne EQ's face (TASK-679B; TASK-635, faces/m12-a): silent and in
 * English, for the docs site. `npm run showcase -- face-eq`. Off camera: a piano figure looping
 * in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-eq',
  title: 'Wavelyne EQ: its face',
  device: { typeId: 'eq', place: 'audioEffects', search: 'Wavelyne EQ' },
  root: 'face-eq',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await tap(hand, page.getByTestId('eq-mode-sketch'));
    const surface = page.getByTestId('eq-surface');
    const shape = [
      [0.08, 0.6],
      [0.3, 0.36],
      [0.52, 0.58],
      [0.74, 0.42],
      [0.94, 0.5],
    ] as const;
    await hand.trace(await Promise.all(shape.map(([sx, sy]) => spot(surface, sx, sy))), 1500);
    await hand.point(page.getByTestId('eq-curve'), 900);
    await hand.drag(page.getByTestId('eq-band-handle-2'), 60, -40, 900);
  },
});
