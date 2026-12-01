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
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';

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
    /**
     * The row back to what is open: its text, the name of what is open
     * within it (drawn bolder), and the key that does the same. No such row
     * without it.
     */
    back?:
      | {
          /** The text before the name, the name and the text after it. */
          readonly before: string;
          readonly name: string;
          readonly after: string;
          readonly keys: string;
        }
      | undefined;
    entries: readonly RailEntry<Id>[];
    onchoose: (id: Id) => void;
    onback?: () => void;
  } = $props();
</script>

<nav class="rail" aria-label={label}>
  {#if back !== undefined}
    <!-- A long name is cut at the edge of the rail; the hint shows it whole. -->
    <Tooltip text={`${back.before}${back.name}${back.after}`} wide>
      {#snippet children(describedBy: string)}
        <button
          class="rail__row rail__row--back"
          type="button"
          aria-describedby={describedBy}
          onclick={() => onback?.()}
        >
          <Icon drawing={ChevronLeft} size="sm" />
          <span class="rail__label">
            {back.before}<strong class="rail__name">{back.name}</strong>{back.after}
          </span>
          <kbd class="rail__key">{back.keys}</kbd>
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
          <kbd class="rail__keys">{entry.keys}</kbd>
        {/if}
      </button>
    {/if}
  {/each}
</nav>

<style>
  /* Measures as the start page of the model draws its rail: rows of one
     height with a small gap, a lit ground on the row pointed at, the row
     chosen and the row with the focus; the row back a little higher. */
  .rail {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-xxs);
    box-sizing: border-box;
    width: var(--start-rail-width);
    padding: var(--rail-padding-block) var(--rail-padding-inline);
    background: var(--color-rail);
    color: var(--color-on-rail);
  }

  .rail__row {
    display: flex;
    box-sizing: border-box;
    width: 100%;
    height: var(--rail-row-height);
    align-items: center;
    gap: var(--space-sm);
    padding: 0 var(--rail-row-padding);
    border: none;
    border-radius: var(--rail-row-radius);
    background: transparent;
    color: inherit;
    font-size: var(--font-size-sm);
    text-align: start;
    cursor: pointer;
  }

  .rail__row:hover:not(:disabled),
  .rail__row:focus-visible,
  .rail__row[aria-current='page'] {
    background: var(--color-rail-hover);
  }

  .rail__row[aria-current='page'] {
    font-weight: var(--font-weight-bold);
  }

  .rail__row:focus-visible {
    outline: none;
  }

  /* A row already lit as the place shown takes a line inside as well, so
     that the focus of the keyboard on it can be seen (WCAG 2.4.7). */
  .rail__row[aria-current='page']:focus-visible {
    box-shadow: inset 0 0 0 var(--focus-ring-width) var(--color-on-rail);
  }

  .rail__row:disabled {
    cursor: not-allowed;
    opacity: var(--rail-disabled-opacity);
  }

  .rail__row--back {
    height: var(--rail-back-height);
    margin-bottom: var(--space-sm);
  }

  /* A label longer than the rail is cut, never drawn past its edge. */
  .rail__label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rail__name {
    font-weight: var(--font-weight-bold);
  }

  .rail__keys,
  .rail__key {
    flex: none;
    font-family: var(--font-family-mono);
    font-size: var(--font-size-xxs);
  }

  /* The key of the row back stands in a small frame, as a key does. */
  .rail__key {
    padding: 0 var(--space-xs);
    border: var(--border-width) solid currentcolor;
    border-radius: var(--radius-sm);
    opacity: var(--rail-key-opacity);
  }

  .rail__separator {
    width: 100%;
    margin: var(--space-sm) 0;
    border: none;
    border-top: var(--border-width) solid var(--color-on-rail);
    opacity: var(--rail-separator-opacity);
  }
</style>
