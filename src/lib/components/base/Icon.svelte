<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  import type { IconDrawing, IconSize } from './icon.ts';

  // The one icon of the interface: a vector drawing, sharp at every size and
  // pixel density, in the colour of the text around it. It says nothing to
  // assistive technology: the control that shows it carries the name.
  //
  // The icon set is held at one exact version (package.json): a newer one may
  // redraw an icon, and the look of the interface would change unnoticed.
  //
  // Its classes are global, since a class reaches the drawing of the set
  // only so, and carry a prefix of the application to meet no other style.
  const { drawing: Drawing, size = 'md' }: { drawing: IconDrawing; size?: IconSize } = $props();
</script>

<Drawing class="app-icon app-icon--{size}" aria-hidden="true" />

<style>
  :global(.app-icon) {
    flex: none;
    color: currentcolor;
  }

  /* The line is as wide as its size asks for, not as the drawing is scaled:
     thin beside text, stronger where the icon is large. */
  :global(.app-icon *) {
    stroke-width: var(--icon-stroke-width);
    vector-effect: non-scaling-stroke;
  }

  :global(.app-icon--xs *),
  :global(.app-icon--sm *) {
    stroke-width: var(--icon-stroke-width-small);
  }

  :global(.app-icon--md *) {
    stroke-width: var(--icon-stroke-width-medium);
  }

  :global(.app-icon--xs) {
    width: var(--icon-size-xs);
    height: var(--icon-size-xs);
  }

  /* A mark beside a name is drawn with a thin line, as the model draws it. */
  :global(.app-icon--mark) {
    width: var(--icon-size-mark);
    height: var(--icon-size-mark);
  }

  :global(.app-icon--mark *) {
    stroke-width: var(--icon-stroke-width-mark);
  }

  :global(.app-icon--sm) {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
  }

  :global(.app-icon--md) {
    width: var(--icon-size-md);
    height: var(--icon-size-md);
  }

  :global(.app-icon--card) {
    width: var(--icon-size-card);
    height: var(--icon-size-card);
  }

  :global(.app-icon--lg) {
    width: var(--icon-size-lg);
    height: var(--icon-size-lg);
  }
</style>
