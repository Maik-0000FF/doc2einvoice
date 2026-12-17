// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

import { showZoom } from '#lib/app/interface-zoom.ts';
import { DEFAULT_SETTINGS } from '#lib/app/settings.svelte.ts';
import type { Settings } from '#lib/ipc/bindings/Settings.ts';
import { fetchSettings } from '#lib/ipc/settings.ts';

// The desktop shell has no server, so pages render in the WebView only.
export const ssr = false;

/**
 * The settings, asked for before the page is first drawn, so that it never
 * shows in another appearance, size or language first. Settings that cannot be
 * asked for are the defaults.
 */
export async function load(): Promise<{ settings: Settings }> {
  const settings = await fetchSettings().catch(() => DEFAULT_SETTINGS);
  await showZoom(settings.zoom);
  return { settings };
}
