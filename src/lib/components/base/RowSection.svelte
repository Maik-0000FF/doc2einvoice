<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" module>
  /** A heading of a section can take h2 to h6, the deepest kept below. */
  const LEVEL_TOP = 2;
  const LEVEL_DEEPEST = 6;

  /** What finds a section among the elements around what was pressed. */
  const SECTION = '[data-section]';
</script>

<script lang="ts" generics="Choice">
  // A section of the form as a row of its panel: an arrow, the name, and
  // below it the fields, drawn only while it is open. It is a disclosure
  // after the ARIA pattern, its name a heading: a tree could hold no fields.
  // The keys that go from row to row are those of the panel (rows.ts).
  //
  // | The row         | Says on its right                                    |
  // | --------------- | ---------------------------------------------------- |
  // | closed          | its main values, then the names of missing ones, at  |
  // |                 | most as many as it is given, then how many are       |
  // |                 | missing                                              |
  // | open            | how many are missing                                 |
  // | either          | how many values are wrong, in the colour of errors   |
  // | in little room  | the values are cut short first, then the names       |
  //
  // The button for the menu of the row stands at its end at all times, in a
  // quiet colour, where the row offers anything; without a menu its place is
  // kept, so that nothing moves from row to row.
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import type { Snippet } from 'svelte';

  import { joinParts } from '#lib/i18n/format.ts';

  import FieldHelp from './FieldHelp.svelte';
  import FoundText from './FoundText.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import {
    ROW_ATTRIBUTE,
    ROW_DEPTH_ATTRIBUTE,
    ROW_MENU_ATTRIBUTE,
    ROW_NAME_ATTRIBUTE,
  } from './rows.ts';
  import type { IconDrawing } from './icon.ts';
  import type { MenuEntry } from './menu.ts';

  const {
    key,
    title,
    icon,
    typedAs,
    level = LEVEL_TOP,
    depth = 0,
    values = [],
    missing = [],
    lacking = 0,
    lackingSaid,
    missingSaid,
    wrong = 0,
    wrongSaid,
    help,
    current = false,
    open,
    ontoggle,
    found,
    menu,
    onenter,
    onpoint,
    onfocusrow,
    children,
  }: {
    /** What the section is remembered by; the title changes with the language. */
    key: string;
    title: string;
    /** The picture before its name. */
    icon: IconDrawing;
    /** The name its letter finds it by, where the title begins with a number. */
    typedAs?: string | undefined;
    /** The level of its heading: 3 for h3; held between h2 and h6. */
    level?: number;
    /** How deep it stands in the form, counted from zero. */
    depth?: number;
    /** Its main values, said while it is closed. */
    values?: readonly string[];
    /** The names of missing values to say while it is closed. */
    missing?: readonly string[];
    /** How many values are missing in all. */
    lacking?: number;
    /** The same in words, for assistive technology and as a hint. */
    lackingSaid?: string | undefined;
    /** What says of a name that its value is missing. */
    missingSaid?: ((name: string) => string) | undefined;
    /** How many values are wrong, its sections included. */
    wrong?: number;
    /** The same in words. */
    wrongSaid?: string | undefined;
    help?:
      | {
          readonly label: string;
          readonly hint: string;
          readonly identifier: string;
          readonly paragraphs: readonly string[];
        }
      | undefined;
    /** The section is the one worked in: it is added to. */
    current?: boolean;
    /** Whether it is open; its owner keeps that, as the keys open it as well. */
    open: boolean;
    ontoggle: (open: boolean) => void;
    /** Where a search found its query in the title. */
    found?: { readonly start: number; readonly end: number } | undefined;
    menu?:
      | {
          readonly label: string;
          readonly entries: () => readonly MenuEntry<Choice>[];
          readonly onchoose: (choice: Choice) => void;
        }
      | undefined;
    /**
     * The user came to the section: its row took the focus, or the pointer
     * was pressed anywhere in it but in a section within it.
     */
    onenter?: (() => void) | undefined;
    /** The pointer came onto the row itself, its title and what it says, or left it. */
    onpoint?: ((on: boolean) => void) | undefined;
    /** The row itself took the focus, or lost it. */
    onfocusrow?: ((on: boolean) => void) | undefined;
    children: Snippet;
  } = $props();

  const id = $props.id();
  let root = $state<HTMLElement>();
  let head = $state<HTMLElement>();
  const heading = $derived(`h${String(Math.min(LEVEL_DEEPEST, Math.max(LEVEL_TOP, level)))}`);
</script>

<!-- The press says where the user works; it does nothing of its own. -->
<section
  class="row-section"
  class:row-section--current={current}
  aria-labelledby="{id}-title"
  aria-current={current ? 'true' : undefined}
  data-section
  data-section-key={key}
  style:--depth={depth}
  bind:this={root}
  onpointerdown={(event) => {
    if (event.target instanceof Element && event.target.closest(SECTION) === root) {
      onenter?.();
    }
  }}
