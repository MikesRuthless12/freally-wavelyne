/**
 * ⛔⛔ **THE REGISTER, COUNTED — TASK-602's Verify.** Every rule of
 * `check-flagship-register.mjs` watched failing on a small planted register: a
 * device with no row, a count with no date, a count with no source, a never-use
 * name missing from the public list, a feature still planned at the closeout,
 * and a library short of its reference's count. ⚠ The real register is private
 * (gitignored), so each case plants its own.
 */

import { describe, expect, it } from 'vitest';

import { presetCountOf, problemsOf, rosterOf } from './check-flagship-register.mjs';

/** A register that passes: one counted M11 row over one new device, one later row, one median. */
function register() {
  return {
    closing: 'M11',
    phases: ['M11', 'M12'],
    references: [
      {
        id: 'ref-a',
        reference: 'Reference A',
        maker: 'Maker A',
        phase: 'M11',
        devices: ['sub'],
        primary: true,
        version: { value: '1.0', date: '2026-11-12', source: 'the maker’s own product page' },
        presets: {
          count: 3,
          status: 'counted',
          date: '2026-11-12',
          source: 'the plugin’s own browser',
        },
        features: [
          { feature: 'a sub', maps: 'Sub 1', status: 'built', test: 'sub::tests::a_sub' },
          {
            feature: 'later',
            maps: 'Wavelyne Utility',
            status: 'planned',
            task: 'TASK-633',
            phase: 'M12',
          },
        ],
        deny: ['Reference A'],
      },
      {
        id: 'ref-b',
        reference: 'Reference B',
        maker: 'Maker B',
        phase: 'M12',
        devices: ['eq'],
        deny: [],
      },
    ],
    hardware: ['SSL'],
    devices: {
      sub: { name: 'Wavelyne Sub', new: true, phase: 'M11', primary: 'ref-a' },
      eq: { phase: 'M12' },
      spring: {
        phase: 'M18',
        median: 'CoreEffect',
        why: 'no reference: its category’s median count',
      },
    },
  };
}

const ROSTER = ['eq', 'spring', 'sub'];
const MARKS = new Set(['Reference A', 'SSL']);
const check = (reg, { roster = ROSTER, closeout = false, presets = 3 } = {}) =>
  problemsOf({ register: reg, roster, marks: MARKS, presetCount: () => presets, closeout });

