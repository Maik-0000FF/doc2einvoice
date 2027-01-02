// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the parts of the bar of the history stand (HistoryBar.svelte), as the
// model lays out its timeline. The measures are roles of the style
// (roles.css); the bar reads them from there and hands them in, so that the
// style stays their one source.
//
// A slot is a gap between two steps: slot 0 before the first, slot `steps`
// after the last. The marker stands in a slot; the steps before it are made.
//
// Steps may lie in folders, each a tile of its own before what it holds. A
// folder open shows its steps after its tile, on a ground of their own; one
// folded hides them, and the slots between them.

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
  /** The innermost folder it lies in; null outside every folder. */
  readonly folder: number | null;
}

/** A folder as the bar shows it. */
export interface HistoryFolderShown {
  readonly id: number;
  readonly name: string;
  /** The folder it lies in; null for one that lies in no other. */
  readonly parent: number | null;
}

/** What is named in the bar: a step or a folder. */
export interface HistoryNamed {
  readonly kind: 'step' | 'folder';
  readonly id: number;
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
  /** The names of the menu of the steps chosen and of that of the transport. */
  readonly stepsMenu: string;
  readonly controlsMenu: string;
  /** The name of the menu of a folder, and its entries. */
  readonly folderMenu: string;
  readonly fold: string;
  readonly unfold: string;
  readonly rename: string;
  readonly ungroup: string;
  readonly selectSteps: string;
  readonly markerHere: string;
  /** The name of the field a step or a folder is named in. */
  readonly nameField: string;
  /** What the hint of a folder says: what it holds, and what a click does. */
  readonly folderHint: (count: number, open: boolean) => string;
  /**
   * Where a step moved by the keys stands now, as it is announced: its place,
   * the folder it went into, null for out of one, and whether it is applied,
   * where that changed.
   */
  readonly movedTo: (moved: {
    readonly at: number;
    readonly count: number;
    readonly into?: string | null | undefined;
    readonly applied?: boolean | undefined;
  }) => string;
  /** Where the marker stands, as it is announced. */
  readonly markerAt: (at: number, count: number) => string;
}

/** The roles of the measures, as roles.css names them. */
export const HISTORY_TOKENS = {
  step: '--history-step',
  pitch: '--history-pitch',
  gutter: '--history-gutter',
  tray: '--history-tray-pad',
  marker: '--history-marker',
  grab: '--history-marker-grab',
  grabEnd: '--history-marker-grab-end',
} as const;

/** The role of how wide the field is that a step or a folder is named in. */
export const NAME_WIDTH_TOKEN = '--history-name-width';

/** The role of how far the line of a step dragged keeps off the marker beside it. */
export const DROP_GAP_TOKEN = '--history-drop-gap';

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
  /** How far the ground of an open folder reaches past its tile and its last step. */
  readonly tray: number;
  /** How wide the marker is drawn. */
  readonly marker: number;
  /** How wide the marker is grabbed between two steps: the gap between them. */
  readonly grab: number;
  /** How wide it is grabbed before the first step and after the last. */
  readonly grabEnd: number;
}

/** The width of the gap between two steps: the pitch less a step. */
function gap(geometry: HistoryGeometry): number {
  return geometry.pitch - geometry.step;
}

/** What the bar draws, in its order: a step by its place, or a folder. */
export type HistoryItem =
  | { readonly kind: 'step'; readonly at: number }
  | {
      readonly kind: 'folder';
      readonly id: number;
      /** Its steps: from the first to before `end`, those of the folders in it among them. */
      readonly first: number;
      readonly end: number;
      readonly open: boolean;
      /** The folder it lies in, and how many are around it. */
      readonly parent: number | null;
      readonly depth: number;
    };

/** The folders around a step, the outermost first. */
function foldersAround(
  step: HistoryStepShown,
  parents: ReadonlyMap<number, number | null>,
): number[] {
  const around: number[] = [];
  let at = step.folder;
  while (at !== null && parents.has(at) && !around.includes(at)) {
    around.unshift(at);
    at = parents.get(at) ?? null;
  }
  return around;
}

/**
 * What the bar draws of the steps in their folders.
 *
 * | A run of steps                    | Drawn                                       |
 * | --------------------------------- | ------------------------------------------- |
 * | in no folder                      | each                                        |
 * | in a folder folded                | the folder alone                            |
 * | in a folder open                  | the folder, then what it holds the same way |
 */
