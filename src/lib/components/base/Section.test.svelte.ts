// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The section of the settings, after the ARIA pattern "disclosure".
//
// | What happens                       | Expected                            |
// | ---------------------------------- | ----------------------------------- |
// | it is drawn the first time         | open: the heading expanded, rows    |
// |                                    | shown                               |
// | the heading clicked                | closed: rows hidden; again: open    |
// | drawn anew after it was closed     | still closed                        |

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import Section from './Section.svelte';
import { openSections } from './sections.svelte.ts';

const ROWS = createRawSnippet(() => ({ render: () => '<p>rows</p>' }));

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;

function draw(key: string): void {
  target = document.createElement('div');
  document.body.append(target);
  component = mount(Section, {
    target,
    props: { key, title: 'Theme', children: ROWS },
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
});
