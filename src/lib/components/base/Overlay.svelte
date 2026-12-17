<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one box over the content: the list of a menu, the options of a
  // choice list, a hint, a help popover.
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
  // | the options of a choice list                     | at least as wide as their list           |
  // | the page or an area around the anchor scrolls    | follows the anchor                       |
  // | its anchor, or `seen`, scrolled out of what the  | closes where `onclose` is given, the     |
  // | areas around it show                             | focus in it back without scrolling; else |
  // |                                                  | not shown until the anchor is seen again |
  // | the wheel turned or a swipe behind an open menu  | closes, the focus staying where it is;   |
  // | or the options of a list, with `onclose`         | the program scrolling does not close it  |
  // | its content scrolls                              | stays where it stands; the content keeps |
  // |                                                  | where it was scrolled to                 |
  // | its content is scrolled past its end             | nothing behind it scrolls on             |
  // | a scrolled area ends below the anchor            | not cut off: it stands in the window     |
  // | the window, the frame or its anchor change size  | placed again                             |
  // | a menu or popover fits neither below nor above   | on the side with more room, cut to that  |
  // |                                                  | room; its content scrolls within         |
  // | a hint fits neither below nor above              | on the side with more room, never cut    |
  // | `beside`                                         | beside its anchor (placeBeside), cut to  |
  // |                                                  | the window and scrolling within          |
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
  //
  // It is two elements: the frame outside, which stands in the window, is
  // framed and cut; and the element of its owner inside, which holds the
  // content and scrolls. The bar of an area that scrolls is placed in the
  // element around the area (scroll-area.ts), so it is the frame, and moves
  // with it.
  import type { Snippet } from 'svelte';
  import type { HTMLAttributes } from 'svelte/elements';

  import {
    type Align,
    clipsAround,
    type Closing,
    closeOnLeave,
    COVERING_ATTRIBUTE,
    inSight,
    type Placed,
    placeBeside,
    roomierSide,
    type Side,
    placeOver,
    SCROLLED_BY_USER,
  } from './overlay.ts';
  import { scrollArea } from './scroll-area.ts';

  let {
    kind,
    open,
    anchor,
    seen,
    align = 'start',
    beside = false,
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
    kind: 'menu' | 'list' | 'popover' | 'tooltip';
    open: boolean;
    /** The element it stands beside. */
    anchor: HTMLElement | undefined;
    /**
     * The element that has to be seen for the box to stay, where that is not
     * the anchor: the mark a help was opened at, beside the field it stands
     * at. The anchor by default.
     */
    seen?: HTMLElement | undefined;
    align?: Align;
    /**
     * It stands beside its anchor, as a submenu beside its entry, not below
     * it: on the right where it fits; with `roomier`, as a menu of several
     * levels needs, at the side with more room. One within another that
     * stands beside goes on to the same side, so that it does not come to
     * lie over the list it was opened from.
     */
    beside?: boolean | 'roomier';
    /** Stays in the document while closed, as a hint whose text describes its control. */
    keep?: boolean;
    /** Holds the anchor and the box: what happens inside keeps the box open. */
    around?: HTMLElement | undefined;
    /** Told when the user turns away from the open box; without it, nothing closes it here. */
    onclose?: ((closing: Closing) => void) | undefined;
    /** Escape closes it; unset where the owner reads the keys itself, as a menu does. */
    escape?: boolean;
    /**
     * The element inside that holds the content: a list for a menu, inline
     * for a hint inside a line.
     */
    tag?: 'div' | 'span' | 'ul';
    /** That element; what is given beside the props (role, name, attachments) goes on it. */
    element?: HTMLElement | undefined;
    children: Snippet;
  } & Omit<
    HTMLAttributes<HTMLElement>,
    // A hint of the system is never shown: the program draws its own.
    'children' | 'class' | 'style' | 'onclose' | 'title'
  > = $props();

  let place = $state<Placed>();
  // The side of its anchor it stands at, for one within it to go on there.
  let side = $state<Side>();
  // The frame outside, which stands in the window.
  let frame = $state<HTMLElement>();
  // A hint is never cut: it has no bar to scroll with, and its text is short.
  const cuts = $derived(kind !== 'tooltip');

  // Places the open frame beside its anchor, and again whenever anything
  // scrolls, the window changes size, or the frame or its anchor do, as a
  // box whose list is filtered while it is open. The place given is that of
  // the frame without its margin, the gap, so the margin is taken off again.
  // Where a frame that cuts fits on neither side, it is cut to the room on
  // its side and its content scrolls; its own height is measured with that
  // cut taken off, so that a cut never decides the next one.
  $effect(() => {
    const box = frame;
    if (!open || anchor === undefined || box === undefined) {
      place = undefined;
      return;
    }
    const to = anchor;
    const seenBy = seen;
    const cut = cuts;
    const fits = kind === 'list';
    const measure = (): void => {
      // The cut is taken off to measure the frame's own height; the content
      // keeps where it was scrolled to, which the browser would otherwise
      // reset while nothing is cut.
      // The content is gone once the box closes, while a last report of a
      // change of size may still come; then there is nothing to keep.
      const content: HTMLElement | null | undefined = element;
      const scrolled = content instanceof HTMLElement ? content.scrollTop : 0;
      box.style.maxHeight = '';
      if (fits) {
        box.style.minWidth = `${String(to.offsetWidth)}px`;
      }
      const gap = Number.parseFloat(getComputedStyle(box).marginTop) || 0;
      const own = { width: box.offsetWidth, height: box.offsetHeight };
      const anchorBox = to.getBoundingClientRect();
      const shown = { width: window.innerWidth, height: window.innerHeight };
      // An anchor scrolled out of what the areas around it show has nothing
      // beside it to stand at: a box that can be closed closes, a hint is
      // not shown until its anchor is seen again.
      const watched = seenBy ?? to;
      if (!inSight(watched.getBoundingClientRect(), clipsAround(watched), shown)) {
        place = undefined;
        // The focus in the box goes back, where it would else be left on
        // nothing as the box goes.
        const held = document.activeElement instanceof Node && box.contains(document.activeElement);
        onclose?.({ why: 'out-of-sight', back: held });
        return;
      }
      const around = box.parentElement?.closest<HTMLElement>('[data-side]')?.dataset['side'];
      const first: Side =
        around === 'left' || around === 'right'
          ? around
          : beside === 'roomier'
            ? roomierSide(anchorBox, shown)
            : 'right';
      const placed = beside
        ? placeBeside(anchorBox, own, shown, first)
        : placeOver(anchorBox, own, gap, shown, align);
      if (cut && placed.height < own.height) {
        box.style.maxHeight = `${String(placed.height)}px`;
      }
      if (content instanceof HTMLElement) {
        content.scrollTop = scrolled;
      }
      side = placed.left < anchorBox.left ? 'left' : 'right';
      place = { ...placed, top: placed.top - gap };
    };
    // Scrolling within the frame moves nothing it stands beside, and every
    // other scrolling moves the frame along with its anchor. The user
    // turning the wheel or swiping behind an open menu or list closes it
    // instead, as in common programs; scrolling by the program itself, such
    // as a view that keeps its page, does not.
    const outside = (event: Event): boolean =>
      !(event.target instanceof Node && box.contains(event.target));
    const onscroll = (event: Event): void => {
      if (outside(event)) {
        measure();
      }
    };
    const closes = kind === 'menu' || kind === 'list' ? onclose : undefined;
    const onturn = (event: Event): void => {
      if (closes !== undefined && outside(event)) {
        closes({ why: 'scrolled', back: false });
      }
    };

    measure();
    // Not every document has it (the one of the tests does not); there the
    // frame is placed on the other occasions only.
    const sizes = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(measure);
    sizes?.observe(box);
    sizes?.observe(to);
    window.addEventListener('scroll', onscroll, { capture: true, passive: true });
    window.addEventListener('resize', measure);
    for (const turn of SCROLLED_BY_USER) {
      window.addEventListener(turn, onturn, { capture: true, passive: true });
    }
    return () => {
      sizes?.disconnect();
      window.removeEventListener('scroll', onscroll, { capture: true });
      window.removeEventListener('resize', measure);
      for (const turn of SCROLLED_BY_USER) {
        window.removeEventListener(turn, onturn, { capture: true });
      }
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
  <!-- Inside a line, as a hint is, the frame is inline as well. -->
  <svelte:element
    this={kind === 'tooltip' ? 'span' : 'div'}
    bind:this={frame}
    class="overlay overlay--{kind}"
    class:overlay--open={open}
    class:overlay--shown={open && place !== undefined}
    {...{ [COVERING_ATTRIBUTE]: open && (kind === 'menu' || kind === 'list') ? '' : undefined }}
    class:overlay--above={place?.above === true}
    class:overlay--beside={beside}
    data-side={beside ? side : undefined}
    style:left={place === undefined ? undefined : `${String(place.left)}px`}
    style:top={place === undefined ? undefined : `${String(place.top)}px`}
  >
    <svelte:element
      this={tag}
      bind:this={element}
      {...rest}
      {@attach cuts ? scrollArea('y') : undefined}
      class="overlay__content overlay__content--{kind}"
    >
      {@render children()}
    </svelte:element>
  </svelte:element>
{/if}

<style>
  /* Unseen, a frame stands at the top left of the window, out of every
     area, until it is placed. Its content takes the height it is given and
     no more, so that a frame cut short lets its content scroll. */
  .overlay {
    position: fixed;
    top: 0;
    left: 0;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    margin: 0;
    border: var(--overlay-border);
    border-radius: var(--overlay-radius);
    background: var(--color-surface);
    color: var(--color-text);
    /* Its text wraps, also where what it belongs to keeps to one line. */
    white-space: normal;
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

  /* The content is the frame its rows are measured in: a row's offsetTop
     counts from the top of the list, in the same terms as its scrolling. */
  .overlay__content {
    position: relative;
    display: block;
    flex: 1 1 auto;
    min-height: 0;
    margin: 0;
    list-style: none;
    /* Scrolling within keeps to the box, also at its ends, as in the lists
       and menus of common programs: nothing behind it scrolls on. */
    overscroll-behavior: contain;
  }

  .overlay--menu {
    z-index: var(--layer-menu);
    min-width: var(--menu-list-least, var(--menu-min-width));
    /* Both set by a menu that is searched or has several levels
       (Menu.svelte), none else. */
    max-width: var(--menu-list-width, none);
    margin-top: var(--overlay-menu-margin-top);
    box-shadow: var(--menu-shadow);
  }

  /* Beside its anchor, as a submenu: no gap, its edge at the anchor's. It
     lies beside or over another menu of the same ground, so its frame and its
     shadow set it off more strongly than one over the content. */
  .overlay--beside {
    margin-top: 0;
    border-color: var(--color-control-border);
    box-shadow: var(--submenu-shadow);
  }

  .overlay__content--menu,
  .overlay__content--list {
    padding: var(--overlay-content-menu-padding);
  }

  /* Set by a menu whose submenus have their name on top (Menu.svelte): what
     comes into view stands below it. */
  .overlay__content--menu {
    scroll-padding-top: var(--menu-title-height, 0);
  }

  /* The options of a choice list: as a menu, and as wide as their list at
     least, which is set where the box is placed. */
  .overlay--list {
    z-index: var(--layer-menu);
    margin-top: var(--overlay-list-margin-top);
    box-shadow: var(--menu-shadow);
  }

  .overlay--popover {
    z-index: var(--layer-popover);
    width: max-content;
    max-width: var(--popover-width);
    margin-top: var(--overlay-popover-margin-top);
    box-shadow: var(--popover-shadow);
  }

  .overlay__content--popover {
    padding: var(--overlay-content-popover-padding);
  }

  .overlay--tooltip {
    z-index: var(--layer-tooltip);
    width: max-content;
    max-width: min(var(--tooltip-width), 100vw);
    margin-top: var(--overlay-tooltip-margin-top);
    box-shadow: var(--tooltip-shadow);
  }

  /* It fades in, and goes at once; where the system asks for less motion it
     is there at once as well. */
  @media (prefers-reduced-motion: no-preference) {
    .overlay--tooltip.overlay--shown {
      transition: opacity var(--tooltip-fade);
    }
  }

  .overlay__content--tooltip {
    padding: var(--tooltip-padding);
    font-size: var(--tooltip-font-size);
    line-height: var(--tooltip-line-height);
    font-weight: var(--overlay-content-tooltip-font-weight);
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
    height: var(--tooltip-bridge-height);
    content: '';
  }

  /* Above its control, the gap that the pointer crosses lies below the hint. */
  .overlay--tooltip.overlay--above::before {
    top: 100%;
    bottom: auto;
  }
</style>
