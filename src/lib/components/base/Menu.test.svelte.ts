// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The menu with real elements: what opens it, where the focus goes, and what
// closes it.
//
// | What the user does                    | Expected                               |
// | ------------------------------------- | -------------------------------------- |
// | clicks the button                     | open, focus on the first entry         |
// | presses down twice, then Enter        | the third entry chosen, focus back     |
// | presses Escape                        | closed, focus back on the button       |
// | clicks a disabled entry               | nothing chosen, stays open             |
// | clicks beside the menu                | closed                                 |
// | moves the focus out of the menu       | closed                                 |
// | ticks an entry to tick                | chosen, stays open                     |
// | the same, its entries one choice      | chosen, closed, focus on the button    |
// | its entries fewer while open          | the keys on the last that is left      |
// | its entries none while open           | closed, focus back on the button       |
// | right on an entry with a submenu      | it opens, focus on its first entry     |
// | left or Escape in a submenu           | it closes, focus back on its entry     |
// | Enter in a submenu                    | its entry chosen, both closed          |
// | Tab in a submenu                      | both closed                            |
// | the pointer rests on its entry        | it opens after the pause               |
// | the pointer rests on another entry    | it closes after the pause, unless the  |
// |                                       | pointer reaches it first               |
// | its section goes while it is open     | it closes, focus back in the menu      |
// | a submenu with nothing to choose      | its entry disabled, it does not open   |
// | the menu goes while a pause runs      | the pause ends with it                 |

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { say } from '#lib/i18n/i18n.svelte.ts';

import Menu from './Menu.svelte';
import type { MenuEntry, MenuItem } from './menu.ts';

type Id = 'open' | 'check' | 'about' | 'quit';

const ENTRIES: readonly MenuEntry<Id>[] = [
  { kind: 'item', id: 'open', label: 'Open', disabled: false, keys: 'Ctrl+O' },
  { kind: 'item', id: 'check', label: 'Check', disabled: false },
  { kind: 'separator' },
  { kind: 'item', id: 'about', label: 'About', disabled: true },
  { kind: 'item', id: 'quit', label: 'Quit', disabled: false },
];

let target: HTMLElement;
let outside: HTMLButtonElement;
let component: ReturnType<typeof mount> | undefined;
let chosen: string[];

function trigger(): HTMLButtonElement {
  const found = target.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]');
  if (found === null) {
    throw new Error('no menu button');
  }
  return found;
}

function entries(): HTMLElement[] {
  return [...target.querySelectorAll<HTMLElement>('[role="menuitem"]')];
}

function press(key: string): void {
  document.activeElement?.dispatchEvent(
    new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }),
  );
  flushSync();
}

