<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one place of two panes in the interface (dock.ts): the main pane, and
  // one beside it at any of its four sides, with the gutter between them. A
  // pane is dragged by its title row to an edge; while it is, the place it
  // would take is shown in the accent, and its name beside the pointer, as
  // the model previews a panel. Either pane folds to a strip at its edge. The
  // owner keeps where they stand and their shares, and is told what the user
  // folds with room; each dock holds its own folding (dock.ts `foldStep`).
  //
  // | What happens                                   | Afterwards                     |
  // | ---------------------------------------------- | ------------------------------ |
  // | a title row pressed and moved 6 px             | the drag begins; the preview   |
  // |                                                | at the edge the pointer is     |
  // |                                                | near (dock.ts `edgeAt`)        |
  // | let go near an edge                            | the pane at that edge          |
  // |                                                | (`onplace`), unless it is      |
  // |                                                | there already                  |
  // | let go over its title row or in the middle     | as before                      |
  // | Escape while dragged, the window loses the     | as before                      |
  // | focus, the pointer lost                        |                                |
  // | a press on a button in the title row           | the button's own, no drag      |
  // | a pane folded (`fold`)                         | a strip; the other opens       |
  // |                                                | (`foldStep`); the focus on the |
  // |                                                | strip                          |
  // | the strip pressed                              | the pane opens, the focus into |
  // |                                                | it                             |
  // | the gutter moved and set                       | the share kept (`onshare`)     |
  // | too little room for both and nothing folded    | the pane beside stands as a    |
  // |                                                | strip (`room` false); it opens |
  // |                                                | again once there is room       |
  // | one opened where both do not fit               | the other folds in its place   |
  // | no pane beside                                 | the main pane fills the place; |
  // |                                                | it is not moved or folded      |
  // |                                                | (`movable` false)              |
  //
  // The panes stand in the document as they are seen, so that the keys and
  // assistive technology go through them in that order. Where they change
  // places, each is moved, not put up again, and gets back where it was
  // scrolled and the focus, which moving takes. A pane folded stays, unseen
  // and as large as it was, so that a view that fits its pages to its width
  // keeps them.
  import { tick, untrack, type Snippet } from 'svelte';
  import type { Attachment } from 'svelte/attachments';

  import { focusWindowPart } from './focus.ts';
  import { KEY } from './keys.ts';
  import { MAIN_BUTTON } from './pointer.ts';
  import Splitter from './Splitter.svelte';
  import Tooltip from './Tooltip.svelte';
  import {
    asideFirst,
    axisOf,
    type DockAxis,
    type DockedPane,
    type DockEdge,
    type DockFold,
    type DockPane,
    dragStarted,
    dropBox,
    effectiveFold,
    edgeAt,
    edgeOf,
    type FoldEvent,
    type FoldState,
    foldStep,
    placeFor,
  } from './dock.ts';
  import type { ScreenBox } from './overlay.ts';
  import { paneFits, pixelsOf } from './split.ts';

  let {
    main,
    aside,
    place,
    shares,
    homes,
    initial,
    least,
    names,
    unfold,
    split,
    room = $bindable(true),
    asideOpen = $bindable(true),
    onplace,
    onshare,
    onkeep,
  }: {
    /** The main pane, given how it stands. */
    main: Snippet<[DockedPane]>;
    /** The pane beside it; none where it is not shown. */
    aside?: Snippet<[DockedPane]> | undefined;
    /** The edge the pane beside stands at. */
    place: DockEdge;
    /** The share of the pane beside in the length both take, by the way they stand. */
    shares: Readonly<Record<DockAxis, number>>;
    /** The shares a double click on the gutter puts back. */
    homes: Readonly<Record<DockAxis, number>>;
    /**
     * Which pane folded the dock starts with; afterwards each dock holds its
     * own folding.
     */
    initial: DockFold;
    /**
     * The least width and height of each pane, as lengths of CSS in px,
     * such as a token: the gutter and the room for both are measured by them.
     */
    least: Readonly<Record<DockPane, Readonly<Record<DockAxis, string>>>>;
    /** The names of the panes, on their strips and beside the pointer. */
    names: Readonly<Record<DockPane, string>>;
    /** What a strip does, as its hint says. */
    unfold: string;
    /** The name of the gutter for assistive technology. */
    split: string;
    /**
     * Whether both panes find room open side by side: reported, so that the
     * owner may say why the pane beside stands folded.
     */
    room?: boolean;
    /** Whether the pane beside stands open, not as a strip: reported. */
    asideOpen?: boolean;
    onplace: (place: DockEdge) => void;
    onshare: (axis: DockAxis, share: number) => void;
    /** Told what the user folds with room for both, to start the next with. */
    onkeep: (kept: DockFold) => void;
  } = $props();

  /** The token of the length of the gutter, read where the panes stand. */
  const GUTTER = '--split-gutter';
  /** The least lengths of the two panes along the way they stand, set below. */
  const MAIN_LEAST = '--dock-main-least';
  const ASIDE_LEAST = '--dock-aside-least';
  /** The token of how far the name of the pane dragged stands off the pointer. */
  const BADGE_OFFSET = '--dock-badge-offset';
  /** What the keys reach first in a pane opened from its strip. */
  const FOCUSABLE = 'button:not(:disabled), input, select, textarea, [tabindex="0"]';
  /** What a press in a title row leaves to itself instead of dragging. */
  const INTERACTIVE = 'button, input, select, textarea, a';
  /** The panes as they are seen: by the place first, then the other. */
  const ORDERS: Readonly<Record<'asideFirst' | 'mainFirst', readonly DockPane[]>> = {
    asideFirst: ['aside', 'main'],
    mainFirst: ['main', 'aside'],
  };
  /** The main pane alone, where the other is not shown. */
  const MAIN_ALONE: readonly DockPane[] = ['main'];

  let root = $state<HTMLElement>();
  // A pane taken down is null, as `bind:this` leaves it.
  const panes: Partial<Record<DockPane, HTMLElement | null>> = $state({});
  const strips: Partial<Record<DockPane, HTMLElement>> = $state({});
  let gutter = $state<{ hasFocus: () => boolean }>();
  /** The size of a pane in pixels. */
  interface PaneSize {
    readonly width: number;
    readonly height: number;
  }
  // The size a pane had as it was folded, which it keeps unseen.
  const frozen: Partial<Record<DockPane, PaneSize | undefined>> = $state({});
  // The size each pane last had open with room for both: a pane the room
  // folds is already squeezed once the change is seen, so it keeps this one.
  const roomy: Partial<Record<DockPane, PaneSize>> = {};

  const axis = $derived(axisOf(place));
  const order = $derived(ORDERS[asideFirst(place) ? 'asideFirst' : 'mainFirst']);
  // Whether both panes fit open, as last measured; the owner is told.
  let fits = $state(true);
  $effect(() => {
    room = fits;
  });
  // The pane beside stands wherever the owner gives one, open or as a strip.
  const asideShown = $derived(aside !== undefined);
  // What this dock holds of the folding, changed only by `foldStep`: each
  // dock, so each draft, holds its own. It starts from what the owner gives.
  let folding = $state<FoldState>({ kept: untrack(() => initial), forced: 'none' });
  // Changes the folding. Only what the user folds or opens by a pane is
  // told (`byUser`): the program opening a pane to lead into it, the owner
  // taking the pane beside away, or the room coming back, say nothing of
  // how the next draft starts.
  function step(event: FoldEvent, byUser = false): void {
    const next = foldStep(folding, event, fits, asideShown);
    if (byUser && next.kept !== folding.kept) {
      onkeep(next.kept);
    }
    folding = next;
  }
  // The pane beside taken away, and room for both again, change it as well.
  $effect.pre(() => {
    if (!asideShown) {
      untrack(() => {
        step({ kind: 'hide' });
      });
    }
  });
  $effect.pre(() => {
    if (fits) {
      untrack(() => {
        step({ kind: 'room' });
      });
    }
  });
  // What stands folded (`effectiveFold`).
  const fold = $derived(effectiveFold(folding.kept, asideShown, fits, folding.forced));
  $effect(() => {
    asideOpen = asideShown && fold !== 'aside';
  });
  // A pane that folds keeps the size it had, however it came to fold:
  // forgotten once it opens.
  //
  // | How it folds                       | Size it keeps                  |
  // | ---------------------------------- | ------------------------------ |
  // | with room                          | as it stands, before the page  |
  // |                                    | changes                        |
  // | as the room goes, both open before | the last one with room, else   |
  // |                                    | the whole dock: already        |
  // |                                    | squeezed once the change shows |
  // | without room, the other open       | as it stands: the room has not |
  // | before (by the user, a key)        | changed it                     |
  let foldBefore: DockFold = 'none';
  $effect.pre(() => {
    const now = fold;
    const before = foldBefore;
    foldBefore = now;
    untrack(() => {
      for (const pane of ORDERS.mainFirst) {
        if (now !== pane) {
          frozen[pane] = undefined;
        }
      }
      const goes = now === 'none' || now === before ? null : panes[now];
      if (now !== 'none' && goes !== undefined && goes !== null) {
        const squeezed = before === 'none' && !fits;
        frozen[now] = squeezed ? (roomy[now] ?? (root && sizeOf(root))) : sizeOf(goes);
      }
    });
  });
  // The panes as the document holds them: the main one alone where the other
  // is not shown.
  const shown = $derived(asideShown ? order : MAIN_ALONE);

  // Gives the focus to an element where it is still there to take it, in a
  // pane that is open, and else to the part of the window around the panes:
  // the focus never falls to nothing.
  function focusOn(element: HTMLElement | null | undefined): void {
    if (
      element?.isConnected === true &&
      (fold === 'none' || panes[fold]?.contains(element) !== true) &&
      root?.contains(element) === true
    ) {
      element.focus({ preventScroll: true });
    } else {
      focusWindowPart(root);
    }
  }

  // Where both panes stand and change places, each is moved in the
  // document, which takes where its parts were scrolled and the focus: they
  // are noted before and given back after.
  //
  // | What changes                           | Afterwards                      |
  // | -------------------------------------- | ------------------------------- |
  // | both shown, and they change places     | each scrolled as before; the    |
  // |                                        | focus, given up before the move |
  // |                                        | so that nothing answers while   |
  // |                                        | the page changes, where it was, |
  // |                                        | or around the panes where that  |
  // |                                        | is gone                         |
  // | the pane beside shown or hidden, a     | nothing: no pane moves, the     |
  // | place chosen while it is hidden        | focus stays where it is         |
  // | the focus outside the panes            | it stays there                  |
  let shownBefore: readonly DockPane[] | undefined;
  $effect.pre(() => {
    const now = shown;
    const before = shownBefore;
    shownBefore = now;
    const moved =
      before !== undefined && before.length > 1 && now.length > 1 && before[0] !== now[0];
    if (!moved || root === undefined) {
      return;
    }
    const scrolled = [...root.querySelectorAll<HTMLElement>('*')]
      .filter((part) => part.scrollTop !== 0 || part.scrollLeft !== 0)
      .map((part) => ({ part, top: part.scrollTop, left: part.scrollLeft }));
    const active = document.activeElement;
    const focused = active instanceof HTMLElement && root.contains(active) ? active : undefined;
    focused?.blur();
    void tick().then(() => {
      for (const { part, top, left } of scrolled) {
        part.scrollTop = top;
        part.scrollLeft = left;
      }
      if (focused !== undefined) {
        focusOn(focused);
      }
    });
  });
  // Where what the dock shows changes, the focus is taken from what goes
  // before it goes, so that nothing answers while the page changes and the
  // focus never falls to nothing.
  //
  // | The focus, as the change comes          | Afterwards                     |
  // | --------------------------------------- | ------------------------------ |
  // | in a pane that stays open, on the strip | where it is                    |
  // | that stays, on the gutter that stays    |                                |
  // | in the pane beside as it goes, in a     | on the part of the window      |
  // | pane as it folds, on a strip or the     | around the panes, at once      |
  // | gutter as they go                       |                                |
  // | on what goes from a pane that stays,    | on the part of the window      |
  // | as its tools that move it               | around the panes, once it went |
  // | outside the dock                        | where it is                    |
  let layoutBefore: string | undefined;
  $effect.pre(() => {
    const layout = [String(asideShown), fold, ...shown].join(' ');
    const changed = layoutBefore !== undefined && layoutBefore !== layout;
    layoutBefore = layout;
    if (!changed || root === undefined) {
      return;
    }
    const within = root;
    untrack(() => {
      const active = document.activeElement;
      if (!(active instanceof HTMLElement) || !within.contains(active)) {
        return;
      }
      const gutterStays = asideShown && fold === 'none';
      const stays =
        shown.some((pane) => fold !== pane && panes[pane]?.contains(active) === true) ||
        (fold !== 'none' && strips[fold]?.contains(active) === true) ||
        (gutterStays && gutter?.hasFocus() === true);
      if (!stays) {
        focusWindowPart(root);
        return;
      }
      void tick().then(() => {
        const now = document.activeElement;
        if (!active.isConnected && (now === null || now === document.body)) {
          focusWindowPart(root);
        }
      });
    });
  });
  // While the gutter is moved, the share follows it here, and is kept once
  // it is set.
  let share = $derived(shares[axis]);
  // The gutter measures the share of the pane that comes first.
  const firstShare = $derived(order[0] === 'aside' ? share : 1 - share);
  const firstHome = $derived(order[0] === 'aside' ? homes[axis] : 1 - homes[axis]);

  function asideShareOf(first: number): number {
    return order[0] === 'aside' ? first : 1 - first;
  }

  // The pane taken by the pointer, while it is: where it was pressed, and,
  // once it moved far enough, where the pointer is and the edge it goes to.
  // The title row the pane was taken by, around its handle, counts as where
  // it was taken from.
  let press:
    | {
        readonly pane: DockPane;
        readonly x: number;
        readonly y: number;
        readonly row: ScreenBox | undefined;
      }
    | undefined;
  let dragged = $state<{
    readonly pane: DockPane;
    readonly x: number;
    readonly y: number;
    readonly edge: DockEdge | undefined;
  }>();

  function boxOf(element: HTMLElement): ScreenBox {
    const { left, top, width, height } = element.getBoundingClientRect();
    return { left, top, width, height };
  }

  function sizeOf(element: HTMLElement): PaneSize {
    const { width, height } = element.getBoundingClientRect();
    return { width, height };
  }

  function lengthOf(token: string): number {
    if (root === undefined) {
      return Number.NaN;
    }
    const rootFont = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
    return pixelsOf(getComputedStyle(root).getPropertyValue(token), rootFont);
  }

  // | Where the panes stand                 | Both fit                      |
  // | ------------------------------------- | ----------------------------- |
  // | long enough for both and the gutter   | yes                           |
  // | shorter                               | no                            |
  // | not laid out, tokens not known        | yes: nothing gives way        |
  function measure(): void {
    if (root === undefined) {
      return;
    }
    const length = axis === 'across' ? root.clientWidth : root.clientHeight;
    fits = paneFits(length, lengthOf(ASIDE_LEAST), lengthOf(GUTTER), lengthOf(MAIN_LEAST));
    if (fits) {
      for (const pane of ORDERS.mainFirst) {
        const element = panes[pane];
        if (element !== undefined && element !== null && fold !== pane) {
          roomy[pane] = sizeOf(element);
        }
      }
    }
  }

  $effect(() => {
    if (root === undefined) {
      return undefined;
    }
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(root);
    // A pane changes its size by the gutter too, with the dock as it was.
    for (const pane of shown) {
      const element = panes[pane];
      if (element !== undefined && element !== null) {
        watch.observe(element);
      }
    }
    return () => {
      watch.disconnect();
    };
  });

  function moveTo(pane: DockPane, edge: DockEdge): void {
    const next = placeFor(pane, edge);
    if (next !== place) {
      onplace(next);
    }
  }

  // Folds or opens a pane as the user asks, by its title row or its strip.
  function foldTo(pane: DockPane, on: boolean): void {
    step({ kind: on ? 'fold' : 'open', pane }, true);
  }

  /**
   * Opens a pane where it is folded, for what leads into it, as a search or
   * a field shown; the focus is left to the caller.
   */
  export function open(pane: DockPane): void {
    step({ kind: 'open', pane });
  }

  // Folds or opens a pane from its title row or its strip, and gives the
  // focus to what stands for it then.
  //
  // | Done                                    | Afterwards, the focus           |
  // | --------------------------------------- | ------------------------------- |
  // | a pane folded                           | on its strip                    |
  // | a pane opened                           | into it; where both do not fit, |
  // |                                         | the other folds in its place    |
  // | what it was to go to is gone            | around the panes                |
  async function setFolded(pane: DockPane, on: boolean): Promise<void> {
    foldTo(pane, on);
    await tick();
    focusOn(on ? strips[pane] : panes[pane]?.querySelector<HTMLElement>(FOCUSABLE));
  }

  function cancel(): void {
    press = undefined;
    dragged = undefined;
  }

  function grabOf(pane: DockPane): Attachment<HTMLElement> {
    return (handle) => {
      const down = (event: PointerEvent): void => {
        if (
          event.button !== MAIN_BUTTON ||
          (event.target instanceof Element && event.target.closest(INTERACTIVE) !== null)
        ) {
          return;
        }
        const row = handle.parentElement;
        press = {
          pane,
          x: event.clientX,
          y: event.clientY,
          row: row === null ? undefined : boxOf(row),
        };
        handle.setPointerCapture(event.pointerId);
        // No selection of text begins with the press: the pointer would
        // select what lies under the preview as it is dragged.
        event.preventDefault();
      };
      const move = (event: PointerEvent): void => {
        if (press?.pane !== pane || root === undefined) {
          return;
        }
        if (
          dragged === undefined &&
          !dragStarted(event.clientX - press.x, event.clientY - press.y)
        ) {
          return;
        }
        dragged = {
          pane,
          x: event.clientX,
          y: event.clientY,
          edge: edgeAt(event.clientX, event.clientY, boxOf(root), press.row),
        };
      };
      const up = (): void => {
        const edge = dragged?.pane === pane ? dragged.edge : undefined;
        cancel();
        if (edge !== undefined) {
          moveTo(pane, edge);
        }
      };
      handle.addEventListener('pointerdown', down);
      handle.addEventListener('pointermove', move);
      handle.addEventListener('pointerup', up);
      handle.addEventListener('lostpointercapture', cancel);
      return () => {
        handle.removeEventListener('pointerdown', down);
        handle.removeEventListener('pointermove', move);
        handle.removeEventListener('pointerup', up);
        handle.removeEventListener('lostpointercapture', cancel);
      };
    };
  }

  const grabs: Readonly<Record<DockPane, Attachment<HTMLElement>>> = {
    main: grabOf('main'),
    aside: grabOf('aside'),
  };

  function dockedOf(pane: DockPane): DockedPane {
    return {
      movable: asideShown,
      grab: grabs[pane],
      dragging: dragged?.pane === pane,
      edge: edgeOf(pane, place),
      moveTo: (edge: DockEdge) => {
        moveTo(pane, edge);
      },
      fold: () => {
        void setFolded(pane, true);
      },
    };
  }

  const docked = $derived({ main: dockedOf('main'), aside: dockedOf('aside') });

  // Where the pane dragged would stand, within the place: the share it has
  // where it stands that way.
  const drop = $derived.by((): ScreenBox | undefined => {
    if (dragged?.edge === undefined || root === undefined) {
      return undefined;
    }
    const whole = boxOf(root);
    const asideShare = shares[axisOf(dragged.edge)];
    const own = dragged.pane === 'aside' ? asideShare : 1 - asideShare;
    const at = dropBox(whole, dragged.edge, own, lengthOf(GUTTER));
    return { ...at, left: at.left - whole.left, top: at.top - whole.top };
  });

  let badgeWidth = $state(0);
  let badgeHeight = $state(0);
  // Beside the pointer, kept within the place, as the model keeps it.
  const badge = $derived.by(() => {
    if (dragged === undefined || root === undefined) {
      return undefined;
    }
    const whole = boxOf(root);
    const offset = lengthOf(BADGE_OFFSET);
    return {
      left: Math.max(0, Math.min(dragged.x - whole.left + offset, whole.width - badgeWidth)),
      top: Math.max(0, Math.min(dragged.y - whole.top + offset, whole.height - badgeHeight)),
    };
  });

  function onwindowkeydown(event: KeyboardEvent): void {
    if (press !== undefined && event.key === KEY.Escape) {
      event.preventDefault();
      event.stopPropagation();
      cancel();
    }
  }
