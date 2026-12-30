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
  cycled,
  moved,
  opened,
  shown,
  tabChoices,
  namedAlike,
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

describe('moved', () => {
  it('moves a tab to another place, the one shown staying shown', () => {
    const tabs = moved(three(2), 1, 2);
    expect(ids(tabs)).toEqual([2, 3, 1]);
    expect(tabs.active).toBe(2);
    expect(ids(moved(three(2), 3, 0))).toEqual([3, 1, 2]);
  });

  it('puts a tab moved past the end at the end', () => {
    expect(ids(moved(three(1), 1, 9))).toEqual([2, 3, 1]);
  });

  it('changes nothing for its own place, nor for a tab not open', () => {
    const tabs = three(1);
    expect(moved(tabs, 2, 1)).toBe(tabs);
    expect(moved(tabs, 9, 0)).toBe(tabs);
  });
});

describe('cycled', () => {
  it('goes to the next tab, and round from the last to the first', () => {
    expect(cycled(three(1), true).active).toBe(2);
    expect(cycled(three(3), true).active).toBe(1);
  });

  it('goes to the tab before, and round from the first to the last', () => {
    expect(cycled(three(2), false).active).toBe(1);
    expect(cycled(three(1), false).active).toBe(3);
  });

  it('changes nothing with fewer than two tabs', () => {
    const one = opened(NO_TABS, draft(1));
    expect(cycled(one, true)).toBe(one);
  });
});

describe('tabChoices', () => {
  it('offers saving for a draft, and closing for every tab', () => {
    expect(tabChoices(three(1), 1)).toEqual(['save', 'saveAs', 'close', 'closeOthers', 'closeAll']);
    expect(tabChoices(three(1), 2)).toEqual(['close', 'closeOthers', 'closeAll']);
  });

  it('offers no closing of the others for the only tab, and nothing for a tab not open', () => {
    expect(tabChoices(opened(NO_TABS, draft(1)), 1)).toEqual([
      'save',
      'saveAs',
      'close',
      'closeAll',
    ]);
    expect(tabChoices(three(1), 9)).toEqual([]);
  });
});

describe('namedAlike', () => {
  it('names the kind only where another kind has the same name', () => {
    expect(
      namedAlike([
        { name: 'a.pdf', kind: 'check' },
        { name: 'a.pdf', kind: 'draft' },
        { name: 'b.pdf', kind: 'draft' },
        { name: 'b.pdf', kind: 'draft' },
      ]),
    ).toEqual([true, true, false, false]);
  });
});