beforeEach(() => {
  chosen = [];
  target = document.createElement('div');
  outside = document.createElement('button');
  document.body.append(target, outside);
  component = mount(Menu, {
    target,
    props: {
      label: 'File',
      entries: ENTRIES,
      onchoose: (id: unknown) => {
        chosen.push(String(id));
      },
    },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
  }
  target.remove();
  outside.remove();
});

describe('Menu', () => {
  it('gives the focus back where it stood when it was opened from outside', () => {
    const menu = component as unknown as { openMenu: () => void };
    outside.focus();

    menu.openMenu();
    flushSync();
    expect(entries()[0]).toBe(document.activeElement);
    press('Escape');
    expect(document.activeElement).toBe(outside);

    // Opened by its button, it gives the focus to the button, as ever.
    trigger().click();
    flushSync();
    press('Escape');
    expect(document.activeElement).toBe(trigger());
  });

  it('gives the focus to its button where no element held it before', () => {
    const menu = component as unknown as { openMenu: () => void };
    (document.activeElement as HTMLElement | null)?.blur();
    expect(document.activeElement).toBe(document.body);

    menu.openMenu();
    flushSync();
    press('Escape');

    expect(document.activeElement).toBe(trigger());
  });

  it('keeps where the focus stood when it is opened a second time while open', () => {
    const menu = component as unknown as { openMenu: () => void };
    outside.focus();

    menu.openMenu();
    flushSync();
    menu.openMenu();
    flushSync();
    press('Escape');

    expect(document.activeElement).toBe(outside);
  });

  it('gives the focus to its button where what held it before is gone', () => {
    const menu = component as unknown as { openMenu: () => void };
    const gone = document.createElement('button');
    document.body.append(gone);
    gone.focus();

    menu.openMenu();
    flushSync();
    gone.remove();
    press('Escape');

    expect(document.activeElement).toBe(trigger());
  });

  it('opens on a click with the focus on the first entry', () => {
    trigger().click();
    flushSync();
    expect(trigger().getAttribute('aria-expanded')).toBe('true');
    expect(target.querySelector('[role="menu"]')?.id).toBe(trigger().getAttribute('aria-controls'));
    expect(document.activeElement).toBe(entries()[0]);
    expect(target.querySelectorAll('[role="separator"]')).toHaveLength(1);
  });

  it('chooses the entry the keys are on, and gives the focus back', () => {
    trigger().focus();
    press('ArrowDown');
    press('ArrowDown');
    press('ArrowDown');
    expect(document.activeElement).toBe(entries()[2]);
    press('ArrowDown');
    press('Enter');
    expect(chosen).toEqual(['quit']);
    expect(entries()).toHaveLength(0);
    expect(document.activeElement).toBe(trigger());
  });

  it('closes on Escape, with the focus back on the button', () => {
    trigger().click();
    flushSync();
    press('Escape');
    expect(trigger().getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(trigger());
  });

  it('does not choose a disabled entry', () => {
    trigger().click();
    flushSync();
    entries()[2]?.click();
    flushSync();
    expect(chosen).toEqual([]);
    expect(entries()).toHaveLength(4);
    expect(entries()[2]?.getAttribute('aria-disabled')).toBe('true');
  });

  it('closes on a click beside it', () => {
    trigger().click();
    flushSync();
    outside.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    flushSync();
    expect(entries()).toHaveLength(0);
  });

  it('closes when the focus leaves it', () => {
    trigger().click();
    flushSync();
    outside.focus();
    flushSync();
    expect(entries()).toHaveLength(0);
  });

  it('shows the keys of an entry', () => {
    trigger().click();
    flushSync();
    expect(entries()[0]?.textContent).toContain('Ctrl+O');
  });
});

describe('Menu with entries to tick', () => {
  const TICKED: readonly MenuEntry<string>[] = [
    {
      kind: 'group',
      label: 'Page',
      items: [
        {
          kind: 'item',
          id: 'all',
          label: 'All pages',
          disabled: false,
          check: 'radio',
          checked: true,
        },
        {
          kind: 'item',
          id: 'one',
          label: 'Page 1',
          disabled: false,
          check: 'radio',
          checked: false,
        },
      ],
    },
    { kind: 'separator' },
    {
      kind: 'item',
      id: 'problems',
      label: 'Only problems',
      disabled: false,
      check: 'box',
      checked: false,
      count: '3',
    },
  ];
  let ticked: ReturnType<typeof mount> | undefined;
  let host: HTMLElement;
  let picked: string[];

  beforeEach(() => {
    picked = [];
    host = document.createElement('div');
    document.body.append(host);
    ticked = mount(Menu<string>, {
      target: host,
      props: {
        label: 'Filter',
        entries: TICKED,
        onchoose: (id: string) => {
          picked.push(id);
        },
      },
    });
    flushSync();
    host.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]')?.click();
    flushSync();
  });

  afterEach(() => {
    if (ticked !== undefined) {
      void unmount(ticked);
    }
    host.remove();
  });

  it('names the choices of a group as a group, and says which are ticked', () => {
    const group = host.querySelector('[role="group"]');
    expect(document.getElementById(group?.getAttribute('aria-labelledby') ?? '')?.textContent).toBe(
      'Page',
    );
    const radios = [...host.querySelectorAll('[role="menuitemradio"]')];
    expect(radios.map((each) => each.getAttribute('aria-checked'))).toEqual(['true', 'false']);
    const box = host.querySelector('[role="menuitemcheckbox"]');
    expect(box?.getAttribute('aria-checked')).toBe('false');
    expect(box?.textContent).toContain('3');
  });

  it('keeps the focus on a press on what is no entry, and lets an entry take it', () => {
    const pressOn = (element: Element | null | undefined): boolean => {
      const press = new PointerEvent('pointerdown', { bubbles: true, cancelable: true });
      element?.dispatchEvent(press);
      return press.defaultPrevented;
    };
    const menu = host.querySelector('[role="menu"]');
    expect(pressOn(host.querySelector('.menu__heading'))).toBe(true);
    expect(pressOn(menu)).toBe(true);
    expect(pressOn(host.querySelector('[role="menuitemcheckbox"]'))).toBe(false);
    expect(host.querySelector('[role="menu"]')).not.toBeNull();
  });

  it('stays open when an entry is ticked', () => {
    host.querySelector<HTMLElement>('[role="menuitemcheckbox"]')?.click();
    flushSync();
    expect(picked).toEqual(['problems']);
    expect(host.querySelector('[role="menu"]')).not.toBeNull();
  });
});

describe('Menu that shows a value', () => {
  it('names a compact button by its value and shows it on, as the full form does', () => {
    const host = document.createElement('div');
    document.body.append(host);
    const compact = mount(Menu<string>, {
      target: host,
      props: {
        label: 'Tax law',
        name: 'Tax law: Germany',
        on: true,
        compact: true,
        entries: [{ kind: 'item', id: 'auto', label: 'Automatic', disabled: false }],
        onchoose: () => undefined,
      },
    });
    flushSync();
    const button = host.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]');
    expect(button?.getAttribute('aria-label')).toBe('Tax law: Germany');
    expect(button?.dataset['on']).toBe('true');
    expect(button?.disabled).toBe(false);
    void unmount(compact);
    host.remove();
  });

  it('holds every text it may show, hidden but the one shown, so that it keeps its width', () => {
    const host = document.createElement('div');
    document.body.append(host);
    const shown = mount(Menu<string>, {
      target: host,
      props: {
        label: 'Germany',
        labels: ['Tax law', 'Not detected', 'Germany'],
        entries: [{ kind: 'item', id: 'auto', label: 'Automatic', disabled: false }],
        onchoose: () => undefined,
      },
    });
    flushSync();
    const button = host.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]');
    const rooms = [...(button?.querySelectorAll<HTMLElement>('.room-text__room') ?? [])];
    expect(
      rooms.map((room) =>
        [...room.querySelectorAll<HTMLElement>('[data-room]')]
          .map((word) => word.dataset['room'])
          .join(' '),
      ),
    ).toEqual(['Tax law', 'Not detected', 'Germany']);
    expect(button?.textContent.trim()).toBe('Germany');
    void unmount(shown);
    host.remove();
  });
});

