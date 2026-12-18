<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Value extends string">
  // The one choice list of the interface, drawn by the program itself: the
  // list of the system would open in the colours of its own theme. Its keys
  // are those of the ARIA pattern "select-only combobox" (select.ts); the
  // focus goes onto the option the keys are on, as in a menu, and back onto
  // the list once it closes. Where its options stand and what else closes
  // them (a click beside them, the focus leaving, the wheel turned behind
  // them) are those of every box over the content (Overlay.svelte).
  //
  // It shows the value its owner holds: a choice is reported, and it stays
  // shown only if the owner takes it over. An owner that disables the control
  // instead is acting on the choice; once it enables the control again, a
  // choice it did not take over is withdrawn.
  //
  // | What happens                         | The list                          |
  // | ------------------------------------ | --------------------------------- |
  // | click on the list                    | opens, or closes if open; the     |
  // |                                      | focus on the option chosen        |
  // | click on an option                   | chooses it and closes, focus back |
  // | the option chosen chosen again       | closes, nothing reported          |
  // | click beside the open options        | closes, focus stays where it went |
  // | the focus leaves, the window loses it | closes                           |
  // | the wheel turned or a swipe behind   | closes, focus stays where it is;  |
  // | the open options                     | the program scrolling keeps it    |
  // | characters typed within a pause      | the keys on the first option      |
  // |                                      | starting with them (select.ts)    |
  // | Escape while open                    | closes, focus back, nothing       |
  // |                                      | chosen; the key goes no further   |
  // | Tab while open                       | chooses, closes, the focus moves  |
  // |                                      | on from the list                  |
  // | disabled                             | stays closed, closes if open      |
  // | the owner takes the choice over      | shows it                          |
  // | the owner refuses it                 | shows the old value               |
  // | the owner disables the list, then    | shows the choice while disabled,  |
  // | enables it again unchanged           | then the old value                |
  // | a value that is no option            | shows nothing chosen              |
  //
  // An option may have a short text: closed, the list shows that of the
  // value chosen, open it shows the full text of every option, so that a
  // narrow list still says in full what can be chosen.
  //
  // | Options                         | Closed, the list shows       | Its width             |
  // | ------------------------------- | ---------------------------- | --------------------- |
  // | without a short text            | the text of the value        | its widest option     |
  // | the value with a short text     | the short text               | the room it stands in |
  // | the value without one, others   | the text of the value        | the room it stands in |
  // | with one                        |                              |                       |
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import { tick } from 'svelte';

  import Icon from './Icon.svelte';
  import Overlay from './Overlay.svelte';
  import { backInPlace, type Closing } from './overlay.ts';
  import { SELECT_ATTRIBUTE, selectKey, TYPING_PAUSE_MS } from './select.ts';
  import Tooltip from './Tooltip.svelte';

  const {
    id,
    label,
    value,
    options,
    disabled = false,
    problem,
    hint,
    onchange,
  }: {
    /** Lets a label name the control. */
    id: string;
    /** The name of the control for assistive technology, where no label names it. */
    label?: string;
    value: Value;
    options: readonly { value: Value; label: string; short?: string | undefined }[];
    disabled?: boolean;
    /**
     * How the choice is wrong or missing, as its owner says beside it: its
     * frame shows it in the colour of that tone (states.css), and assistive
     * technology hears that it is invalid. None for a sound choice.
     */
    problem?: 'warning' | 'danger' | undefined;
    /** What the choice decides, shown as a hint on hover and focus. */
    hint?: string;
    onchange: (value: Value) => void;
  } = $props();

  /** What finds an option among the elements of the open list. */
  const OPTION = '[data-select-option]';

  let open = $state(false);
  // The option the keys are on while open.
  let at = $state(-1);
  // A choice reported while the owner acts on it, by disabling the list.
  let pending = $state<Value>();
  let root = $state<HTMLElement>();
  let control = $state<HTMLButtonElement>();
  let list = $state<HTMLElement>();

  const shownValue = $derived(pending ?? value);
  const chosen = $derived(options.findIndex((option) => option.value === shownValue));
  const shownOption = $derived(options[chosen]);
  // Whether an option has a short text: only then does the list take the
  // room it stands in, else it is as wide as its widest option.
  const shortens = $derived(options.some((option) => option.short !== undefined));
  const labels = $derived(options.map((option) => option.label));

  function show(position: number): void {
    open = true;
    at = position;
  }

  // `still`: the focus goes back without scrolling to it (overlay.ts).
  function close(back: boolean, still = false): void {
    open = false;
    at = -1;
    if (back) {
      control?.focus({ preventScroll: still });
    }
  }

  // Waits until the owner has answered the choice, by taking it over or by
  // disabling the control; one that did neither has refused it.
  async function settle(choice: Value): Promise<void> {
    pending = choice;
    onchange(choice);
    await tick();
    if (!disabled) {
      pending = undefined;
    }
  }

  function choose(position: number, back: boolean): void {
    const option = options[position];
    close(back);
    if (option !== undefined && option.value !== shownValue) {
      void settle(option.value);
    }
  }

  // Enabled again, the list shows the value of its owner once more; a list
  // disabled while open closes.
  $effect(() => {
    if (disabled) {
      if (open) {
        close(false);
      }
    } else {
      pending = undefined;
    }
  });

  // The option the keys are on takes the focus, once it is drawn.
  $effect(() => {
    if (open && at >= 0) {
      list?.querySelectorAll<HTMLElement>(OPTION)[at]?.focus();
    }
  });

  // What was typed within the pause, to look for an option by; it starts
  // anew after the pause, and with any key that is not typed.
  let typed = '';
  let typing: ReturnType<typeof setTimeout> | undefined;

  $effect(() => () => {
    clearTimeout(typing);
  });

  function keepTyped(text: string | undefined): void {
    clearTimeout(typing);
    typed = text ?? '';
    typing =
      text === undefined
        ? undefined
        : setTimeout(() => {
            typed = '';
          }, TYPING_PAUSE_MS);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (disabled) {
      return;
    }
    const outcome = selectKey(event, { open, at: open ? at : chosen, typed }, labels);
    keepTyped(outcome.kind === 'stay' || outcome.kind === 'move' ? outcome.typed : undefined);
    if (outcome.kind === 'none') {
      return;
    }
    // The keys the list takes reach no toolbar or dialog around it.
    event.stopPropagation();
    switch (outcome.kind) {
      case 'stay':
        event.preventDefault();
        return;
      case 'move':
        event.preventDefault();
        show(outcome.at);
        return;
      case 'close':
        event.preventDefault();
        close(true);
        return;
      case 'choose':
        // Tab moves the focus on from the list, by itself.
        if (!outcome.onward) {
          event.preventDefault();
        }
        choose(outcome.at, true);
    }
  }
