// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The places of the parts of the bar of the history, row by row of their
// tables (history-bar.ts), with the measures of the model.

import { describe, expect, it } from 'vitest';

import {
  contentWidth,
  edgePull,
  edgeRoll,
  grabWidth,
  type HistoryGeometry,
  slotAt,
  slotMiddle,
  stepStart,
  transportSlot,
} from './history-bar.ts';

const STEP = 28;
const GEOMETRY: HistoryGeometry = {
  step: STEP,
  pitch: 32,
  gutter: 16,
  marker: 12,
  grab: 4,
  grabEnd: 18,
};

describe('slotMiddle', () => {
  it.each([
    ['the first slot', 0, 3, 6],
    ['the first slot without steps', 0, 0, 6],
    ['between the first and the second step', 1, 3, 46],
    ['between the second and the third step', 2, 3, 78],
    ['the end', 3, 3, 118],
  ])('%s', (_case, slot, steps, middle) => {
    expect(slotMiddle(slot, steps, GEOMETRY)).toBe(middle);
  });

  it('lies in the gap between two steps', () => {
    const end = stepStart(0, GEOMETRY) + STEP;
    expect(slotMiddle(1, 3, GEOMETRY)).toBe(end + (32 - STEP) / 2);
  });
});

describe('slotAt', () => {
  it.each([
    ['before the first middle', -5, 1, 0, true],
    ['nearest a middle after the marker', 80, 1, 2, false],
    ['nearest a middle before the marker', 45, 3, 1, true],
    ["at the marker's own, left of it", 44, 1, 1, true],
    ["at the marker's own, right of it", 48, 1, 1, false],
    ['after the last middle', 500, 1, 3, false],
  ])('%s', (_case, x, marker, slot, before) => {
    expect(slotAt(x, 3, marker, GEOMETRY)).toEqual({ slot, before });
  });
});

describe('grabWidth', () => {
  it('is the gap between two steps, and wider at the ends', () => {
    expect(grabWidth(1, 3, GEOMETRY)).toBe(4);
    expect(grabWidth(0, 3, GEOMETRY)).toBe(18);
    expect(grabWidth(3, 3, GEOMETRY)).toBe(18);
  });
});

describe('contentWidth', () => {
  it('holds every step and the gutter after the last, or the gutter alone', () => {
    expect(contentWidth(0, GEOMETRY)).toBe(16);
    expect(contentWidth(3, GEOMETRY)).toBe(128);
  });
});

describe('edgePull', () => {
  it.each([
    ['between the bands', 200, 0],
    ['half deep in the band at the start', 112, 0.5],
    ['at the start', 100, 1],
    ['past the start', 50, 1],
    ['half deep in the band at the end', 388, -0.5],
    ['past the end', 450, -1],
  ])('%s', (_case, at, pull) => {
    expect(edgePull(at, 100, 400, 24)).toBe(pull);
  });

  it('pulls nowhere without a band', () => {
    expect(edgePull(100, 100, 400, 0)).toBe(0);
  });
});

describe('edgeRoll', () => {
  it('rolls against the pull at the speed, a long pause counted short', () => {
    expect(edgeRoll(1, 600, 50, 100)).toBe(-30);
    expect(edgeRoll(-0.5, 600, 100, 100)).toBe(30);
    expect(edgeRoll(1, 600, 1000, 100)).toBe(-60);
    expect(edgeRoll(1, 600, -5, 100)).toBe(-0);
  });
});

describe('transportSlot', () => {
  it.each([
    ['first', 2, 0],
    ['back', 2, 1],
    ['back', 0, 0],
    ['on', 2, 3],
    ['on', 4, 4],
    ['last', 0, 4],
  ] as const)('%s from %i', (way, marker, slot) => {
    expect(transportSlot(way, marker, 4)).toBe(slot);
  });
});
