// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { overflows, scrolledBy, thumbOn } from './scroll-bar.ts';

describe('overflows', () => {
  it.each([
    [100, 100, false],
    [100, 101, false],
    [100, 102, true],
    [100, 99, false],
  ])('view %d, content %d: %s', (view, content, scrolls) => {
    expect(overflows(content, view)).toBe(scrolls);
  });
});

describe('thumbOn', () => {
  it.each<[number, number, number, number, number, [number, number] | undefined]>([
    [100, 100, 0, 100, 20, undefined],
    [100, 101, 0, 100, 20, undefined],
    [100, 400, 0, 100, 20, [0, 25]],
    [100, 400, 300, 100, 20, [75, 25]],
    [100, 400, 150, 100, 20, [37.5, 25]],
    [100, 10000, 0, 100, 20, [0, 20]],
    [100, 10000, 9900, 100, 20, [80, 20]],
    [100, 400, 500, 100, 20, [75, 25]],
    [0, 400, 0, 0, 20, undefined],
  ])(
    'view %d, content %d, scrolled %d, track %d, least %d',
    (view, content, scrolled, track, least, thumb) => {
      const found = thumbOn({ view, content, scrolled, track, least });
      expect(found === undefined ? undefined : [found.start, found.length]).toEqual(thumb);
    },
  );
});

describe('scrolledBy', () => {
  it.each([
    [100, 25, 400, 100, 75, 300],
    [100, 25, 400, 100, 0, 0],
    [100, 100, 100, 100, 10, 0],
  ])(
    'track %d, thumb %d, content %d, view %d, moved %d',
    (track, thumb, content, view, moved, by) => {
      expect(scrolledBy(track, thumb, content, view, moved)).toBe(by);
    },
  );
});
