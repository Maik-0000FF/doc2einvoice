// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { nextZoom, ZOOM_STEPS, ZOOM_WHOLE, zoomChoices } from './interface-zoom.ts';

describe('zoomChoices', () => {
  const LIST = [50, 70, 80, 90, 100, 110, 120, 130, 150, 170, 200, 240];

  it('offers the same sizes whichever of them is shown', () => {
    for (const zoom of LIST) {
      expect(zoomChoices(zoom)).toEqual(LIST);
    }
  });

  it('holds the size shown in its place, also one only the keys lead to', () => {
    expect(zoomChoices(140)).toEqual([50, 70, 80, 90, 100, 110, 120, 130, 140, 150, 170, 200, 240]);
  });
});

// The table of nextZoom, and every step in both directions.
describe('nextZoom', () => {
  it.each([
    [ZOOM_WHOLE, 110, 90],
    [200, 220, 190],
    [240, undefined, 220],
    [50, 60, undefined],
  ])('at %d %% leads to %s and %s', (zoom, larger, smaller) => {
    expect(nextZoom(zoom, true)).toBe(larger);
    expect(nextZoom(zoom, false)).toBe(smaller);
  });

  it('goes through every step, and back the same way', () => {
    const through = (from: number | undefined, larger: boolean): number[] =>
      from === undefined ? [] : [from, ...through(nextZoom(from, larger), larger)];
    expect(through(ZOOM_STEPS[0], true)).toEqual(ZOOM_STEPS);
    expect(through(ZOOM_STEPS.at(-1), false)).toEqual([...ZOOM_STEPS].reverse());
  });
});