>
  <!-- The pointer only tells what the row holds; the row is operated by its
       button. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="control-row-head"
    data-control="row"
    data-on={current ? 'true' : undefined}
    bind:this={head}
    onpointerenter={() => onpoint?.(true)}
    onpointerleave={() => onpoint?.(false)}
  >
    <svelte:element this={heading} class="control-row-heading">
      <button
        class="control-row"
        data-control="bare"
        type="button"
        aria-expanded={open}
        aria-controls={id}
        {...{
          [ROW_ATTRIBUTE]: key,
          [ROW_DEPTH_ATTRIBUTE]: depth,
          [ROW_NAME_ATTRIBUTE]: typedAs ?? title,
        }}
        onfocus={() => {
          onenter?.();
          onfocusrow?.(true);
        }}
        onblur={() => onfocusrow?.(false)}
        onclick={(event) => {
          // Some web views give a button pressed by the pointer no focus; the
          // arrow keys go on from the row pressed there as well.
          if (document.activeElement !== event.currentTarget) {
            event.currentTarget.focus({ focusVisible: false });
          }
          ontoggle(!open);
        }}
      >
        <span class="row-section__arrow" class:row-section__arrow--open={open}>
          <Icon drawing={ChevronRight} size="xs" />
        </span>
        <span class="row-section__icon"><Icon drawing={icon} size="sm" /></span>
        <span class="row-section__title one-line" id="{id}-title">
          <FoundText text={title} {found} />
        </span>
        {#if !open}
          <span class="row-section__brief">
            {#if values.length > 0}
              <span class="row-section__values one-line">{joinParts(values)}</span>
            {/if}
            {#each missing as name, index (index)}
              <span class="row-section__missing one-line">
                <span aria-hidden="true">{name}</span>
                <span class="announcer">{missingSaid?.(name) ?? name}</span>
              </span>
            {/each}
          </span>
        {/if}
        {#if lacking > 0}
          <span class="row-section__count">
            <span aria-hidden="true">{lacking}</span>
            <span class="announcer">{lackingSaid}</span>
          </span>
        {/if}
        {#if wrong > 0}
          <span class="row-section__count row-section__count--wrong">
            <span aria-hidden="true">{wrong}</span>
            <span class="announcer">{wrongSaid}</span>
          </span>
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
        anchor={head}
      />
    {/if}
    <span class="row-section__menu" {...{ [ROW_MENU_ATTRIBUTE]: '' }}>
      {#if menu !== undefined}
        <Menu
          label={menu.label}
          icon={Ellipsis}
          compact
          size="small"
          entries={menu.entries}
          onchoose={menu.onchoose}
        />
      {/if}
    </span>
  </div>
  <div {id} class="row-section__content" hidden={!open}>
    {#if open}
      {@render children()}
    {/if}
  </div>
</section>

<style>
  .row-section {
    --inset: calc(var(--row-section-inset) + var(--depth) * var(--row-section-indent));
  }

  .control-row-head {
    display: flex;
    align-items: center;
    gap: var(--row-section-gap);
    height: var(--row-section-height);
    margin-inline: var(--row-section-margin);
    padding-right: var(--row-section-end);
    border-radius: var(--row-section-radius);
  }

  .control-row-heading {
    display: block;
    flex: 1;
    min-width: 0;
    height: 100%;
    margin: 0;
    font-size: inherit;
    /* Not bold as a heading: its name alone is, while it is worked in. */
    font-weight: var(--row-section-title-font-weight);
  }

  /* The whole row opens and closes but for the mark and the menu at its end. */
  .control-row {
    display: flex;
    align-items: center;
    gap: var(--row-section-gap);
    width: 100%;
    height: 100%;
    padding: 0 0 0 var(--inset);
    border-style: none;
    border-radius: inherit;
    font: inherit;
    text-align: start;
  }

  .row-section__arrow {
    display: inline-flex;
    flex: none;
    color: var(--color-text-muted);
    transition: rotate var(--row-section-turn);
  }

  .row-section__arrow--open {
    rotate: 90deg;
  }

  .row-section__icon {
    display: inline-flex;
    flex: none;
    color: var(--color-accent);
  }

  /* The name stays whole as long as it can: the values give way first, then
     the names of what is missing. */
  .row-section__title {
    flex: 0 1 auto;
    min-width: var(--row-section-title-least);
    font-size: var(--row-section-title-font-size);
    font-weight: var(--row-section-title-font-weight);
  }

  .row-section--current > .control-row-head .row-section__title {
    font-weight: var(--row-section-title-current-font-weight);
  }

  /* On the ground of the section worked in, the quiet ink would be too faint. */
  .row-section--current > .control-row-head .row-section__values {
    color: var(--color-text-muted);
  }

  .row-section__brief {
    display: flex;
    flex: 1 1 0;
    align-items: center;
    justify-content: flex-end;
    gap: var(--row-section-parts-gap);
    min-width: 0;
    padding-left: var(--row-section-brief-padding-left);
  }

  .row-section__values {
    flex: 0 1000 auto;
    min-width: 0;
    color: var(--color-text-quiet);
    font-variant-numeric: tabular-nums;
  }

  .row-section__missing,
  .row-section__count {
    padding: var(--row-section-missing-padding);
    border-radius: var(--row-section-missing-radius);
    background: var(--color-missing-ground);
    color: var(--color-warning);
    font-size: var(--row-section-missing-font-size);
    line-height: var(--row-section-missing-line-height);
  }

  .row-section__missing {
    flex: 0 1 auto;
    min-width: 0;
  }

  .row-section__count {
    flex: none;
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }

  .row-section__brief + .row-section__count,
  .row-section__count + .row-section__count {
    margin-left: 0;
  }

  .row-section__count--wrong {
    background: var(--color-danger-ground);
    color: var(--color-danger);
  }

  .row-section__menu {
    display: flex;
    flex: none;
    justify-content: center;
    width: var(--icon-button-small-size);
  }

  .row-section__content {
    display: flex;
    flex-direction: column;
    gap: var(--row-section-fields-gap);
  }

  .row-section__content[hidden] {
    display: none;
  }

  /* The fields stand in below the name of their row; the rows within it go
     from edge to edge and stand in by themselves. */
  .row-section__content > :global(:not(.row-section)) {
    margin-left: calc(var(--inset) + var(--row-section-fields-inset));
    margin-right: var(--row-section-fields-end);
  }
</style>
