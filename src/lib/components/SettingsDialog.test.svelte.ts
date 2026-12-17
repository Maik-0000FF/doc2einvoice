// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings dialog over the settings the window holds.
//
// | What happens                       | Shown           | Kept       | Dialog |
// | ---------------------------------- | --------------- | ---------- | ------ |
// | opened                             | as kept         | –          | open   |
// | a segment chosen                   | the change      | unsent     | open   |
// | Cancel                             | as kept         | unsent     | closed |
// | Escape (the dialog's cancel)       | as kept         | unsent     | closed |
// | Apply                              | the change      | sent       | open   |
// | OK                                 | the change      | sent       | closed |
// | OK, the core cannot keep it        | the change      | unchanged  | open,  |
// |                                    |                 |            | says so|
// | Defaults of this page              | that page's     | unsent     | open   |
// |                                    | settings reset  |            |        |
// | an edge dragged out, let go        | larger, the     | the size   | open   |
// |                                    | change tried    | alone      |        |
// |                                    | out stays       |            |        |
// | an edge dragged in past the least  | the least size  | unsent     | open   |
// | Escape while an edge is dragged    | as before       | unsent     | open   |

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { DEFAULT_SETTINGS, SETTINGS_LEAST, settings } from '#lib/app/settings.svelte.ts';
import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import { keepSettings } from '#lib/ipc/settings.ts';

import { MAIN_BUTTON } from './base/pointer.ts';
import SettingsDialog from './SettingsDialog.svelte';

vi.mock('#lib/ipc/settings.ts', () => ({
  keepSettings: vi.fn((kept: Settings) => Promise.resolve(kept)),
}));

const KEPT: Settings = {
  ...DEFAULT_SETTINGS,
  language: 'english',
  notation: 'de-CH',
  appearance: 'light',
  markFill: 'blue',
};

let target: HTMLElement;
let component: ReturnType<typeof mount> | undefined;
let open = $state(true);

const button = (name: string): HTMLButtonElement | undefined =>
  [...target.querySelectorAll('button')].find(
    (each) => each.textContent.trim() === name || each.getAttribute('aria-label') === name,
  );
const radio = (name: string): HTMLElement | undefined =>
  [...target.querySelectorAll<HTMLElement>('[role="radio"]')].find(
    (each) => each.textContent.trim() === name,
  );
const tab = (name: string): HTMLElement | undefined =>
  [...target.querySelectorAll<HTMLElement>('[role="tab"]')].find(
    (each) => each.textContent.trim() === name,
  );

// Lets everything that is due settle: the settings are asked of the core in
// turn, so their answer takes more than one step to arrive.
async function settle(): Promise<void> {
  await tick();
  await new Promise((resolve) => {
    setTimeout(resolve, 0);
  });
  flushSync();
}

/** The dialog, measured as drawn: as large as its size says, as in a window large enough. */
function dialog(): HTMLDialogElement {
  const found = target.querySelector('dialog');
  if (found === null) {
    throw new Error('no dialog');
  }
  const drawn = (token: string): number => Number.parseFloat(found.style.getPropertyValue(token));
  Object.defineProperty(found, 'clientWidth', {
    configurable: true,
    get: () => drawn('--dialog-panes-width'),
  });
  Object.defineProperty(found, 'clientHeight', {
    configurable: true,
    get: () => drawn('--dialog-panes-height'),
  });
  return found;
}

function grip(name: string): HTMLElement {
  const found = dialog().querySelector<HTMLElement>(`.dialog__grip--${name}`);
  if (found === null) {
    throw new Error(`no grip ${name}`);
  }
  return found;
}

function pointer(on: HTMLElement, type: string, clientX: number, clientY: number): void {
  on.dispatchEvent(
    new PointerEvent(type, {
      clientX,
      clientY,
      button: MAIN_BUTTON,
      pointerId: 1,
      bubbles: true,
      cancelable: true,
    }),
  );
  flushSync();
}

function chooseDark(): void {
  tab(i18n.t('settings.appearance'))?.click();
  flushSync();
  radio(i18n.t('settings.appearanceDark'))?.click();
  flushSync();
}

beforeEach(() => {
  vi.mocked(keepSettings).mockClear();
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
    this.dispatchEvent(new Event('close'));
  };
  HTMLElement.prototype.setPointerCapture = (): void => undefined;
  settings.start(KEPT);
  open = true;
  target = document.createElement('div');
  document.body.append(target);
  component = mount(SettingsDialog, {
    target,
    props: {
      get open() {
        return open;
      },
      set open(next: boolean) {
        open = next;
      },
    },
  });
  flushSync();
});

afterEach(() => {
  if (component !== undefined) {
    void unmount(component);
    component = undefined;
  }
  target.remove();
});