</script>

<svelte:window onkeydowncapture={onwindowkeydown} onblur={cancel} />

<div
  bind:this={root}
  class="dock"
  class:dock--down={axis === 'down'}
  class:dock--both={asideShown && fold === 'none'}
  class:dock--first-folded={asideShown && fold === order[0]}
  class:dock--last-folded={asideShown && fold === order[1]}
  class:dock--aside-first={order[0] === 'aside'}
  class:dock--dragging={dragged !== undefined}
  style:--first-share={firstShare}
  style:--dock-main-least={least.main[axis]}
  style:--dock-aside-least={least.aside[axis]}
>
  {#each shown as pane, index (pane)}
    {#if fold === pane}
      <div class="dock__strip pane">
        <Tooltip text={unfold}>
          {#snippet children(describedBy: string)}
            <button
              bind:this={strips[pane]}
              class="control-dock-strip"
              data-control="surface"
              type="button"
              aria-expanded="false"
              aria-describedby={describedBy}
              onclick={() => {
                void setFolded(pane, false);
              }}
            >
              <span class="dock__strip-name">{names[pane]}</span>
            </button>
          {/snippet}
        </Tooltip>
      </div>
    {/if}
    <!-- A folded pane stays, unseen and as large as it was. -->
    <div
      class="dock__pane"
      class:dock__pane--folded={fold === pane}
      style:width={fold === pane && frozen[pane] !== undefined
        ? `${String(frozen[pane].width)}px`
        : null}
      style:height={fold === pane && frozen[pane] !== undefined
        ? `${String(frozen[pane].height)}px`
        : null}
      bind:this={panes[pane]}
    >
      {@render (pane === 'aside' && aside !== undefined ? aside : main)(docked[pane])}
    </div>
    {#if index === 0 && asideShown && fold === 'none'}
      <Splitter
        bind:this={gutter}
        bind:share={
          () => firstShare,
          (first: number) => {
            share = asideShareOf(first);
          }
        }
        home={firstHome}
        {axis}
        label={split}
        onsettle={(first: number) => {
          onshare(axis, asideShareOf(first));
        }}
      />
    {/if}
  {/each}
  {#if dragged !== undefined}
    {#if drop !== undefined}
      <div
        class="dock__drop"
        style:left="{drop.left}px"
        style:top="{drop.top}px"
        style:width="{drop.width}px"
        style:height="{drop.height}px"
      ></div>
    {/if}
    {#if badge !== undefined}
      <div
        class="dock__badge one-line"
        aria-hidden="true"
        bind:clientWidth={badgeWidth}
        bind:clientHeight={badgeHeight}
        style:left="{badge.left}px"
        style:top="{badge.top}px"
      >
        {names[dragged.pane]}
      </div>
    {/if}
  {/if}
</div>

<style>
  /* One track for a pane alone; for two, the first takes its share of the
     length both leave the gutter, the last the rest, and neither goes below
     its least length, also when the window is made smaller after the gutter
     was moved. The gutter reads the least lengths as they stand. */
  .dock {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  .dock--both {
    --dock-first-track: minmax(
      0,
      clamp(
        var(--split-min-first),
        round(down, (100% - var(--split-gutter)) * var(--first-share), var(--dock-track-step)),
        100% - var(--split-gutter) - var(--split-min-second)
      )
    );
    --dock-tracks: var(--dock-first-track) var(--split-gutter) minmax(0, 1fr);
    --split-min-first: var(--dock-main-least);
    --split-min-second: var(--dock-aside-least);
  }

  .dock--both.dock--aside-first {
    --split-min-first: var(--dock-aside-least);
    --split-min-second: var(--dock-main-least);
  }

  /* A pane folded: its strip, the gutter as a gap, the other the rest. */
  .dock--first-folded {
    --dock-tracks: var(--dock-strip-size) minmax(0, 1fr);
  }

  .dock--last-folded {
    --dock-tracks: minmax(0, 1fr) var(--dock-strip-size);
  }

  .dock--first-folded,
  .dock--last-folded {
    gap: var(--split-gutter);
  }

  .dock:is(.dock--both, .dock--first-folded, .dock--last-folded) {
    grid-template-columns: var(--dock-tracks);
  }

  .dock--down:is(.dock--both, .dock--first-folded, .dock--last-folded) {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: var(--dock-tracks);
  }

  .dock--dragging {
    user-select: none;
  }

  .dock__pane {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  /* A pane folded is laid out of the way, at the size it had, never larger
     than the place where the window was made smaller since; folded before
     it was ever open, at that of the place. It is unseen, and neither the
     pointer nor the keys reach it; a hint of its title row went with the
     press or the key that folded it (Tooltip.svelte). */
  .dock__pane--folded {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    max-width: 100%;
    height: 100%;
    max-height: 100%;
    visibility: hidden;
    pointer-events: none;
  }

  /* A menu, a list or a hint that stood open in a pane as it folded goes
     unseen with it: an open one would otherwise show over the rest. */
  .dock__pane--folded :global(.overlay) {
    visibility: hidden;
  }

  .dock__strip {
    display: grid;
    min-width: 0;
    min-height: 0;
  }

  /* The hint around the button stretches it over the whole strip: a name
     turned would otherwise take the height of the window. */
  .dock__strip > :global(.tooltip) {
    display: flex;
  }

  /* The strip is the head of the pane, laid along its edge: its name turned
     where the pane stands beside the other. */
  .control-dock-strip {
    --control-ground: var(--color-pane-head);

    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: 0;
    padding: 0;
    border-style: none;
    font-size: var(--dock-strip-font-size);
    font-weight: var(--dock-strip-font-weight);
    line-height: var(--dock-strip-line-height);
  }

  /* The name is turned, not the button: a web view that draws its buttons
     as the system does may lay one out in one way only. */
  .dock:not(.dock--down) .dock__strip-name {
    writing-mode: vertical-rl;
  }

  /* The name on one line, not cut at the height of its line, as the tail
     of a g reaches below it; the strip cuts what is longer than it. */
  .dock__strip-name {
    white-space: nowrap;
  }

  /* Where the pane dragged would stand, over the panes. */
  .dock__drop {
    position: absolute;
    z-index: var(--layer-menu);
    box-sizing: border-box;
    border: var(--dock-drop-border);
    border-radius: var(--dock-drop-radius);
    background: var(--dock-drop-ground);
    pointer-events: none;
  }

  .dock__badge {
    position: absolute;
    z-index: var(--layer-menu);
    max-width: 100%;
    padding: var(--dock-badge-padding);
    border: var(--dock-badge-border);
    border-radius: var(--dock-badge-radius);
    background: var(--dock-badge-ground);
    font-size: var(--dock-badge-font-size);
    pointer-events: none;
  }
</style>
