// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The help of a field (FieldHelp.svelte, opened from Field.svelte), row by
// row of its table, with real elements.

import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import Field from './Field.svelte';

const HELP = {
  label: 'Help on Invoice number',
  hint: 'Shows what belongs into this field. (F1)',
  paragraphs: ['The number of the invoice.', 'An identifier, exactly as it is printed.'],
};

const input = createRawSnippet((id: () => string) => ({
  render: () => `<input id="${id()}" />`,
}));

let target: HTMLElement;
let outside: HTMLButtonElement;
let component: ReturnType<typeof mount> | undefined;

function draw(
  help:
    | (typeof HELP & { codes?: readonly { code: string; name: string; note?: string }[] })
    | undefined,
): void {
  component = mount(Field, {
    target,
    props: { name: 'Invoice number', identifier: 'BT-1', control: input, help },
  });
  flushSync();
}

function field(): HTMLInputElement {
  const found = target.querySelector('input');
  if (found === null) {
    throw new Error('no field');
  }
  return found;
}

function mark(): HTMLButtonElement {
  const found = target.querySelector<HTMLButtonElement>('button[data-control="mark"]');
  if (found === null) {
    throw new Error('no mark');
  }
  return found;
}

function help(): HTMLElement | null {
  return target.querySelector<HTMLElement>('[role="dialog"]');
}

// The help takes the focus once it is drawn, after the turn that opened it.
async function settle(): Promise<void> {
  flushSync();
  await Promise.resolve();
  flushSync();
}

function key(on: Element, init: KeyboardEventInit): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
  on.dispatchEvent(event);
  return event;
}

beforeEach(() => {
  target = document.createElement('div');
  outside = document.createElement('button');
  document.body.append(target, outside);
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
  }
  target.remove();
  outside.remove();
});

describe('FieldHelp', () => {
  it('names the mark and says the help is closed', () => {
    draw(HELP);
    expect(mark().getAttribute('aria-label')).toBe(HELP.label);
    expect(mark().getAttribute('aria-expanded')).toBe('false');
    expect(help()).toBeNull();
  });

  it('opens on a click with the focus in it, and names it as controlled', async () => {
    draw(HELP);
    mark().click();
    await settle();
    expect(help()).not.toBeNull();
    expect(document.activeElement).toBe(help());
    expect(mark().getAttribute('aria-expanded')).toBe('true');
    expect(mark().getAttribute('aria-controls')).toBe(help()?.id);
  });

  it('says what belongs into the field, under the name of the field', async () => {
    draw(HELP);
    mark().click();
    await settle();
    const title = document.getElementById(help()?.getAttribute('aria-labelledby') ?? '');
    expect(title?.textContent).toBe('Invoice number');
    expect([...(help()?.querySelectorAll('p') ?? [])].map((p) => p.textContent)).toEqual([
      'Invoice number BT-1',
      ...HELP.paragraphs,
    ]);
  });

  it('lists the codes the field takes, each with its name', async () => {
    draw({
      ...HELP,
      codes: [
        { code: 'S', name: 'Standard rate' },
        { code: 'Z', name: 'Zero rate' },
      ],
    });
    mark().click();
    await settle();
    const terms = [...(help()?.querySelectorAll('dt') ?? [])].map((term) => term.textContent);
    const names = [...(help()?.querySelectorAll('dd') ?? [])].map((name) => name.textContent);
    expect(terms).toEqual(['S', 'Z']);
    expect(names).toEqual(['Standard rate', 'Zero rate']);
  });

  it('says what is said of a code beside its name', async () => {
    draw({ ...HELP, codes: [{ code: '380', name: 'Invoice', note: 'recommended' }] });
    mark().click();
    await settle();
    expect(help()?.querySelector('dd')?.textContent.replace(/\s+/g, ' ').trim()).toBe(
      'Invoice · recommended',
    );
  });

  it('lists no codes where the field takes none', async () => {
    draw(HELP);
    mark().click();
    await settle();
    expect(help()?.querySelector('dl')).toBeNull();
  });

  it('closes on a second click on the mark', async () => {
    draw(HELP);
    mark().click();
    await settle();
    mark().click();
    flushSync();
    expect(help()).toBeNull();
  });

  it('closes on Escape, with the focus back on the mark it was opened by', async () => {
    draw(HELP);
    mark().click();
    await settle();
    key(help() ?? target, { key: 'Escape' });
    flushSync();
    expect(help()).toBeNull();
    expect(document.activeElement).toBe(mark());
  });

  it('opens on F1 in the field, and Escape brings the focus back to the field', async () => {
    draw(HELP);
    field().focus();
    const pressed = key(field(), { key: 'F1' });
    await settle();
    expect(pressed.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(help());
    key(help() ?? target, { key: 'Escape' });
    flushSync();
    expect(document.activeElement).toBe(field());
  });

  it('opens on Ctrl and ? in the field as well', async () => {
    draw(HELP);
    field().focus();
    key(field(), { key: '?', ctrlKey: true, shiftKey: true });
    await settle();
    expect(help()).not.toBeNull();
  });

  it('stays open on F1 while open, and Escape still brings the focus back to the field', async () => {
    draw(HELP);
    field().focus();
    key(field(), { key: 'F1' });
    await settle();
    key(help() ?? target, { key: 'F1' });
    await settle();
    expect(help()).not.toBeNull();
    expect(document.activeElement).toBe(help());
    key(help() ?? target, { key: 'Escape' });
    flushSync();
    expect(help()).toBeNull();
    expect(document.activeElement).toBe(field());
  });

  it('closes on a click beside it', async () => {
    draw(HELP);
    mark().click();
    await settle();
    outside.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    flushSync();
    expect(help()).toBeNull();
  });

  it('closes when the focus leaves it', async () => {
    draw(HELP);
    mark().click();
    await settle();
    outside.focus();
    flushSync();
    expect(help()).toBeNull();
  });

  it('is not there without a help, and leaves F1 to the window', () => {
    draw(undefined);
    expect(target.querySelector('[data-control="mark"]')).toBeNull();
    field().focus();
    expect(key(field(), { key: 'F1' }).defaultPrevented).toBe(false);
  });
});
