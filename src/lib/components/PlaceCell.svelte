<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Finding extends { readonly location: string }">
  // The place of a finding in its table: where the document stands beside it,
  // a button with a short name (places.ts) that leads there, its hint the
  // whole place; elsewhere, as in a dialog, the whole place as text.
  import { placeNames } from '#lib/check/places.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';

  import Button from './base/Button.svelte';
  import type { LeadToPlace } from './place-cell.ts';

  const {
    findings,
    finding,
    onplace,
  }: {
    /** All findings of the table: they tell which places need a number. */
    findings: readonly Finding[];
    finding: Finding;
    onplace?: LeadToPlace | undefined;
  } = $props();

  let button = $state<{ focus: () => void }>();

  const name = $derived(
    placeNames(findings.map((each) => each.location))[findings.indexOf(finding)] ??
      i18n.t('check.xml.document'),
  );
</script>

{#if onplace === undefined}
  {finding.location}
{:else}
  <Button
    bind:this={button}
    hint={i18n.t('check.xml.showPlace', { place: finding.location })}
    onclick={() => {
      onplace(finding.location, () => button?.focus());
    }}
  >
    {name}
  </Button>
{/if}