export function historyItems(
  steps: readonly HistoryStepShown[],
  folders: readonly HistoryFolderShown[],
  open: ReadonlySet<number>,
): HistoryItem[] {
  const parents = new Map(folders.map((folder) => [folder.id, folder.parent]));
  const paths = steps.map((step) => foldersAround(step, parents));
  const items: HistoryItem[] = [];
  const walk = (from: number, to: number, depth: number, parent: number | null): void => {
    let at = from;
    while (at < to) {
      const id = paths[at]?.[depth];
      if (id === undefined) {
        items.push({ kind: 'step', at });
        at += 1;
        continue;
      }
      let end = at + 1;
      while (end < to && paths[end]?.[depth] === id) {
        end += 1;
      }
      const shown = open.has(id);
      items.push({ kind: 'folder', id, first: at, end, open: shown, parent, depth });
      if (shown) {
        walk(at, end, depth + 1, id);
      }
      at = end;
    }
  };
  walk(0, steps.length, 0, null);
  return items;
}

/** A place a step can be dropped at: a slot, and the folder it goes into there. */
export interface HistoryTarget {
  readonly slot: number;
  readonly into: number | null;
  /** The middle of the gap. */
  readonly x: number;
}

/** Where everything in the bar stands. */
export interface HistoryPlaces {
  /** Each item, in the order of the items. */
  readonly items: readonly {
    readonly item: HistoryItem;
    readonly start: number;
    readonly width: number;
  }[];
  /** The grounds of the folders open, the outer ones first. */
  readonly trays: readonly {
    readonly id: number;
    readonly start: number;
    readonly end: number;
    readonly depth: number;
    /**
     * How far it reaches above and below the tiles: a pixel less the deeper it
     * lies, and one at least, so that each stands apart from the one around it.
     */
    readonly reach: number;
  }[];
  /** Where a step can go, from the start on. */
  readonly targets: readonly HistoryTarget[];
  /** The middle of the marker in each slot that is not hidden in a folder. */
  readonly slots: ReadonlyMap<number, number>;
  /** How wide it all is, with the gutter after the last, which holds the marker. */
  readonly width: number;
}

/**
 * Places what the bar draws one after the other. A folder is as wide as its
 * name asks for (`widths`), a step's width until that is measured.
 *
 * | A gap                                | A step goes there           | The marker     |
 * | ------------------------------------ | --------------------------- | -------------- |
 * | before everything                    | to the start, in no folder  | stands there   |
 * | after a step, or a folder folded     | after it, in its folder     | stands there   |
 * | after the tile of a folder open      | into it, at its start       | not: before it |
 * | after the last step in a folder open | into it, at its end         | not: after it  |
 * | after the ground of that folder      | after it, outside           | stands there   |
 *
 * The first gap and the one after everything are as wide as half the marker,
 * as nothing stands on their other side.
 */
export function placeHistory(
  items: readonly HistoryItem[],
  widths: ReadonlyMap<number, number>,
  geometry: HistoryGeometry,
): HistoryPlaces {
  const between = gap(geometry);
  const half = geometry.marker / 2;
  const placed: HistoryPlaces['items'][number][] = [];
  const trays: HistoryPlaces['trays'][number][] = [];
  const targets: HistoryTarget[] = [{ slot: 0, into: null, x: half }];
  const slots = new Map<number, number>([[0, half]]);
  const around: { id: number; start: number; end: number; tray: number }[] = [];
  let x = geometry.gutter;
  const target = (slot: number, into: number | null, stands: boolean): void => {
    const middle = x + between / 2;
    targets.push({ slot, into, x: middle });
    if (stands) {
      slots.set(slot, middle);
    }
  };
  // Whether a folder open ends at a slot: the marker then stands after it.
  const endsFolder = (slot: number): boolean => around.at(-1)?.end === slot;
  const close = (slot: number): void => {
    while (endsFolder(slot)) {
      const folder = around.pop();
      if (folder === undefined) {
        return;
      }
      const end = x - between + geometry.tray;
      const tray = trays[folder.tray];
      if (tray !== undefined) {
        trays[folder.tray] = { ...tray, end };
      }
      x = end;
      target(slot, around.at(-1)?.id ?? null, !endsFolder(slot));
      x += between;
    }
  };
  for (const item of items) {
    const into = around.at(-1)?.id ?? null;
    if (item.kind === 'folder' && item.open) {
      trays.push({
        id: item.id,
        start: x,
        end: x,
        depth: item.depth,
        reach: Math.max(geometry.tray - item.depth, 1),
      });
      around.push({ id: item.id, start: x, end: item.end, tray: trays.length - 1 });
      x += geometry.tray;
    }
    const width = item.kind === 'step' ? geometry.step : (widths.get(item.id) ?? geometry.step);
    placed.push({ item, start: x, width });
    x += width;
    if (item.kind === 'folder' && item.open) {
      target(item.first, item.id, false);
      x += between;
      continue;
    }
    const slot = item.kind === 'step' ? item.at + 1 : item.end;
    target(slot, into, !endsFolder(slot));
    x += between;
    close(slot);
  }
  // After everything the marker stands clear of the last one.
  const last = targets.at(-1);
  if (last !== undefined && items.length > 0) {
    targets[targets.length - 1] = { ...last, x: x + half };
    slots.set(last.slot, x + half);
  }
  return {
    items: placed,
    trays,
    targets,
    slots,
    width: (items.length > 0 ? x : 0) + geometry.gutter,
  };
}

