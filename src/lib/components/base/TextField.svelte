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
  import { tick } from 'svelte';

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
    /** Reports a value; the field waits until the owner has answered. */
    oncommit: (value: string) => Promise<void>;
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

  $effect(() => {
    if (!typed) {
      text = shownValue;
    }
  });

  function showValue(): void {
    text = shownValue;
    typed = false;
  }

  async function commit(): Promise<void> {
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
    pending = reported;
    try {
      await oncommit(result.value);
    } catch {
      // The owner says why at its own place; the field shows its value.
    }
    await tick();
    if (pending === reported) {
      pending = undefined;
    }
    if (text === reported) {
      showValue();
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
    void commit();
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
      listOpen = suggestions !== undefined;
      marked = -1;
    }}
    onblur={() => {
      closeList();
      void commit();
    }}
    onkeydown={(event) => {
      if (listKey(event)) {
        event.preventDefault();
        return;
      }
      if (event.key === 'Enter') {
        event.preventDefault();
        void commit();
      } else if (event.key === 'Escape') {
        event.preventDefault();
        showValue();
        onrevert?.('escape');
      }
    }}
  />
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
    display: block;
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

  .control-text-field::placeholder {
    color: var(--color-text-muted);
  }
</style>
