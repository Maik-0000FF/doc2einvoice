// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { whenFocusLeft } from './focus.ts';

describe('whenFocusLeft', () => {
  // The region holds one element; the focus is on it or elsewhere.
  let focusedInRegion: boolean;
  let windowFocused: boolean;
  const inside = {};
  const region = { contains: (element: unknown) => element === inside } as unknown as Element;

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal('document', {
      hasFocus: () => windowFocused,
      get activeElement() {
        return focusedInRegion ? inside : {};
      },
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it.each([
    ['in the window, outside the region', true, false, () => region, true],
    ['in the window, back in the region', true, true, () => region, false],
    ['in another window', false, false, () => region, false],
    ['in the window, the region gone', true, false, () => undefined, true],
  ])('with the focus %s, calls back: %s', (_case, inWindow, back, of, called) => {
    windowFocused = inWindow;
    focusedInRegion = back;
    const left = vi.fn();
    whenFocusLeft(of, left);
    expect(left).not.toHaveBeenCalled();
    vi.runAllTimers();
    expect(left).toHaveBeenCalledTimes(called ? 1 : 0);
  });
});