/**
 * The middle of the marker in a slot: its own gap, or, hidden in a folder
 * folded, the gap right after that folder.
 */
export function markerMiddle(slot: number, places: HistoryPlaces): number {
  const own = places.slots.get(slot);
  if (own !== undefined) {
    return own;
  }
  const hiding = places.items
    .map(({ item }) => item)
    .find((item) => item.kind === 'folder' && !item.open && item.first < slot && slot < item.end);
  const after =
    hiding?.kind === 'folder'
      ? places.targets.find((each) => each.slot === hiding.end && each.into === hiding.parent)
      : undefined;
  return (after ?? places.targets.at(-1))?.x ?? 0;
}

/**
 * The slot a marker taken from the slot `from` goes to at a place in the bar.
 *
 * | The gap nearest to the place             | The slot                             |
 * | ---------------------------------------- | ------------------------------------ |
 * | any but that the marker stands in        | that of the gap                      |
 * | the one it stands in, its slot shown     | its own, which is that of the gap    |
 * | the one it stands in, its slot hidden in | its own: a press that moves nothing, |
 * | a folder folded before the gap           | or a drag back, changes no value     |
 */
export function slotAt(x: number, from: number, places: HistoryPlaces): number {
  let best = 0;
  let distance = Number.POSITIVE_INFINITY;
  for (const [slot, middle] of places.slots) {
    const away = Math.abs(middle - x);
    if (away < distance) {
      best = slot;
      distance = away;
    }
  }
  return places.slots.get(best) === markerMiddle(from, places) ? from : best;
}

/** Where a step dragged goes, and on which side of the marker. */
export interface HistoryDrop extends HistoryTarget {
  /** Before the marker: it is made there. */
  readonly before: boolean;
}

/**
 * Where a step dragged to a place in the bar goes, as the model has it.
 *
 * | The place                             | It goes                                    |
 * | ------------------------------------- | ------------------------------------------ |
 * | on the tile of a folder folded        | before that folder                         |
 * | on the tile of a folder open          | into it, at its start                      |
 * | anywhere else                         | to the nearest gap; one in an open folder  |
 * |                                       | only from the ground of that folder        |
 *
 * It is made where its slot lies before the marker, or, at the marker's own,
 * where the place is left of it.
 */
export function dropAt(x: number, marker: number, places: HistoryPlaces): HistoryDrop {
  const on = places.items.find(
    ({ item, start, width }) => item.kind === 'folder' && start <= x && x <= start + width,
  );
  const reached =
    on === undefined
      ? undefined
      : places.targets.findLast((each) =>
          on.item.kind === 'folder' && on.item.open
            ? each.slot === on.item.first && each.into === on.item.id
            : each.x <= on.start,
        );
  const grounds = new Map(places.trays.map((tray) => [tray.id, tray]));
  const within = ({ into }: HistoryTarget): boolean => {
    const ground = into === null ? undefined : grounds.get(into);
    return ground === undefined || (ground.start <= x && x <= ground.end);
  };
  const nearest = places.targets
    .filter(within)
    .reduce<HistoryTarget>(
      (best, each) => (Math.abs(each.x - x) < Math.abs(best.x - x) ? each : best),
      places.targets[0] ?? { slot: 0, into: null, x: 0 },
    );
  const target = reached ?? nearest;
  const before =
    target.slot < marker || (target.slot === marker && x < markerMiddle(marker, places));
  return { ...target, before };
}

/**
 * Where a step goes that is moved one place by the keys, or nowhere at an end.
 *
 * | Beside it, the way it goes            | It goes                               |
 * | ------------------------------------- | ------------------------------------- |
 * | another step                          | past it                               |
 * | the marker                            | past it, its place among the steps    |
 * |                                       | the same: made, or not any more       |
 * | a folder folded                       | past all of it                        |
 * | a folder open                         | into it, at that end                  |
 * | the end of the folder it lies in      | out of it, beside it                  |
 * | nothing                               | nowhere                               |
 */
