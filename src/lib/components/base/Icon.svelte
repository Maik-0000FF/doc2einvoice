<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script module lang="ts">
  import type { Component } from 'svelte';

  /** A drawing of the free icon set, imported one by one from `@lucide/svelte/icons/…`. */
  export type IconDrawing = Component<{ class?: string; 'aria-hidden'?: 'true' }>;

  /** How large an icon is: beside text, or on a control of a toolbar. */
  export type IconSize = 'sm' | 'md';
</script>

<script lang="ts">
  // The one icon of the interface: a vector drawing, sharp at every size and
  // pixel density, in the colour of the text around it. It says nothing to
  // assistive technology: the control that shows it carries the name.
  const { drawing: Drawing, size = 'md' }: { drawing: IconDrawing; size?: IconSize } = $props();
</script>

<Drawing class="icon icon--{size}" aria-hidden="true" />

<style>
  :global(.icon) {
    flex: none;
    color: currentcolor;
  }

  /* The stroke keeps its width whatever the size the drawing is scaled to. */
  :global(.icon *) {
    stroke-width: var(--icon-stroke-width);
    vector-effect: non-scaling-stroke;
  }

  :global(.icon--sm) {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
  }

  :global(.icon--md) {
    width: var(--icon-size-md);
    height: var(--icon-size-md);
  }
</style>
