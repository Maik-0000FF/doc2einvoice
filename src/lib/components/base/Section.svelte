<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" module>
  /** The levels a heading of a section can take: h2 to h6, the deepest kept below. */
  const LEVEL_TOP = 2;
  const LEVEL_DEEPEST = 6;
</script>

<script lang="ts">
  // The one section of the interface, of the settings and of the form alike,
  // as the model draws it: a heading that opens and closes it, after the ARIA
  // pattern "disclosure": an arrow, the title in small capitals, a line to
  // the edge, and what it holds on the right; its content below, drawn only
  // while it is open. It starts open; what the user chose is kept by its
  // key (sections.svelte.ts), and can be opened from outside. The heading
  // is a row of a list (states.css, kind `item`); its level says how deep
  // the section stands.
  // Given a help, the mark that opens it stands beside the heading, not in
  // it: the heading holds only the row that opens and closes the section, so
  // that it is named by its title alone. Where sections with and without a
  // help stand below each other, those without keep the place of the mark,
  // so that their lines end at the same place.
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import type { Snippet } from 'svelte';

  import Icon from './Icon.svelte';
  import FieldHelp from './FieldHelp.svelte';
  import { sectionOpen, setSectionOpen } from './sections.svelte.ts';

  const {
    key,
    title,
    level = 3,
    aside,
    help,
    keepsHelpPlace = false,
    onenter,
    children,
  }: {
    /** What the section is remembered by; the title changes with the language. */
    key: string;
    title: string;
    /** The level of its heading: 3 for h3; held between h2 and h6. */
    level?: number;
    /** What it holds, said on the right of its heading, such as "3 values". */
    aside?: string | undefined;
    /** What the section stands for demands, opened from a mark beside its heading. */
    help?:
      | {
          /** The name of the mark, such as "Help on Seller postal address". */
          readonly label: string;
          readonly hint: string;
          /** The identifier of what the section stands for, such as `BG-5`. */
          readonly identifier: string;
          readonly paragraphs: readonly string[];
        }
      | undefined;
    /** Whether a section without a help keeps the place of the mark free. */
    keepsHelpPlace?: boolean;
    /**
     * The user came to the section: its heading took the focus or was
     * clicked. Both are reported, since a click gives a button the focus in
     * some browsers only.
     */
    onenter?: (() => void) | undefined;
    children: Snippet;
  } = $props();

  const id = $props.id();
  let headElement = $state<HTMLElement>();
  // Open until the user closes it, and again once it is opened from outside.
  const open = $derived(sectionOpen(key));
  const heading = $derived(`h${String(Math.min(LEVEL_DEEPEST, Math.max(LEVEL_TOP, level)))}`);
</script>

<section class="section" aria-labelledby="{id}-title">
  <div class="section__head" bind:this={headElement}>
    <svelte:element this={heading} class="section__heading">
      <button
        class="control-section-toggle"
        data-control="item"
        type="button"
        aria-expanded={open}
        aria-controls={id}
        onfocus={onenter}
        onclick={() => {
          setSectionOpen(key, !open);
          onenter?.();
        }}
      >
        <Icon drawing={open ? ChevronDown : ChevronRight} size="xs" />
        <span class="section__title" id="{id}-title">{title}</span>
        <span class="section__rule"></span>
        {#if aside !== undefined}
          <span class="section__aside">{aside}</span>
        {/if}
      </button>
    </svelte:element>
    {#if help !== undefined}
      <FieldHelp
        label={help.label}
        hint={help.hint}
        {title}
        identifier={help.identifier}
        paragraphs={help.paragraphs}
        anchor={headElement}
      />
    {:else if keepsHelpPlace}
      <span class="section__help-place"></span>
    {/if}
  </div>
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

  .section__head {
    display: flex;
    align-items: center;
    gap: var(--space-xs);
    margin: 0 0 var(--space-sm);
  }

  .section__heading {
    display: flex;
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: inherit;
  }

  /* As wide as the mark of a help (FieldHelp.svelte). */
  .section__help-place {
    flex: none;
    width: var(--icon-size-mark);
  }

  .control-section-toggle {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    flex: 1;
    min-width: 0;
    height: var(--section-height);
    padding: 0 var(--space-xs);
    border-style: none;
    border-radius: var(--radius-sm);
    text-align: start;
  }

  .section__title,
  .section__aside {
    flex: none;
    color: var(--color-text-muted);
    font-size: var(--font-size-xs);
  }

  .section__title {
    font-weight: var(--font-weight-bold);
    letter-spacing: var(--section-tracking);
    text-transform: uppercase;
  }

  .control-section-toggle :global(.app-icon) {
    color: var(--color-text-muted);
  }

  .section__rule {
    flex: 1;
    border-top: var(--border-width) solid var(--color-border);
  }

  .section__content {
    display: flex;
    flex-direction: column;
    gap: var(--settings-row-gap);
  }

  .section__content[hidden] {
    display: none;
  }
</style>
