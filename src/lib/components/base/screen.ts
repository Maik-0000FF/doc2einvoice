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

/** What a length on the screen may be over a whole pixel by the arithmetic alone. */
const ROUNDED = 1e-6;

/** The parts of a pixel the engines lay out by. */
const LAYOUT_PARTS = 64;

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

/**
 * The gap between boxes of one width, at least `gap`, so that each starts at
 * the same part of a pixel of the screen. They are then rounded onto whole
 * pixels alike, and every gap between them is drawn as wide. It is given in
 * the parts of a pixel the engines lay out by, the nearest one: they would cut
 * off what is finer, at every box anew.
 *
 * | Width, gap, density | Gap      | One box and its gap on the screen |
 * | ------------------- | -------- | --------------------------------- |
 * | 80, 3, 1            | 3        | 83                                |
 * | 102.5, 3, 1         | 3.5      | 106                               |
 * | 102.5, 3, 1.2       | 3.328125 | 127, all but a hair               |
 * | 80, 3, 2            | 3        | 166                               |
 */
export function evenGap(width: number, gap: number, density: number): number {
  const exact = Math.ceil((width + gap) * density - ROUNDED) / density - width;
  return Math.round(exact * LAYOUT_PARTS) / LAYOUT_PARTS;
}

/**
 * How close to half a pixel an edge may lie before it counts as on the turn:
 * more than the hairs of a whole row of boxes come to.
 */
const TURN = 0.2;

/** The steps boxes are moved by until none of their edges lies there. */
const MOVE_STEP = 0.05;

/**
 * How far to move boxes of one width, the first of them at `left`, so that
 * none of their edges lies at half a pixel of the screen, where a hair of
 * difference rounds one up and the next down. Less than a pixel of the
 * screen; nothing where no edge lies there.
 *
 * | Left, width, density | Moved by |
 * | -------------------- | -------- |
 * | 10, 80, 1            | 0        |
 * | 10.5, 80, 1          | 0.2      |
 * | 10, 80.5, 1          | 0.2      |
 * | 10.2, 80.2, 1        | 0.5: the right edge lies there, then the left |
 */
export function offTheTurn(left: number, width: number, density: number): number {
  const clear = (edge: number): boolean =>
    Math.abs(edge - Math.floor(edge) - 0.5) >= TURN - ROUNDED;
  for (let moved = 0; moved < 1; moved += MOVE_STEP) {
    if (clear(left * density + moved) && clear((left + width) * density + moved)) {
      return moved / density;
    }
  }
  return 0;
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
