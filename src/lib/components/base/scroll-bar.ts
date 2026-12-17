// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the thumb of a scroll bar stands and how long it is (scroll-area.ts),
// along one axis: as much of the track as the view shows of the content,
// never shorter than its least length, at the place the view has scrolled
// to.

/** One axis of an area that scrolls, in pixels. */
export interface ScrollAxis {
  /** How much the view shows. */
  readonly view: number;
  /** How much the content holds. */
  readonly content: number;
  /** How far the view has scrolled. */
  readonly scrolled: number;
  /** How long the track of the bar is. */
  readonly track: number;
  /** The least length of the thumb. */
  readonly least: number;
}

/**
 * What content may measure beyond its view without being any longer: where
 * the interface is shown larger or smaller, a pixel of the page is no whole
 * one of the screen, and an engine rounds the two apart.
 */
const ROUNDED_APART = 1;

/**
 * Whether the content is longer than its view, so that there is something to
 * scroll.
 *
 * | View, content | Scrolls              |
 * | ------------- | -------------------- |
 * | 100, 100      | no                   |
 * | 100, 101      | no: rounded apart    |
 * | 100, 102      | yes                  |
 * | 100, 99       | no                   |
 */
export function overflows(content: number, view: number): boolean {
  return content - view > ROUNDED_APART;
}

/**
 * The thumb on its track, or none where nothing scrolls.
 *
 * | View, content, scrolled, track, least | Thumb (start, length) |
 * | ------------------------------------- | --------------------- |
 * | 100, 100, 0, 100, 20                  | none: nothing scrolls |
 * | 100, 101, 0, 100, 20                  | none: rounded apart   |
 * | 100, 400, 0, 100, 20                  | 0, 25                 |
 * | 100, 400, 300, 100, 20                | 75, 25: at the end    |
 * | 100, 400, 150, 100, 20                | 37.5, 25: halfway     |
 * | 100, 10000, 0, 100, 20                | 0, 20: never shorter  |
 * | 100, 10000, 9900, 100, 20             | 80, 20                |
 * | 100, 400, 500, 100, 20                | 75, 25: held at end   |
 * | 0, 400, 0, 0, 20                      | none: no track        |
 */
export function thumbOn(axis: ScrollAxis): { start: number; length: number } | undefined {
  const range = axis.content - axis.view;
  if (!overflows(axis.content, axis.view) || !(axis.track > 0) || !(axis.view > 0)) {
    return undefined;
  }
  const length = Math.min(
    axis.track,
    Math.max(axis.least, (axis.track * axis.view) / axis.content),
  );
  const share = Math.min(1, Math.max(0, axis.scrolled / range));
  return { start: (axis.track - length) * share, length };
}

/**
 * How far the view scrolls for a move of the thumb by `moved` pixels: the
 * thumb crosses its free track while the view crosses all it can scroll.
 *
 * | Track, thumb, content, view, moved | Scrolls by |
 * | ---------------------------------- | ---------- |
 * | 100, 25, 400, 100, 75              | 300        |
 * | 100, 25, 400, 100, 0               | 0          |
 * | 100, 100, 100, 100, 10             | 0: no room |
 */
export function scrolledBy(
  track: number,
  thumb: number,
  content: number,
  view: number,
  moved: number,
): number {
  const free = track - thumb;
  return free > 0 ? (moved * (content - view)) / free : 0;
}
