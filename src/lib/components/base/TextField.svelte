<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script module lang="ts">
  /** How the user gave up what was typed: Escape, or the shown value typed again. */
  export type RevertedBy = 'escape' | 'unchanged';
</script>

<script lang="ts" generics="Reason">
  // The one text field of the interface. It shows the value its owner holds.
  // What is typed is reported when the field is left or Enter is pressed, and
  // once the owner has answered, the field shows what the owner holds then:
  // the text if the owner took it over, the old value if not. Escape brings
  // the value of the owner back and reports only that the typing was given up.
  //
  // What the user is typing is never overwritten: a value the owner sets
  // meanwhile is shown once the field is left alone, and the end of a report
  // resets the field only while it still holds the text that was reported.
  //
  // Given what to say of a value taken (`taken`), the field shows at its end
  // what became of what it reported, in a place it keeps for that, so that
  // nothing moves when the mark comes or goes. The field stays open to the
  // keys meanwhile: typing on is never refused.
  //
  // | What happens                              | The field                                 |
  // | ----------------------------------------- | ----------------------------------------- |
  // | a value reported                          | a turning circle at its end until the     |
  // |                                           | owner answers                             |
  // | the owner took it                         | the value as the owner shows it, a tick   |
  // |                                           | at its end for a moment, the text said to |
  // |                                           | assistive technology                      |
  // | the owner took it, the value reported by  | as above, and the text selected once the  |
  // | Enter, the focus still in it              | value is shown, to be typed over          |
  // | the owner took it, reported on leaving or | as above, nothing selected                |
  // | by a suggestion taken                     |                                           |
  // | the owner did not take it                 | no mark; the owner says why at its place  |
  // | Enter, the text as the value shows it     | nothing reported, no mark                 |
  // | typed on while it waits, even back to the | the circle stays until the answer; then   |
  // | same text                                 | no tick, the text typed stays             |
  // | taken from the page while it waits        | the late answer leaves it alone           |
  // | Escape, also while it waits               | the mark goes; a late answer stays quiet, |
  // |                                           | and the same text can be sent again       |
  // | no `taken` given                          | no mark, nothing said, nothing selected   |
  //
  // Given suggestions, it is a combobox (ARIA pattern "combobox" with a
  // "listbox"): it suggests the codes of a list while the user types, in a
  // box over the content (Overlay.svelte), as the model suggests them. What
  // is typed is never changed: a code is written as the list writes it only
  // when the user takes it from the list.
  //
  // | What happens                              | The list                                  |
  // | ----------------------------------------- | ----------------------------------------- |
  // | the user types                            | opens with what matches (suggestions.ts), |
  // |                                           | none marked                               |
  // | the user types, nothing matches           | closed                                    |
  // | ↓ while closed                            | opens, the first one marked               |
  // | ↓ / ↑ while open                          | the next / the one before marked, never   |
  // |                                           | past the first or the last                |
  // | Enter while one is marked                 | it is taken and reported, the list closes |
  // | Enter while none is marked                | what is typed is reported, as without     |
  // | a click on one                            | it is taken and reported; the focus stays |
  // | a press on the row that says to type on,  | nothing: the focus stays in the field,    |
  // | or on the edge of the list                | what is typed stays and is not reported   |
  // | Escape while open                         | closes; what is typed stays               |
  // | Escape while closed                       | the value of the owner comes back         |
  // | the field is left                         | closes; what is typed is reported         |
  // | more match than are shown                 | the last row says to type on to narrow it |
  // | always, while open                        | the field names the list and the one marked |
  // | always, while open                        | the hint of the field is not shown: it    |
  // |                                           | would lie over the list                   |
  import Check from '@lucide/svelte/icons/check';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import { tick } from 'svelte';

  import { millisecondsOf } from '#lib/styles/time.ts';

  import { announce } from './announce.ts';
  import Icon from './Icon.svelte';
  import Overlay from './Overlay.svelte';
  import { keptInView, prepare, suggest, type Suggestion } from './suggestions.ts';
  import Tooltip from './Tooltip.svelte';

  const {
    value,
    id,
    label,
    placeholder,
    hint,
    disabled = false,
    show = (shown: string): string => shown,
    read = (typed: string): { value: string } => ({ value: typed }),
    onrefuse,
    onrevert,
    oncommit,
    suggestions,
    taken,
  }: {
    value: string;
    /**
     * The codes the field suggests while the user types, the name of their
     * list, and what its last row says where more match than are shown.
     */
    suggestions?:
      | {
          readonly entries: readonly Suggestion[];
          readonly label: string;
          readonly more: string;
        }
      | undefined;
    /** What the field shows while it is empty: an example of the form a value takes. */
    placeholder?: string | undefined;
    /** What belongs into the field, shown as a hint on hover and focus. */
    hint?: string | undefined;
    disabled?: boolean;
    /**
     * How the value of the owner is shown, as the user reads it; the value
     * itself if not given.
     */
    show?: (value: string) => string;
    /**
     * How what the user typed is read as a value of the owner: the value, or
     * why it cannot be read. Taken as it is if not given.
     */
    read?: (typed: string) => { value: string } | { refused: Reason };
    /** Reports why a typed text cannot be read; nothing is reported to `oncommit` then. */
    onrefuse?: (reason: Reason) => void;
    /**
     * Reports that the user gave up what was typed, and how: Escape, or the
     * shown value typed again and left or confirmed.
     */
    onrevert?: (how: RevertedBy) => void;
    /**
     * Reports a value; the field waits until the owner has answered, and
     * learns from the answer whether the owner took it.
     */
    oncommit: (value: string) => Promise<boolean>;
    /**
     * What is said to assistive technology once the owner took a value, as
     * "Taken"; given it, the field shows what became of a value at its end.
     */
    taken?: string | undefined;
  } & (
    | {
        /** Lets a visible label name the field (`<label for>`). */
        id: string;
        label?: never;
      }
    | {
        id?: never;
        /** The name of the field for assistive technology, where no label names it. */
        label: string;
      }
  ) = $props();

  // What the field shows of the value of the owner. Every comparison with
  // what is typed is made with this, never with the value itself: a value
  // shown as `1.234,50` and typed again as `1.234,50` is no change.
  const shownValue = $derived(show(value));

  const listId = $props.id();
  // The list of suggestions is open, and which row of it is marked.
  let listOpen = $state(false);
  let marked = $state(-1);
  let input = $state<HTMLInputElement>();
  let around = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  const prepared = $derived(suggestions === undefined ? [] : prepare(suggestions.entries));

  // `value` is read once here on purpose: the effect below follows it.
  // svelte-ignore state_referenced_locally
  let text = $state(show(value));
  // The user typed since the field last showed the value of the owner.
  let typed = $state(false);
  // The text reported last, until the owner has answered it.
  let pending: string | undefined;

  /** How a value came to be reported: Enter, leaving the field, or a suggestion taken. */
  type ReportedBy = 'enter' | 'leave' | 'suggestion';

  /** The token that says how long the tick of a value taken stays (tokens.css). */
  const TAKEN_TIME = '--field-taken-time';

  // What the end of the field shows of the value reported last, if anything.
  let mark = $state<'sending' | 'taken'>();
  let markTimer: ReturnType<typeof setTimeout> | undefined;
  // Counts what is typed and what is reported, so that an answer knows
  // whether the field was typed in since its report and whether a later
  // report came after it; and whether the field is gone from the page, so
  // that a late answer leaves it alone.
  let edits = 0;
  let reports = 0;
  let gone = false;

  // Whether the field is still on the page and not typed in since the count
  // given, read anew after each wait.
  function untouchedSince(count: number): boolean {
    return !gone && edits === count;
  }

  function markAs(next: 'sending' | 'taken' | undefined): void {
    clearTimeout(markTimer);
    markTimer = undefined;
    if (gone) {
      return;
    }
    mark = taken === undefined ? undefined : next;
    if (mark === 'taken' && input !== undefined) {
      const time = millisecondsOf(getComputedStyle(input).getPropertyValue(TAKEN_TIME));
      markTimer = setTimeout(() => {
        mark = undefined;
      }, time);
    }
  }

  $effect(() => () => {
    gone = true;
    clearTimeout(markTimer);
  });

  $effect(() => {
    if (!typed) {
      text = shownValue;
    }
  });

  function showValue(): void {
    text = shownValue;
    typed = false;
  }

  async function commit(by: ReportedBy): Promise<void> {
    if (!typed || text === pending) {
      return;
    }
    if (text === shownValue) {
      typed = false;
      onrevert?.('unchanged');
      return;
    }
    const result = read(text);
    if ('refused' in result) {
      // What cannot be read stays in the field, to be corrected.
      onrefuse?.(result.refused);
      return;
    }
    const reported = text;
    const editsThen = edits;
    reports += 1;
    const report = reports;
    pending = reported;
    markAs('sending');
    let took = false;
    try {
      took = await oncommit(result.value);
    } catch {
      // The owner says why at its own place; the field shows its value.
    }
    await tick();
    if (gone) {
      return;
    }
    if (pending === reported) {
      pending = undefined;
    }
    // A later report holds the mark now, and says what became of it.
    if (report !== reports) {
      return;
    }
    // Typed in meanwhile, even back to the same text: what was reported is
    // no longer what the user is at, and the field says nothing of it.
    if (edits !== editsThen) {
      markAs(undefined);
      return;
    }
    showValue();
    if (!took) {
      markAs(undefined);
      return;
    }
    markAs('taken');
    if (taken !== undefined) {
      announce(taken);
      // Selected once the value is shown as the owner shows it.
      const field = input;
      if (by === 'enter' && field !== undefined && document.activeElement === field) {
        await tick();
        if (untouchedSince(editsThen)) {
          field.select();
        }
      }
    }
  }

  // What the list suggests for what is typed.
  const found = $derived(suggest(prepared, typed ? text : ''));
  const shownList = $derived(listOpen && found.items.length > 0);

  function closeList(): void {
    listOpen = false;
    marked = -1;
  }

  // Takes a suggestion: its code as the list writes it, reported at once.
  function take(code: string): void {
    text = code;
    typed = true;
    closeList();
    void commit('suggestion');
  }

  // The marked row stays in view of the list, which scrolls past a dozen
  // rows: it is scrolled to where the row is wholly seen, as the model keeps
  // the chosen row in view.
  $effect(() => {
    const box: HTMLElement | null | undefined = list;
    const row = marked >= 0 && shownList ? box?.children.item(marked) : null;
    if (!(box instanceof HTMLElement) || !(row instanceof HTMLElement)) {
      return;
    }
    box.scrollTop = keptInView(box.scrollTop, box.clientHeight, row.offsetTop, row.offsetHeight);
  });

  // The keys of the list; true where the key was the list's to take.
  function listKey(event: KeyboardEvent): boolean {
    if (suggestions === undefined) {
      return false;
    }
    const last = found.items.length - 1;
    switch (event.key) {
      case 'ArrowDown':
        if (!listOpen) {
          listOpen = true;
          marked = last >= 0 ? 0 : -1;
        } else {
          marked = Math.min(marked + 1, last);
        }
        return true;
      case 'ArrowUp':
        if (listOpen) {
          marked = Math.max(marked - 1, 0);
        }
        return listOpen;
      case 'Enter': {
        const chosen = shownList && marked >= 0 ? found.items[marked] : undefined;
        if (chosen !== undefined) {
          take(chosen.code);
          return true;
        }
        closeList();
        return false;
      }
      case 'Escape':
        if (shownList) {
          closeList();
          return true;
        }
        return false;
      default:
        return false;
    }
  }
