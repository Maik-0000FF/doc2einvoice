// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The text field of several lines, in a real browser, where the keys, the
// sizes and the scrolling are real. What it has in common with a field of one
// line is tested there (TextField.browser.test.svelte.ts).
//
// | What happens                              | Expected                          |
// | ----------------------------------------- | --------------------------------- |
// | Enter, also with Shift                    | a new line, nothing reported      |
// | Ctrl+Enter                                | the text reported with its breaks |
// | the same, given a next field              | the focus on it                   |
// | the field left                            | the text reported                 |
// | Escape                                    | the value shown, nothing reported |
// | a value with `\r\n` or `\r`, typed in and | nothing reported                  |
// | typed back                                |                                   |
// | text with line breaks pasted by the menu  | each a line feed; Ctrl+Z takes it |
// |                                           | back                              |
// | `asNeeded`, no break in the value         | one line                          |
// | the same, a break in the value            | several lines, the break shown    |
// | the value comes to hold one, the focus in | several lines, the focus in it    |
// | the field                                 |                                   |
// | the last break taken out                  | still several lines               |
// | suggestions given                         | one line                          |
// | a text that grows                         | the field grows, up to its most   |
// |                                           | lines; then it scrolls by its bar |
// | an engine that cannot size it by its text | the least lines, and it scrolls;  |
// |                                           | emptied, it has no bar            |
// | the mark of a value sent                  | at the first line, clear of the   |
// |                                           | bar                               |

import '#lib/styles/base.css';
import '#lib/styles/look.css';
import '#lib/styles/roles.css';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';

import { FIELD_MARK_ATTRIBUTE } from './field-mark.ts';
import type { FieldLines } from './fields.ts';
import type { Suggestion } from './suggestions.ts';
import TextField from './TextField.svelte';

const clipboard = vi.hoisted(() => ({ text: '' }));
vi.mock('#lib/ipc/clipboard.ts', () => ({
  clipboardText: () => Promise.resolve(clipboard.text),
  copyText: () => Promise.resolve(true),
}));

const DISCOUNT = '#SKONTO#TAGE=14#PROZENT=2.00#';
const FIELD_WIDTH = '300px';
/** Lines enough to go past the most a field shows. */
const MANY = Array.from({ length: 30 }, (_, line) => `Line ${String(line)}`).join('\n');

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let next: HTMLButtonElement;
let reported: string[];
let owner: {
  value: string;
  lines: FieldLines;
  movesOn: boolean;
  answers: boolean;
  suggestions: readonly Suggestion[] | undefined;
};

function draw(part: Partial<typeof owner> = {}): void {
  const held: typeof owner = $state({
    value: '',
    lines: 'several',
    movesOn: false,
    answers: true,
    suggestions: undefined,
    ...part,
  });
  owner = held;
  component = mount(TextField, {
    target,
    props: {
      // The menu names its entries by their keys.
      say: String,
      label: 'Payment terms',
      taken: 'Value applied.',
      get value() {
        return held.value;
      },
      get lines() {
        return held.lines;
      },
      get suggestions() {
        return held.suggestions === undefined
          ? undefined
          : { entries: held.suggestions, label: 'Codes', more: 'More' };
      },
      get nextField() {
        return held.movesOn
          ? () => () => {
              next.focus();
              return true;
            }
          : undefined;
      },
      oncommit: (text: string) => {
        reported.push(text);
        if (!held.answers) {
          return new Promise<boolean>(() => undefined);
        }
        held.value = text;
        return Promise.resolve(true);
      },
    },
  });
  flushSync();
}

beforeEach(() => {
  target = document.createElement('div');
  target.style.width = FIELD_WIDTH;
  next = document.createElement('button');
  next.textContent = 'Next';
  document.body.append(target, next);
  reported = [];
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
  next.remove();
});

function area(): HTMLTextAreaElement {
  const found = target.querySelector('textarea');
  if (found === null) {
    throw new Error('No field of several lines');
  }
  return found;
}

/** Waits for the turns the browser draws and measures in. */
async function settled(): Promise<void> {
  for (let turn = 0; turn < 2; turn += 1) {
    await new Promise((done) => requestAnimationFrame(done));
    flushSync();
  }
}

const bar = (): HTMLElement | null => target.querySelector('.scroll-bar--y');
const thumbHeight = (): number =>
  target.querySelector<HTMLElement>('.scroll-bar__thumb')?.offsetHeight ?? 0;

