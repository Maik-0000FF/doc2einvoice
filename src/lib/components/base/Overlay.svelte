<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one box over the content: the list of a menu, a hint, a help popover.
  // Each of them is this element, so how such a box looks, on which layer it
  // lies, where it stands beside the element it belongs to (its anchor) and
  // what closes it are set here and nowhere else. What it holds, and what
  // the keys do inside it, are its owner's.
  //
  // | What happens                                     | The box                                  |
  // | ------------------------------------------------ | ---------------------------------------- |
  // | `open` and an anchor                             | placed beside the anchor, then shown     |
  // | open, not yet placed                             | transparent, so that it never flashes at |
  // |                                                  | 0, 0; what is in it can take the focus   |
  // | no room for it below the anchor                  | shown above it                           |
  // | it would reach past the right edge of the window | moved left until it fits                 |
  // | the page or an area around the anchor scrolls    | follows the anchor                       |
  // | a scrolled area ends below the anchor            | not cut off: it stands in the window     |
  // | the window, the box or its anchor change size     | placed again                             |
  // | it fits neither below nor above                  | on the side with more room, cut to that  |
  // |                                                  | room; a menu or popover scrolls within   |
  // | closed, `keep` set                               | stays in the document, unseen            |
  // | closed, `keep` not set                           | not in the document                      |
  // | open, `onclose` given                            | closes as closeOnLeave says (overlay.ts) |
  // | open, `onclose` given, `escape` not set          | Escape is left to the owner              |
  // | closed                                           | nothing is watched                       |
  //
  // The box stands in the window itself (position: fixed), not in the areas
  // around its anchor: no area that scrolls cuts it off. This holds only
  // while no element around it sets `transform`, `filter`, `contain`,
  // `will-change` or `perspective`: such an element becomes the frame a
  // fixed element is placed in, and would cut it off again. Its gap to the
  // anchor is its top margin, set in the style for each kind.
  import type { Snippet } from 'svelte';
  import type { HTMLAttributes } from 'svelte/elements';

  import { type Align, type Closing, closeOnLeave, type Placed, placeOver } from './overlay.ts';
  import { scrollArea } from './scroll-area.ts';

  let {
    kind,
    open,
    anchor,
    align = 'start',
    keep = false,
    around,
    onclose,
    escape = true,
    tag = 'div',
    element = $bindable(),
    children,
    ...rest
  }: {
    /** What it is: which layer it lies on, and how it looks. */
    kind: 'menu' | 'popover' | 'tooltip';
    open: boolean;
    /** The element it stands beside. */
    anchor: HTMLElement | undefined;
    align?: Align;
    /** Stays in the document while closed, as a hint whose text describes its control. */
    keep?: boolean;
    /** Holds the anchor and the box: what happens inside keeps the box open. */
    around?: HTMLElement | undefined;
    /** Told when the user turns away from the open box; without it, nothing closes it here. */
    onclose?: ((closing: Closing) => void) | undefined;
    /** Escape closes it; unset where the owner reads the keys itself, as a menu does. */
    escape?: boolean;
    /** The element it is: a list for a menu, inline for a hint inside a line. */
    tag?: 'div' | 'span' | 'ul';
    element?: HTMLElement | undefined;
    children: Snippet;
  } & Omit<HTMLAttributes<HTMLElement>, 'children' | 'class' | 'style' | 'onclose'> = $props();

  let place = $state<Placed>();

  // Places the open box beside its anchor, and again whenever anything
  // scrolls, the window changes size, or the box or its anchor do, as a box
  // whose list is filtered while it is open. The place given is that of the
  // box without its margin, the gap, so the margin is taken off again. Where
  // the box fits on neither side, it is cut to the room on its side and
  // scrolls within; its own height is measured with that cut taken off, so
  // that a cut never decides the next one.
  $effect(() => {
    const box = element;
    if (!open || anchor === undefined || box === undefined) {
      place = undefined;
      return;
    }
    const to = anchor;
    const measure = (): void => {
      box.style.maxHeight = '';
      const gap = Number.parseFloat(getComputedStyle(box).marginTop) || 0;
      const own = { width: box.offsetWidth, height: box.offsetHeight };
      const placed = placeOver(
        to.getBoundingClientRect(),
        own,
        gap,
        { width: window.innerWidth, height: window.innerHeight },
        align,
      );
      box.style.maxHeight = placed.height < own.height ? `${String(placed.height)}px` : '';
      place = { ...placed, top: placed.top - gap };
    };
    measure();
    // Not every document has it (the one of the tests does not); there the
    // box is placed on the other occasions only.
    const sizes = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(measure);
    sizes?.observe(box);
    sizes?.observe(to);
    window.addEventListener('scroll', measure, { capture: true, passive: true });
    window.addEventListener('resize', measure);
    return () => {
      sizes?.disconnect();
      window.removeEventListener('scroll', measure, { capture: true });
      window.removeEventListener('resize', measure);
    };
  });

  // Watches, while it is open, for the user turning away from it.
  $effect(() => {
    if (!open || around === undefined || onclose === undefined) {
      return;
    }
    return closeOnLeave(around, onclose, escape);
  });
