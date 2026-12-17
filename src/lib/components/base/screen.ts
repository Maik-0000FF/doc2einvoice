// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The screen the window is on, as the parts of the interface that draw for
// it (the view of a PDF, the pictures of the files opened last) follow it.
//
// How many pixels of the screen a pixel of the page takes is the scale of
// the screen times the size of the interface. An engine tells its page a
// ratio (`devicePixelRatio`) that holds both, or the scale alone: that
// differs between engines and between versions of one. Which of the two it
// is, is told by the scale the core knows.
//
// | Scale | Size  | Ratio told | Holds     | Density |
// | ----- | ----- | ---------- | --------- | ------- |
// | 1     | 100 % | 1          | the same  | 1       |
// | 1     | 150 % | 1.5        | both      | 1.5     |
// | 1     | 150 % | 1          | the scale | 1.5     |
// | 2     | 50 %  | 1          | both      | 1       |
// | 2     | 50 %  | 2          | the scale | 1       |

/** The scale of the screen, and how much larger the interface is shown, 1 for neither. */
export interface ScreenZoom {
  readonly scale: number;
  readonly zoom: number;
}

let shown: ScreenZoom | undefined;
// Who is told once the size of the interface changes.
const told = new Set<() => void>();

/** How many pixels of the screen a pixel of the page takes, given the ratio the engine tells. */
export function densityOf(ratio: number, screen: ScreenZoom | undefined): number {
  if (screen === undefined) {
    return ratio;
  }
  const { scale, zoom } = screen;
  const holdsBoth = Math.abs(ratio - scale * zoom) <= Math.abs(ratio - scale);
  return holdsBoth ? ratio : ratio * zoom;
}

/** How many pixels of the screen a pixel of the page takes now. */
export function pixelDensity(): number {
  return densityOf(window.devicePixelRatio, shown);
}

/** Takes in which size the interface is shown now, on a screen of which scale. */
export function noteZoom(now: ScreenZoom): void {
  shown = now;
  for (const tell of told) {
    tell();
  }
}

/** Calls `changed` each time the engine tells another ratio; returns what stops it. */
export function whenRatioChanges(changed: () => void): () => void {
  let query: MediaQueryList | undefined;
  function watch(): void {
    query?.removeEventListener('change', onchange);
    query = window.matchMedia(`(resolution: ${String(window.devicePixelRatio)}dppx)`);
    query.addEventListener('change', onchange);
  }
  function onchange(): void {
    watch();
    changed();
  }
  watch();
  return () => {
    query?.removeEventListener('change', onchange);
  };
}

/**
 * Calls `moved` with the pixel density each time it may have changed: the
 * window moved to another screen, or the interface is shown in another
 * size. Returns what stops it.
 */
export function whenDensityChanges(moved: (density: number) => void): () => void {
  const tell = (): void => {
    moved(pixelDensity());
  };
  told.add(tell);
  const stop = whenRatioChanges(tell);
  return () => {
    told.delete(tell);
    stop();
  };
}
