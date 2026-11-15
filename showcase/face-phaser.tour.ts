import { filmFace, turn } from './steps';

/**
 * The feature video of Wavelyne Phaser's face (TASK-679B; TASK-654, faces/m13-a): silent and in
 * English, for the docs site. `npm run showcase -- face-phaser`. Off camera: a piano figure
 * looping in the Pattern Rack, through it.
 */
filmFace({
  name: 'face-phaser',
  title: 'Wavelyne Phaser: its face',
  device: { typeId: 'phaser', place: 'audioEffects', search: 'Phaser' },
  root: 'face-phaser',
  voice: { search: 'piano' },
  moves: async (page, hand) => {
    await turn(hand, page.getByTestId('phaser-param-rate'), 50);
    await hand.point(page.getByTestId('phaser-sweep'), 1500);
    await turn(hand, page.getByTestId('phaser-param-stages'), 40);
  },
});
