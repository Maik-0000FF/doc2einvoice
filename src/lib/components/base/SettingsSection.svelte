<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" module>
  import { SvelteMap } from 'svelte/reactivity';

  // Which sections the user closed or opened, by their key, while the
  // program runs: a section keeps its state when the dialog is opened again,
  // as the model keeps it.
  const opened = new SvelteMap<string, boolean>();
</script>

<script lang="ts">
  // The one section of a page of settings, as the model draws it: a heading
  // that opens and closes it, after the ARIA pattern "disclosure": an arrow,
  // the title in small capitals, and a line to the edge; its rows below.
  // The heading is a row of a list (states.css, kind `item`).
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import type { Snippet } from 'svelte';

  import Icon from './Icon.svelte';

  const {
    key,
    title,
    children,
  }: {
    /** What the section is remembered by; the title changes with the language. */
    key: string;
    title: string;
    children: Snippet;
  } = $props();

  const id = $props.id();
  // Read once: a section is drawn anew for each page it stands on.
  // svelte-ignore state_referenced_locally
  let open = $state(opened.get(key) ?? true);
</script>

<section class="settings-section">
  <h3 class="settings-section__heading">
    <button
      class="control-section-toggle"
      data-control="item"
      type="button"
      aria-expanded={open}
      aria-controls={id}
      onclick={() => {
        open = !open;
        opened.set(key, open);
      }}
    >
      <Icon drawing={open ? ChevronDown : ChevronRight} size="xs" />
      <span class="settings-section__title">{title}</span>
      <span class="settings-section__rule"></span>
    </button>
  </h3>
  <div {id} class="settings-section__rows" hidden={!open}>{@render children()}</div>
</section>

<style>
  .settings-section {
    margin-top: var(--settings-section-gap);
  }

  .settings-section__heading {
    margin: 0 0 var(--space-sm);
    font-size: inherit;
  }

  .control-section-toggle {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    width: 100%;
    height: var(--settings-section-height);
    padding: 0 var(--space-xs);
    border-style: none;
    border-radius: var(--radius-sm);
    text-align: start;
  }

  .settings-section__title {
    flex: none;
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
    font-weight: var(--font-weight-bold);
    letter-spacing: var(--settings-section-tracking);
    text-transform: uppercase;
  }

  .control-section-toggle :global(.app-icon) {
    color: var(--color-text-muted);
  }

  .settings-section__rule {
    flex: 1;
    border-top: var(--border-width) solid var(--color-border);
  }

  .settings-section__rows {
    display: flex;
    flex-direction: column;
    gap: var(--settings-row-gap);
  }

  .settings-section__rows[hidden] {
    display: none;
  }
</style>