describe('Menu of one choice', () => {
  it('closes once an entry is ticked, the focus back on its button', () => {
    const picked: string[] = [];
    const host = document.createElement('div');
    document.body.append(host);
    const single = mount(Menu<string>, {
      target: host,
      props: {
        label: 'Tax law',
        single: true,
        entries: [
          {
            kind: 'item',
            id: 'auto',
            label: 'Automatic',
            disabled: false,
            check: 'radio',
            checked: true,
          },
          {
            kind: 'item',
            id: 'none',
            label: 'None',
            disabled: false,
            check: 'radio',
            checked: false,
          },
        ],
        onchoose: (id: string) => {
          picked.push(id);
        },
      },
    });
    flushSync();
    const button = host.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]');
    button?.click();
    flushSync();
    [...host.querySelectorAll<HTMLElement>('[role="menuitemradio"]')][1]?.click();
    flushSync();
    expect(picked).toEqual(['none']);
    expect(host.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(button);
    void unmount(single);
    host.remove();
  });
});

describe('Menu put together as it opens', () => {
  it('asks for its entries only then, and opens by a key and from outside', () => {
    const place = document.createElement('div');
    document.body.append(place);
    let asked = 0;
    const menu = mount(Menu<string>, {
      target: place,
      props: {
        label: 'Add',
        entries: () => {
          asked += 1;
          return [{ kind: 'item' as const, id: 'one', label: 'One', disabled: false }];
        },
        onchoose: () => undefined,
      },
    });
    flushSync();
    expect(asked).toBe(0);
    const button = place.querySelector('button');
    button?.focus();
    press('ArrowDown');
    expect(asked).toBeGreaterThan(0);
    expect(document.activeElement?.textContent).toContain('One');
    press('Escape');
    expect(place.querySelector('[role="menu"]')).toBeNull();
    expect((menu as { openMenu: () => boolean }).openMenu()).toBe(true);
    flushSync();
    expect(place.querySelector('[role="menu"]')).not.toBeNull();
    void unmount(menu);
    place.remove();
  });
});

