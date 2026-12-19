// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the parts of the bar of the history stand (HistoryBar.svelte), as the
// model lays out its timeline. The measures are roles of the style
// (roles.css); the bar reads them from there and hands them in, so that the
// style stays their one source.
//
// A slot is a gap between two steps: slot 0 before the first, slot `steps`
// after the last. The marker stands in a slot; the steps before it are made.

import { MILLISECONDS_PER_SECOND } from '#lib/i18n/format.ts';

import type { HintParts } from './hint.ts';
import type { IconDrawing } from './icon.ts';

/** A step as the bar shows it. */
export interface HistoryStepShown {
  readonly id: number;
  readonly icon: IconDrawing;
  readonly hint: HintParts;
  /** Left out though it stands before the marker. */
  readonly struck: boolean;
  readonly failed: boolean;
  /** What it changed is under the pointer or the focus elsewhere. */
  readonly lit: boolean;
}

/** The texts of the bar, in the language shown. */
export interface HistoryTexts {
  readonly title: string;
  readonly first: string;
  readonly back: string;
  readonly play: string;
  readonly playFromStart: string;
  readonly stop: string;
  readonly forward: string;
  readonly last: string;
  readonly markerHint: string;
  /** Where the marker stands, as it is announced. */
  readonly markerAt: (at: number, count: number) => string;
}

/** The roles of the measures, as roles.css names them. */
export const HISTORY_TOKENS = {
  step: '--history-step',
  pitch: '--history-pitch',
  gutter: '--history-gutter',
  marker: '--history-marker',
  grab: '--history-marker-grab',
  grabEnd: '--history-marker-grab-end',
} as const;

/** The role of the pause between two steps played. */
export const PLAY_TOKEN = '--history-play';

/**
 * The roles of the rolling at an edge while the marker is dragged: how wide
 * the band at an edge is, how fast it rolls deep in it in pixels a second,
 * and the longest time between two frames that counts.
 */
export const EDGE_TOKENS = {
  band: '--history-edge-band',
  speed: '--history-edge-speed',
  most: '--history-edge-frame-most',
} as const;

/**
 * How hard a drag pulls the steps towards an edge, as the model rolls them:
 * from 0 at the inner side of the band to 1 at the edge and past it;
 * towards the start positive, towards the end negative.
 *
 * | The pointer                          | Pull                     |
 * | ------------------------------------ | ------------------------ |
 * | between the bands                    | 0                        |
 * | in the band at the start, half deep  | 0.5                      |
 * | at the start, or past it             | 1                        |
 * | in the band at the end, half deep    | -0.5                     |
 * | at the end, or past it               | -1                       |
 * | no band                              | 0                        |
 */
export function edgePull(at: number, start: number, end: number, band: number): number {
  if (!(band > 0)) {
    return 0;
  }
  const near = (depth: number): number => Math.min(1, Math.max(0, depth / band));
  return near(start + band - at) - near(at - (end - band));
}

/**
 * How far the steps roll in a frame, as a change of how far they are
 * scrolled: against the pull, by the speed for the time since the frame
 * before, that time counted at most as long as `most`.
 */
export function edgeRoll(pull: number, speed: number, elapsed: number, most: number): number {
  return (-pull * speed * Math.min(Math.max(0, elapsed), most)) / MILLISECONDS_PER_SECOND;
}

/** The measures of the bar, in pixels. */
export interface HistoryGeometry {
  /** How wide a step is. */
  readonly step: number;
  /** From the start of one step to that of the next. */
  readonly pitch: number;
  /** Before the first step, and after the end slot. */
  readonly gutter: number;
  /** How wide the marker is drawn. */
  readonly marker: number;
  /** How wide the marker is grabbed between two steps: the gap between them. */
  readonly grab: number;
  /** How wide it is grabbed before the first step and after the last. */
  readonly grabEnd: number;
}

/** Where the step at a position begins. */
export function stepStart(at: number, geometry: HistoryGeometry): number {
  return geometry.gutter + at * geometry.pitch;
}

/** The width of the gap between two steps: the pitch less a step. */
function gap(geometry: HistoryGeometry): number {
  return geometry.pitch - geometry.step;
}

/**
 * The middle of the marker in a slot.
 *
 * | Slot                      | Middle                                        |
 * | ------------------------- | --------------------------------------------- |
 * | 0, steps there or not     | half a marker from the start                  |
 * | between two steps         | in the middle of the gap before the later one |
 * | the end, after the last   | half a marker after the gap behind the last   |
 */
export function slotMiddle(slot: number, steps: number, geometry: HistoryGeometry): number {
  const half = geometry.marker / 2;
  if (slot <= 0) {
    return half;
  }
  if (slot >= steps) {
    return stepStart(steps, geometry) + half;
  }
  return stepStart(slot, geometry) - gap(geometry) / 2;
}

/**
 * The slot nearest to a place in the bar: where a marker or a step dragged
 * there goes, and on which side of the marker.
 *
 * | The place                                  | Slot              | Before |
 * | ------------------------------------------ | ----------------- | ------ |
 * | before the first middle                    | 0                 | before a marker after it |
 * | nearer one middle than any other           | that one          | slot < marker, or at the marker's own left of it |
 * | after the last middle                      | the end           |        |
 */
export function slotAt(
  x: number,
  steps: number,
  marker: number,
  geometry: HistoryGeometry,
): { readonly slot: number; readonly before: boolean } {
  let best = 0;
  let distance = Number.POSITIVE_INFINITY;
  for (let slot = 0; slot <= steps; slot += 1) {
    const away = Math.abs(slotMiddle(slot, steps, geometry) - x);
    if (away < distance) {
      best = slot;
      distance = away;
    }
  }
  const middle = slotMiddle(marker, steps, geometry);
  return { slot: best, before: best < marker || (best === marker && x < middle) };
}

/**
 * Where the marker is grabbed, around its middle: in the gap between two
 * steps only, so that a step beside it keeps its own clicks; wider at the
 * ends, where no step is beside it.
 */
export function grabWidth(slot: number, steps: number, geometry: HistoryGeometry): number {
  return slot <= 0 || slot >= steps ? geometry.grabEnd : geometry.grab;
}

/**
 * How wide the content of the bar is: every step, and the gutter after the
 * last, which holds the marker at the end; without steps the gutter alone.
 */
export function contentWidth(steps: number, geometry: HistoryGeometry): number {
  return (steps > 0 ? stepStart(steps, geometry) : 0) + geometry.gutter;
}

/**
 * The slot the transport goes to, from the marker, among `steps`.
 *
 * | Asked     | Slot                           |
 * | --------- | ------------------------------ |
 * | first     | 0                              |
 * | back      | one before, not below 0        |
 * | on        | one after, not past the end    |
 * | last      | the end                        |
 */
export function transportSlot(
  way: 'first' | 'back' | 'on' | 'last',
  marker: number,
  steps: number,
): number {
  switch (way) {
    case 'first':
      return 0;
    case 'back':
      return Math.max(0, marker - 1);
    case 'on':
      return Math.min(steps, marker + 1);
    case 'last':
      return steps;
  }
}
