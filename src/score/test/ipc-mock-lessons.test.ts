/**
 * The lessons' stand-in answers in the bridge's shapes (Phase M5): every course of the map has its
 * golden map, a Day it does not hold is refused, the learner's progress is kept, the Monitor switch
 * is off until set, and the listening commands reach Handscore's listening stand-in.
 */

import { describe, expect, it } from 'vitest';

import { COURSES } from '../state/lessons';
import type {
  CourseView,
  DayView,
  ListenDevices,
  MonitorAnswer,
  NotebookPage,
} from '../lib/bridge-types';
import { BridgeRefusal } from '../lib/ipc';
import { mockLessons } from './ipc-mock-lessons';

describe('the lessons’ stand-in', () => {
  it('holds a map for each of the twenty-four courses, each listing them all', async () => {
    const bridge = mockLessons();
    for (const id of COURSES) {
      const map = await bridge.invoke<CourseView>('lessons_course', { course: id });
      expect(map.course).toBe(id);
      expect(map.sections.length, id).toBeGreaterThan(0);
      expect(map.courses.map((c) => c.id).sort()).toEqual([...COURSES].sort());
    }
  });

  it('enters on the course open last, the producer’s project set aside, and gives it back', async () => {
    const bridge = mockLessons();
    const map = await bridge.invoke<CourseView>('lessons_enter');
    expect(map.course).toBe('piano');
    expect(bridge.state.project).toBe('lesson');
    await bridge.invoke('lessons_exit');
    expect(bridge.state.project).toBe('producer');
  });

  it('answers the Days its golden holds, and refuses the rest', async () => {
    const bridge = mockLessons();
    const day = await bridge.invoke<DayView>('lessons_day', { course: 'piano', day: 1, today: 1 });
    expect(day.steps.length).toBeGreaterThan(3);
    await expect(
      bridge.invoke('lessons_day', { course: 'piano', day: 999, today: 1 }),
    ).rejects.toBeInstanceOf(BridgeRefusal);
  });

  it('keeps the place, Read Aloud’s choices and the clocks', async () => {
    const bridge = mockLessons();
    await bridge.invoke('lessons_place_set', {
      course: 'piano',
      place: { day: 1, step: 2, word: 5, bars: null, tempo: null, hand: null, view: 'front' },
    });
    await bridge.invoke('lessons_read_aloud_set', { on: true, voice: null, pace: 1.5 });
    await bridge.invoke('lessons_clock_add', { course: 'piano', day: 1, seconds: 30, today: 9 });
    const map = await bridge.invoke<CourseView>('lessons_enter');
    expect(map.place?.step).toBe(2);
    expect(map.placeText).not.toBe('');
    expect(map.readAloud).toEqual({ on: true, voice: null, pace: 1.5 });
    expect(map.clocks.total).toBe(30);
  });

  it('⛔ keeps the Monitor switch off until it is set, per course (`listen_monitor`)', async () => {
    const bridge = mockLessons();
    const kept = async () =>
      (await bridge.invoke<ListenDevices>('listen_devices')).settings.monitor ?? {};
    expect(await kept()).toEqual({});
    // No lesson open: kept, and refused for want of a track to route.
    await expect(
      bridge.invoke('listen_monitor', { course: 'guitar', on: true }),
    ).rejects.toBeInstanceOf(BridgeRefusal);
    expect(await kept()).toEqual({ guitar: true });
    await bridge.invoke('lessons_enter');
    const answer = await bridge.invoke<MonitorAnswer>('listen_monitor', {
      course: 'guitar',
      on: false,
    });
    expect(answer).toMatchObject({ monitor: {}, course: 'guitar', on: false });
    await expect(
      bridge.invoke('listen_monitor', { course: 'nope', on: true }),
    ).rejects.toBeInstanceOf(BridgeRefusal);
  });

  it('⛔ sends the course map’s own Monitor switch, off until it is set', async () => {
    const bridge = mockLessons();
    expect((await bridge.invoke<CourseView>('lessons_course', { course: 'guitar' })).monitor).toBe(
      false,
    );
    await bridge.invoke('lessons_enter');
    await bridge.invoke('listen_monitor', { course: 'guitar', on: true });
    expect((await bridge.invoke<CourseView>('lessons_course', { course: 'guitar' })).monitor).toBe(
      true,
    );
  });

  it('⛔ lists every notebook page kept, by course, Day and step, its first words (`lessons_notebook_pages`)', async () => {
    const bridge = mockLessons();
    expect(await bridge.invoke('lessons_notebook_pages')).toEqual([]);
    for (const [course, day, step, text] of [
      ['lyrics', 14, 'why', 'Why it works.'],
      ['songwriting', 6, 'log', '\n\n  First line.\nSecond'],
      ['songwriting', 1, 'map', 'A map'],
      ['songwriting', 1, 'titles', '   '],
    ] as const)
      await bridge.invoke('lessons_notebook', { course, day, step, text });
    expect(await bridge.invoke<NotebookPage[]>('lessons_notebook_pages')).toEqual([
      { course: 'songwriting', day: 1, step: 'map', preview: 'A map' },
      { course: 'songwriting', day: 6, step: 'log', preview: 'First line.' },
      { course: 'lyrics', day: 14, step: 'why', preview: 'Why it works.' },
    ]);
  });

  it('⛔ raps a take only with Rap & Flow’s Listen on, settles it once, and keeps it for the Check', async () => {
    const bridge = mockLessons();
    await bridge.invoke('lessons_enter');
    await expect(bridge.invoke('lessons_flow_take_start')).rejects.toBeInstanceOf(BridgeRefusal);
    bridge.state.listen.rap = true;
    expect(await bridge.invoke('lessons_flow_take_start')).toEqual({ countIn: 0, stage: null });
    bridge.state.rap!.heard = 3;
    expect(await bridge.invoke('lessons_flow_take_status')).toEqual({ state: 'rapping', heard: 3 });
    expect(await bridge.invoke('lessons_flow_take_stop')).toEqual({ settling: 1 });
    expect(await bridge.invoke('lessons_flow_take_stop')).toMatchObject({
      rapped: { heard: 3, matched: 3 },
    });
    expect(bridge.state.rapped).toBe(3);
    await bridge.invoke('lessons_make_check', {
      course: 'rap',
      day: 1,
      step: 'first-bars',
      seconds: 1,
      today: 1,
    });
    expect(bridge.state.rapped).toBeNull();
    expect(await bridge.invoke('lessons_flow_take_status')).toEqual({ state: 'idle', heard: 0 });
  });

  it('hands the listening commands to the listening stand-in, and refuses what neither knows', async () => {
    const bridge = mockLessons();
    await expect(bridge.invoke('listen_status')).resolves.toMatchObject({ open: false });
    await expect(bridge.invoke('tts_speak', { text: 'x', rate: 1 })).rejects.toBeInstanceOf(
      BridgeRefusal,
    );
  });
});