export function nextPlace(
  at: number,
  folder: number | null,
  way: 'back' | 'on',
  marker: number,
  places: HistoryPlaces,
): HistoryDrop | undefined {
  const markerAt = markerMiddle(marker, places);
  // Every gap in turn; the one the marker stands in on both sides of it.
  const gaps = places.targets.flatMap((target): HistoryDrop[] =>
    target.slot === marker && target.x === markerAt
      ? [
          { ...target, before: true },
          { ...target, before: false },
        ]
      : [
          {
            ...target,
            before: target.slot < marker || (target.slot === marker && target.x < markerAt),
          },
        ],
  );
  const beside = way === 'on' ? at + 1 : at;
  const own = gaps.findIndex(
    (gap) => gap.slot === beside && gap.into === folder && gap.before === at < marker,
  );
  if (own < 0) {
    return undefined;
  }
  const ahead = way === 'on' ? gaps.slice(own + 1) : gaps.slice(0, own).reverse();
  return ahead.find((gap) => !dropChangesNothing(at, folder, gap, marker));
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

/** How a step was clicked: alone, with Ctrl (Command on macOS), or with Shift. */
export interface StepClick {
  readonly id: number;
  readonly toggle: boolean;
  readonly range: boolean;
}

/**
 * The steps chosen after a click, as the model chooses its chips, and the
 * step a range is counted from then.
 *
 * | Clicked                        | Chosen afterwards                     | Counted from |
 * | ------------------------------ | ------------------------------------- | ------------ |
 * | alone                          | that one                              | it           |
 * | with Ctrl, not chosen          | those before, and it                  | it           |
 * | with Ctrl, chosen              | those before, without it              | it           |
 * | with Shift                     | all from where it is counted to it,   | as before    |
 * |                                | in the order of the steps             |              |
 * | with Shift and Ctrl            | those before, and that range          | as before    |
 * | with Shift, nothing counted    | from the first chosen, else it alone  | that one     |
 */
export function chosenAfter(
  click: StepClick,
  order: readonly number[],
  chosen: readonly number[],
  from: number | undefined,
): { readonly chosen: number[]; readonly from: number } {
  if (click.range) {
    const start = from ?? chosen[0] ?? click.id;
    const [a, b] = [order.indexOf(start), order.indexOf(click.id)].sort((x, y) => x - y);
    const span = a === undefined || b === undefined || a < 0 ? [click.id] : order.slice(a, b + 1);
    const kept = click.toggle ? chosen.filter((id) => !span.includes(id)) : [];
    return { chosen: order.filter((id) => kept.includes(id) || span.includes(id)), from: start };
  }
  if (click.toggle) {
    const next = chosen.includes(click.id)
      ? chosen.filter((id) => id !== click.id)
      : order.filter((id) => chosen.includes(id) || id === click.id);
    return { chosen: next, from: click.id };
  }
  return { chosen: [click.id], from: click.id };
}

/**
 * Where the line stands that shows where a step dragged would go: in the
 * middle of its gap, or beside the marker where that stands in it, on the
 * side the step would go to, as the model draws it.
 */
export function dropLine(
  drop: HistoryDrop,
  markerAt: number,
  geometry: HistoryGeometry,
  off: number,
): number {
  if (drop.x !== markerAt) {
    return drop.x;
  }
  const beside = geometry.marker / 2 + off;
  return drop.before ? drop.x - beside : drop.x + beside;
}

/**
 * Whether a step dropped stays as it was: at its own place, in its folder, on
 * the side of the marker it stands on.
 */
export function dropChangesNothing(
  at: number,
  folder: number | null,
  drop: Pick<HistoryDrop, 'slot' | 'into' | 'before'>,
  marker: number,
): boolean {
  const own = drop.slot === at || drop.slot === at + 1;
  const made = at < marker;
  const madeThen = drop.slot < marker || (drop.slot === marker && drop.before);
  return own && drop.into === folder && made === madeThen;
}

/**
 * Whether steps can be put into a folder: they follow one another. The core
 * says the same (`Layout::group`); the menu asks here, as it opens at once.
 */
export function canGroup(order: readonly number[], chosen: readonly number[]): boolean {
  const places = chosen.map((id) => order.indexOf(id)).sort((a, b) => a - b);
  const [first] = places;
  return first !== undefined && first >= 0 && places.every((at, index) => at === first + index);
}