describe('SettingsDialog', () => {
  it('shows a change at once, and Apply only once there is one', () => {
    expect(button(i18n.t('settings.apply'))?.disabled).toBe(true);
    chooseDark();
    expect(settings.shown.appearance).toBe('dark');
    expect(keepSettings).not.toHaveBeenCalled();
    expect(button(i18n.t('settings.apply'))?.disabled).toBe(false);
  });

  it('shows the kept settings again on Cancel, and closes', () => {
    chooseDark();
    button(i18n.t('settings.cancel'))?.click();
    flushSync();
    expect(settings.shown).toEqual(KEPT);
    expect(open).toBe(false);
    expect(keepSettings).not.toHaveBeenCalled();
  });

  it('shows the kept settings again on Escape', () => {
    chooseDark();
    target.querySelector('dialog')?.dispatchEvent(new Event('cancel'));
    flushSync();
    expect(settings.shown).toEqual(KEPT);
  });

  it('keeps the change on Apply and stays open', async () => {
    chooseDark();
    button(i18n.t('settings.apply'))?.click();
    await settle();
    expect(keepSettings).toHaveBeenCalledExactlyOnceWith({ ...KEPT, appearance: 'dark' });
    expect(open).toBe(true);
  });

  it('keeps the change on OK and closes', async () => {
    chooseDark();
    button(i18n.t('settings.ok'))?.click();
    await settle();
    expect(keepSettings).toHaveBeenCalledOnce();
    expect(open).toBe(false);
  });

  it('stays open and says so where the change cannot be kept', async () => {
    vi.mocked(keepSettings).mockRejectedValueOnce(new Error('disk full'));
    chooseDark();
    button(i18n.t('settings.ok'))?.click();
    await settle();
    expect(open).toBe(true);
    expect(target.textContent).toContain('disk full');
    expect(target.querySelector('[role="alert"]')?.textContent).toContain('disk full');
    expect(settings.kept).toEqual(KEPT);
  });

  it('takes nothing and cannot be closed while the settings are being kept', async () => {
    let answer: (kept: Settings) => void = () => undefined;
    vi.mocked(keepSettings).mockImplementationOnce(
      () =>
        new Promise<Settings>((resolve) => {
          answer = resolve;
        }),
    );
    chooseDark();
    const panel = target.querySelector<HTMLElement>('[role="tabpanel"]');
    expect(panel?.inert).toBe(false);
    button(i18n.t('settings.apply'))?.click();
    await tick();
    flushSync();
    expect(panel?.inert).toBe(true);
    expect(button(i18n.t('settings.cancel'))?.disabled).toBe(true);

    const dialog = target.querySelector('dialog');
    const escape = new Event('cancel', { cancelable: true });
    dialog?.dispatchEvent(escape);
    flushSync();
    expect(escape.defaultPrevented).toBe(true);
    expect(settings.shown.appearance).toBe('dark');
    expect(button(i18n.t('settings.close'))?.disabled).toBe(true);
    // A browser may close it on a second Escape all the same.
    dialog?.close();
    flushSync();
    expect(open).toBe(true);
    expect(dialog?.hasAttribute('open')).toBe(true);

    answer({ ...KEPT, appearance: 'dark' });
    await settle();
    expect(settings.kept.appearance).toBe('dark');
    expect(panel?.inert).toBe(false);
    expect(button(i18n.t('settings.cancel'))?.disabled).toBe(false);
  });

  it('says a failure that comes after Escape was pressed while keeping', async () => {
    let fail: (error: Error) => void = () => undefined;
    vi.mocked(keepSettings).mockImplementationOnce(
      () =>
        new Promise<Settings>((_resolve, reject) => {
          fail = reject;
        }),
    );
    chooseDark();
    button(i18n.t('settings.ok'))?.click();
    await tick();
    flushSync();
    target.querySelector('dialog')?.dispatchEvent(new Event('cancel', { cancelable: true }));
    flushSync();

    fail(new Error('disk full'));
    await settle();
    expect(open).toBe(true);
    expect(target.querySelector('[role="alert"]')?.textContent).toContain('disk full');
    expect(settings.kept).toEqual(KEPT);
  });

  it('names the page shown, and points no label at a group of controls', () => {
    for (const name of ['settings.general', 'settings.appearance', 'settings.workspace'] as const) {
      tab(i18n.t(name))?.click();
      flushSync();
      const panel = target.querySelector('[role="tabpanel"]');
      expect(panel?.getAttribute('aria-label')).toBe(i18n.t(name));
      for (const label of target.querySelectorAll('label')) {
        const pointed = document.getElementById(label.htmlFor);
        expect(pointed?.getAttribute('role'), label.textContent).not.toBe('radiogroup');
        expect(pointed, label.textContent).not.toBeNull();
      }
      for (const group of target.querySelectorAll('[role="radiogroup"]')) {
        const named = document.getElementById(group.getAttribute('aria-labelledby') ?? '');
        expect(named?.textContent.trim(), group.id).not.toBe('');
        expect(named, group.id).not.toBeNull();
      }
    }
  });

  it('sets only the page shown back to its defaults', () => {
    chooseDark();
    button(i18n.t('settings.pageDefaults'))?.click();
    flushSync();
    expect(settings.shown).toEqual({
      ...KEPT,
      appearance: DEFAULT_SETTINGS.appearance,
      markFill: DEFAULT_SETTINGS.markFill,
    });
  });

  it('locks the colours of a mark while it is not shown, and keeps it only on Apply', () => {
    tab(i18n.t('settings.appearance'))?.click();
    flushSync();
    // The first is the one of the font in fields.
    const [, fillShown] = [...target.querySelectorAll<HTMLElement>('[role="checkbox"]')];
    expect(fillShown?.getAttribute('aria-checked')).toBe('true');
    fillShown?.click();
    flushSync();
    expect(settings.shown.markFillShown).toBe(false);
    expect(keepSettings).not.toHaveBeenCalled();
    const fills = target.querySelector<HTMLElement>('[role="radiogroup"][id]');
    const firstFill = [
      ...target.querySelectorAll<HTMLButtonElement>('[role="radiogroup"] [role="radio"]'),
    ].find((radio) => radio.getAttribute('aria-label') === i18n.t('settings.markYellow'));
    expect(fills).not.toBeNull();
    expect(firstFill?.disabled).toBe(true);
  });

  it('names each checkbox by its row as well', () => {
    tab(i18n.t('settings.appearance'))?.click();
    flushSync();
    const names = [...target.querySelectorAll('[role="checkbox"]')].map((box) =>
      (box.getAttribute('aria-labelledby') ?? '')
        .split(' ')
        .map((id) => document.getElementById(id)?.textContent.trim())
        .join(' '),
    );
    expect(names).toEqual([
      `${i18n.t('settings.fieldFont')} ${i18n.t('settings.fieldFontFixed')}`,
      `${i18n.t('settings.markFill')} ${i18n.t('settings.show')}`,
      `${i18n.t('settings.markFrame')} ${i18n.t('settings.show')}`,
    ]);
  });

  it('shows the interface in the size chosen, and keeps it only on Apply', () => {
    tab(i18n.t('settings.appearance'))?.click();
    flushSync();
    const list = [...target.querySelectorAll<HTMLElement>('[role="combobox"]')].find((each) =>
      each.textContent.includes('100'),
    );
    list?.click();
    flushSync();
    [...document.querySelectorAll<HTMLElement>('[role="option"]')]
      .find((option) => option.textContent.trim() === i18n.t('app.zoomPercent', { percent: 150 }))
      ?.click();
    flushSync();
    expect(settings.shown.zoom).toBe(150);
    expect(keepSettings).not.toHaveBeenCalled();
  });

  it('is dragged larger at an edge, and keeps the size alone at once', async () => {
    chooseDark();
    const east = grip('e');
    pointer(east, 'pointerdown', 1000, 300);
    pointer(east, 'pointermove', 1050, 300);
    expect(dialog().clientWidth).toBe(SETTINGS_LEAST.width + 100);
    pointer(east, 'pointerup', 1050, 300);
    await settle();
    expect(keepSettings).toHaveBeenCalledExactlyOnceWith({
      ...KEPT,
      settingsWidth: SETTINGS_LEAST.width + 100,
    });
    expect(settings.shown.appearance).toBe('dark');
    expect(settings.shown.settingsWidth).toBe(SETTINGS_LEAST.width + 100);
    expect(open).toBe(true);
  });

  it('grows no smaller than its least size', async () => {
    const corner = grip('se');
    pointer(corner, 'pointerdown', 1000, 600);
    pointer(corner, 'pointermove', 900, 500);
    pointer(corner, 'pointerup', 900, 500);
    await settle();
    expect(dialog().clientWidth).toBe(SETTINGS_LEAST.width);
    expect(dialog().clientHeight).toBe(SETTINGS_LEAST.height);
    expect(keepSettings).not.toHaveBeenCalled();
  });

  it('goes back on Escape while dragged, and stays open', async () => {
    const south = grip('s');
    pointer(south, 'pointerdown', 500, 600);
    pointer(south, 'pointermove', 500, 700);
    expect(dialog().clientHeight).toBe(SETTINGS_LEAST.height + 200);
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true }));
    flushSync();
    pointer(south, 'pointerup', 500, 700);
    await settle();
    expect(dialog().clientHeight).toBe(SETTINGS_LEAST.height);
    expect(keepSettings).not.toHaveBeenCalled();
    expect(open).toBe(true);
  });
});
