<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one help of a field or of a group of the form: a quiet mark beside
  // its name that opens what belongs into it, in a box over the content
  // (Overlay.svelte, kind `popover`), as the model opens the help of a
  // setting. The texts are its owner's; how the help opens, where it stands
  // and what closes it are set here.
  //
  // | What happens                              | The help                                   |
  // | ----------------------------------------- | ------------------------------------------ |
  // | click on the mark                         | opens, the focus goes into it              |
  // | click on the mark while it is open        | closes, the focus stays on the mark        |
  // | `show(from)`, as F1 in the field does     | opens, the focus goes into it              |
  // | `show` while it is open, as F1 in it does | stays open, the focus goes into it; where  |
  // |                                           | Escape sends the focus back stays the same |
  // | Escape in it, opened by the mark          | closes, the focus goes back to the mark    |
  // | Escape in it, opened by `show(from)`      | closes, the focus goes back to `from`      |
  // | Escape, `from` gone meanwhile             | closes, the focus goes back to the mark    |
  // | a click beside it                         | closes, the focus stays where it went      |
  // | the focus leaves mark and help            | closes                                     |
  // | the window loses the focus                | closes                                     |
  // | where it stands                           | below or above `anchor`, the whole field:  |
  // |                                           | never over the field it explains           |
  // | the pointer on the mark while closed      | the hint names what it does and its keys   |
  // | the pointer on the mark while open        | no hint: the help says it already          |
  // | always                                    | the mark is named, says whether the help   |
  // |                                           | is open, and names the help it controls    |
  import Info from '@lucide/svelte/icons/info';

  import Icon from './Icon.svelte';
  import Overlay from './Overlay.svelte';
  import { backInPlace, type Closing } from './overlay.ts';
  import type { Hint } from './hint.ts';
  import Tooltip from './Tooltip.svelte';

  const {
    label,
    hint,
    title,
    identifier,
    paragraphs,
    codes = [],
    anchor,
  }: {
    /** The name of the mark, such as "Help on Invoice number". */
    label: string;
    /** What the mark does, with its keys. */
    hint: Hint;
    /** The name of what the field is for, the heading of the help. */
    title: string;
    /** The identifier of what the field is for, such as `BT-1`. */
    identifier: string;
    /** What the help says, a paragraph each. */
    paragraphs: readonly string[];
    /** The codes the field takes, each with its name, in the order of their list. */
    codes?:
      | readonly {
          readonly code: string;
          readonly name: string;
          /** What is said of the code beside its name, such as that a profile recommends it. */
          readonly note?: string | undefined;
        }[]
      | undefined;
    /** The element the help stands beside: the whole field, so that it never covers it. */
    anchor: HTMLElement | undefined;
  } = $props();

  const id = $props.id();

  let open = $state(false);
  let around = $state<HTMLElement>();
  let mark = $state<HTMLButtonElement>();
  let help = $state<HTMLElement>();
  // Where the focus goes back to after Escape: the mark, or the field the
  // help was opened from.
  let from: HTMLElement | undefined;

  /**
   * Opens the help with the focus in it; Escape gives the focus back to
   * `back`. Once open, it keeps where the focus goes back to: a key of help
   * pressed in the help itself does not make the help that place.
   */
  export function show(back?: HTMLElement): void {
    if (!open) {
      from = back;
    }
    open = true;
    focusHelp();
  }

  // The help takes the focus once it is drawn.
  function focusHelp(): void {
    queueMicrotask(() => {
      help?.focus();
    });
  }

  function close(closing: Closing): void {
    if (!open) {
      return;
    }
    open = false;
    if (closing.back) {
      const to = from?.isConnected === true ? from : mark;
      to?.focus({ preventScroll: backInPlace(closing) });
    }
    from = undefined;
  }
</script>

<span class="field-help" bind:this={around}>
  <Tooltip text={hint} quiet={open}>
    {#snippet children(hintId: string)}
      <button
        bind:this={mark}
        class="control-mark"
        data-control="mark"
        type="button"
        aria-label={label}
        aria-describedby={hintId}
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onclick={() => {
          if (open) {
            close({ why: 'beside', back: false });
          } else {
            show();
          }
        }}
      >
        <Icon drawing={Info} size="mark" />
      </button>
    {/snippet}
  </Tooltip>
  <Overlay
    kind="popover"
    {open}
    {anchor}
    seen={mark}
    {around}
    onclose={close}
    bind:element={help}
    {id}
    role="dialog"
    aria-labelledby="{id}-title"
    tabindex={-1}
  >
    <p class="field-help__head">
      <span class="field-help__title" id="{id}-title">{title}</span>
      <span class="field-help__identifier">{identifier}</span>
    </p>
    {#each paragraphs as paragraph, index (index)}
      <p class="field-help__text">{paragraph}</p>
    {/each}
    {#if codes.length > 0}
      <dl class="field-help__codes">
        {#each codes as entry (entry.code)}
          <dt class="field-help__code">{entry.code}</dt>
          <dd class="field-help__code-name">
            {entry.name}{#if entry.note !== undefined}<span class="field-help__code-note">
                {` · ${entry.note}`}
              </span>{/if}
          </dd>
        {/each}
      </dl>
    {/if}
  </Overlay>
</span>

<style>
  .field-help {
    display: inline-flex;
    align-self: center;
  }

  /* The mark at rest: quiet, without a frame; under the pointer, with the
     focus and open it takes the ink of the text (states.css, kind `mark`). */
  .control-mark {
    --control-ink: var(--color-text-muted);

    display: inline-grid;
    place-items: center;
    padding: 0;
    border-style: none;
    border-radius: 50%;
  }

  .field-help__head {
    display: flex;
    align-items: baseline;
    gap: var(--field-help-head-gap);
    margin: var(--field-help-head-margin);
  }

  .field-help__title {
    font-size: var(--field-help-title-font-size);
    font-weight: var(--field-help-title-font-weight);
  }

  .field-help__identifier {
    color: var(--color-text-muted);
    font-size: var(--field-help-identifier-font-size);
  }

  .field-help__text {
    margin: var(--field-help-text-margin);
    font-size: var(--field-help-text-font-size);
  }

  /* The codes of a list as the model lists them: the code in a fixed width
     on the left, its name beside it in quiet ink. */
  .field-help__codes {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--field-help-codes-gap);
    margin: var(--field-help-codes-margin);
    font-size: var(--field-help-codes-font-size);
  }

  .field-help__code {
    font-family: var(--field-help-code-font-family);
  }

  .field-help__code-name {
    margin: 0;
    color: var(--color-text-muted);
  }

  /* What is said of a code stands after its name, in the accent, so that the
     codes a profile recommends are found at a glance. */
  .field-help__code-note {
    color: var(--color-accent);
  }
</style>
