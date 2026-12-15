// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The section of the settings and of the form, after the ARIA pattern "disclosure".
//
// | What happens                       | Expected                            |
// | ---------------------------------- | ----------------------------------- |
// | it is drawn the first time         | open: the heading expanded, rows    |
// |                                    | shown                               |
// | the heading clicked                | closed: rows hidden; again: open    |
// | drawn anew after it was closed     | still closed                        |
// | given a help                       | a mark beside the heading, not in   |
// |                                    | it, opens the help; the section     |
// |                                    | stays as it was                     |
// | given a help, the heading clicked  | closed and open as without a help   |
// | given none                         | no mark, and no place kept for it   |
// | given none, keeping the place      | no mark, its place kept free        |
// | given what can be added            | a menu that adds it, before the     |
// |                                    | button that discards; none keeps    |
// |                                    | its place where asked               |

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import Section from './Section.svelte';
import { openSections } from './sections.svelte.ts';

const ROWS = createRawSnippet(() => ({ render: () => '<p>rows</p>' }));

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

const HELP = {
  label: 'Help on Theme',
  hint: 'Shows what this group demands.',
  identifier: 'BG-5',
  paragraphs: ['Required in EN 16931 (BR-08).'],
};

function draw(key: string, help?: typeof HELP, keepsHelpPlace = false): void {
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Section, {
    target,
    props: { key, title: 'Theme', help, keepsHelpPlace, children: ROWS },
  });
  flushSync();
}

function remove(): void {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
}

const heading = (): HTMLButtonElement | null => target.querySelector('button');
const rows = (): HTMLElement | null =>
  target.querySelector<HTMLElement>(`#${heading()?.getAttribute('aria-controls') ?? ''}`);

afterEach(remove);