</script>

{#snippet control(describedBy: string | undefined)}
  <input
    bind:this={input}
    class="control-text-field"
    class:control-text-field--marked={taken !== undefined}
    data-control="field"
    type="text"
    {id}
    role={suggestions === undefined ? undefined : 'combobox'}
    aria-autocomplete={suggestions === undefined ? undefined : 'list'}
    aria-expanded={suggestions === undefined ? undefined : shownList}
    aria-controls={shownList ? listId : undefined}
    aria-activedescendant={shownList && marked >= 0 ? `${listId}-${String(marked)}` : undefined}
    aria-label={id === undefined ? label : undefined}
    aria-describedby={describedBy}
    {placeholder}
    value={text}
    {disabled}
    oninput={(event) => {
      text = event.currentTarget.value;
      typed = true;
      edits += 1;
      // The tick of a value taken goes; a value still being sent keeps its
      // circle until its answer is in.
      if (mark === 'taken') {
        markAs(undefined);
      }
      listOpen = suggestions !== undefined;
      marked = -1;
    }}
    onblur={() => {
      closeList();
      void commit('leave');
    }}
    onkeydown={(event) => {
      if (listKey(event)) {
        event.preventDefault();
        return;
      }
      if (event.key === 'Enter') {
        event.preventDefault();
        void commit('enter');
      } else if (event.key === 'Escape') {
        event.preventDefault();
        // What was sent is given up as well: its late answer stays quiet,
        // and the same text can be sent again.
        edits += 1;
        pending = undefined;
        markAs(undefined);
        showValue();
        onrevert?.('escape');
      }
    }}
  />
  {#if mark !== undefined}
    <span class="text-field__mark text-field__mark--{mark}" aria-hidden="true">
      <Icon drawing={mark === 'taken' ? Check : LoaderCircle} size="sm" />
    </span>
  {/if}
{/snippet}

<span class="text-field" bind:this={around}>
  {#if hint === undefined}
    {@render control(undefined)}
  {:else}
    <Tooltip text={hint} wide quiet={shownList}>
      {#snippet children(id: string)}{@render control(id)}{/snippet}
    </Tooltip>
  {/if}
  {#if suggestions !== undefined}
    <Overlay
      kind="menu"
      tag="ul"
      open={shownList}
      anchor={input}
      {around}
      bind:element={list}
      id={listId}
      role="listbox"
      aria-label={suggestions.label}
      onpointerdown={(event: PointerEvent) => {
        // A press anywhere in the list keeps the focus in the field: on a
        // suggestion, on the row that says to type on, on the edge.
        event.preventDefault();
      }}
    >
      {#each found.items as item, index (item.code)}
        <!-- The keys stay in the field (aria-activedescendant). -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id="{listId}-{String(index)}"
          class="control-suggestion"
          data-control="item"
          role="option"
          aria-selected={index === marked}
          onclick={() => {
            take(item.code);
          }}
          onpointermove={() => {
            marked = index;
          }}
        >
          <span class="text-field__code">{item.code}</span>
          {#if item.name !== undefined}
            <span class="text-field__name">
              {item.name}{#if item.note !== undefined}<span class="text-field__note">
                  {` · ${item.note}`}
                </span>{/if}
            </span>
          {/if}
        </li>
      {/each}
      {#if found.more}
        <li class="text-field__more" role="presentation">{suggestions.more}</li>
      {/if}
    </Overlay>
  {/if}
</span>

<style>
  .text-field {
    position: relative;
    display: block;
  }

  /* What became of a value, at the end of the field, in the room it keeps
     for it: a turning circle in quiet ink while it waits, a tick in the
     colour of success once taken. */
  .text-field__mark {
    position: absolute;
    top: 50%;
    inset-inline-end: var(--space-sm);
    display: flex;
    color: var(--color-text-muted);
    pointer-events: none;
    transform: translateY(-50%);
  }

  .text-field__mark--taken {
    color: var(--color-success);
  }

  .text-field__mark--sending {
    animation: text-field-turn var(--field-sending-turn) linear infinite;
  }

  @keyframes text-field-turn {
    to {
      rotate: 1turn;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .text-field__mark--sending {
      animation: none;
    }
  }

  /* A suggestion as the model lists them: the code in a fixed width on the
     left, its name in quiet ink beside it; marked and under the pointer as
     every row (states.css, kind `item`). */
  .control-suggestion {
    display: flex;
    align-items: center;
    gap: var(--space-md);
    min-height: var(--suggestion-row-height);
    padding: 0 var(--space-md);
  }

  .text-field__code {
    font-family: var(--font-family-mono);
  }

  .text-field__name {
    color: var(--color-text-muted);
  }

  /* What is said of a code stands after its name in the accent, as in the
     help of a field. */
  .text-field__note {
    color: var(--color-accent);
  }

  .text-field__more {
    padding: var(--space-xs) var(--space-md);
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }

  /* A field at rest; focus and disabled come from states.css (kind
     `field`). */
  .control-text-field {
    --control-ground: var(--color-control-fill);
    --control-border: var(--color-control-border);

    box-sizing: border-box;
    width: 100%;
    padding: var(--space-xs) var(--space-sm);
    border-width: var(--border-width);
    border-style: solid;
    border-radius: var(--radius-md);
    font: inherit;
  }

  .control-text-field--marked {
    padding-inline-end: calc(var(--space-sm) + var(--field-mark-size) + var(--space-xs));
  }

  .control-text-field::placeholder {
    color: var(--color-text-muted);
  }
</style>
