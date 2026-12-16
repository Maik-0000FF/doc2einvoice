<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one notice that lies over the content for a moment, as the model
  // draws it: a card at the bottom of the part it stands in, with what just
  // happened, a button to take it back, and a cross to close it, a ring
  // around which shrinks with the time left. It takes no focus and covers
  // nothing for long; what it says its owner announces as well, since a text
  // that goes by itself may be missed.
  //
  // | What happens                          | The notice                        |
  // | ------------------------------------- | --------------------------------- |
  // | it is drawn                           | stands for `duration`, then tells |
  // |                                       | its owner that it is over         |
  // | it is drawn, no `duration` given      | stands until it is closed, used   |
  // |                                       | or replaced; no ring              |
  // | the pointer on it, or the focus in it | its time stands still, the ring   |
  // |                                       | as well                           |
  // | both gone                             | its time goes on from where it    |
  // |                                       | stood                             |
  // | its button pressed                    | over, then done: what is done may |
  // |                                       | tell something in its place       |
  // | the cross pressed, Escape in it       | over                              |
  // | `duration` changes while it stands    | its time and its ring stay those  |
  // |                                       | it was drawn with                 |
  // | another one takes its place           | drawn anew by its owner, with its |
  // |                                       | whole time (`{#key}`)             |
  import X from '@lucide/svelte/icons/x';

  import { KEY } from './keys.ts';
  import type { ToastAction } from './toast.svelte.ts';

  import Button from './Button.svelte';

  const {
    text,
    action,
    closeLabel,
    duration,
    onover,
  }: {
    /** What happened, in a short sentence. */
    text: string;
    /** What can be done about it. */
    action: ToastAction;
    /** The name of the cross for assistive technology. */
    closeLabel: string;
    /** How long it stands, in milliseconds, while nobody holds it; none: until it is closed. */
    duration: number | undefined;
    /** The notice is over: its time is up, or it was closed or used. */
    onover: () => void;
  } = $props();

  let pointed = $state(false);
  let focused = $state(false);
  const held = $derived(pointed || focused);

  // Read once on purpose: a notice drawn keeps its time, and its ring runs
  // with it.
  // svelte-ignore state_referenced_locally
  const time = duration;
  // The time left, counted only while nothing holds the notice.
  let left = time;

  $effect(() => {
    if (held || left === undefined) {
      return;
    }
    const stood = left;
    const since = performance.now();
    const timer = setTimeout(onover, stood);
    return () => {
      clearTimeout(timer);
      left = Math.max(0, stood - (performance.now() - since));
    };
  });
</script>

<!-- The pointer and the focus hold it; what can be done stands in buttons. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="toast"
  class:toast--held={held}
  style:--toast-time={time === undefined ? undefined : `${String(time)}ms`}
  onpointerenter={() => {
    pointed = true;
  }}
  onpointerleave={() => {
    pointed = false;
  }}
  onfocusin={() => {
    focused = true;
  }}
  onfocusout={() => {
    focused = false;
  }}
  onkeydown={(event) => {
    if (event.key === KEY.Escape) {
      event.preventDefault();
      event.stopPropagation();
      onover();
    }
  }}
>
  <span class="toast__text">{text}</span>
  <!-- What can be done is the main thing about the card: it stands out. -->
  <Button
    emphasis="primary"
    icon={action.icon}
    onclick={() => {
      // Over first: what is done may tell something itself.
      const { run } = action;
      onover();
      run();
    }}
  >
    {action.label}
  </Button>
  <span class="toast__close">
    {#if time !== undefined}
      <svg class="toast__ring" viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="12" r="11" pathLength="1" />
      </svg>
    {/if}
    <Button icon={X} size="small" label={closeLabel} onclick={onover} />
  </span>
</div>

<style>
  .toast {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    max-width: 100%;
    padding: var(--space-xs) var(--space-sm) var(--space-xs) var(--space-md);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    box-shadow: var(--toast-shadow);
    color: var(--color-text);
    font-size: var(--font-size-sm);
  }

  .toast__text {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .toast__close {
    position: relative;
    display: inline-flex;
    flex: none;
  }

  /* The ring lies over the edge of the button and lets the pointer through
     to it; it begins at the top and shrinks with the time left. */
  .toast__ring {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    transform: rotate(-90deg);
    pointer-events: none;
  }

  .toast__ring circle {
    fill: none;
    stroke: var(--color-text-muted);
    stroke-dasharray: 1;
    stroke-width: var(--toast-ring-width);
    animation: toast-time var(--toast-time) linear forwards;
  }

  .toast--held .toast__ring circle {
    animation-play-state: paused;
  }

  @keyframes toast-time {
    to {
      stroke-dashoffset: 1;
    }
  }
</style>
