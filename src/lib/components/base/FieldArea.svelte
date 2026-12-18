<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The area the fields of a form stand in: it reports when the pointer
  // leaves them, and when the focus leaves them, with the element it went
  // to; each field reports itself when they come to it (Field.svelte).
  import type { Snippet } from 'svelte';

  import { whenFocusLeaves } from './focus.ts';

  const {
    onpointleft,
    onfocusleft,
    children,
  }: {
    /** Reports that the pointer left the fields. */
    onpointleft?: () => void;
    /** Reports that the focus left the fields, with the element it went to. */
    onfocusleft?: (movedTo: Element | null) => void;
    children: Snippet;
  } = $props();

  let area = $state<HTMLElement>();
</script>

<div
  class="field-area"
  bind:this={area}
  role="presentation"
  onpointerleave={() => onpointleft?.()}
  onfocusout={(event) => {
    whenFocusLeaves(
      event,
      () => area,
      (movedTo) => onfocusleft?.(movedTo),
    );
  }}
>
  {@render children()}
</div>

<style>
  /* As wide as the form, whatever fields the filters leave: the fields keep
     their width as others come and go. */
  .field-area {
    display: flex;
    align-self: stretch;
    flex-direction: column;
    gap: var(--field-area-gap);
  }
</style>
