<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one heading of a page, above every other, with an optional line of
  // hint below it that says what can be done there.
  const { text, hint }: { text: string; hint?: string | undefined } = $props();
</script>

<hgroup class="page-title">
  <h1 class="page-title__text">{text}</h1>
  {#if hint !== undefined}
    <p class="page-title__hint">{hint}</p>
  {/if}
</hgroup>

<style>
  .page-title {
    display: flex;
    flex-direction: column;
    gap: var(--page-title-gap);
    margin: 0;
  }

  .page-title__text {
    margin: 0;
    font-size: var(--page-title-text-font-size);
    font-weight: var(--page-title-text-font-weight);
  }

  .page-title__hint {
    margin: 0;
    color: var(--color-text-muted);
    font-size: var(--page-title-hint-font-size);
  }
</style>
