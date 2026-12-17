// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Asks the core to show the whole interface in a size.

import { invoke } from '@tauri-apps/api/core';

/** The command of the core that shows the interface in a size. */
export const ZOOM_INTERFACE_COMMAND = 'zoom_interface';

/** Shows the interface in a size, in percent; resolves to the scale of the screen. */
export function zoomInterface(zoom: number): Promise<number> {
  return invoke<number>(ZOOM_INTERFACE_COMMAND, { zoom });
}
