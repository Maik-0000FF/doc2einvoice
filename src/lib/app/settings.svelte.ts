// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings of the user as the window holds them: those kept by the core,
// and those shown, which the settings dialog changes at once so that the user
// sees them. Only Apply and OK keep what is shown; Cancel shows the kept
// again. So a setting only tried out never reaches the disk.

import defaults from '#lib/ipc/bindings/settings-defaults.json';
import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import { keepSettings } from '#lib/ipc/settings.ts';

/**
 * The settings before the user chose any: those of the core, written next to
 * the bindings by its tests, so that each default is set once. JSON knows no
 * names of a union, only strings; the core wrote them from the same type.
 */
export const DEFAULT_SETTINGS = defaults as Settings;

let kept = $state<Settings>(DEFAULT_SETTINGS);
let shown = $state<Settings>(DEFAULT_SETTINGS);

export const settings = {
  /** The settings in effect: the kept ones, or the ones being tried out. */
  get shown(): Settings {
    return shown;
  },
  /** The settings kept, which Cancel goes back to. */
  get kept(): Settings {
    return kept;
  },
  /** Whether what is shown differs from what is kept. */
  get changed(): boolean {
    return (Object.keys(shown) as (keyof Settings)[]).some((key) => shown[key] !== kept[key]);
  },
  /** Takes the settings the core kept, as the window starts. */
  start(initial: Settings): void {
    kept = initial;
    shown = initial;
  },
  /** Shows a change at once, without keeping it. */
  show(change: Partial<Settings>): void {
    shown = { ...shown, ...change };
  },
  /** Keeps what is shown. Rejects if the core could not keep it. */
  async apply(): Promise<void> {
    const keptNow = await keepSettings(shown);
    kept = keptNow;
    shown = keptNow;
  },
  /**
   * Keeps a change made outside the dialog, such as the line between the PDF
   * and the form moved: shown and kept at once. Outside the dialog nothing
   * is being tried out, so what is shown is kept whole. Rejects if the core
   * could not keep it; it stays shown then, and is kept with the next change.
   */
  async keepNow(change: Partial<Settings>): Promise<void> {
    shown = { ...shown, ...change };
    kept = await keepSettings(shown);
  },
  /** Shows the kept settings again. */
  cancel(): void {
    shown = kept;
  },
};
