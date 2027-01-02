// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The files open in the window, one tab each, in the order of their tabs,
// and the one that is shown. A tab is named by the identifier the core holds
// its document by, a draft or a check alike.

/** What a tab holds. */
export type DocumentKind = 'draft' | 'check';

/** An open file, as its tab stands for it. */
export interface OpenDocument {
  /** The identifier the core holds the document by. */
  readonly id: number;
  readonly kind: DocumentKind;
}

/** The tabs, in their order, and the one shown; none while no file is open. */
export interface Tabs<Document extends OpenDocument = OpenDocument> {
  readonly list: readonly Document[];
  readonly active: number | undefined;
}

/**
 * Which of the tabs have to say what they are beside their name: those another
 * tab of another kind shares the name with, as a check and the draft made from
 * it do. Files of one name and one kind lie in different folders; saying the
 * kind would not tell them apart.
 */
export function namedAlike(
  tabs: readonly { readonly name: string; readonly kind: string }[],
): boolean[] {
  return tabs.map((tab) => tabs.some((each) => each.name === tab.name && each.kind !== tab.kind));
}

/** No file open. */
export const NO_TABS: Tabs<never> = { list: [], active: undefined };

/** The place of the tab of `id` in the row, or -1 where it has none. */
function placeOf(tabs: Tabs, id: number | undefined): number {
  return tabs.list.findIndex((each) => each.id === id);
}

/**
 * The tabs once a file was opened, and that file shown.
 *
 * | Opened                               | Tabs afterwards                       |
 * | ------------------------------------ | ------------------------------------- |
 * | a file, no tab open                  | its tab alone, shown                  |
 * | a file, a tab shown                  | its tab right after the one shown,    |
 * |                                      | and shown                             |
 * | a file whose tab is open already     | unchanged, that tab shown             |
 */
export function opened<Document extends OpenDocument>(
  tabs: Tabs<Document>,
  document: Document,
): Tabs<Document> {
  if (placeOf(tabs, document.id) >= 0) {
    return { list: tabs.list, active: document.id };
  }
  const at = placeOf(tabs, tabs.active) + 1;
  return {
    list: [...tabs.list.slice(0, at), document, ...tabs.list.slice(at)],
    active: document.id,
  };
}

/**
 * The tabs once the tab of `id` was closed.
 *
 * | Closed                               | Shown afterwards                      |
 * | ------------------------------------ | ------------------------------------- |
 * | a tab not shown                      | the one shown before                  |
 * | the tab shown, a tab after it        | the tab after it                      |
 * | the tab shown, the last in the row   | the tab before it                     |
 * | the only tab                         | none                                  |
 * | a tab not open                       | unchanged                             |
 */
export function closed<Document extends OpenDocument>(
  tabs: Tabs<Document>,
  id: number,
): Tabs<Document> {
  const at = placeOf(tabs, id);
  if (at < 0) {
    return tabs;
  }
  const list = tabs.list.filter((each) => each.id !== id);
  if (tabs.active !== id) {
    return { list, active: tabs.active };
  }
  const next = list[Math.min(at, list.length - 1)];
  return { list, active: next?.id };
}

/**
 * The tabs with the tab of `id` shown; unchanged where it is not open.
 */
export function shown<Document extends OpenDocument>(
  tabs: Tabs<Document>,
  id: number,
): Tabs<Document> {
  return placeOf(tabs, id) < 0 ? tabs : { list: tabs.list, active: id };
}

/** The document shown, if a tab is. */
export function activeDocument<Document extends OpenDocument>(
  tabs: Tabs<Document>,
): Document | undefined {
  return tabs.list.find((each) => each.id === tabs.active);
}

/**
 * The tabs with the tab of `id` moved to `place` in the row, as a tab
 * dragged there is; the one shown stays shown.
 *
 * | Moved                                | Row afterwards                        |
 * | ------------------------------------ | ------------------------------------- |
 * | to another place                     | the tab there, the others in order    |
 * | to its own place                     | unchanged                             |
 * | past the end                         | at the end                            |
 * | a tab not open                       | unchanged                             |
 */
export function moved<Document extends OpenDocument>(
  tabs: Tabs<Document>,
  id: number,
  place: number,
): Tabs<Document> {
  const at = placeOf(tabs, id);
  const document = tabs.list[at];
  if (document === undefined || at === place) {
    return tabs;
  }
  const others = tabs.list.filter((each) => each.id !== id);
  const to = Math.min(Math.max(place, 0), others.length);
  return {
    list: [...others.slice(0, to), document, ...others.slice(to)],
    active: tabs.active,
  };
}

/**
 * The tab shown after the next (`forward`) or the one before, round from the
 * last to the first, as Ctrl+Tab and Ctrl+Shift+Tab go.
 *
 * | Tabs                                 | Shown afterwards                      |
 * | ------------------------------------ | ------------------------------------- |
 * | fewer than two                       | unchanged                             |
 * | forward, from the last               | the first                             |
 * | back, from the first                 | the last                              |
 * | otherwise                            | the neighbour on that side            |
 */
export function cycled<Document extends OpenDocument>(
  tabs: Tabs<Document>,
  forward: boolean,
): Tabs<Document> {
  const count = tabs.list.length;
  if (count < 2) {
    return tabs;
  }
  const at = Math.max(placeOf(tabs, tabs.active), 0);
  const next = tabs.list[(at + (forward ? 1 : count - 1)) % count];
  return { list: tabs.list, active: next?.id };
}

/** What the menu of a tab offers, in the order it lists them. */
export type TabChoice = 'save' | 'saveAs' | 'close' | 'closeOthers' | 'closeAll';

/**
 * The entries of the menu of the tab of `id`, in their order: saving first,
 * as it is done before closing, then closing that tab, the others, all.
 *
 * | Tab                                  | Entries                               |
 * | ------------------------------------ | ------------------------------------- |
 * | a draft                              | save, save as, close, close the       |
 * |                                      | others, close all                     |
 * | a check                              | close, close the others, close all:   |
 * |                                      | a check holds nothing to save         |
 * | the only tab                         | without closing the others            |
 * | a tab not open                       | none                                  |
 */
export function tabChoices(tabs: Tabs, id: number): TabChoice[] {
  const tab = tabs.list.find((each) => each.id === id);
  if (tab === undefined) {
    return [];
  }
  return [
    ...(tab.kind === 'draft' ? (['save', 'saveAs'] as const) : []),
    'close',
    ...(tabs.list.length > 1 ? (['closeOthers'] as const) : []),
    'closeAll',
  ];
}
