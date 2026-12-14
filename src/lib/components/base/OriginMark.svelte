<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one mark of where a value came from, beside a field and in the
  // status bar alike: an icon in the colour of its origin, and the text its
  // owner gives, such as "read" or "12 read". The colour never stands alone:
  // the icon tells the origins apart without it, and the text names the
  // origin for everyone, assistive technology among them, which the icon
  // says nothing to.
  //
  // | Origin  | Icon        | Colour                  |
  // | ------- | ----------- | ----------------------- |
  // | rule    | scan-text   | `--color-origin-read`   |
  // | derived | sigma       | `--color-origin-derived` |
  // | model   | lightbulb   | `--color-origin-model`  |
  // | user    | keyboard    | `--color-origin-user`   |
  import Keyboard from '@lucide/svelte/icons/keyboard';
  import Lightbulb from '@lucide/svelte/icons/lightbulb';
  import ScanText from '@lucide/svelte/icons/scan-text';
  import Sigma from '@lucide/svelte/icons/sigma';

  import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';

  import Icon from './Icon.svelte';
  import type { IconDrawing, IconSize } from './icon.ts';

  const {
    origin,
    text,
    size = 'xs',
  }: {
    /** Where the value came from. */
    origin: OriginKind;
    /** What the mark says beside its icon; none where its owner says it. */
    text?: string | undefined;
    /** The size of the icon, after the text around it. */
    size?: IconSize;
  } = $props();

  /** The icon of each origin. */
  const DRAWINGS: Readonly<Record<OriginKind, IconDrawing>> = {
    rule: ScanText,
    derived: Sigma,
    model: Lightbulb,
    user: Keyboard,
  };
</script>

<span class="origin-mark origin-mark--{origin}">
  <Icon drawing={DRAWINGS[origin]} {size} />
  {#if text !== undefined}
    <span class="origin-mark__text">{text}</span>
  {/if}
</span>

<style>
  .origin-mark {
    display: inline-flex;
    align-items: center;
    gap: var(--space-xs);
  }

  .origin-mark--rule {
    color: var(--color-origin-read);
  }

  .origin-mark--derived {
    color: var(--color-origin-derived);
  }

  .origin-mark--model {
    color: var(--color-origin-model);
  }

  .origin-mark--user {
    color: var(--color-origin-user);
  }
</style>
