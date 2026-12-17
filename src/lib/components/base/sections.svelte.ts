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

/**
 * Whether the section with a key is open: as it was left, or `initially`
 * while nobody opened or closed it.
 */
export function sectionOpen(key: string, initially = true): boolean {
  return opened.get(key) ?? initially;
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

/** What finds the sections within an element, and the heading that opens one. */
const SECTION = '[data-section-key]';
const SECTION_HEADING = '[aria-expanded]';

/**
 * Gives the heading of the section with a key the focus: the section is
 * scrolled into view, and its owner hears that the user came to it. Returns
 * whether a section took it.
 *
 * | Sections within the element          | Done                       |
 * | ------------------------------------ | -------------------------- |
 * | one has the key                      | its heading focused: true  |
 * | none has it, or there is no element  | nothing: false             |
 */
export function focusSection(within: Element | undefined, key: string): boolean {
  const section = [...(within?.querySelectorAll<HTMLElement>(SECTION) ?? [])].find(
    (each) => each.dataset['sectionKey'] === key,
  );
  const heading = section?.querySelector<HTMLElement>(SECTION_HEADING);
  heading?.focus();
  return heading !== null && heading !== undefined;
}
