<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one view of the pages of a PDF: all pages one below the other, each
  // as wide as the view, on a muted ground.
  //
  // A page is always sharp: it is drawn as many pixels wide as the screen
  // shows it (its width times the pixel density of the screen, rounded up to a
  // step), and drawn anew whenever that changes, after a short pause. The page
  // drawn before stays until the new one has arrived, so the view never goes
  // blank while it sharpens. Only pages in or next to the view are drawn; the
  // others give their image back.
  //
  // | What happens                              | Pages                            |
  // | ----------------------------------------- | -------------------------------- |
  // | the view is shown                         | the visible ones are drawn       |
  // | the view gets wider or narrower           | drawn anew after the pause       |
  // | the window moves to a screen of another density | drawn anew                 |
  // | a page scrolls out of reach               | its image is given back          |
  // | a page cannot be drawn                    | an empty page with a note        |
  import { onMount } from 'svelte';

  import { drawnWidth } from './pdf-view.ts';
  import { millisecondsOf } from './tooltip.ts';

  const {
    pages,
    source,
    pageLabel,
    failedText,
  }: {
    /** The size of each page as it is shown, in points. */
    pages: readonly { readonly width: number; readonly height: number }[];
    /** The address of a page drawn the given number of pixels wide. */
    source: (page: number, pixels: number) => string;
    /** What a page is called for assistive technology, such as "Page 1 of 3". */
    pageLabel: (page: number) => string;
    /** What stands on a page that could not be drawn. */
    failedText: string;
  } = $props();

  /** The token of the pause before pages are drawn anew. */
  const REDRAW_PAUSE_TOKEN = '--pdf-redraw-pause';
  /** How far beyond the view a page is still drawn: one view above and below. */
  const REACH = '100% 0px';

  let view = $state<HTMLElement>();
  let width = $state(0);
  let density = $state(window.devicePixelRatio);
  // Whether each page is in or next to the view.
  const near = $state<boolean[]>([]);
  // The address each page shows, and whether it could not be drawn.
  const shown = $state<(string | undefined)[]>([]);
  const failed = $state<boolean[]>([]);
  // The address each page was last asked for: an image that arrives for an
  // older ask is not shown over the one asked for since.
  const asked: (string | undefined)[] = [];
  const pageElements: HTMLElement[] = [];

  const pixels = $derived(drawnWidth(width, density));

  // Follows a move of the window to a screen of another pixel density.
  $effect(() => {
    const query = window.matchMedia(`(resolution: ${String(density)}dppx)`);
    const moved = (): void => {
      density = window.devicePixelRatio;
    };
    query.addEventListener('change', moved);
    return () => {
      query.removeEventListener('change', moved);
    };
  });

  // Draws the pages near the view at the current width, after the pause.
  $effect(() => {
    const wanted = pixels;
    const reached = [...near];
    if (view === undefined || wanted === 0) {
      return;
    }
    const pause = millisecondsOf(getComputedStyle(view).getPropertyValue(REDRAW_PAUSE_TOKEN));
    const timer = setTimeout(() => {
      pages.forEach((_, index) => {
        if (reached[index] !== true) {
          shown[index] = undefined;
          asked[index] = undefined;
          return;
        }
        const address = source(index, wanted);
        if (shown[index] === address || asked[index] === address) {
          return;
        }
        asked[index] = address;
        // Loaded beside the page: the page drawn before stays until this one
        // is there.
        const image = new Image();
        image.onload = () => {
          if (asked[index] === address) {
            shown[index] = address;
            failed[index] = false;
          }
        };
        image.onerror = () => {
          if (asked[index] === address) {
            failed[index] = true;
          }
        };
        image.src = address;
      });
    }, pause);
    return () => {
      clearTimeout(timer);
    };
  });

  onMount(() => {
    if (typeof IntersectionObserver === 'undefined') {
      pages.forEach((_, index) => {
        near[index] = true;
      });
      return undefined;
    }
    const watch = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          const index = pageElements.indexOf(entry.target as HTMLElement);
          if (index >= 0) {
            near[index] = entry.isIntersecting;
          }
        }
      },
      { root: view ?? null, rootMargin: REACH },
    );
    for (const element of pageElements) {
      watch.observe(element);
    }
    return () => {
      watch.disconnect();
    };
  });
</script>

<div class="pdf-view" bind:this={view}>
  <div class="pdf-view__pages" bind:clientWidth={width}>
    <!-- The pages never change order. -->
    {#each pages as page, index (index)}
      <div
        class="pdf-view__page"
        style:aspect-ratio="{page.width} / {page.height}"
        bind:this={pageElements[index]}
      >
        {#if failed[index] === true}
          <span class="pdf-view__failed">{failedText}</span>
        {:else if shown[index] !== undefined}
          <img class="pdf-view__image" src={shown[index]} alt={pageLabel(index)} />
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .pdf-view {
    box-sizing: border-box;
    height: 100%;
    overflow: auto;
    padding: var(--space-sm);
    background: var(--color-pdf-ground);
  }

  .pdf-view__pages {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }

  .pdf-view__page {
    position: relative;
    width: 100%;
    background: var(--color-paper);
    box-shadow: var(--pdf-page-shadow);
  }

  .pdf-view__image {
    display: block;
    width: 100%;
    height: 100%;
  }

  .pdf-view__failed {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: var(--space-md);
    color: var(--color-danger);
    font-size: var(--font-size-sm);
    text-align: center;
  }
</style>