// A menu with a field that searches it.
//
// | What happens                          | Expected                               |
// | ------------------------------------- | -------------------------------------- |
// | it opens                              | the focus in the field, nothing at     |
// |                                       | hand                                   |
// | text typed                            | what is found, the first at hand, the  |
// |                                       | focus still in the field, the count    |
// |                                       | beside it                              |
// | arrows, Enter in the field            | another at hand, chosen, all closed    |
// | Escape, text in the field             | emptied, the entries back; again:      |
// |                                       | closed                                 |
// | arrow down in the empty field, up     | onto the first entry, back             |
// | a letter on an entry                  | the focus in the field                 |
// | nothing found                         | open, no entry, said beside the field  |
// | Enter on one found that opens a       | its submenu, the focus in it; Escape:  |
// | submenu                               | back in the field, the text kept       |
// | closed and opened again               | the field empty                        |
describe('Menu with a field that searches it', () => {
  const item = (id: string): MenuItem<string> => ({
    kind: 'item',
    id,
    label: id,
    disabled: false,
  });
  const ENTRIES: readonly MenuEntry<string>[] = [item('Seller'), item('Buyer')];
  const FOUND: readonly MenuEntry<string>[] = [
    item('Seller name'),
    item('Seller city'),
    { kind: 'submenu', label: 'More', items: [item('Line 1'), item('Line 2')] },
  ];
  let place: HTMLElement;
  let searched: ReturnType<typeof mount> | undefined;
  let picked: string[];

  beforeEach(() => {
    // Nothing scrolls without a layout.
    HTMLElement.prototype.scrollIntoView = () => undefined;
    picked = [];
    place = document.createElement('div');
    document.body.append(place);
    searched = mount(Menu<string>, {
      target: place,
      props: {
        label: 'Add',
        entries: () => ENTRIES,
        search: {
          label: 'Search',
          placeholder: 'Search',
          find: (query: string) => ({
            entries: query.startsWith('s') ? FOUND : [],
            more: query === 'seller',
          }),
          found: (count: number, more: boolean) =>
            more ? `more than ${String(count)}` : `${String(count)} found`,
          say,
        },
        onchoose: (id: string) => {
          picked.push(id);
        },
      },
    });
    flushSync();
    place.querySelector('button')?.click();
    flushSync();
  });

  afterEach(() => {
    Reflect.deleteProperty(HTMLElement.prototype, 'scrollIntoView');
    if (searched !== undefined) {
      void unmount(searched);
      searched = undefined;
    }
    place.remove();
  });

  const field = (): HTMLInputElement | null => place.querySelector('[role="searchbox"]');
  const shown = (): (string | undefined)[] =>
    [...place.querySelectorAll('[data-menu-level="0"] .menu__label')].map(
      (each) => each.textContent,
    );
  const atHand = (): string | null | undefined =>
    place.querySelector('[data-at-hand] .menu__label')?.textContent;
  function type(text: string): void {
    const input = field();
    if (input === null) {
      throw new Error('no field');
    }
    input.value = text;
    input.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
  }

  it('has the focus in the field, and finds while it is typed', () => {
    expect(document.activeElement).toBe(field());
    expect(shown()).toEqual(['Seller', 'Buyer']);
    expect(atHand()).toBeUndefined();

    type('se');
    expect(shown()).toEqual(['Seller name', 'Seller city', 'More']);
    expect(atHand()).toBe('Seller name');
    expect(document.activeElement).toBe(field());
    expect(place.textContent).toContain('4 found');
    const named = field()?.getAttribute('aria-activedescendant') ?? '';
    expect(document.getElementById(named)?.textContent).toContain('Seller name');

    press('ArrowDown');
    expect(atHand()).toBe('Seller city');
    press('Enter');
    expect(picked).toEqual(['Seller city']);
    expect(place.querySelector('[role="menu"]')).toBeNull();
  });

  it('empties the field by Escape, then closes, and opens empty again', () => {
    type('se');
    press('Escape');
    expect(field()?.value).toBe('');
    expect(shown()).toEqual(['Seller', 'Buyer']);
    press('Escape');
    expect(field()).toBeNull();
    place.querySelector('button')?.click();
    flushSync();
    expect(field()?.value).toBe('');
  });

  it('goes from the field to the entries and back', () => {
    press('ArrowDown');
    expect(document.activeElement?.textContent).toContain('Seller');
    press('ArrowUp');
    expect(document.activeElement).toBe(field());
    press('ArrowDown');
    press('ArrowDown');
    press('n');
    expect(document.activeElement).toBe(field());
  });

  it('stays open where nothing is found', () => {
    type('x');
    expect(shown()).toEqual([]);
    expect(place.textContent).toContain('0 found');
    press('Enter');
    expect(field()).not.toBeNull();
    expect(picked).toEqual([]);
  });

  it('says that there is more than is shown', () => {
    type('seller');
    expect(place.textContent).toContain('more than 3');
  });

  it('leaves the keys of the menu of its field to that menu', () => {
    type('se');
    const input = field();
    input?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    flushSync();
    const inner = document.activeElement;
    expect(inner).not.toBe(input);
    expect(inner?.getAttribute('role')).toBe('menuitem');
    press('Escape');
    expect(field()?.value).toBe('se');
    input?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    flushSync();
    press('Enter');
    expect(picked).toEqual([]);
    expect(field()).not.toBeNull();
  });

  it('forgets the entry the pointer was on once the field is pressed', () => {
    type('se');
    press('ArrowUp');
    press('Enter');
    expect(document.activeElement?.textContent).toContain('Line 1');
    field()?.focus();
    flushSync();
    expect(atHand()).toBe('Seller name');
    press(' ');
    expect(picked).toEqual([]);
    expect(place.querySelector('[data-menu-level="1"]')).toBeNull();

    type('');
    press('ArrowDown');
    field()?.focus();
    flushSync();
    press(' ');
    press('Enter');
    expect(picked).toEqual([]);
    expect(document.activeElement).toBe(field());
  });

  it('opens the submenu of one found, and comes back to the field', () => {
    type('se');
    press('ArrowUp');
    expect(atHand()).toBe('More');
    press('Enter');
    expect(document.activeElement?.textContent).toContain('Line 1');
    press('Escape');
    expect(document.activeElement).toBe(field());
    expect(field()?.value).toBe('se');
    press('Enter');
    press('ArrowDown');
    press('Enter');
    expect(picked).toEqual(['Line 2']);
  });
});

