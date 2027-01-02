<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The place of a finding, or of a value left out, in its table: where the
  // document stands beside it, a button with a short name (places.ts) that
  // leads there, its hint the whole place; elsewhere, as in a dialog without
  // one, the whole place as text.
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import type { LeadToPlace } from './place-cell.ts';

  const {
    location,
    name,
    onplace,
  }: {
    /** The whole place. */
    location: string;
    /** Its short name (`namesOfPlaces`); none for the whole document. */
    name: string | undefined;
    onplace?: LeadToPlace | undefined;
  } = $props();

  let button = $state<{ focus: () => void }>();
</script>

{#if onplace === undefined}
  {location}
{:else}
  <Button
    bind:this={button}
    hint={i18n.t('check.xml.showPlace', { place: location })}
    onclick={() => {
      onplace(location, () => button?.focus());
    }}
  >
    {name ?? i18n.t('check.xml.document')}
  </Button>
{/if}
