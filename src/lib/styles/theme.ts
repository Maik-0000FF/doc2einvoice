// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Which appearance the window has. The colours of both stand in look.css:
// the light ones on :root, the dark ones on [data-theme='dark']. The
// application always sets the attribute itself, also when it follows the
// system, so that no colour has to stand twice.

/** What the user chose: the appearance of the system, or one of the two. */
export type ThemePreference = 'system' | 'light' | 'dark';

/** The appearance the window has. */
export type Theme = 'light' | 'dark';

/** A colour of the style, named by its token, as a control is given one to be drawn in. */
export type ColorToken = `var(--color-${string})`;

/** The attribute of the document the tokens of the dark appearance hang on. */
export const THEME_ATTRIBUTE = 'data-theme';

/** The attribute of the document while fields are set in letters of one width (base.css). */
export const FIXED_WIDTH_ATTRIBUTE = 'data-fixed-width';

/** Asks the system whether it is dark. */
export const SYSTEM_DARK = '(prefers-color-scheme: dark)';

/**
 * The appearance for a choice, with the system dark or not.
 *
 * | Choice | System dark | Appearance |
 * | ------ | ----------- | ---------- |
 * | system | no          | light      |
 * | system | yes         | dark       |
 * | light  | any         | light      |
 * | dark   | any         | dark       |
 */
export function themeOf(preference: ThemePreference, systemDark: boolean): Theme {
  if (preference === 'system') {
    return systemDark ? 'dark' : 'light';
  }
  return preference;
}

/**
 * Gives the document the appearance chosen, and keeps it on the one of the
 * system while that is the choice. Returns what stops following the system.
 */
export function followTheme(
  preference: ThemePreference,
  root: HTMLElement = document.documentElement,
): () => void {
  const system = window.matchMedia(SYSTEM_DARK);
  const apply = (): void => {
    root.setAttribute(THEME_ATTRIBUTE, themeOf(preference, system.matches));
  };
  apply();
  if (preference !== 'system') {
    return () => undefined;
  }
  system.addEventListener('change', apply);
  return () => {
    system.removeEventListener('change', apply);
  };
}
