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
  // | a row is taken away that held the focus       | stays where it is: only where  |
  // | before, until a click on nothing took it      | the focus stands as the row    |
  // |                                               | goes counts                    |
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
  // The files of the rows as they are drawn now, to tell which file a row
  // stands for while the files given have changed already.
  let drawn: (string | number)[] = [];
  // Where the focus stands in a row whose file is about to go: the place of
  // the row, and which control of it.
  let leaving: { row: number; control: number } | undefined;

  function controlsOf(row: Element | undefined): HTMLElement[] {
    return row === undefined ? [] : [...row.querySelectorAll<HTMLElement>(CONTROLS)];
  }

  /** Puts the focus into the list: on its first row, or on what stands for none. */
  export function focus(): void {
    (controlsOf(list?.children[0])[0] ?? sentence)?.focus();
  }

  // Before the rows are drawn anew: is the focus in a row whose file goes?
  // It is looked for now and not remembered from before, so that a focus
  // that left meanwhile, for another control or for nothing, is not handed
  // on.
  $effect.pre(() => {
    const listed = items.map(key);
    const rows = [...(list?.children ?? [])];
    const active = document.activeElement;
    const row = rows.findIndex((each) => active !== null && each.contains(active));
    const file = drawn[row];
    leaving =
      file === undefined || listed.includes(file)
        ? undefined
        : {
            row,
            control: Math.max(
              0,
              controlsOf(rows[row]).findIndex((each) => each === active),
            ),
          };
  });

  // After they are drawn: the focus of the row that went is handed on,
  // unless something else took it meanwhile.
  $effect(() => {
    drawn = items.map(key);
    const was = leaving;
    leaving = undefined;
    if (was === undefined) {
      return;
    }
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
  <ul class="file-list" bind:this={list}>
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
