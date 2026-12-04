// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// Which sections (Section.svelte) are open, by their key, while the program
// runs: a section keeps its state when it is drawn again, as the model keeps
// it, and what shows something in a section can open it from outside.
//
// | Done                                   | The section                    |
// | -------------------------------------- | ------------------------------ |
// | nothing yet                            | open                           |
// | closed by its heading                  | closed, also when drawn again  |
// | opened by its heading                  | open                           |
// | opened from outside, drawn or not      | open                           |

import { SvelteMap } from 'svelte/reactivity';

const opened = new SvelteMap<string, boolean>();

/** Whether the section with a key is open. */
export function sectionOpen(key: string): boolean {
  return opened.get(key) ?? true;
}

/** Opens or closes the section with a key, as a click on its heading does. */
export function setSectionOpen(key: string, open: boolean): void {
  opened.set(key, open);
}

/** Opens the sections with the keys named: what is shown in them is then seen. */
export function openSections(keys: readonly string[]): void {
  for (const key of keys) {
    setSectionOpen(key, true);
  }
}
