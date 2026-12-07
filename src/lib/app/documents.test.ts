// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The tabs of the open files, row by row of the tables in documents.ts.

import { describe, expect, it } from 'vitest';

import {
  NO_TABS,
  type OpenDocument,
  type Tabs,
  activeDocument,
  closed,
  opened,
  shown,
} from './documents.ts';

const draft = (id: number): OpenDocument => ({ id, kind: 'draft' });
const check = (id: number): OpenDocument => ({ id, kind: 'check' });
const ids = (tabs: Tabs): number[] => tabs.list.map((each) => each.id);

/** Three tabs, 1, 2 and 3, the one of `active` shown. */
const three = (active: number): Tabs => ({ list: [draft(1), check(2), draft(3)], active });

describe('opened', () => {
  it('shows the first file alone', () => {
    const tabs = opened(NO_TABS, draft(1));
    expect(ids(tabs)).toEqual([1]);
    expect(tabs.active).toBe(1);
  });

  it('puts a file right after the tab shown, and shows it', () => {
    const tabs = opened(three(1), check(4));
    expect(ids(tabs)).toEqual([1, 4, 2, 3]);
    expect(tabs.active).toBe(4);
    expect(ids(opened(three(3), draft(4)))).toEqual([1, 2, 3, 4]);
  });

  it('shows the tab of a file open already, and adds none', () => {
    const tabs = opened(three(1), draft(3));
    expect(ids(tabs)).toEqual([1, 2, 3]);
    expect(tabs.active).toBe(3);
  });
});

describe('closed', () => {
  it('keeps the tab shown where another is closed', () => {
    const tabs = closed(three(1), 3);
    expect(ids(tabs)).toEqual([1, 2]);
    expect(tabs.active).toBe(1);
  });

  it('shows the tab after the one shown that is closed', () => {
    expect(closed(three(2), 2).active).toBe(3);
  });

  it('shows the tab before the last one, where that is closed', () => {
    expect(closed(three(3), 3).active).toBe(2);
  });

  it('shows none once the only tab is closed', () => {
    expect(closed(opened(NO_TABS, draft(1)), 1)).toEqual(NO_TABS);
  });

  it('changes nothing for a tab not open', () => {
    const tabs = three(2);
    expect(closed(tabs, 9)).toBe(tabs);
  });
});

describe('shown', () => {
  it('shows the tab named, and leaves the tabs where it is not open', () => {
    expect(shown(three(1), 2).active).toBe(2);
    const tabs = three(1);
    expect(shown(tabs, 9)).toBe(tabs);
  });

  it('names the document shown', () => {
    expect(activeDocument(three(2))).toEqual(check(2));
    const none: Tabs = NO_TABS;
    expect(activeDocument(none)).toBeUndefined();
  });
});
