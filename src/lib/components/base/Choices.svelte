<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Value extends string">
  // The one list of ways to go on, as a dialog offers them that asks what to
  // do: each a button as wide as the list, with what it does and a sentence
  // on it. Pressing one is the answer; nothing is chosen first and agreed to
  // after.
  //
  // | The way                       | Pressed      | Its sentence              |
  // | ----------------------------- | ------------ | ------------------------- |
  // | can be gone                   | the answer   | what it does              |
  // | cannot (`unavailable`)        | does nothing | why not, in its place; it |
  // |                               |              | takes the focus, so that  |
  // |                               |              | the reason is heard       |
  // | any, while one runs (`busy`)  | does nothing | as before; the focus      |
  // |                               |              | stays where it is         |
  //
  // Up and down lead from one to the next and round, Pos1 and Ende to the
  // first and the last, and the Tab key stops at each, as at any button.
  import { KEY } from './keys.ts';

  const {
    label,
    choices,
    busy,
    onchoose,
  }: {
    /** The name of the list for assistive technology. */
    label: string;
    choices: readonly {
      readonly value: Value;
      readonly title: string;
      readonly text: string;
      /** Why it cannot be gone; none where it can. */
      readonly unavailable?: string | undefined;
      /** The way most take: it stands out, and there is one at most. */
      readonly main?: boolean;
    }[];
    /** The way that runs just now; none while none does. */
    busy?: Value | undefined;
    onchoose: (value: Value) => void;
  } = $props();

  const listId = $props.id();
  let list = $state<HTMLElement>();

  const buttons = (): HTMLButtonElement[] => [...(list?.querySelectorAll('button') ?? [])];

  /** Puts the focus on the first way that can be gone. */
  export function focus(): void {
    const first = choices.findIndex((choice) => choice.unavailable === undefined);
    buttons()[Math.max(first, 0)]?.focus();
  }

  function onkeydown(event: KeyboardEvent): void {
    const all = buttons();
    const at = all.findIndex((button) => button === event.target);
    const to = {
      [KEY.ArrowDown]: (at + 1) % all.length,
      [KEY.ArrowUp]: (at - 1 + all.length) % all.length,
      [KEY.Home]: 0,
      [KEY.End]: all.length - 1,
    }[event.key];
    if (at >= 0 && to !== undefined) {
      event.preventDefault();
      all[to]?.focus();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<ul class="choices" aria-label={label} {onkeydown} bind:this={list}>
  {#each choices as choice, at (choice.value)}
    {@const textId = `${listId}-${String(at)}`}
    <li>
      <button
        class="control-choice"
        class:control-choice--main={choice.main === true}
        data-control="surface"
        data-explained
        type="button"
        aria-disabled={choice.unavailable !== undefined || busy !== undefined ? true : undefined}
        aria-busy={busy === choice.value}
        aria-labelledby={`${textId}-title`}
        aria-describedby={textId}
        onclick={() => {
          if (choice.unavailable === undefined && busy === undefined) {
            onchoose(choice.value);
          }
        }}
      >
        <span class="choice__title" data-faded id={`${textId}-title`}>{choice.title}</span>
        <span class="choice__text" id={textId}>{choice.unavailable ?? choice.text}</span>
      </button>
    </li>
  {/each}
</ul>

<style>
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--choices-gap);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* How it looks at rest; its states come from states.css. */
  .control-choice {
    --control-ground: var(--color-surface);
    --control-border: var(--color-border);
    --control-ink: var(--color-text);

    display: flex;
    flex-direction: column;
    gap: var(--choice-words-gap);
    box-sizing: border-box;
    width: 100%;
    padding: var(--choice-padding);
    border-width: var(--choice-border-width);
    border-style: solid;
    border-radius: var(--choice-radius);
    text-align: start;
  }

  /* The way most take keeps its colours under the pointer. */
  .control-choice--main {
    --control-ground: var(--color-main-tile);
    --control-hover-ground: var(--color-main-tile);
    --control-border: var(--color-main-tile-border);
    --control-ink: var(--color-main-tile-ink);
  }

  .choice__title {
    font-size: var(--choice-title-font-size);
    font-weight: var(--choice-title-font-weight);
  }

  .choice__text {
    color: var(--color-text-muted);
    font-size: var(--choice-text-font-size);
  }
</style>
