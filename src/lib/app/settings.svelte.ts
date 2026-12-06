// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings of the user as the window holds them: those kept by the core,
// and those shown, which the settings dialog changes at once so that the user
// sees them. Only Apply and OK keep what is shown; Cancel shows the kept
// again. So a setting only tried out never reaches the disk.

import defaults from '#lib/ipc/bindings/settings-defaults.json';
import ranges from '#lib/ipc/bindings/settings-ranges.json';
import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import { inTurn } from '#lib/ipc/in-turn.ts';
import { keepSettings } from '#lib/ipc/settings.ts';

/**
 * The settings before the user chose any: those of the core, written next to
 * the bindings by its tests, so that each default is set once. JSON knows no
 * names of a union, only strings; the core wrote them from the same type.
 */
export const DEFAULT_SETTINGS = defaults as Settings;

/**
 * The whole of a width in the thousandths a share of it is kept in, as the
 * core counts it: the share of the PDF beside the form, and that of the
 * outline in the draft.
 */
export const SHARE_WHOLE: number = ranges.shareWhole;

/**
 * The least size of the settings window in CSS pixels, as the core holds it:
 * also the size it starts at.
 */
export const SETTINGS_LEAST = {
  width: ranges.settingsLeastWidth,
  height: ranges.settingsLeastHeight,
} as const;

let kept = $state<Settings>(DEFAULT_SETTINGS);
// Counts what was asked of the core to keep. Every answer says what the core
// keeps now, and is taken as kept; only the answer to the latest is shown as
// well, so that an earlier one does not undo what the user chose since.
let keepsAsked = 0;
// What is asked of the core is asked one after the other. Two requests
// under way at once may reach the core in the other order, and the older
// settings would be the ones on the disk.
const keepInTurn = inTurn();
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
    const asked = ++keepsAsked;
    const wanted = shown;
    const keptNow = await keepInTurn(() => keepSettings(wanted));
    kept = keptNow;
    if (asked === keepsAsked) {
      shown = keptNow;
    }
  },
  /**
   * Keeps a change made outside the dialog, such as the line between the PDF
   * and the form moved: shown and kept at once. Outside the dialog nothing
   * is being tried out, so what is shown is kept whole. Rejects if the core
   * could not keep it; it stays shown then, and is kept with the next change.
   */
  async keepNow(change: Partial<Settings>): Promise<void> {
    shown = { ...shown, ...change };
    // What Apply asked before is not shown over this change.
    keepsAsked += 1;
    const wanted = shown;
    kept = await keepInTurn(() => keepSettings(wanted));
  },
  /**
   * Keeps a change made while others are being tried out, such as the
   * settings window dragged larger: kept beside the kept settings alone, and
   * shown beside those tried out, which stay tried out. Rejects if the core
   * could not keep it; it stays shown then, and is kept by Apply or OK.
   */
  async keepBeside(change: Partial<Settings>): Promise<void> {
    shown = { ...shown, ...change };
    // What Apply asked before is not shown over this change.
    keepsAsked += 1;
    const wanted = { ...kept, ...change };
    kept = await keepInTurn(() => keepSettings(wanted));
  },
  /** Shows the kept settings again. */
  cancel(): void {
    shown = kept;
  },
};
