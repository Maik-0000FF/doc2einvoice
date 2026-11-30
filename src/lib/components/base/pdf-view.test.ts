// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { drawnWidth } from './pdf-view.ts';

describe('drawnWidth', () => {
  it.each([
    [600, 1, 640],
    [600, 2, 1216],
    [640, 1, 640],
    [641, 1, 704],
    [600, 1.25, 768],
    [0, 2, 0],
  ])('draws a page shown %d wide at density %d as %d pixels', (shown, density, drawn) => {
    expect(drawnWidth(shown, density)).toBe(drawn);
  });
});