// A context menu: opened from outside at an element of its owner.
//
// | What happens                               | Expected                          |
// | ------------------------------------------ | --------------------------------- |
// | it is drawn                                | no button                         |
// | opened, then Escape                        | the focus back where it stood     |
// | opened, what held the focus gone, Escape   | the focus on the element          |
// | opened, both gone, Escape                  | closed, the focus nowhere         |
// | a right click in its list                  | taken: no other menu opens        |
describe('Menu as a context menu', () => {
  let row: HTMLElement;
  let context: ReturnType<typeof mount> | undefined;
  let place: HTMLElement;

  beforeEach(() => {
    row = document.createElement('div');
    row.tabIndex = 0;
    place = document.createElement('div');
    document.body.append(row, place);
    context = mount(Menu, {
      target: place,
      props: { label: 'Row', entries: ENTRIES, opensAt: row, onchoose: () => undefined },
    });
    flushSync();
  });

  afterEach(() => {
    if (context !== undefined) {
      void unmount(context);
    }
    row.remove();
    place.remove();
  });

  const open = (): void => {
    (context as unknown as { openMenu: () => void }).openMenu();
    flushSync();
  };
  const items = (): HTMLElement[] => [...place.querySelectorAll<HTMLElement>('[role="menuitem"]')];

  it('has no button of its own', () => {
    expect(place.querySelector('button')).toBeNull();
  });

  it('gives the focus back where it stood, else to its element, else nowhere', () => {
    outside.focus();
    open();
    press('Escape');
    expect(document.activeElement).toBe(outside);

    const gone = document.createElement('button');
    document.body.append(gone);
    gone.focus();
    open();
    gone.remove();
    press('Escape');
    expect(document.activeElement).toBe(row);

    outside.focus();
    open();
    const entry = items()[0];
    outside.remove();
    row.remove();
    entry?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(items()).toHaveLength(0);
    document.body.append(outside);
  });

  it('takes a right click in its list, so that no other menu opens', () => {
    open();
    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    items()[1]?.dispatchEvent(event);

    expect(event.defaultPrevented).toBe(true);
    expect(items()).toHaveLength(4);
  });
});

