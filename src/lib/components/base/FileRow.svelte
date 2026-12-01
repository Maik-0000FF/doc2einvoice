<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one row of a file in a list of files: a picture of the file (its
  // icon until there is a preview), its name, the folder it is in, when it
  // was opened and what kind it is. The whole row opens the file; the pointer
  // or the keyboard on it lights its ground, and a hint names the folder in
  // full. A file that is gone is marked and cannot be opened. One control of
  // the owner may stand at its end (`end`), such as a menu of the row; a
  // right click on the row, the context menu key or Shift and F10 ask the
  // owner for it (`oncontext`).
  import type { Snippet } from 'svelte';

  import Icon from './Icon.svelte';
  import Tooltip from './Tooltip.svelte';

  import type { IconDrawing } from './icon.ts';

  const {
    icon,
    name,
    folder,
    when,
    kind,
    missing,
    disabled = false,
    onopen,
    end,
    oncontext,
  }: {
    /** What stands for the file until there is a preview of it. */
    icon: IconDrawing;
    name: string;
    folder: string;
    /** When the file was opened, as the language says it. */
    when: string;
    /** What kind of file it is, in a word. */
    kind: string;
    /** Says that the file is gone, if it is. */
    missing?: string | undefined;
    disabled?: boolean;
    onopen: () => void;
    end?: Snippet;
    oncontext?: () => void;
  } = $props();

  // The keys that ask for the menu of a row, as on every desktop.
  function onkeydown(event: KeyboardEvent): void {
    const asked = event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10');
    if (asked && oncontext !== undefined) {
      event.preventDefault();
      oncontext();
    }
  }

  function oncontextmenu(event: MouseEvent): void {
    if (oncontext !== undefined) {
      event.preventDefault();
      oncontext();
    }
  }

  const place = $derived(missing === undefined ? folder : `${missing} · ${folder}`);
</script>

<!-- The keys and the right click reach the row from its controls. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="file-row" class:file-row--missing={missing !== undefined} {onkeydown} {oncontextmenu}>
  <Tooltip text={place} wide>
    {#snippet children(describedBy: string)}
      <button
        class="file-row__open"
        type="button"
        disabled={disabled || missing !== undefined}
        aria-describedby={describedBy}
        onclick={onopen}
      >
        <span class="file-row__preview"><Icon drawing={icon} /></span>
        <span class="file-row__name">{name}</span>
        <span class="file-row__folder">{place}</span>
        <span class="file-row__when">{when}</span>
        <span class="file-row__kind">{kind}</span>
      </button>
    {/snippet}
  </Tooltip>
  {#if end !== undefined}
    <span class="file-row__end">{@render end()}</span>
  {/if}
</div>

<style>
  .file-row {
    display: flex;
    align-items: center;
    gap: var(--space-xs);
    padding-right: var(--space-sm);
    border-radius: var(--radius-md);
  }

  /* The hint around the button takes what the action at the end leaves. */
  .file-row > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }

  .file-row:hover,
  .file-row:focus-within {
    background: var(--color-hover);
  }

  .file-row__open {
    display: grid;
    grid-template-columns:
      var(--file-row-preview-width) minmax(0, 2fr) minmax(0, 3fr)
      max-content max-content;
    align-items: center;
    gap: var(--space-md);
    box-sizing: border-box;
    width: 100%;
    height: var(--file-row-height);
    padding: var(--space-sm) var(--space-md);
    border: none;
    background: transparent;
    color: var(--color-text);
    text-align: start;
    cursor: pointer;
  }

  .file-row__open:disabled {
    cursor: not-allowed;
  }

  .file-row__preview {
    display: flex;
    justify-content: center;
    color: var(--color-text-muted);
  }

  .file-row__name,
  .file-row__folder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file-row__name {
    font-weight: var(--font-weight-bold);
  }

  .file-row--missing .file-row__name {
    color: var(--color-text-muted);
  }

  .file-row__folder {
    color: var(--color-text-muted);
    font-family: var(--font-family-mono);
    font-size: var(--font-size-sm);
  }

  .file-row__when,
  .file-row__kind {
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
    white-space: nowrap;
  }

  /* The kind after a dot in the colour of the rail, as one mark per kind. */
  .file-row__kind::before {
    content: '';
    display: inline-block;
    width: var(--space-sm);
    height: var(--space-sm);
    margin-right: var(--space-xs);
    border-radius: 50%;
    background: var(--color-rail);
  }

  .file-row__end {
    flex: none;
  }
</style>
