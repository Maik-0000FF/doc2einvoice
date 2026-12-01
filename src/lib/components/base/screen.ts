// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The screen the window is on, as the parts of the interface that draw for
// it (the view of a PDF, the pictures of the files opened last) follow it.

/**
 * Calls `moved` with the new pixel density once the window moves to a screen
 * of another density than `density`; the returned function stops watching.
 * Called anew with the new density, it watches for the next move.
 */
export function whenDensityChanges(density: number, moved: (density: number) => void): () => void {
  const query = window.matchMedia(`(resolution: ${String(density)}dppx)`);
  const changed = (): void => {
    moved(window.devicePixelRatio);
  };
  query.addEventListener('change', changed);
  return () => {
    query.removeEventListener('change', changed);
  };
}
