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
  // | What happens                                     | Hint                                   |
  // | ------------------------------------------------ | -------------------------------------- |
  // | the pointer enters the control                   | shown after the pause for hovering     |
  // | the pointer moves from the control onto the hint | stays                                  |
  // | the pointer leaves control and hint              | gone, unless the keyboard focus is in it |
  // | the keyboard focus enters the control            | shown after the pause for focus        |
  // | a click puts the focus into the control          | not shown for the focus; gone once the pointer leaves |
  // | a click brings no focus, the keyboard focuses later | shown after the pause for focus     |
  // | pressed inside, let go outside, the keyboard focuses later | shown after the pause for focus |
  // | the focus leaves the control                     | gone, unless the pointer is on it      |
  // | pointer or focus leaves before the pause is over | never shown                            |
  // | Escape while it is shown                         | gone; the key goes no further          |
  // | Escape while it is not shown yet, or not at all  | the key goes on to the control         |
  // | any other key while it is shown or about to be   | gone; the key goes on to the control   |
  // | the control is disabled, the pointer enters      | shown: the pointer is caught around it |
  // | there is no room for it below the control        | shown above it                         |
  // | it would reach past the right edge of the window | moved left until it fits               |
  // | the page or an area around the control scrolls   | follows the control                    |
  // | a scrolled area ends below the control           | not cut off: it stands above every area |
  // | always                                           | the control is described by the hint   |
  //
  // The hint stands in the window itself (position: fixed), not in the
  // areas around the control: no area that scrolls cuts it off, and a hint
  // not shown takes no room there. Its place is measured each time it shows
  // and whenever anything scrolls or the window changes size while it does.
  // This holds only while no element around a hint sets `transform`,
  // `filter`, `contain`, `will-change` or `perspective`: such an element
  // becomes the frame a fixed element is placed in, and would cut the hint
  // off again.
  //
  // A disabled control takes no focus, so its hint cannot be reached with the
  // keyboard; it is reached with the pointer only. The text of the hint is
  // always there, only unseen, so that assistive technology reads it as the
  // description of the control as soon as the control is focused.
  import { type Snippet, untrack } from 'svelte';

  import { FOCUS_DELAY_TOKEN, HOVER_DELAY_TOKEN, millisecondsOf, placeHint } from './tooltip.ts';

  const {
    text,
    wide = false,
    atPointer = false,
    children,
  }: {
    text: string;
    /** The control fills the width it is given, as a text field does. */
    wide?: boolean;
    /**
     * The hint stands where the pointer is on the control, not at its left
     * edge: for a wide control such as a row, as hover texts of desktop
     * programs do. Shown by the keyboard, it stands at the left edge.
     */
    atPointer?: boolean;
    /** Draws the control; it is given the identifier of the hint to name in `aria-describedby`. */
    children: Snippet<[string]>;
  } = $props();

  const id = $props.id();

  let hovered = $state(false);
  // The focus is in the control, and it came from the keyboard.
  let focused = $state(false);
  // Closed by the user until pointer and focus have both left.
  let dismissed = $state(false);
  // Shown, once the pause is over.
  let visible = $state(false);
  // Where the hint stands in the window, and whether above its control.
  let place = $state<{ left: number; top: number; above: boolean }>();
  // A pointer was pressed inside: the focus that follows comes from a click.
  let pressed = false;
  let around = $state<HTMLElement>();
  let hint = $state<HTMLElement>();

  const wanted = $derived((hovered || focused) && !dismissed);

  // Shows the hint once the pause is over, and hides it at once when it is
  // no longer wanted. The pause is read from the style, where it is set.
  // A hint already shown stays as it is when the pointer joins the focus or
  // the other way round; only a hint about to appear waits.
  $effect(() => {
    if (!wanted || around === undefined) {
      visible = false;
      return;
    }
    if (untrack(() => visible)) {
      return;
    }
    const token = untrack(() => hovered) ? HOVER_DELAY_TOKEN : FOCUS_DELAY_TOKEN;
    const pause = millisecondsOf(getComputedStyle(around).getPropertyValue(token));
    const timer = setTimeout(() => {
      visible = true;
    }, pause);
    return () => {
      clearTimeout(timer);
    };
  });

  // Places a shown hint beside its control, and keeps it there while
  // anything scrolls or the window changes size. The gap to the control is
  // the margin of the hint, set in the style; the margin is taken off again,
  // since the place given is that of the hint's own box.
  $effect(() => {
    if (!visible || around === undefined || hint === undefined) {
      place = undefined;
      return;
    }
    const control = around;
    const shown = hint;
    const measure = (): void => {
      const gap = Number.parseFloat(getComputedStyle(shown).marginTop) || 0;
      const box = placeHint(
        control.getBoundingClientRect(),
        { width: shown.offsetWidth, height: shown.offsetHeight },
        gap,
        { width: window.innerWidth, height: window.innerHeight },
        atPointer && hovered ? pointerLeft : undefined,
      );
      place = { ...box, top: box.top - gap };
    };
    measure();
    window.addEventListener('scroll', measure, { capture: true, passive: true });
    window.addEventListener('resize', measure);
    return () => {
      window.removeEventListener('scroll', measure, { capture: true });
      window.removeEventListener('resize', measure);
    };
  });

  // Where the pointer is on the control, for a hint placed there.
  let pointerLeft = $state<number>();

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
  bind:this={around}
  class="tooltip"
  class:tooltip--wide={wide}
  onpointerenter={(event) => {
    hovered = true;
    pointerLeft = event.clientX;
  }}
  onpointermove={(event) => {
    // Followed only until the hint shows; then it stays where it stands.
    if (!visible) {
      pointerLeft = event.clientX;
    }
  }}
  onpointerleave={() => {
    hovered = false;
    // A press whose button is let go outside ends here as well.
    pressed = false;
    leave();
  }}
  onpointerdown={() => {
    pressed = true;
  }}
  onpointerup={() => {
    // The focus of a click comes when the button is pressed. A press that
    // brought none (a disabled control, the hint itself, a system that does
    // not focus buttons on a click) must not keep the next focus from the
    // keyboard from showing the hint.
    pressed = false;
  }}
  onfocusin={() => {
    // A click focuses the control as well; only a focus from the keyboard
    // shows the hint for as long as it stays.
    focused = !pressed;
    pressed = false;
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
    if (!wanted) {
      return;
    }
    const seen = visible;
    dismissed = true;
    if (seen && event.key === 'Escape') {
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
    class:tooltip__hint--shown={visible && place !== undefined}
    class:tooltip__hint--above={place?.above === true}
    style:left={place === undefined ? undefined : `${String(place.left)}px`}
    style:top={place === undefined ? undefined : `${String(place.top)}px`}
  >
    {text}
  </span>
</span>

<style>
  .tooltip {
    position: relative;
    display: inline-block;
    max-width: 100%;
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

  /* Hidden, a hint stands at the top left of the window, out of every
     area, until it is placed. */
  .tooltip__hint {
    position: fixed;
    top: 0;
    left: 0;
    z-index: var(--layer-tooltip);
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
    /* A line break in the text starts a new line: a title above its text. */
    white-space: pre-line;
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

  /* Above its control, the gap that the pointer crosses lies below the hint. */
  .tooltip__hint--above::before {
    top: 100%;
    bottom: auto;
  }

  .tooltip__hint--shown {
    visibility: visible;
  }
</style>
