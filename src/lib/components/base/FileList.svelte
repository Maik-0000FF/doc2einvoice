<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one list of files: a framed box with a line between its rows, each
  // drawn by the owner (`row`, a FileRow); a sentence stands in its place
  // while it is empty.
  //
  // A row that is taken away takes the focus with it, and the keys would
  // start again at the top of the window. The list hands it on:
  //
  // | What happens                                  | The focus                      |
  // | --------------------------------------------- | ------------------------------ |
  // | the row the focus is in is taken away         | goes to the row in its place:  |
  // |                                               | the next one, else the one     |
  // |                                               | before, on the control at the  |
  // |                                               | same place in it               |
  // | that control cannot take it there             | on the first one that can      |
  // | the last row is taken away with the focus in  | goes to the sentence that      |
  // | it                                            | stands for the empty list      |
  // | a row is taken away, the focus elsewhere      | stays where it is              |
  // | the rows change, none of them gone            | stays where it is              |
  // | `focus()`, as after the whole list was taken  | the first control of the first |
  // | away from outside                             | row, or the sentence           |
  import { tick, type Snippet } from 'svelte';

  const {
    items,
    key,
    row,
    empty,
  }: {
    items: readonly Item[];
    key: (item: Item) => string | number;
    row: Snippet<[Item]>;
    /** What stands while there is no file. */
    empty: string;
  } = $props();

  /** What in a row can take the focus. */
  const CONTROLS = 'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled)';

  let list = $state<HTMLElement>();
  let sentence = $state<HTMLElement>();
  // Where the focus last was in the list: the file of its row, the place of
  // the row, and which control of the row. Read when that row is gone.
  let held: { key: string | number; row: number; control: number } | undefined;

  function controlsOf(row: Element | undefined): HTMLElement[] {
    return row === undefined ? [] : [...row.querySelectorAll<HTMLElement>(CONTROLS)];
  }

  function remember(event: FocusEvent): void {
    const rows = [...(list?.children ?? [])];
    const row = rows.findIndex(
      (each) => event.target instanceof Node && each.contains(event.target),
    );
    const item = items[row];
    held =
      item === undefined
        ? undefined
        : {
            key: key(item),
            row,
            control: Math.max(
              0,
              controlsOf(rows[row]).findIndex((each) => each === event.target),
            ),
          };
  }

  function forget(event: FocusEvent): void {
    // Gone to another control; a row taken away reports no control.
    if (event.relatedTarget instanceof Node && list?.contains(event.relatedTarget) !== true) {
      held = undefined;
    }
  }

  /** Puts the focus into the list: on its first row, or on what stands for none. */
  export function focus(): void {
    (controlsOf(list?.children[0])[0] ?? sentence)?.focus();
  }

  $effect(() => {
    // Read first, whatever follows: the files are what this waits for.
    const listed = items.map(key);
    const was = held;
    if (was === undefined || listed.includes(was.key)) {
      return;
    }
    held = undefined;
    // The rows are drawn anew before the focus is looked for.
    void tick().then(() => {
      const active = document.activeElement;
      if (active !== null && active !== document.body) {
        return;
      }
      const controls = controlsOf(list?.children[Math.min(was.row, items.length - 1)]);
      (controls[was.control] ?? controls[0] ?? sentence)?.focus();
    });
  });
</script>

{#if items.length === 0}
  <!-- A script can give it the focus; the Tab key does not stop at it. -->
  <p class="file-list__empty" tabindex="-1" bind:this={sentence}>{empty}</p>
{:else}
  <ul class="file-list" bind:this={list} onfocusin={remember} onfocusout={forget}>
    {#each items as item (key(item))}
      <li class="file-list__item">{@render row(item)}</li>
    {/each}
  </ul>
{/if}

<style>
  /* The rows reach the frame on every side, as their lit ground does; the
     frame clips that ground at its round corners, so no gap of the ground
     around shows as a second frame. */
  .file-list {
    margin: 0;
    padding: 0;
    overflow: hidden;
    list-style: none;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-xl);
    background: var(--color-surface);
  }

  .file-list__item + .file-list__item {
    border-top: var(--border-width) solid var(--color-border);
  }

  .file-list__empty {
    margin: 0;
    color: var(--color-text-muted);
  }
</style>
