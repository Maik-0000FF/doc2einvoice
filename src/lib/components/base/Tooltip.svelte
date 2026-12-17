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
  // | the pointer comes from a control whose hint was  | shown at once, but on a wide control   |
  // | just seen                                        |                                        |
  // | the pointer moves from the control onto the hint | stays                                  |
  // | the pointer leaves control and hint              | gone, unless the keyboard focus is in it |
  // | the keyboard focus enters the control, the       | shown after the pause for focus        |
  // | keyboard used last (focus.ts)                    |                                        |
  // | the focus is given to the control by a part that | not shown                              |
  // | closes, the pointer used last                    |                                        |
  // | the pointer is pressed on the control or the hint | gone, as in common programs, until    |
  // |                                                  | pointer and focus have both left: no  |
  // |                                                  | hint lies over the list or menu it opens |
  // | the control is clicked without a press before, as | the same                              |
  // | by assistive technology                          |                                        |
  // | a click puts the focus into the control          | not shown for the focus               |
  // | a click brings no focus, the keyboard focuses later | shown after the pause for focus     |
  // | pressed inside, let go outside, the keyboard focuses later | shown after the pause for focus |
  // | the focus leaves the control                     | gone, unless the pointer is on it      |
  // | pointer or focus leaves before the pause is over | never shown                            |
  // | Escape while it is shown                         | gone; the key goes no further          |
  // | Escape while it is not shown yet, or not at all  | the key goes on to the control         |
  // | any other key while it is shown or about to be   | gone; the key goes on to the control   |
  // | the control is disabled, the pointer enters      | shown: the pointer is caught around it |
  // | `quiet` set, whatever happens                    | not shown; gone at once if shown       |
  // | a menu or the options of a list open as the      | not shown; shown when pointer or focus |
  // | pause ends                                       | come again after it closed             |
  // | there is no room, it would reach past the window, | as every box over the content          |
  // | the page scrolls, an area ends below the control | (Overlay.svelte)                       |
  // | always                                           | the control is described by the hint   |
  //
  // A disabled control takes no focus, so its hint cannot be reached with the
  // keyboard; it is reached with the pointer only. The text of the hint is
  // always there, only unseen, so that assistive technology reads it as the
  // description of the control as soon as the control is focused.
  import { type Snippet, untrack } from 'svelte';

  import { millisecondsOf } from '#lib/styles/time.ts';

  import HintCard from './HintCard.svelte';
  import Key from './Key.svelte';
  import Overlay from './Overlay.svelte';
  import { keyboardInUse } from './focus.ts';
  import { type Hint, partsOf } from './hint.ts';
  import { somethingCovers } from './overlay.ts';
  import {
    FOCUS_DELAY_TOKEN,
    GRACE_TOKEN,
    hintLeft,
    hintsForgotten,
    HOVER_DELAY_TOKEN,
    hoverPause,
  } from './tooltip.ts';
  import { KEY } from './keys.ts';

  const {
    text,
    wide = false,
    atPointer = false,
    quiet = false,
    id: given,
    children,
  }: {
    /** What it says: a text, or its parts, as of a card (hint.ts). */
    text: Hint;
    /** The control fills the width it is given, as a text field does. */
    wide?: boolean;
    /**
     * The hint stands where the pointer is on the control, not at its left
     * edge: for a wide control such as a row, as hover texts of desktop
     * programs do. Shown by the keyboard, it stands at the left edge.
     */
    atPointer?: boolean;
    /**
     * Not shown while set, as on a mark whose help is open and says it
     * already: a hint on top would say it twice.
     */
    quiet?: boolean;
    /**
     * The identifier of the hint, where an element outside the control names
     * it in `aria-describedby`, as a row of a tree whose label alone shows it.
     */
    id?: string | undefined;
    /** Draws the control; it is given the identifier of the hint to name in `aria-describedby`. */
    children: Snippet<[string]>;
  } = $props();

  const parts = $derived(partsOf(text));

  const ownId = $props.id();
  const id = $derived(given ?? ownId);

  let hovered = $state(false);
  // The focus is in the control, and it came from the keyboard.
  let focused = $state(false);
  // Closed by the user until pointer and focus have both left.
  let dismissed = $state(false);
  // Shown, once the pause is over.
  let visible = $state(false);
  // A pointer was pressed inside: the focus that follows comes from a click.
  let pressed = false;
  let around = $state<HTMLElement>();

  const wanted = $derived((hovered || focused) && !dismissed && !quiet);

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
    const style = getComputedStyle(around);
    const time = (token: string): number => millisecondsOf(style.getPropertyValue(token));
    const pause = untrack(() => hovered)
      ? hoverPause(Date.now(), time(HOVER_DELAY_TOKEN), time(GRACE_TOKEN), wide)
      : time(FOCUS_DELAY_TOKEN);
    const timer = setTimeout(() => {
      // No hint over an open menu or list: it shows once pointer or focus
      // come to its control again after that is closed.
      if (!somethingCovers()) {
        visible = true;
      }
    }, pause);
    return () => {
      clearTimeout(timer);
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
    if (visible) {
      hintLeft(Date.now());
    }
    hovered = false;
    // A press whose button is let go outside ends here as well.
    pressed = false;
    leave();
  }}
  onpointerdown={() => {
    hintsForgotten();
    pressed = true;
    dismissed = true;
  }}
  onpointerup={() => {
    // The focus of a click comes when the button is pressed. A press that
    // brought none (a disabled control, the hint itself, a system that does
    // not focus buttons on a click) must not keep the next focus from the
    // keyboard from showing the hint.
    pressed = false;
  }}
  onfocusin={() => {
    // A click focuses the control as well, and so does a part that gives the
    // focus back as it closes; only a focus while the keyboard is in use
    // shows the hint for as long as it stays (focus.ts).
    focused = !pressed && keyboardInUse();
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
  onclickcapture={() => {
    // A click of assistive technology comes without a press. Clicked while
    // nothing wants the hint, nothing is closed: no leaving would follow
    // that lets the hint show again.
    if (wanted) {
      dismissed = true;
    }
  }}
  onkeydowncapture={(event) => {
    if (!wanted) {
      return;
    }
    const seen = visible;
    dismissed = true;
    if (seen && event.key === KEY.Escape) {
      event.preventDefault();
      event.stopPropagation();
    }
  }}
>
  {@render children(id)}
  <Overlay
    kind="tooltip"
    tag="span"
    open={visible}
    keep
    anchor={around}
    align={atPointer && hovered && pointerLeft !== undefined ? { at: pointerLeft } : 'start'}
    id={parts.name === undefined ? id : undefined}
    role="tooltip"
  >
    {#if parts.name !== undefined}
      <HintCard {...parts} {id} />
    {:else}
      <!-- One line, as a break in a text starts a new line here. -->
      <!-- prettier-ignore -->
      <span>{parts.keys === undefined ? parts.text : `${parts.text} `}{#if parts.keys !== undefined}<Key keys={parts.keys} />{/if}</span>
    {/if}
  </Overlay>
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

  /* A disabled control lets the pointer through to this element, which
     shows the hint: set in states.css with the other states. */
</style>
