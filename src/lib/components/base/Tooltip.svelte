<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one hint of the interface: a short text that explains a control, shown
  // while the pointer is on it or the keyboard focus is in it. Every hint is
  // this element, so how it looks, when it appears and how it goes away are
  // set here and nowhere else. The attribute `title` is not used for hints:
  // it does not appear on keyboard focus, and the system decides how it looks
  // and when it shows.
  //
  // | What happens                                   | Hint                                 |
  // | ---------------------------------------------- | ------------------------------------ |
  // | the pointer enters the control                 | shown after the pause for hovering   |
  // | the pointer moves from the control onto the hint | stays                              |
  // | the pointer leaves control and hint            | gone, unless the focus is inside     |
  // | the focus enters the control                   | shown after the pause for focus      |
  // | the focus leaves the control                   | gone, unless the pointer is on it    |
  // | Escape while it is shown                       | gone; the key goes no further        |
  // | Escape while it is not shown                   | the key goes on to the control       |
  // | any other key while it is shown                | gone; the key goes on to the control |
  // | the control is disabled, the pointer enters    | shown: the pointer is caught around it |
  // | always                                         | the control is described by the hint |
  //
  // A disabled control takes no focus, so its hint cannot be reached with the
  // keyboard; it is reached with the pointer only.
  import type { Snippet } from 'svelte';

  const {
    text,
    wide = false,
    children,
  }: {
    text: string;
    /** The control fills the width it is given, as a text field does. */
    wide?: boolean;
    /** Draws the control; it is given the identifier of the hint to name in `aria-describedby`. */
    children: Snippet<[string]>;
  } = $props();

  const id = $props.id();

  let hovered = $state(false);
  let focused = $state(false);
  // Closed by the user until pointer and focus have both left.
  let dismissed = $state(false);
  // How far the hint is moved to the left, so that it stays inside the window.
  let shift = $state(0);
  let hint = $state<HTMLElement>();

  const shown = $derived((hovered || focused) && !dismissed);

  // Moves a shown hint back inside the window where it would reach past its
  // right edge. It is measured where it is laid out without a shift.
  $effect(() => {
    if (!shown || hint === undefined) {
      shift = 0;
      return;
    }
    const overflow = hint.getBoundingClientRect().right + shift - window.innerWidth;
    shift = Math.max(0, overflow);
  });

  function leave(): void {
    if (!hovered && !focused) {
      dismissed = false;
    }
  }
</script>

<!-- The handlers only follow pointer, focus and keys of the control inside;
     the control itself is the element the user operates. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<span
  class="tooltip"
  class:tooltip--wide={wide}
  onpointerenter={() => {
    hovered = true;
  }}
  onpointerleave={() => {
    hovered = false;
    leave();
  }}
  onfocusin={() => {
    focused = true;
  }}
  onfocusout={(event) => {
    const to = event.relatedTarget;
    if (to instanceof Node && event.currentTarget.contains(to)) {
      return;
    }
    focused = false;
    leave();
  }}
  onkeydowncapture={(event) => {
    if (!shown) {
      return;
    }
    dismissed = true;
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
    }
  }}
>
  {@render children(id)}
  <span
    bind:this={hint}
    {id}
    role="tooltip"
    class="tooltip__hint"
    class:tooltip__hint--shown={shown}
    class:tooltip__hint--by-focus={focused && !hovered}
    style:translate={shift === 0 ? undefined : `-${String(shift)}px 0`}
  >
    {text}
  </span>
</span>

<style>
  .tooltip {
    position: relative;
    display: inline-block;
  }

  .tooltip--wide {
    display: block;
  }

  /* A disabled control lets the pointer through to the element around it,
     which shows the hint. */
  .tooltip :global(:disabled) {
    pointer-events: none;
  }

  .tooltip:has(:global(:disabled)) {
    cursor: not-allowed;
  }

  .tooltip__hint {
    position: absolute;
    top: 100%;
    left: 0;
    z-index: var(--tooltip-layer);
    box-sizing: border-box;
    width: max-content;
    max-width: var(--tooltip-width);
    margin-top: var(--space-xs);
    padding: var(--space-xs) var(--space-sm);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    box-shadow: var(--tooltip-shadow);
    color: var(--color-text);
    font-size: var(--font-size-sm);
    font-weight: var(--font-weight-regular);
    text-align: left;
    white-space: normal;
    visibility: hidden;
  }

  /* The gap above the hint belongs to it, so that the pointer crosses no
     empty space on its way from the control onto the hint. */
  .tooltip__hint::before {
    position: absolute;
    right: 0;
    bottom: 100%;
    left: 0;
    height: var(--space-xs);
    content: '';
  }

  .tooltip__hint--shown {
    visibility: visible;
    transition: visibility 0s var(--tooltip-delay-hover);
  }

  .tooltip__hint--shown.tooltip__hint--by-focus {
    transition-delay: var(--tooltip-delay-focus);
  }
</style>