</script>

{#if open || keep}
  <svelte:element
    this={tag}
    bind:this={element}
    {...rest}
    {@attach kind === 'tooltip' ? undefined : scrollArea('y')}
    class="overlay overlay--{kind}"
    class:overlay--open={open}
    class:overlay--shown={open && place !== undefined}
    class:overlay--above={place?.above === true}
    style:left={place === undefined ? undefined : `${String(place.left)}px`}
    style:top={place === undefined ? undefined : `${String(place.top)}px`}
  >
    {@render children()}
  </svelte:element>
{/if}

<style>
  /* Unseen, a box stands at the top left of the window, out of every area,
     until it is placed. */
  .overlay {
    position: fixed;
    top: 0;
    left: 0;
    box-sizing: border-box;
    margin: 0;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    color: var(--color-text);
    list-style: none;
    visibility: hidden;
  }

  /* Open but not yet placed, it is not seen and not hit, yet what is in it
     can take the focus, as the first entry of a menu does at once. */
  .overlay--open {
    visibility: visible;
    opacity: 0;
    pointer-events: none;
  }

  .overlay--shown {
    opacity: 1;
    pointer-events: auto;
  }

  .overlay--menu {
    z-index: var(--layer-menu);
    min-width: var(--menu-min-width);
    max-height: var(--menu-max-height);
    margin-top: var(--space-xxs);
    padding: var(--space-xs) 0;
    box-shadow: var(--menu-shadow);
  }

  .overlay--popover {
    z-index: var(--layer-popover);
    width: max-content;
    max-width: var(--popover-width);
    margin-top: var(--space-xs);
    padding: var(--space-sm) var(--space-md);
    box-shadow: var(--popover-shadow);
  }

  .overlay--tooltip {
    z-index: var(--layer-tooltip);
    width: max-content;
    max-width: var(--tooltip-width);
    margin-top: var(--space-xs);
    padding: var(--space-xs) var(--space-sm);
    box-shadow: var(--tooltip-shadow);
    font-size: var(--font-size-sm);
    font-weight: var(--font-weight-regular);
    text-align: left;
    /* A line break in the text starts a new line: a title above its text. */
    white-space: pre-line;
  }

  /* The gap above a hint belongs to it, so that the pointer crosses no
     empty space on its way from the control onto the hint. */
  .overlay--tooltip::before {
    position: absolute;
    right: 0;
    bottom: 100%;
    left: 0;
    height: var(--space-xs);
    content: '';
  }

  /* Above its control, the gap that the pointer crosses lies below the hint. */
  .overlay--tooltip.overlay--above::before {
    top: 100%;
    bottom: auto;
  }
</style>
