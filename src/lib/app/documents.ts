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