describe('the keys of a field of several lines', () => {
  it('begins a line at Enter and reports at Ctrl+Enter', async () => {
    draw();
    await userEvent.click(area());
    await userEvent.keyboard('30 days{Enter}net{Shift>}{Enter}{/Shift}cash');
    expect(area().value).toBe('30 days\nnet\ncash');
    expect(reported).toEqual([]);
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    await settled();
    expect(reported).toEqual(['30 days\nnet\ncash']);
    expect(document.activeElement).toBe(area());
  });

  it('moves on at Ctrl+Enter alone', async () => {
    draw({ movesOn: true });
    await userEvent.click(area());
    await userEvent.keyboard('a{Enter}');
    expect(document.activeElement).toBe(area());
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    await settled();
    expect(document.activeElement).toBe(next);
  });

  it('reports what was typed once it is left, and gives it up at Escape', async () => {
    draw({ value: 'old' });
    await userEvent.click(area());
    await userEvent.keyboard('{Control>}a{/Control}new{Enter}{Escape}');
    expect(area().value).toBe('old');
    await userEvent.keyboard('{Control>}a{/Control}new{Enter}');
    next.focus();
    await settled();
    expect(reported).toEqual(['new\n']);
  });

  it.each(['a\r\nb', 'a\rb'])('takes %j typed back for no change', async (value) => {
    draw({ value });
    expect(area().value).toBe('a\nb');
    area().focus();
    area().setSelectionRange(3, 3);
    await userEvent.keyboard('x{Backspace}');
    next.focus();
    await settled();
    expect(reported).toEqual([]);
  });

  it('pastes line breaks by its menu, and takes them back', async () => {
    draw();
    clipboard.text = `30 days\r\n${DISCOUNT}\r`;
    await userEvent.click(area(), { button: 'right' });
    await vi.waitFor(() => {
      const paste = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((entry) =>
        entry.textContent.includes('textMenu.paste'),
      );
      expect(paste?.getAttribute('aria-disabled')).not.toBe('true');
      paste?.click();
    });
    await vi.waitFor(() => {
      expect(area().value).toBe(`30 days\n${DISCOUNT}\n`);
    });
    await userEvent.keyboard('{Control>}z{/Control}');
    expect(area().value).toBe('');
  });
});

describe('the lines of a field', () => {
  it('holds one line until its value has a break, and then stays of several', async () => {
    draw({ value: 'Mr Max', lines: 'asNeeded' });
    const single = target.querySelector('input');
    expect(single).not.toBeNull();
    single?.focus();
    owner.value = 'Mr\nMax';
    flushSync();
    await settled();
    expect(area().value).toBe('Mr\nMax');
    expect(document.activeElement).toBe(area());
    expect(reported).toEqual([]);
    owner.value = 'Mr Max';
    flushSync();
    await settled();
    expect(area().value).toBe('Mr Max');
    expect(document.activeElement).toBe(area());
  });

  it('is of several lines at once where the value has a break', () => {
    draw({ value: 'Mr\r\nMax', lines: 'asNeeded' });
    expect(area().value).toBe('Mr\nMax');
  });

  it('holds one line where it suggests codes', () => {
    draw({ lines: 'several', suggestions: [{ code: 'AAI' }] });
    expect(target.querySelector('textarea')).toBeNull();
    expect(target.querySelector('input')).not.toBeNull();
  });
});

describe('the size of a field of several lines', () => {
  it('grows with its text, then scrolls by its own bar', async () => {
    draw();
    await settled();
    const least = area().offsetHeight;
    expect(area().offsetWidth).toBe(Number.parseInt(FIELD_WIDTH, 10));
    expect(bar()?.hidden).toBe(true);
    owner.value = 'a\nb\nc\nd';
    flushSync();
    await settled();
    const grown = area().offsetHeight;
    expect(grown).toBeGreaterThan(least);
    expect(area().scrollHeight).toBeLessThanOrEqual(area().clientHeight);
    owner.value = MANY;
    flushSync();
    await settled();
    const most = area().offsetHeight;
    expect(most).toBeGreaterThan(grown);
    expect(area().scrollHeight).toBeGreaterThan(area().clientHeight);
    expect(bar()?.hidden).toBe(false);
    // More text changes no size any more: the thumb follows all the same.
    const thumb = thumbHeight();
    owner.value = `${MANY}\n${MANY}`;
    flushSync();
    await settled();
    expect(area().offsetHeight).toBe(most);
    expect(thumbHeight()).toBeLessThan(thumb);
  });

  it('keeps its least lines and scrolls where it cannot be sized by its text', async () => {
    draw();
    area().style.setProperty('field-sizing', 'fixed');
    await settled();
    const least = area().offsetHeight;
    expect(bar()?.hidden).toBe(true);
    await userEvent.click(area());
    await userEvent.keyboard('a{Enter}b{Enter}c{Enter}d');
    await settled();
    expect(area().offsetHeight).toBe(least);
    expect(bar()?.hidden).toBe(false);
    await userEvent.clear(area());
    await settled();
    expect(bar()?.hidden).toBe(true);
  });

  it('shows its mark at the first line, clear of the bar', async () => {
    draw({ value: MANY, answers: false });
    await userEvent.click(area());
    await userEvent.keyboard('x{Control>}{Enter}{/Control}');
    await settled();
    const mark = target.querySelector(`[${FIELD_MARK_ATTRIBUTE}]`)?.getBoundingClientRect();
    const box = area().getBoundingClientRect();
    const track = bar()?.getBoundingClientRect();
    if (mark === undefined || track === undefined) {
      throw new Error('No mark or no bar');
    }
    const line = Number.parseFloat(getComputedStyle(area()).lineHeight);
    expect(mark.top).toBeGreaterThanOrEqual(box.top);
    expect(mark.bottom).toBeLessThan(box.top + 2 * line);
    expect(mark.right).toBeLessThanOrEqual(track.left);
  });
});
