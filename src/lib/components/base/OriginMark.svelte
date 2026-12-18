<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one mark of where a value came from beside a field: an icon in the
  // colour of its origin (origin.ts), and the text its owner gives, such as
  // "read". The text names the origin for everyone, assistive technology
  // among them, which the icon says nothing to.
  import type { OriginKind } from '#lib/ipc/bindings/OriginKind.ts';

  import Icon from './Icon.svelte';
  import type { IconSize } from './icon.ts';
  import { ORIGIN_MARKS } from './origin.ts';

  const {
    origin,
    text,
    size = 'mark',
  }: {
    /** Where the value came from. */
    origin: OriginKind;
    /** What the mark says beside its icon; none where its owner says it. */
    text?: string | undefined;
    /** The size of the icon, after the text around it. */
    size?: IconSize;
  } = $props();
</script>

<span class="origin-mark" style:color={ORIGIN_MARKS[origin].color}>
  <Icon drawing={ORIGIN_MARKS[origin].drawing} {size} />
  {#if text !== undefined}
    <span class="origin-mark__text">{text}</span>
  {/if}
</span>

<style>
  .origin-mark {
    display: inline-flex;
    align-items: center;
    gap: var(--origin-mark-gap);
  }
</style>
