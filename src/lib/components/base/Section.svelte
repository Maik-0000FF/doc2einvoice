<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // A section of the settings, as the model draws it: a heading that opens
  // and closes it, after the ARIA pattern "disclosure": an arrow, the title
  // in small capitals and a line to the edge; its content below, drawn only
  // while it is open. It starts open; what the user chose is kept by its key
  // (sections.svelte.ts). The heading is a row of a list (states.css, kind
  // `item`). The sections of the form are rows (RowSection.svelte).
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import type { Snippet } from 'svelte';

  import Icon from './Icon.svelte';
  import { sectionOpen, setSectionOpen } from './sections.svelte.ts';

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
  const open = $derived(sectionOpen(key));
</script>

<section class="section" aria-labelledby="{id}-title">
  <h3 class="section__heading">
    <button
      class="control-section-toggle"
      data-control="item"
      type="button"
      aria-expanded={open}
      aria-controls={id}
      onclick={() => {
        setSectionOpen(key, !open);
      }}
    >
      <Icon drawing={open ? ChevronDown : ChevronRight} size="xs" />
      <span class="section__title one-line" id="{id}-title">{title}</span>
      <span class="section__rule"></span>
    </button>
  </h3>
  <div {id} class="section__content" hidden={!open}>
    {#if open}
      {@render children()}
    {/if}
  </div>
</section>

<style>
  .section {
    margin-top: var(--section-gap);
  }

  .section__heading {
    margin: 0;
    font-size: inherit;
  }

  .control-section-toggle {
    display: flex;
    align-items: center;
    gap: var(--section-toggle-gap);
    width: 100%;
    height: var(--section-height);
    padding: var(--section-toggle-padding);
    border-style: none;
    border-radius: var(--section-toggle-radius);
    text-align: start;
  }

  .section__title {
    flex: 0 1 auto;
    min-width: 0;
    color: var(--color-text-muted);
    font-size: var(--section-title-font-size);
    font-weight: var(--section-title-font-weight);
    letter-spacing: var(--section-tracking);
    text-transform: uppercase;
  }

  .control-section-toggle :global(.app-icon) {
    color: var(--color-text-muted);
  }

  .section__rule {
    flex: 1;
    border-top: var(--section-rule-border-top);
  }

  .section__content {
    display: flex;
    flex-direction: column;
    gap: var(--section-parts-gap);
    margin-top: var(--section-content-margin-top);
  }

  .section__content[hidden] {
    display: none;
  }
</style>
