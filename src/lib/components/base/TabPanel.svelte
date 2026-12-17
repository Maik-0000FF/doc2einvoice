<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The content of a tab (DocumentTab.svelte), after the ARIA pattern
  // "tabs": one panel for each tab, all on each other in one cell of their
  // owner, the one of the tab on seen. The others stay laid out, unseen and
  // out of reach (`inert`): hidden by `display: none`, a view would lose
  // where it was scrolled to and measure no width for what it draws. Each
  // panel scrolls by itself, so that each keeps where it was scrolled to and
  // none takes the height of a longer one.
  //
  // | Panel          | Seen | Takes the pointer, the focus, the keys | Laid out |
  // | -------------- | ---- | -------------------------------------- | -------- |
  // | of the tab on  | yes  | yes                                    | yes      |
  // | of another tab | no   | no                                     | yes      |
  import type { Snippet } from 'svelte';

  import { scrollArea } from './scroll-area.ts';

  const {
    label,
    shown,
    toEdge = false,
    children,
  }: {
    /** What names the panel for assistive technology: the name of its tab. */
    label: string;
    /** Whether its tab is on. */
    shown: boolean;
    /**
     * Whether its content reaches to its edge, as the panes of a draft: room
     * for a bar is kept only while there is something to scroll
     * (scroll-area.ts), and the edge around the panes is its own, so that it
     * does not cut off their shadows.
     */
    toEdge?: boolean;
    children: Snippet;
  } = $props();
</script>

<div
  class="tab-panel"
  class:tab-panel--hidden={!shown}
  class:tab-panel--to-edge={toEdge}
  role="tabpanel"
  aria-label={label}
  inert={!shown}
  {@attach scrollArea('y', { room: toEdge ? 'needed' : 'always' })}
>
  {@render children()}
</div>

<style>
  /* Each panel takes the one cell of its owner (`grid-area`), so that all
     lie on each other and the one seen has the room of all. */
  .tab-panel {
    display: flex;
    flex-direction: column;
    grid-area: 1 / 1;
    align-items: center;
    min-width: 0;
    min-height: 0;
  }

  .tab-panel--to-edge {
    padding: var(--tab-panel-edge);
  }

  .tab-panel--hidden {
    visibility: hidden;
  }
</style>
