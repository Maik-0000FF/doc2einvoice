<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" module>
  /** The levels a heading of a section can take: h2 to h6, the deepest kept below. */
  const LEVEL_TOP = 2;
  const LEVEL_DEEPEST = 6;

  /** What finds a section among the elements around what was pressed. */
  const SECTION = '[data-section]';
  /** How a section that reports where the user works is marked, for states.css. */
  const ENTERABLE = 'enterable';
</script>

<script lang="ts" generics="Choice">
  // The one section of the interface, of the settings and of the form alike,
  // as the model draws it: a heading that opens and closes it, after the ARIA
  // pattern "disclosure": an arrow, the title in small capitals, a line to
  // the edge, and what it holds on the right; its content below, drawn only
  // while it is open. It starts open; what the user chose is kept by its
  // key (sections.svelte.ts), and can be opened from outside. The heading
  // is a row of a list (states.css, kind `item`); its level says how deep
  // the section stands.
  // A section in the content of another is drawn as its part: stood in, with
  // a line down its side.
  // Given a help, the mark that opens it stands beside the heading, not in
  // it: the heading holds only the row that opens and closes the section, so
  // that it is named by its title alone. Where sections with and without a
  // help stand below each other, those without keep the place of the mark,
  // so that their lines end at the same place.
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { type Snippet, tick } from 'svelte';

  import Plus from '@lucide/svelte/icons/plus';
  import Trash from '@lucide/svelte/icons/trash';

  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import type { MenuEntry } from './menu.ts';
  import FieldHelp from './FieldHelp.svelte';
  import { sectionOpen, setSectionOpen } from './sections.svelte.ts';
  import Tooltip from './Tooltip.svelte';

  const {
    key,
    title,
    level = 3,
    aside,
    help,
    keepsHelpPlace = false,
    current = false,
    add,
    keepsAddPlace = false,
    discard,
    keepsDiscardPlace = false,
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
     * The section is the one worked in: a frame stands around it, so that
     * it is seen where something is added. The frame stands a little beyond
     * its edge and takes no room, so that nothing moves when another section
     * is worked in.
     *
     * A section that reports where the user works (`onenter`) also shows
     * that it can be chosen: under the pointer it stands on a quiet grey
     * ground, the innermost such section alone. Frame and ground are grey,
     * so that neither is taken for the focus of the keyboard or for a
     * control that is on.
     *
     * | Section                                   | Drawn                    |
     * | ----------------------------------------- | ------------------------ |
     * | reports nothing, as in the settings       | as ever, also under the pointer |
     * | reports, the pointer elsewhere            | as ever                  |
     * | reports, the pointer in it                | on the grey ground       |
     * | reports, the pointer in a section in it   | as ever: the inner one is lit |
     * | the one worked in                         | framed                   |
     * | the one worked in, under the pointer      | framed, on the ground    |
     */
    current?: boolean;
    /**
     * What can be added to the section, offered by a menu at the very end of
     * its heading, beside the heading and not in it, after the button that
     * discards it, so that it ends every heading at the same edge. It offers
     * what "Add" offers there.
     */
    add?:
      | {
          /** The name of the menu, such as "Add to Invoice line 3". */
          readonly label: string;
          readonly hint: string;
          readonly entries: readonly MenuEntry<Choice>[];
          readonly onchoose: (choice: Choice) => void;
        }
      | undefined;
    /**
     * Whether a section without that menu keeps its place free, as the place
     * of the button that discards it is kept (`keepsDiscardPlace`).
     */
    keepsAddPlace?: boolean;
    /**
     * The section can be discarded whole: a button beside its heading does
     * it, not in it, as the mark of a help stands, and before the menu that
     * adds to it. It is the button that removes the value of a field, so
     * that removing looks the same wherever it stands; what it removes is
     * the section it stands at.
     */
    discard?:
      | {
          /** The name of the button, such as "Discard Invoice line 3". */
          readonly label: string;
          readonly hint: string;
          readonly onclick: () => void;
        }
      | undefined;
    /**
     * Whether a section without that button keeps its place free: where
     * sections stand below each other and one of them comes to have the
     * button or to lose it, the lines of all end at the same place, and none
     * changes its length.
     */
    keepsDiscardPlace?: boolean;
    /**
     * The user came to the section: its heading took the focus or was
     * clicked, or the pointer was pressed anywhere in it, also where nothing
     * stands. A section within it reports for itself and this one does not.
     *
     * | Done                                      | Reported by             |
     * | ----------------------------------------- | ----------------------- |
     * | the heading takes the focus               | the section             |
     * | a click on the heading, no focus given    | the section             |
     * | a press on free ground or on a row in it  | the section             |
     * | a press in a section within it            | that section alone      |
     */
    onenter?: (() => void) | undefined;
    children: Snippet;
  } = $props();

  /** The parts of the line that are cut short where room lacks. */
  const TITLE = '.section__title';
  const CUTTABLE = '.section__title, .section__aside';

  const id = $props.id();
  let headElement = $state<HTMLElement>();
  // The line of the heading, whether it cut its title or summary short
  // (only then does its hint say them in full), and whether the title alone
  // is wider than the line, so that the summary goes and the title yields.
  //
  // | Room of the line                     | Shown                             |
  // | ------------------------------------ | --------------------------------- |
  // | title and summary fit                | both whole                        |
  // | the title fits, the summary not      | the title whole, the summary cut  |
  // |                                      | short                             |
  // | the title alone does not fit         | the title cut short, no summary   |
  // None before the line is drawn, and null once it is gone.
  let lineElement = $state<HTMLElement | null>();
  let cut = $state(false);
  let titleYields = $state(false);

  function measure(): void {
    const line = lineElement;
    if (line === undefined || line === null) {
      return;
    }
    const titleText = line.querySelector<HTMLElement>(TITLE);
    if (titleText !== null) {
      // The whole title needs its own width from where it starts; the
      // width it has now may be cut, the width of its text never is.
      const start = titleText.getBoundingClientRect().left - line.getBoundingClientRect().left;
      const end = line.clientWidth - Number.parseFloat(getComputedStyle(line).paddingRight);
      titleYields = start + titleText.scrollWidth > end;
    }
    // A title that yields is cut short, also while this measuring still sees
    // it whole: it is cut only once the line is drawn for it to yield.
    cut =
      titleYields ||
      [...line.querySelectorAll<HTMLElement>(CUTTABLE)].some(
        (each) => each.scrollWidth > each.clientWidth,
      );
  }

  // Measured again whenever the room of the line changes, and whenever its
  // text does: a summary that grows while the draft is changed, or a title
  // in another language, at the same width.
  $effect(() => {
    const line = lineElement;
    if (line === undefined || line === null || typeof ResizeObserver === 'undefined') {
      return undefined;
    }
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(line);
    return () => {
      watch.disconnect();
    };
  });
  // What the hint of a line cut short says: the title, and the summary below.
  const hint = $derived(aside === undefined ? title : `${title}\n${aside}`);
  // The text the line was measured with last; another text is measured once
  // it is drawn.
  let measuredText: string | undefined;
  $effect(() => {
    if (hint !== measuredText) {
      measuredText = hint;
      void tick().then(measure);
    }
  });
  let root = $state<HTMLElement>();
  // Open until the user closes it, and again once it is opened from outside.
  const open = $derived(sectionOpen(key));
  const heading = $derived(`h${String(Math.min(LEVEL_DEEPEST, Math.max(LEVEL_TOP, level)))}`);
