<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Id">
  // The one rail of the interface: a column in the colour of the start page
  // beside its content, with a row for each place to go or thing to do, the
  // keys that do it at the end of the row, and lines between groups. A row
  // "back" may lead it, back to what is open. What the rows do, the owner
  // says with `onchoose`.
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';

  import Icon from './Icon.svelte';
  import Tooltip from './Tooltip.svelte';
  import type { RailEntry } from './rail.ts';

  const {
    label,
    back,
    entries,
    onchoose,
    onback,
  }: {
    /** The name of the rail for assistive technology. */
    label: string;
    /** The text of the row back to what is open; no such row without it. */
    back?: string | undefined;
    entries: readonly RailEntry<Id>[];
    onchoose: (id: Id) => void;
    onback?: () => void;
  } = $props();
</script>

<nav class="rail" aria-label={label}>
  {#if back !== undefined}
    <!-- A long name is cut at the edge of the rail; the hint shows it whole. -->
    <Tooltip text={back} wide>
      {#snippet children(describedBy: string)}
        <button
          class="rail__row rail__row--back"
          type="button"
          aria-describedby={describedBy}
          onclick={() => onback?.()}
        >
          <Icon drawing={ArrowLeft} size="sm" />
          <span class="rail__label">{back}</span>
        </button>
      {/snippet}
    </Tooltip>
  {/if}
  {#each entries as entry, index (index)}
    {#if entry.kind === 'separator'}
      <hr class="rail__separator" />
    {:else}
      <button
        class="rail__row"
        type="button"
        disabled={entry.disabled}
        aria-current={entry.current === true ? 'page' : undefined}
        onclick={() => {
          onchoose(entry.id);
        }}
      >
        <span class="rail__label">{entry.label}</span>
        {#if entry.keys !== undefined}
          <span class="rail__keys">{entry.keys}</span>
        {/if}
      </button>
    {/if}
  {/each}
</nav>

<style>
  .rail {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-xxs);
    box-sizing: border-box;
    width: var(--start-rail-width);
    padding: var(--space-md) var(--space-sm);
    background: var(--color-rail);
    color: var(--color-on-rail);
  }

  .rail__row {
    display: flex;
    box-sizing: border-box;
    width: 100%;
    align-items: center;
    gap: var(--space-sm);
    padding: var(--space-sm) var(--space-md);
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: inherit;
    text-align: start;
    cursor: pointer;
  }

  .rail__row:hover:not(:disabled),
  .rail__row[aria-current='page'] {
    background: var(--color-rail-hover);
  }

  .rail__row:focus-visible {
    outline-color: var(--color-on-rail);
  }

  .rail__row:disabled {
    cursor: not-allowed;
    opacity: var(--rail-disabled-opacity);
  }

  .rail__row--back {
    margin-bottom: var(--space-sm);
    font-weight: var(--font-weight-bold);
  }

  /* A label longer than the rail is cut, never drawn past its edge. */
  .rail__label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rail__keys {
    font-size: var(--font-size-xs);
  }

  .rail__separator {
    width: 100%;
    margin: var(--space-sm) 0;
    border: none;
    border-top: var(--border-width) solid var(--color-on-rail);
    opacity: var(--rail-separator-opacity);
  }
</style>
