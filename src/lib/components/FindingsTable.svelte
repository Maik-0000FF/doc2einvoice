<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The rules an invoice does not satisfy: the identifier of each rule, how
  // serious it is, where in the document it was checked, and the wording of
  // the rule as its publisher wrote it.
  import { namesOfPlaces } from '#lib/check/places.ts';
  import { SEVERITY_KEYS, SEVERITY_TONES } from '#lib/check/summary.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { RuleNote } from '#lib/ipc/bindings/RuleNote.ts';

  import type { LeadToPlace } from './place-cell.ts';
  import PlaceCell from './PlaceCell.svelte';
  import Note from './base/Note.svelte';
  import Table from './base/Table.svelte';
  import { byPosition, type TableColumn } from './base/table.ts';

  const {
    findings,
    repeated,
    onplace,
  }: {
    findings: readonly RuleNote[];
    /** The places of elements the document has several of (`placeNames`). */
    repeated?: readonly string[] | undefined;
    /** Leads to the place of a finding; without it the place is only named. */
    onplace?: LeadToPlace | undefined;
  } = $props();

  const placeNames = $derived(namesOfPlaces(findings, repeated));

  const columns: readonly TableColumn<RuleNote>[] = $derived([
    { heading: i18n.t('check.findings.rule'), cell: ruleCell, wrap: 'never' },
    { heading: i18n.t('check.findings.severity'), cell: severityCell },
    { heading: i18n.t('check.findings.location'), cell: locationCell, wrap: 'anywhere' },
    { heading: i18n.t('check.findings.text'), cell: textCell },
  ]);
</script>

{#snippet ruleCell(finding: RuleNote)}{finding.ruleId}{/snippet}
{#snippet severityCell(finding: RuleNote)}
  <Note tone={SEVERITY_TONES[finding.severity]} size="body" inline>
    {i18n.t(SEVERITY_KEYS[finding.severity])}
  </Note>
{/snippet}
{#snippet locationCell(finding: RuleNote)}
  <PlaceCell location={finding.location} name={placeNames.get(finding)} {onplace} />
{/snippet}
{#snippet textCell(finding: RuleNote)}
  {finding.message}
  {#if finding.evaluationError !== null}
    <Note tone="danger" size="body">
      {i18n.t('check.findings.notEvaluated', { code: finding.evaluationError })}
    </Note>
  {/if}
{/snippet}

{#if findings.length === 0}
  <Note>{i18n.t('check.findings.none')}</Note>
{:else}
  <!-- A rule can be broken on several nodes, and on one node several times. -->
  <Table {columns} rows={findings} key={byPosition} />
{/if}