describe('Menu whose entries change while it is open', () => {
  let shown = $state<readonly MenuEntry<Id>[]>(ENTRIES);
  let place: HTMLElement;
  let changing: ReturnType<typeof mount> | undefined;

  beforeEach(() => {
    shown = ENTRIES;
    place = document.createElement('div');
    document.body.append(place);
    changing = mount(Menu, {
      target: place,
      props: {
        label: 'Changing',
        get entries() {
          return shown;
        },
        onchoose: () => undefined,
      },
    });
    flushSync();
  });

  afterEach(() => {
    if (changing !== undefined) {
      void unmount(changing);
    }
    place.remove();
  });

  const button = (): HTMLButtonElement | null => place.querySelector('button');
  const items = (): HTMLElement[] => [...place.querySelectorAll<HTMLElement>('[role="menuitem"]')];

  it('keeps the keys on the last entry where fewer are left', () => {
    button()?.click();
    flushSync();
    press('End');
    expect(document.activeElement?.textContent).toContain('Quit');

    shown = ENTRIES.slice(0, 2);
    flushSync();
    expect(items()).toHaveLength(2);
    expect(document.activeElement).toBe(items()[1]);
  });

  it('closes where none is left, with the focus back on its button', () => {
    button()?.click();
    flushSync();

    shown = [];
    flushSync();
    expect(items()).toHaveLength(0);
    expect(document.activeElement).toBe(button());
  });
});

