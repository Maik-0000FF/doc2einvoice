// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from 'vitest';

import { type DialogSize, GRIPS, type Grip, sizeAt } from './dialog-size.ts';

const START: DialogSize = { width: 900, height: 600 };
const LEAST: DialogSize = { width: 880, height: 576 };
const FROM = { x: 500, y: 400 };

function grip(name: string): Grip {
  const found = GRIPS.find((each) => each.name === name);
  if (found === undefined) {
    throw new Error(`no grip ${name}`);
  }
  return found;
}

function drag(name: string, dx: number, dy: number, start = START): DialogSize {
  return sizeAt(start, grip(name), FROM, { x: FROM.x + dx, y: FROM.y + dy }, LEAST);
}

describe('the size of a dialog dragged at an edge or a corner', () => {
  it('grows on both sides as an edge is dragged out', () => {
    expect(drag('e', 10, 0)).toEqual({ width: 920, height: 600 });
    expect(drag('w', -10, 0)).toEqual({ width: 920, height: 600 });
    expect(drag('s', 0, 10)).toEqual({ width: 900, height: 620 });
    expect(drag('n', 0, -10)).toEqual({ width: 900, height: 620 });
  });

  it('shrinks as an edge is dragged in', () => {
    expect(drag('e', -5, 0)).toEqual({ width: 890, height: 600 });
  });

  it('grows on both axes at a corner', () => {
    expect(drag('se', 10, 10)).toEqual({ width: 920, height: 620 });
    expect(drag('nw', -10, -10)).toEqual({ width: 920, height: 620 });
    expect(drag('ne', 10, -10)).toEqual({ width: 920, height: 620 });
    expect(drag('sw', -10, 10)).toEqual({ width: 920, height: 620 });
  });

  it('stays as it is when an edge is dragged along itself', () => {
    expect(drag('e', 0, -50)).toEqual(START);
    expect(drag('s', 50, 0)).toEqual(START);
  });

  it('never goes below the least size', () => {
    expect(drag('e', -100, 0)).toEqual({ width: LEAST.width, height: 600 });
    expect(drag('se', -100, -100)).toEqual(LEAST);
    expect(drag('e', 1, 0, { width: 700, height: 500 })).toEqual(LEAST);
  });

  it('keeps whole pixels', () => {
    expect(drag('e', 0.3, 0)).toEqual({ width: 901, height: 600 });
  });
});
