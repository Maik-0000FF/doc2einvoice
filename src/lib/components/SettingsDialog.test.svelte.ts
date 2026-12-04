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

import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { DEFAULT_SETTINGS, settings } from '#lib/app/settings.svelte.ts';
import { i18n } from '#lib/i18n/i18n.svelte.ts';
import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import { keepSettings } from '#lib/ipc/settings.ts';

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
    const [fillShown] = [...target.querySelectorAll<HTMLElement>('[role="checkbox"]')];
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

  it('names each checkbox of a mark by its row as well', () => {
    tab(i18n.t('settings.appearance'))?.click();
    flushSync();
    const names = [...target.querySelectorAll('[role="checkbox"]')].map((box) =>
      (box.getAttribute('aria-labelledby') ?? '')
        .split(' ')
        .map((id) => document.getElementById(id)?.textContent.trim())
        .join(' '),
    );
    expect(names).toEqual([
      `${i18n.t('settings.markFill')} ${i18n.t('settings.markShown')}`,
      `${i18n.t('settings.markFrame')} ${i18n.t('settings.markShown')}`,
    ]);
  });
});
