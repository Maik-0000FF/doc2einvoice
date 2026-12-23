<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // Two views in one place, one of them or both with a gutter between them
  // (Splitter.svelte). Unlike the panes of a dock (Dock.svelte) they are not
  // moved or folded: the owner chooses what is shown and how both stand, and
  // is told the room there is (`width`, `height`).
  //
  // | Shown    | The first                    | The second   | The gutter |
  // | -------- | ---------------------------- | ------------ | ---------- |
  // | `first`  | fills the place              | taken down   | none       |
  // | `second` | laid out behind the other,   | fills the    | none       |
  // |          | unseen and out of reach: it  | place        |            |
  // |          | keeps where it was scrolled  |              |            |
  // | `both`   | its share, never below its   | the rest     | between    |
  // |          | least length                 |              | them       |
  import type { Snippet } from 'svelte';

  import type { SplitAxis } from './split.ts';
  import Splitter from './Splitter.svelte';

  let {
    first,
    second,
    shown,
    axis,
    share = $bindable(),
    home,
    least,
    label,
    width = $bindable(0),
    height = $bindable(0),
    onsettle,
  }: {
    first: Snippet;
    second: Snippet;
    shown: 'first' | 'second' | 'both';
    /** How both stand: side by side, or the first above the second. */
    axis: SplitAxis;
    /** The share of the first in the length both take. */
    share: number;
    /** The share a double click on the gutter puts back. */
    home: number;
    /** The least lengths of the two along the axis, as tokens that stand in px. */
    least: { readonly first: string; readonly second: string };
    /** The name of the gutter for assistive technology. */
    label: string;
    /** The room of the place, in pixels: reported. */
    width?: number;
    height?: number;
    /** Reports the share once the gutter is set. */
    onsettle: (share: number) => void;
  } = $props();
</script>

<div
  class="split-views"
  class:split-views--across={shown === 'both' && axis === 'across'}
  class:split-views--down={shown === 'both' && axis === 'down'}
  style:--first-share={share}
  style:--split-min-first="var({least.first})"
  style:--split-min-second="var({least.second})"
  bind:clientWidth={width}
  bind:clientHeight={height}
>
  <div
    class="split-views__view"
    class:split-views__view--unseen={shown === 'second'}
    inert={shown === 'second'}
  >
    {@render first()}
  </div>
  {#if shown === 'both'}
    <Splitter bind:share {home} {axis} {label} {onsettle} />
  {/if}
  {#if shown !== 'first'}
    <div class="split-views__view">{@render second()}</div>
  {/if}
</div>

<style>
  .split-views {
    --split-views-first: minmax(
      0,
      clamp(
        var(--split-min-first),
        (100% - var(--split-gutter)) * var(--first-share),
        100% - var(--split-gutter) - var(--split-min-second)
      )
    );
    --split-views-tracks: var(--split-views-first) var(--split-gutter) minmax(0, 1fr);

    position: relative;
    display: grid;
    flex: 1;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    min-height: 0;
  }

  .split-views--across {
    grid-template-columns: var(--split-views-tracks);
  }

  .split-views--down {
    grid-template-rows: var(--split-views-tracks);
  }

  .split-views__view {
    min-width: 0;
    min-height: 0;
  }

  .split-views__view--unseen {
    position: absolute;
    inset: 0;
    visibility: hidden;
  }
</style>
