<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one folded text of the interface: a line that names a long text, and
  // the text itself, shown when the line is opened. The text keeps its lines
  // and paragraphs as they are written and scrolls within its own height.
  import { scrollArea } from './scroll-area.ts';

  const { summary, text }: { summary: string; text: string } = $props();
</script>

<details class="folded">
  <summary class="control-folded-summary" data-control="item">{summary}</summary>
  <!-- Reachable with the keyboard, so that it can be scrolled without a mouse. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <pre class="folded__text long-words" tabindex="0" {@attach scrollArea('y')}>{text}</pre>
</details>

<style>
  .folded {
    margin-bottom: var(--folded-margin-bottom);
    font-size: var(--folded-font-size);
  }

  .folded__text {
    max-height: var(--folded-text-height);
    margin: var(--folded-text-margin);
    padding: var(--folded-text-padding);
    border: var(--folded-text-border);
    border-radius: var(--folded-text-radius);
    font-family: inherit;
    white-space: pre-wrap;
  }
</style>
