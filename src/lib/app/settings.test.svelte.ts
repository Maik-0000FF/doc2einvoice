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
// | two kept at once                | the later    | sent one after    |
// |                                 |              | the other, the    |
// |                                 |              | second once the   |
// |                                 |              | first is answered;|
// |                                 |              | the later stays   |
// | kept after one the core refused | the change   | sent all the same |
// | two kept at once, the core      | the later    | the earlier: what |
// | keeps the earlier and refuses   |              | the core holds    |
// | the later                       |              |                   |
// | kept beside a change tried out  | both         | the one kept      |
// | (the settings window dragged)   |              | beside alone; the |
// |                                 |              | other stays tried |
// |                                 |              | out, Cancel drops |
// |                                 |              | it alone          |
// | kept beside while Apply is      | both         | both: the one     |
// | answered                        |              | beside is laid    |
// |                                 |              | over what Apply   |
// |                                 |              | kept              |
// | Cancel while one kept beside is | the one kept | as answered       |
// | not answered                    | beside       |                   |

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
    await settings.keepNow({ pdfWidthShare: 550 });
    expect(keepSettings).toHaveBeenCalledExactlyOnceWith({
      ...DEFAULT_SETTINGS,
      pdfWidthShare: 550,
    });
    expect(settings.kept.pdfWidthShare).toBe(550);
    expect(settings.changed).toBe(false);
  });

  it('asks the core one after the other, and the later of two stays', async () => {
    const answers: ((kept: Settings) => void)[] = [];
    vi.mocked(keepSettings).mockImplementation(
      () =>
        new Promise<Settings>((resolve) => {
          answers.push(resolve);
        }),
    );
    const first = settings.keepNow({ pdfWidthShare: 300 });
    const second = settings.keepNow({ pdfWidthShare: 500 });
    await Promise.resolve();
    expect(keepSettings).toHaveBeenCalledExactlyOnceWith({
      ...DEFAULT_SETTINGS,
      pdfWidthShare: 300,
    });
    expect(settings.shown.pdfWidthShare).toBe(500);

    answers[0]?.({ ...DEFAULT_SETTINGS, pdfWidthShare: 300 });
    await first;
    expect(keepSettings).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, pdfWidthShare: 500 });
    expect(keepSettings).toHaveBeenCalledTimes(2);
    expect(settings.kept.pdfWidthShare).toBe(300);
    expect(settings.shown.pdfWidthShare).toBe(500);

    answers[1]?.({ ...DEFAULT_SETTINGS, pdfWidthShare: 500 });
    await second;
    expect(settings.kept.pdfWidthShare).toBe(500);
    expect(settings.shown.pdfWidthShare).toBe(500);
    vi.mocked(keepSettings).mockImplementation((kept: Settings) => Promise.resolve(kept));
  });

  it('takes as kept what the core holds where it refuses the later of two', async () => {
    vi.mocked(keepSettings)
      .mockImplementationOnce((kept: Settings) => Promise.resolve(kept))
      .mockRejectedValueOnce(new Error('disk full'));
    const first = settings.keepNow({ pdfWidthShare: 300 });
    const second = settings.keepNow({ pdfWidthShare: 500 });
    await first;
    await expect(second).rejects.toThrow('disk full');
    expect(settings.kept.pdfWidthShare).toBe(300);
    expect(settings.shown.pdfWidthShare).toBe(500);
    expect(settings.changed).toBe(true);
  });

  it('keeps a change beside one tried out, and leaves that tried out', async () => {
    settings.show({ appearance: 'dark' });
    await settings.keepBeside({ settingsWidth: 1000 });
    expect(keepSettings).toHaveBeenCalledExactlyOnceWith({
      ...DEFAULT_SETTINGS,
      settingsWidth: 1000,
    });
    expect(settings.shown).toEqual({ ...DARK, settingsWidth: 1000 });
    expect(settings.kept).toEqual({ ...DEFAULT_SETTINGS, settingsWidth: 1000 });
    expect(settings.changed).toBe(true);

    settings.cancel();
    expect(settings.shown).toEqual({ ...DEFAULT_SETTINGS, settingsWidth: 1000 });
  });

  it('keeps a change beside what Apply keeps while it is answered', async () => {
    const answers: ((kept: Settings) => void)[] = [];
    vi.mocked(keepSettings).mockImplementation(
      (wanted: Settings) =>
        new Promise<Settings>((resolve) => {
          answers.push(() => {
            resolve(wanted);
          });
        }),
    );
    settings.show({ appearance: 'dark' });
    const applied = settings.apply();
    const sized = settings.keepBeside({ settingsWidth: 1000 });
    await Promise.resolve();
    answers[0]?.(DARK);
    await applied;
    await Promise.resolve();
    answers[1]?.(DARK);
    await sized;
    expect(keepSettings).toHaveBeenLastCalledWith({ ...DARK, settingsWidth: 1000 });
    expect(settings.kept).toEqual({ ...DARK, settingsWidth: 1000 });
    vi.mocked(keepSettings).mockImplementation((kept: Settings) => Promise.resolve(kept));
  });

  it('shows on Cancel what is still being kept beside', async () => {
    let answer: (() => void) | undefined;
    vi.mocked(keepSettings).mockImplementationOnce(
      (wanted: Settings) =>
        new Promise<Settings>((resolve) => {
          answer = () => {
            resolve(wanted);
          };
        }),
    );
    settings.show({ appearance: 'dark' });
    const sized = settings.keepBeside({ settingsWidth: 1000 });
    settings.cancel();
    expect(settings.shown).toEqual({ ...DEFAULT_SETTINGS, settingsWidth: 1000 });
    await Promise.resolve();
    answer?.();
    await sized;
    expect(settings.kept).toEqual({ ...DEFAULT_SETTINGS, settingsWidth: 1000 });
    expect(settings.changed).toBe(false);
  });

  it('asks the core again after a request it refused', async () => {
    vi.mocked(keepSettings).mockRejectedValueOnce(new Error('disk full'));
    await expect(settings.keepNow({ pdfWidthShare: 300 })).rejects.toThrow('disk full');
    await settings.keepNow({ pdfWidthShare: 500 });
    expect(keepSettings).toHaveBeenLastCalledWith({ ...DEFAULT_SETTINGS, pdfWidthShare: 500 });
    expect(settings.kept.pdfWidthShare).toBe(500);
  });
});
