<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one mark of what became of a value a field sent, at the end of the
  // field: a turning circle in quiet ink while the field waits for its owner,
  // a tick in the colour of success for a moment once the owner took it. It
  // takes no room of its own: the field keeps the room for it, so nothing
  // moves when it comes or goes.
  //
  // | What happens                         | The mark                         |
  // | ------------------------------------ | -------------------------------- |
  // | sending                              | the circle, turning; it stands   |
  // |                                      | still where reduced motion is    |
  // |                                      | asked for                        |
  // | not sending, the tick shown          | the tick, for the time of        |
  // |                                      | `--field-taken-time`             |
  // | the tick shown again before its time | its time starts anew             |
  // | the tick hidden                      | nothing                          |
  // | taken from the page                  | its time stops                   |
  import Check from '@lucide/svelte/icons/check';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';

  import { millisecondsOf } from '#lib/styles/time.ts';

  import { FIELD_MARK_ATTRIBUTE, FIELD_MARK_SIZE, TAKEN_TIME_TOKEN } from './field-mark.ts';
  import Icon from './Icon.svelte';

  const { sending }: { sending: boolean } = $props();

  let ticked = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let place = $state<HTMLElement>();

  /** Shows the tick of a value taken, for the time the style gives it. */
  export function showTaken(): void {
    clearTimeout(timer);
    ticked = true;
    const time =
      place === undefined ? '' : getComputedStyle(place).getPropertyValue(TAKEN_TIME_TOKEN);
    timer = setTimeout(() => {
      ticked = false;
    }, millisecondsOf(time));
  }

  /** Takes the tick away before its time. */
  export function hide(): void {
    clearTimeout(timer);
    ticked = false;
  }

  $effect(() => () => {
    clearTimeout(timer);
  });

  const shown = $derived(sending ? 'sending' : ticked ? 'taken' : undefined);
</script>

<span class="field-mark" bind:this={place} aria-hidden="true">
  {#if shown !== undefined}
    <span
      class="field-mark__drawing field-mark__drawing--{shown}"
      {...{ [FIELD_MARK_ATTRIBUTE]: shown }}
    >
      <Icon drawing={shown === 'taken' ? Check : LoaderCircle} size={FIELD_MARK_SIZE} />
    </span>
  {/if}
</span>

<style>
  .field-mark {
    position: absolute;
    top: var(--field-mark-top);
    inset-inline-end: var(--field-mark-inset-inline-end);
    display: flex;
    color: var(--color-text-muted);
    pointer-events: none;
    transform: translateY(-50%);
  }

  .field-mark__drawing {
    display: flex;
  }

  .field-mark__drawing--taken {
    color: var(--color-success);
  }

  .field-mark__drawing--sending {
    animation: field-mark-turn var(--field-sending-turn) linear infinite;
  }

  @keyframes field-mark-turn {
    to {
      rotate: 1turn;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .field-mark__drawing--sending {
      animation: none;
    }
  }
</style>
