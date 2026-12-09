// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

// A choice list (Select.svelte) as a test operates it: found, read and
// chosen in as the user chooses, with a click on the list and one on the
// option.

import { flushSync, tick } from 'svelte';

import { SELECT_ATTRIBUTE } from './select.ts';

/** The control of the choice list within an element; with `id`, that one. */
export function selectIn(within: ParentNode, id?: string): HTMLButtonElement {
  const wanted = id === undefined ? `[${SELECT_ATTRIBUTE}]` : `[${SELECT_ATTRIBUTE}]#${id}`;
  const control = within.querySelector(wanted);
  if (!(control instanceof HTMLButtonElement)) {
    throw new Error(`no choice list ${id ?? ''}`);
  }
  return control;
}

/** The options of an open list, by the value each stands for. */
export function optionsOf(control: HTMLButtonElement): HTMLElement[] {
  const list = document.getElementById(control.getAttribute('aria-controls') ?? '');
  return [...(list?.querySelectorAll<HTMLElement>('[role="option"]') ?? [])];
}

/** Chooses the option of `value`, then waits until the list has settled. */
export async function chooseIn(control: HTMLButtonElement, value: string): Promise<void> {
  control.click();
  flushSync();
  const option = optionsOf(control).find((each) => each.dataset['value'] === value);
  if (option === undefined) {
    throw new Error(`no option ${value}`);
  }
  option.click();
  flushSync();
  await tick();
  flushSync();
}
