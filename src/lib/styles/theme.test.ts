// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, describe, expect, it, vi } from 'vitest';

import { followTheme, THEME_ATTRIBUTE, themeOf } from './theme.ts';

import type { ThemePreference } from './theme.ts';

describe('themeOf', () => {
  it.each([
    ['system', false, 'light'],
    ['system', true, 'dark'],
    ['light', true, 'light'],
    ['dark', false, 'dark'],
  ] as const)('takes %s with the system dark: %s as %s', (preference, systemDark, theme) => {
    expect(themeOf(preference, systemDark)).toBe(theme);
  });
});

describe('followTheme', () => {
  // A system whose appearance a test switches, and a document that keeps its attributes.
  function setup(dark: boolean): {
    root: HTMLElement;
    attributes: Map<string, string>;
    switchTo: (next: boolean) => void;
  } {
    const system = { matches: dark, listeners: new Set<() => void>() };
    vi.stubGlobal('window', {
      matchMedia: () => ({
        get matches() {
          return system.matches;
        },
        addEventListener: (_event: string, listener: () => void) => system.listeners.add(listener),
        removeEventListener: (_event: string, listener: () => void) =>
          system.listeners.delete(listener),
      }),
    });
    const attributes = new Map<string, string>();
    const root = {
      setAttribute: (name: string, value: string) => attributes.set(name, value),
    } as unknown as HTMLElement;
    const switchTo = (next: boolean): void => {
      system.matches = next;
      for (const listener of system.listeners) {
        listener();
      }
    };
    return { root, attributes, switchTo };
  }

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('follows the system while that is the choice, and stops when asked', () => {
    const { root, attributes, switchTo } = setup(false);
    const stop = followTheme('system', root);
    expect(attributes.get(THEME_ATTRIBUTE)).toBe('light');
    switchTo(true);
    expect(attributes.get(THEME_ATTRIBUTE)).toBe('dark');
    stop();
    switchTo(false);
    expect(attributes.get(THEME_ATTRIBUTE)).toBe('dark');
  });

  it.each(['light', 'dark'] as ThemePreference[])('keeps %s whatever the system does', (choice) => {
    const { root, attributes, switchTo } = setup(choice === 'light');
    followTheme(choice, root);
    switchTo(choice !== 'dark');
    expect(attributes.get(THEME_ATTRIBUTE)).toBe(choice);
  });
});
