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
// | given a help                       | a mark beside the heading opens it, |
// |                                    | and the heading still opens and closes |
// | given none                         | no mark                             |

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import Section from './Section.svelte';

const ROWS = createRawSnippet(() => ({ render: () => '<p>rows</p>' }));

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

const HELP = {
  label: 'Help on Theme',
  hint: 'Shows what this group demands.',
  identifier: 'BG-5',
  paragraphs: ['Required in EN 16931 (BR-08).'],
};

function draw(key: string, help?: typeof HELP): void {
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Section, { target, props: { key, title: 'Theme', help, children: ROWS } });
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
});

describe('Section with a help', () => {
  const mark = (): HTMLButtonElement | null =>
    target.querySelector<HTMLButtonElement>('button[data-control="mark"]');

  it('opens its help from a mark beside the heading, not in it', () => {
    draw('helped', HELP);
    expect(mark()?.getAttribute('aria-label')).toBe(HELP.label);
    expect(heading()?.contains(mark())).toBe(false);
    mark()?.click();
    flushSync();
    expect(target.querySelector('[role="dialog"]')?.textContent).toContain(HELP.paragraphs[0]);
    expect(heading()?.getAttribute('aria-expanded')).toBe('true');
  });

  it('shows no mark without a help', () => {
    draw('plain');
    expect(mark()).toBeNull();
  });
});