describe('check-flagship-register', () => {
  it('passes a register that is counted, dated, sourced and complete', () => {
    expect(check(register())).toEqual([]);
    expect(check(register(), { closeout: true })).toEqual([]);
  });

  it('fails a device on the roster with no row', () => {
    const problems = check(register(), { roster: [...ROSTER, 'compressor'] });
    expect(problems).toContainEqual({
      category: 'rows',
      detail: expect.stringContaining('compressor is on the roster'),
    });
  });

  it('fails a device row no reference names and no median answers', () => {
    const reg = register();
    reg.devices.compressor = { phase: 'M12' };
    const problems = check(reg, { roster: [...ROSTER, 'compressor'] });
    expect(problems).toContainEqual({
      category: 'rows',
      detail: expect.stringContaining('compressor: no reference names it'),
    });
  });

  it('fails a count with no date', () => {
    const reg = register();
    delete reg.references[0].presets.date;
    expect(check(reg)).toContainEqual({
      category: 'counted',
      detail: 'ref-a: its preset count has no date (YYYY-MM-DD)',
    });
  });

  it('fails a count with no source, and a version with no date', () => {
    const reg = register();
    reg.references[0].presets.source = '';
    reg.references[0].version.date = 'last week';
    const details = check(reg).map((p) => p.detail);
    expect(details).toContain('ref-a: its preset count has no source');
    expect(details).toContain('ref-a: its version has no date (YYYY-MM-DD)');
  });

  it('fails a row of a started phase with no feature list, and asks nothing of a later phase', () => {
    const reg = register();
    reg.references[0].features = [];
    expect(check(reg).map((p) => p.detail)).toContain(
      'ref-a: no feature list read from its manual',
    );
    // ⚠ ref-b (M12) has no version, count or features, and that is right before M12 starts.
    expect(check(register()).filter((p) => p.detail.startsWith('ref-b'))).toEqual([]);
  });

  it('fails a never-use name the public list does not carry', () => {
    const reg = register();
    reg.references[0].deny.push('Brand New Mark');
    expect(check(reg)).toContainEqual({
      category: 'denylist',
      detail: 'ref-a: "Brand New Mark" is not in data/clean-room-denylist.json',
    });
  });

  it('holds the closing phase to built at the closeout, and only then', () => {
    const reg = register();
    reg.references[0].features[0] = {
      feature: 'a sub',
      maps: 'Sub 1',
      status: 'planned',
      task: 'TASK-605',
    };
    expect(check(reg)).toEqual([]);
    expect(check(reg, { closeout: true }).map((p) => p.detail)).toContain(
      'ref-a · a sub: still planned at the closeout (TASK-605)',
    );
  });

  it('fails a built feature with no test at the closeout, and a gap with no reason anytime', () => {
    const reg = register();
    reg.references[0].features[0] = { feature: 'a sub', maps: 'Sub 1', status: 'built' };
    reg.references[0].features.push({ feature: 'a model thing', maps: '—', status: 'gap' });
    const details = check(reg, { closeout: true }).map((p) => p.detail);
    expect(details).toContain('ref-a · a sub: built, and no test named that proves it');
    expect(details).toContain('ref-a · a model thing: a gap says why');
  });

  it('fails a library short of its reference’s count at the closeout, and a missing one', () => {
    expect(check(register(), { closeout: true, presets: 2 }).map((p) => p.detail)).toContain(
      'sub’s library holds 2 presets; ref-a counts 3'.replace('’', "'"),
    );
    expect(check(register(), { closeout: true, presets: null }).map((p) => p.detail)).toContain(
      'sub has no factory library (crates/wavelyne-dsp/presets/sub.toml)',
    );
  });

  it('fails the closing phase’s new device missing from the roster at the closeout', () => {
    const problems = check(register(), { roster: ['eq', 'spring'], closeout: true });
    expect(problems.map((p) => p.detail)).toContain(
      "sub (Wavelyne Sub) is the closing phase's new device and is not on the roster",
    );
    expect(check(register(), { roster: ['eq', 'spring'] })).toEqual([]);
  });

  it('holds every phase a shared closeout closes, from `closingFrom` through `closing`', () => {
    // ⛔ The owner's TASK-620 answer: M12, M13 and M14 under ONE closeout. The earlier phases'
    // rows are held to built at it as the last one's are.
    const reg = register();
    reg.phases = ['M11', 'M12', 'M13'];
    reg.closing = 'M13';
    reg.closingFrom = 'M12';
    reg.references[1].primary = true;
    reg.references[1].version = { value: '4', date: '2026-11-12', source: 'the maker’s own page' };
    reg.references[1].presets = {
      count: 3,
      status: 'counted',
      date: '2026-11-12',
      source: 'the plugin’s own browser',
    };
    reg.references[1].features = [
      { feature: 'bands', maps: 'Wavelyne EQ', status: 'planned', task: 'TASK-621' },
    ];
    const details = check(reg, { closeout: true }).map((p) => p.detail);
    expect(details).toContain('ref-b · bands: still planned at the closeout (TASK-621)');
    // ⚠ M11 is before `closingFrom`: its rows are not held again.
    reg.references[0].features[0] = { feature: 'a sub', maps: 'Sub 1', status: 'planned' };
    expect(
      check(reg, { closeout: true }).filter((p) => p.detail.startsWith('ref-a · a sub')),
    ).toEqual([]);
    // ⛔ A library short of the earlier phase's primary count fails too.
    expect(check(reg, { closeout: true, presets: 2 }).map((p) => p.detail)).toContain(
      "eq's library holds 2 presets; ref-b counts 3",
    );
  });

  it('holds a primary row only to the devices it is primary for (`primaryFor`)', () => {
    // ⚠ One reference can be the bar for one of its devices and a secondary for another (a
    // modulation suite primary for the flanger, secondary for the chorus and the delay).
    const reg = register();
    reg.references[0].devices = ['sub', 'eq'];
    reg.references[0].primaryFor = ['sub'];
    const presets = (typeId) => (typeId === 'sub' ? 3 : 1);
    const problems = problemsOf({
      register: reg,
      roster: ROSTER,
      marks: MARKS,
      presetCount: presets,
      closeout: true,
    });
    expect(problems.filter((p) => p.detail.includes('library'))).toEqual([]);
    reg.references[0].primaryFor = ['sub', 'eq'];
    expect(
      problemsOf({
        register: reg,
        roster: ROSTER,
        marks: MARKS,
        presetCount: presets,
        closeout: true,
      }).map((p) => p.detail),
    ).toContain("eq's library holds 1 presets; ref-a counts 3");
  });

  it('fails a `primaryFor` naming a device its row does not map to', () => {
    const reg = register();
    reg.references[0].primaryFor = ['compressor'];
    expect(check(reg)).toContainEqual({
      category: 'references',
      detail: 'ref-a: "primaryFor" names compressor, which the row does not map to',
    });
  });

  it('fails a `closingFrom` after `closing` or outside `phases`', () => {
    const reg = register();
    reg.closingFrom = 'M12';
    expect(check(reg)).toContainEqual({
      category: 'shape',
      detail: '"closingFrom" is "M12", not one of "phases" at or before "closing"',
    });
  });

  it('reads the roster and a library as the files write them', () => {
    const source = [
      'pub static ALL: &[DeviceSpec] = &[',
      '    DeviceSpec {',
      '        type_id: "kick_carve",',
      '        name: "Wavelyne Kick Carve",',
      '    },',
      '];',
      '// a test: let spec = DeviceSpec { type_id: "not_this", .. };',
    ].join('\n');
    expect(rosterOf(source)).toEqual(['kick_carve']);
    expect(presetCountOf('[[preset]]\nname = "a"\n\n[[preset]]\nname = "b"\n[preset.set]\n')).toBe(
      2,
    );
  });
});