</script>

<!-- The press says where the user works; it does nothing of its own. -->
<section
  class="section"
  class:section--current={current}
  aria-labelledby="{id}-title"
  aria-current={current ? 'true' : undefined}
  data-section={onenter === undefined ? '' : ENTERABLE}
  data-section-key={key}
  bind:this={root}
  onpointerdown={(event) => {
    if (event.target instanceof Element && event.target.closest(SECTION) === root) {
      onenter?.();
    }
  }}
>
  <div class="section__head" bind:this={headElement}>
    <svelte:element this={heading} class="section__heading">
      <!-- The hint is for the eye alone: the button is named by its whole
           text already, also where the line shows it cut short, so it
           describes nothing more to assistive technology. -->
      <Tooltip text={hint} wide atPointer quiet={!cut}>
        <button
          class="control-section-toggle"
          class:control-section-toggle--narrow={titleYields}
          data-control="item"
          type="button"
          aria-expanded={open}
          aria-controls={id}
          onfocus={onenter}
          onclick={() => {
            setSectionOpen(key, !open);
          }}
          bind:this={lineElement}
        >
          <Icon drawing={open ? ChevronDown : ChevronRight} size="xs" />
          <span class="section__title" id="{id}-title">{title}</span>
          <span class="section__rule"></span>
          {#if aside !== undefined}
            <span class="section__aside">{aside}</span>
          {/if}
        </button>
      </Tooltip>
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
    {#if discard !== undefined}
      <Button icon={Trash} label={discard.label} hint={discard.hint} onclick={discard.onclick} />
    {:else if keepsDiscardPlace}
      <span class="section__discard-place"></span>
    {/if}
    {#if add !== undefined}
      <Menu
        label={add.label}
        hint={add.hint}
        icon={Plus}
        compact
        entries={add.entries}
        onchoose={add.onchoose}
      />
    {:else if keepsAddPlace}
      <span class="section__add-place"></span>
    {/if}
  </div>
  <div {id} class="section__content" hidden={!open}>
    {#if open}
      {@render children()}
    {/if}
  </div>
</section>

<style>
  /* The frame of the section worked in stands beyond the edge as an outline:
     a border would move the rows. The ground under the pointer is drawn the
     same way, with the other states (states.css); both are rounded alike. */
  .section {
    margin-top: var(--section-gap);
    border-radius: var(--section-radius);
  }

  .section--current {
    outline: var(--section-current-outline);
    outline-offset: var(--section-current-reach);
  }

  /* The heading, the mark of its help, the button that discards it and the
     menu that adds to it stand as far apart as buttons beside each other. */
  .section__head {
    display: flex;
    align-items: center;
    gap: var(--icon-button-gap);
    margin: 0;
  }

  .section__heading {
    display: block;
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: inherit;
  }

  /* As wide as the buttons of the menu that adds to the section and of the
     one that discards it (Button.svelte). */
  .section__add-place,
  .section__discard-place {
    flex: none;
    width: var(--icon-button-size);
  }

  /* As wide as the mark of a help (FieldHelp.svelte). */
  .section__help-place {
    flex: none;
    width: var(--icon-size-mark);
  }

  /* The line of the heading keeps to its room: what does not fit is cut
     within it, so that it never runs over the mark of the help or the
     button that discards the section beside it. */
  .control-section-toggle {
    display: flex;
    align-items: center;
    gap: var(--section-toggle-gap);
    width: 100%;
    min-width: 0;
    height: var(--section-height);
    padding: var(--section-toggle-padding);
    overflow: hidden;
    border-style: none;
    border-radius: var(--section-toggle-radius);
    text-align: start;
  }

  /* Title and summary are cut short with "…" where room lacks, the hint of
     the line then saying both in full. The rule between them goes first,
     the summary next; the title stays whole, and yields only where it alone
     is wider than the line: the summary is gone then. */
  .section__title,
  .section__aside {
    min-width: 0;
    overflow: hidden;
    color: var(--color-text-muted);
    font-size: var(--section-title-font-size);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .section__title {
    flex: none;
    font-weight: var(--section-title-font-weight);
    letter-spacing: var(--section-tracking);
    text-transform: uppercase;
  }

  .section__aside {
    flex: 0 1 auto;
  }

  .control-section-toggle--narrow .section__title {
    flex: 0 1 auto;
  }

  .control-section-toggle--narrow .section__aside {
    display: none;
  }

  .control-section-toggle :global(.app-icon) {
    color: var(--color-text-muted);
  }

  .section__rule {
    flex: 1;
    border-top: var(--section-rule-border-top);
  }

  /* The room between the heading and the content belongs to the content: a
     closed section is as high as its heading, so that its frame and its
     ground under the pointer stand evenly around it. */
  .section__content {
    display: flex;
    flex-direction: column;
    gap: var(--section-parts-gap);
    margin-top: var(--section-content-margin-top);
  }

  .section__content[hidden] {
    display: none;
  }

  /* A section within a section stands in from its edge, a line down its
     side: it is seen that it belongs to the one around it, also while that
     one is neither framed nor under the pointer. */
  .section__content > :global(.section) {
    position: relative;
    padding-left: var(--section-indent);
  }

  /* The line is drawn on the section, not as its border: the corners of the
     section stay round, and so do those of its frame and of its ground under
     the pointer. */
  .section__content > :global(.section)::before {
    position: absolute;
    inset-block: 0;
    left: 0;
    border-left: var(--section-nested-line-border-left);
    content: '';
  }
</style>
