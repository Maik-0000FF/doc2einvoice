// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from '@tauri-apps/api/core';

import type { Settings } from './bindings/Settings.ts';

// Names of the commands as registered by the application core.
export const SETTINGS_COMMAND = 'settings';
export const KEEP_SETTINGS_COMMAND = 'keep_settings';

/** The settings the core keeps. */
export function fetchSettings(): Promise<Settings> {
  return invoke<Settings>(SETTINGS_COMMAND);
}

/** Keeps the settings the user applied; resolves to them as kept. */
export function keepSettings(settings: Settings): Promise<Settings> {
  return invoke<Settings>(KEEP_SETTINGS_COMMAND, { settings });
}
