// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings as the window holds them.
//
// | What happens                    | Shown        | Kept (core)       |
// | ------------------------------- | ------------ | ----------------- |
// | started                         | as kept      | as given          |
// | a change shown                  | the change   | unchanged, unsent |
// | Cancel                          | as kept      | unchanged         |
// | Apply                           | as applied   | sent once         |
// | Apply, the core cannot keep it  | the change   | unchanged; throws |
// | kept at once (outside the       | the change   | sent at once      |
// | dialog: the line moved)         |              |                   |
// | two kept at once, the earlier   | the later    | the later stays   |
// | answered last                   |              |                   |

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import { keepSettings } from '#lib/ipc/settings.ts';

import { DEFAULT_SETTINGS, settings } from './settings.svelte.ts';

vi.mock('#lib/ipc/settings.ts', () => ({
  keepSettings: vi.fn((kept: Settings) => Promise.resolve(kept)),
}));

const DARK: Settings = { ...DEFAULT_SETTINGS, appearance: 'dark' };

beforeEach(() => {
  vi.mocked(keepSettings).mockClear();
  settings.start(DEFAULT_SETTINGS);
});

describe('settings', () => {
  it('shows a change at once, without keeping it', () => {
    settings.show({ appearance: 'dark' });
    expect(settings.shown).toEqual(DARK);
    expect(settings.kept).toEqual(DEFAULT_SETTINGS);
    expect(settings.changed).toBe(true);
    expect(keepSettings).not.toHaveBeenCalled();
  });

  it('shows the kept settings again on Cancel', () => {
    settings.show({ appearance: 'dark' });
    settings.cancel();
    expect(settings.shown).toEqual(DEFAULT_SETTINGS);
    expect(settings.changed).toBe(false);
  });

  it('keeps what is shown on Apply', async () => {
    settings.show({ appearance: 'dark' });
    await settings.apply();
    expect(keepSettings).toHaveBeenCalledExactlyOnceWith(DARK);
    expect(settings.kept).toEqual(DARK);
    expect(settings.changed).toBe(false);
  });

  it('keeps the change shown where the core cannot keep it', async () => {
    vi.mocked(keepSettings).mockRejectedValueOnce(new Error('disk full'));
    settings.show({ appearance: 'dark' });
    await expect(settings.apply()).rejects.toThrow('disk full');
    expect(settings.shown).toEqual(DARK);
    expect(settings.kept).toEqual(DEFAULT_SETTINGS);
  });

  it('keeps a change made outside the dialog at once', async () => {
    await settings.keepNow({ pdfShare: 550 });
    expect(keepSettings).toHaveBeenCalledExactlyOnceWith({ ...DEFAULT_SETTINGS, pdfShare: 550 });
    expect(settings.kept.pdfShare).toBe(550);
    expect(settings.changed).toBe(false);
  });

  it('takes only the answer to the latest, when an earlier one arrives last', async () => {
    const answers: ((kept: Settings) => void)[] = [];
    vi.mocked(keepSettings).mockImplementation(
      () =>
        new Promise<Settings>((resolve) => {
          answers.push(resolve);
        }),
    );
    const first = settings.keepNow({ pdfShare: 300 });
    const second = settings.keepNow({ pdfShare: 500 });
    answers[1]?.({ ...DEFAULT_SETTINGS, pdfShare: 500 });
    await second;
    answers[0]?.({ ...DEFAULT_SETTINGS, pdfShare: 300 });
    await first;
    expect(settings.kept.pdfShare).toBe(500);
    expect(settings.shown.pdfShare).toBe(500);
    vi.mocked(keepSettings).mockImplementation((kept: Settings) => Promise.resolve(kept));
  });
});