describe('Section', () => {
  it('is open at first, and closes and opens by its heading', () => {
    draw('first');
    expect(heading()?.getAttribute('aria-expanded')).toBe('true');
    expect(rows()?.hidden).toBe(false);

    heading()?.click();
    flushSync();
    expect(heading()?.getAttribute('aria-expanded')).toBe('false');
    expect(rows()?.hidden).toBe(true);

    heading()?.click();
    flushSync();
    expect(rows()?.hidden).toBe(false);
  });

  it('stays closed when it is drawn anew', () => {
    draw('second');
    heading()?.click();
    flushSync();
    remove();

    draw('second');
    expect(heading()?.getAttribute('aria-expanded')).toBe('false');
  });

  it('opens from outside, drawn or not', () => {
    draw('third');
    heading()?.click();
    flushSync();
    expect(rows()?.hidden).toBe(true);

    openSections(['third']);
    flushSync();
    expect(heading()?.getAttribute('aria-expanded')).toBe('true');
    expect(rows()?.hidden).toBe(false);

    heading()?.click();
    flushSync();
    remove();
    openSections(['third']);
    draw('third');
    expect(heading()?.getAttribute('aria-expanded')).toBe('true');
  });

  it('keeps the place of the button that discards it, where it has none', () => {
    const drawn = (props: Record<string, unknown>): void => {
      target = document.createElement('div');
      document.body.append(target);
      component = mount(Section, {
        target,
        props: { key: 'sixth', title: 'Theme', children: ROWS, ...props },
      });
      flushSync();
    };
    const place = (): Element | null => target.querySelector('.section__discard-place');
    const button = (): Element | null => target.querySelector('button[aria-label="Discard Theme"]');

    drawn({});
    expect(place()).toBeNull();
    remove();

    drawn({ keepsDiscardPlace: true });
    expect(place()).not.toBeNull();
    remove();

    let pressed = 0;
    drawn({
      keepsDiscardPlace: true,
      discard: {
        label: 'Discard Theme',
        hint: 'Discards it.',
        onclick: () => {
          pressed += 1;
        },
      },
    });
    expect(place()).toBeNull();
    (button() as HTMLButtonElement | null)?.click();
    expect(pressed).toBe(1);
  });

  it('offers what can be added by a menu at its heading, before the button that discards it', () => {
    const drawn = (props: Record<string, unknown>): void => {
      target = document.createElement('div');
      document.body.append(target);
      component = mount(Section, {
        target,
        props: { key: 'seventh', title: 'Theme', children: ROWS, ...props },
      });
      flushSync();
    };
    const place = (): Element | null => target.querySelector('.section__add-place');
    const menu = (): HTMLButtonElement | null =>
      target.querySelector('button[aria-label="Add to Theme"]');

    drawn({ keepsAddPlace: true });
    expect(place()).not.toBeNull();
    expect(menu()).toBeNull();
    remove();

    const chosen: string[] = [];
    drawn({
      keepsAddPlace: true,
      add: {
        label: 'Add to Theme',
        hint: 'Adds to it.',
        entries: [{ kind: 'item', id: 'accent', label: 'Accent', disabled: false }],
        onchoose: (choice: string) => chosen.push(choice),
      },
      discard: { label: 'Discard Theme', hint: 'Discards it.', onclick: () => undefined },
    });
    expect(place()).toBeNull();
    const buttons = [
      ...target.querySelectorAll('.section__head > * button, .section__head > button'),
    ];
    expect(buttons.map((button) => button.getAttribute('aria-label')).slice(-2)).toEqual([
      'Add to Theme',
      'Discard Theme',
    ]);
    menu()?.click();
    flushSync();
    document.querySelector<HTMLElement>('[role="menuitem"]')?.click();
    flushSync();
    expect(chosen).toEqual(['accent']);
  });

  it('says that it is the one worked in, and only then', () => {
    draw('fifth');
    expect(target.querySelector('[aria-current]')).toBeNull();
    remove();

    target = document.createElement('div');
    document.body.append(target);
    component = mount(Section, {
      target,
      props: { key: 'fifth', title: 'Theme', children: ROWS, current: true },
    });
    flushSync();
    expect(target.querySelector('section')?.getAttribute('aria-current')).toBe('true');
    // It reports nothing, so it does not show that it can be chosen.
    expect(target.querySelector('[data-section="enterable"]')).toBeNull();
  });

  it('reports that the user came to it, by the focus or by a press anywhere in it', () => {
    let focused = 0;
    target = document.createElement('div');
    document.body.append(target);
    component = mount(Section, {
      target,
      props: {
        key: 'fourth',
        title: 'Theme',
        children: ROWS,
        onenter: () => {
          focused += 1;
        },
      },
    });
    flushSync();

    expect(target.querySelector('[data-section="enterable"]')).not.toBeNull();
    heading()?.focus();
    expect(focused).toBe(1);
    // A press alone gives no focus here, as in some browsers.
    heading()?.dispatchEvent(new Event('pointerdown', { bubbles: true }));
    expect(focused).toBe(2);
    rows()?.dispatchEvent(new Event('pointerdown', { bubbles: true }));
    expect(focused).toBe(3);
  });
});

describe('Section with a help', () => {
  const mark = (): HTMLButtonElement | null =>
    target.querySelector<HTMLButtonElement>('button[data-control="mark"]');

  const headingElement = (): HTMLElement | null => target.querySelector('h3');
  const place = (): HTMLElement | null => target.querySelector('.section__help-place');

  it('opens its help from a mark beside the heading, not in it', () => {
    draw('helped', HELP);
    expect(mark()?.getAttribute('aria-label')).toBe(HELP.label);
    expect(headingElement()?.contains(mark())).toBe(false);
    mark()?.click();
    flushSync();
    const help = target.querySelector('[role="dialog"]');
    expect(help?.textContent).toContain(HELP.paragraphs[0]);
    expect(headingElement()?.contains(help)).toBe(false);
    expect(heading()?.getAttribute('aria-expanded')).toBe('true');
  });

  it('closes and opens by its heading as without a help', () => {
    draw('helped-toggled', HELP);
    heading()?.click();
    flushSync();
    expect(heading()?.getAttribute('aria-expanded')).toBe('false');
    expect(rows()?.hidden).toBe(true);

    heading()?.click();
    flushSync();
    expect(rows()?.hidden).toBe(false);
  });

  it('shows no mark and keeps no place without a help', () => {
    draw('plain');
    expect(mark()).toBeNull();
    expect(place()).toBeNull();
  });

  it('keeps the place of the mark free where it is told to', () => {
    draw('plain-kept', undefined, true);
    expect(mark()).toBeNull();
    expect(place()).not.toBeNull();
  });
});