describe('Menu with submenus', () => {
  type Field = 'name' | 'city' | 'number';
  const NESTED: readonly MenuEntry<Field>[] = [
    { kind: 'item', id: 'number', label: 'Number', disabled: false },
    {
      kind: 'submenu',
      label: 'Seller',
      count: '2',
      items: [
        { kind: 'item', id: 'name', label: 'Name', disabled: false },
        { kind: 'item', id: 'city', label: 'City', disabled: false },
      ],
    },
    { kind: 'submenu', label: 'Buyer', items: [] },
  ];
  let shown = $state<readonly MenuEntry<Field>[]>(NESTED);
  let place: HTMLElement;
  let nested: ReturnType<typeof mount> | undefined;
  let picked: string[];

  beforeEach(() => {
    vi.useFakeTimers();
    shown = NESTED;
    picked = [];
    place = document.createElement('div');
    document.body.append(place);
    nested = mount(Menu, {
      target: place,
      props: {
        label: 'Fields',
        get entries() {
          return shown;
        },
        onchoose: (id: unknown) => {
          picked.push(String(id));
        },
      },
    });
    flushSync();
  });

  afterEach(() => {
    vi.useRealTimers();
    if (nested !== undefined) {
      void unmount(nested);
    }
    place.remove();
  });

  const button = (): HTMLButtonElement | null => place.querySelector('button');
  const seller = (): HTMLElement | null =>
    place.querySelector('[aria-haspopup="menu"][role="menuitem"]');
  const submenu = (): HTMLElement | null => place.querySelector('ul[role="menu"][aria-labelledby]');
  const inSubmenu = (): HTMLElement[] => [
    ...(submenu()?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? []),
  ];
  /** Opens the menu with the keys on the entry of the submenu. */
  function openAtSeller(): void {
    button()?.click();
    flushSync();
    press('ArrowDown');
  }

  it('opens a submenu by the right arrow, the focus on its first entry', () => {
    openAtSeller();
    expect(document.activeElement).toBe(seller());
    expect(seller()?.getAttribute('aria-expanded')).toBe('false');

    press('ArrowRight');
    expect(seller()?.getAttribute('aria-expanded')).toBe('true');
    expect(document.activeElement).toBe(inSubmenu()[0]);
    expect(submenu()?.getAttribute('aria-labelledby')).toBe(seller()?.id);
  });

  it.each(['ArrowLeft', 'Escape'])('closes a submenu by %s, the focus back on its entry', (key) => {
    openAtSeller();
    press('ArrowRight');
    press(key);
    expect(submenu()).toBeNull();
    expect(document.activeElement).toBe(seller());
  });

  it('chooses an entry of a submenu by Enter and closes both', () => {
    openAtSeller();
    press('ArrowRight');
    press('ArrowDown');
    press('Enter');
    expect(picked).toEqual(['city']);
    expect(submenu()).toBeNull();
    expect(place.querySelector('[role="menu"]')).toBeNull();
  });

  it('names no submenu on top where none holds another', () => {
    openAtSeller();
    press('ArrowRight');
    expect(submenu()).not.toBeNull();
    expect(place.querySelector('.menu__title')).toBeNull();
  });

  it('closes both by Tab', () => {
    openAtSeller();
    press('ArrowRight');
    press('Tab');
    expect(place.querySelector('[role="menu"]')).toBeNull();
  });

  it('opens a submenu after the pointer rested on its entry, and closes it on another', () => {
    button()?.click();
    flushSync();
    seller()?.dispatchEvent(new PointerEvent('pointerenter'));
    flushSync();
    expect(submenu()).toBeNull();
    vi.runAllTimers();
    flushSync();
    expect(submenu()).not.toBeNull();

    place
      .querySelector<HTMLElement>('[role="menuitem"]')
      ?.dispatchEvent(new PointerEvent('pointerenter'));
    submenu()?.dispatchEvent(new PointerEvent('pointerenter'));
    vi.runAllTimers();
    flushSync();
    expect(submenu()).not.toBeNull();

    place
      .querySelector<HTMLElement>('[role="menuitem"]')
      ?.dispatchEvent(new PointerEvent('pointerenter'));
    vi.runAllTimers();
    flushSync();
    expect(submenu()).toBeNull();
  });

  it('closes a submenu whose section went, the focus back in the menu', () => {
    openAtSeller();
    press('ArrowRight');
    shown = [NESTED[0], NESTED[2]].filter((entry) => entry !== undefined);
    flushSync();
    expect(submenu()).toBeNull();
    expect(place.querySelector('[role="menu"]')?.contains(document.activeElement)).toBe(true);
  });

  it('closes a submenu as the pointer rests on an entry with nothing to choose', () => {
    button()?.click();
    flushSync();
    const rest = (element: Element | undefined | null): void => {
      element?.dispatchEvent(new PointerEvent('pointerenter'));
      vi.runAllTimers();
      flushSync();
    };
    rest(seller());
    expect(submenu()).not.toBeNull();
    rest(place.querySelector('[role="menuitem"][aria-disabled="true"]'));
    expect(submenu()).toBeNull();
  });

  it('lets no pause run on once the menu is gone', () => {
    button()?.click();
    flushSync();
    // Timers of other parts of the page may run; the pause is one more.
    const others = vi.getTimerCount();
    seller()?.dispatchEvent(new PointerEvent('pointerenter'));
    expect(vi.getTimerCount()).toBe(others + 1);
    if (nested !== undefined) {
      void unmount(nested);
      nested = undefined;
    }
    expect(vi.getTimerCount()).toBe(others);
  });

  describe('in a submenu', () => {
    const DEEP: readonly MenuEntry<Field>[] = [
      {
        kind: 'submenu',
        label: 'Lines',
        items: [
          { kind: 'item', id: 'number', label: 'Another', disabled: false },
          {
            kind: 'submenu',
            label: 'Line 1',
            items: [
              { kind: 'item', id: 'name', label: 'Name', disabled: false },
              { kind: 'item', id: 'city', label: 'City', disabled: false },
            ],
          },
        ],
      },
      { kind: 'item', id: 'number', label: 'Number', disabled: false },
    ];
    const at = (level: number): HTMLElement[] => [
      ...place.querySelectorAll<HTMLElement>(`[data-menu-level="${String(level)}"]`),
    ];
    const names = (level: number): string[] =>
      at(level).map((each) => each.querySelector('.menu__label')?.textContent ?? '');
    const rest = (element: HTMLElement | undefined): void => {
      element?.dispatchEvent(new PointerEvent('pointerenter'));
      vi.runAllTimers();
      flushSync();
    };

    beforeEach(() => {
      shown = DEEP;
      flushSync();
      button()?.click();
      flushSync();
    });

    it('opens another by the keys, and goes back one at a time', () => {
      press('ArrowRight');
      press('ArrowDown');
      expect(document.activeElement).toBe(at(1)[1]);
      press('ArrowRight');
      expect(names(2)).toEqual(['Name', 'City']);
      expect(document.activeElement).toBe(at(2)[0]);

      press('Escape');
      expect(at(2)).toEqual([]);
      expect(document.activeElement).toBe(at(1)[1]);
      press('ArrowLeft');
      expect(at(1)).toEqual([]);
      expect(document.activeElement).toBe(at(0)[0]);
      press('Escape');
      expect(place.querySelector('[role="menu"]')).toBeNull();
    });

    it('names each submenu on top and marks the way to it', () => {
      press('ArrowRight');
      press('ArrowDown');
      press('ArrowRight');
      const titles = [...place.querySelectorAll('.menu__title')].map((each) => each.textContent);
      expect(titles).toEqual(['Lines', 'Line 1']);
      const marked = [...place.querySelectorAll('[data-opened] .menu__label')];
      expect(marked.map((each) => each.textContent)).toEqual(['Lines', 'Line 1']);
      press('ArrowLeft');
      expect(place.querySelectorAll('[data-opened]')).toHaveLength(1);
    });

    it('chooses an entry in it and closes all', () => {
      press('ArrowRight');
      press('ArrowDown');
      press('Enter');
      press('ArrowDown');
      press('Enter');
      expect(picked).toEqual(['city']);
      expect(place.querySelector('[role="menu"]')).toBeNull();
    });

    it('opens another under the pointer, and closes it on an entry beside it alone', () => {
      rest(at(0)[0]);
      rest(at(1)[1]);
      expect(names(2)).toEqual(['Name', 'City']);
      rest(at(1)[0]);
      expect(at(2)).toEqual([]);
      expect(names(1)).toEqual(['Another', 'Line 1']);
      rest(at(1)[1]);
      rest(at(0)[1]);
      expect([at(1), at(2)]).toEqual([[], []]);
    });

    it('goes back to the list around one whose entry went', () => {
      press('ArrowRight');
      press('ArrowDown');
      press('ArrowRight');
      const [lines] = DEEP;
      shown = lines?.kind === 'submenu' ? [{ ...lines, items: lines.items.slice(0, 1) }] : [];
      flushSync();
      expect(at(2)).toEqual([]);
      expect(document.activeElement).toBe(at(1)[0]);
    });
  });

  it('does not open a submenu with nothing to choose', () => {
    button()?.click();
    flushSync();
    press('End');
    expect(document.activeElement?.getAttribute('aria-disabled')).toBe('true');
    press('ArrowRight');
    expect(submenu()).toBeNull();
  });
});