</script>

{#snippet choice(describedBy: string | undefined)}
  <!-- The keys of the control and of its options both reach the list here. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="select" class:select--fill={shortens} bind:this={root} {onkeydown}>
    <button
      type="button"
      class="control-select"
      data-control="field"
      {...{ [SELECT_ATTRIBUTE]: '' }}
      bind:this={control}
      {id}
      role="combobox"
      aria-label={label}
      aria-describedby={describedBy}
      aria-haspopup="listbox"
      aria-expanded={open}
      aria-controls="{id}-options"
      aria-invalid={problem === undefined ? undefined : true}
      data-problem={problem}
      value={shownValue}
      {disabled}
      onclick={() => {
        if (open) {
          close(true);
        } else {
          show(Math.max(chosen, 0));
        }
      }}
    >
      <span class="select__value">
        <!-- Every option stands here unseen, so that the list is as wide
             as its widest one and does not change its width with a choice. -->
        {#if !shortens}
          {#each options as option (option.value)}
            <span class="select__sizer" aria-hidden="true">{option.label}</span>
          {/each}
        {/if}
        <span class="select__text">{shownOption?.short ?? shownOption?.label ?? ''}</span>
      </span>
      <Icon drawing={ChevronDown} size="sm" />
    </button>
    <Overlay
      kind="list"
      tag="ul"
      {open}
      anchor={control}
      around={root}
      escape={false}
      onclose={(closing: Closing) => {
        if (open) {
          close(closing.back, backInPlace(closing));
        }
      }}
      bind:element={list}
      id="{id}-options"
      role="listbox"
      aria-label={label}
      onpointerdown={(event: PointerEvent) => {
        // What is no option cannot take the focus; a press on it would send
        // the focus to nothing, which closes the list as the focus leaving it.
        if (!(event.target instanceof Element) || event.target.closest(OPTION) === null) {
          event.preventDefault();
        }
      }}
    >
      {#each options as option, position (option.value)}
        <!-- The keys of an option reach the list around it. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          class="control-select-option"
          data-control="item"
          data-select-option
          data-value={option.value}
          role="option"
          tabindex="-1"
          aria-selected={position === chosen}
          onclick={() => {
            choose(position, true);
          }}
          onpointermove={() => {
            if (at !== position) {
              show(position);
            }
          }}
        >
          {option.label}
        </li>
      {/each}
    </Overlay>
  </div>
{/snippet}

{#if hint === undefined}
  {@render choice(undefined)}
{:else}
  <Tooltip text={hint}>
    {#snippet children(describedBy: string)}{@render choice(describedBy)}{/snippet}
  </Tooltip>
{/if}

<style>
  .select {
    display: inline-flex;
    max-width: 100%;
  }

  /* A list with short texts takes the room it stands in. */
  .select--fill {
    display: flex;
    width: 100%;
  }

  /* A choice at rest; focus and disabled come from states.css (kind
     `field`). */
  .control-select {
    --control-ground: var(--color-control-fill);
    --control-border: var(--color-control-border);

    display: flex;
    flex: 1 1 auto;
    align-items: center;
    gap: var(--select-gap);
    min-width: 0;
    padding: var(--select-padding);
    border-width: var(--select-border-width);
    border-style: solid;
    border-radius: var(--select-radius);
    text-align: start;
  }

  /* The text chosen over the unseen options, in one cell, so that the
     widest of them sets the width. */
  .select__value {
    display: grid;
    flex: 1 1 auto;
    min-width: 0;
  }

  .select__sizer,
  .select__text {
    grid-area: 1 / 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .select__sizer {
    visibility: hidden;
  }

  /* An option at rest; under the pointer, with the focus of the keyboard
     and chosen as every row (states.css, kind `item`). */
  .control-select-option {
    padding: var(--select-option-padding);
    white-space: nowrap;
  }
</style>
