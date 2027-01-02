<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The export of the e-invoice of a draft: what is agreed to once before the
  // first one, then, for each, the format and that the invoice was compared
  // with the original as a whole. The core writes and checks it and asks for
  // the file.
  //
  // | Done                                   | Then                               |
  // | -------------------------------------- | ---------------------------------- |
  // | asked for, never agreed yet            | the notice                         |
  // | agreed to it                           | kept for good; the dialog          |
  // | the notice cancelled                   | gone; asked again the next time    |
  // | asked for, agreed before               | the dialog, nothing confirmed yet  |
  // | the format chosen                      | kept for the next time; what was   |
  // |                                        | said of the other one gone         |
  // | not confirmed                          | "Export" rests                     |
  // | "Export"                               | the dialog held until the core     |
  // |                                        | answers                            |
  // | exported                               | gone; its owner told the name      |
  // | the file dialog cancelled              | the dialog stays as it is          |
  // | not written                            | the dialog stays and says why, the |
  // |                                        | rules broken in a list             |
  // | the draft changed meanwhile            | the same; it is compared anew, so  |
  // |                                        | nothing can be confirmed any more  |
  // | the tab of the draft closed            | gone                               |
  import { settings } from '#lib/app/settings.svelte.ts';
  import { SYNTAX_KEYS } from '#lib/check/summary.ts';
  import {
    brokenRules,
    type ExportAsked,
    type ExportFailure,
    failureMessages,
    SYNTAXES,
  } from '#lib/draft/export.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { SyntaxKind } from '#lib/ipc/bindings/SyntaxKind.ts';
  import { exportInvoice } from '#lib/ipc/export-invoice.ts';

  import Button from './base/Button.svelte';
  import Checkbox from './base/Checkbox.svelte';
  import Dialog from './base/Dialog.svelte';
  import Note from './base/Note.svelte';
  import Segments from './base/Segments.svelte';
  import SubHeading from './base/SubHeading.svelte';
  import FindingsTable from './FindingsTable.svelte';

  const { onexported }: { onexported: (name: string) => void } = $props();

  // The paragraphs of the notice, in the order they are read.
  const NOTICE = [
    'export.notice.values',
    'export.notice.responsibility',
    'export.notice.issuer',
    'export.notice.liability',
  ] as const;

  const formatId = $props.id();

  // The draft asked for; none while no export is.
  let asked = $state<ExportAsked>();
  let agreed = $state(false);
  let confirmed = $state(false);
  let running = $state(false);
  // Why nothing was written the last time, and in which format.
  let failure = $state<{ readonly why: ExportFailure; readonly syntax: SyntaxKind }>();

  // What was compared is not the draft any more: only closing is left.
  const outdated = $derived(failure?.why.kind === 'changed');

  const noticeOpen = $derived(asked !== undefined && !settings.shown.exportNoticeAgreed);
  const dialogOpen = $derived(asked !== undefined && settings.shown.exportNoticeAgreed);
  const broken = $derived(failure?.why.kind === 'rejected' ? brokenRules(failure.why.check) : []);
  const said = $derived(
    failure === undefined
      ? []
      : failureMessages(failure.why, failure.syntax, {
          term: (identifier) => i18n.termName(identifier),
          syntax: (syntax) => i18n.t(SYNTAX_KEYS[syntax]),
        }),
  );

  /** Begins the export of a draft. */
  export function start(draft: ExportAsked): void {
    asked = draft;
    agreed = false;
    confirmed = false;
    failure = undefined;
  }

  function end(): void {
    asked = undefined;
    failure = undefined;
  }

  // A setting that cannot be written stays in effect for now, and is asked
  // for again the next time the program runs.
  function keep(change: Parameters<typeof settings.keepNow>[0]): void {
    settings.keepNow(change).catch(() => undefined);
  }

  function agree(): void {
    if (agreed) {
      keep({ exportNoticeAgreed: true });
    }
  }

  function choose(syntax: SyntaxKind): void {
    if (!outdated) {
      failure = undefined;
    }
    keep({ exportSyntax: syntax });
  }

  async function run(): Promise<void> {
    if (asked === undefined || !confirmed || running) {
      return;
    }
    const syntax = settings.shown.exportSyntax;
    running = true;
    failure = undefined;
    const outcome = await exportInvoice(asked.draft, asked.revision, syntax).catch(
      () => ({ kind: 'internal' }) as const,
    );
    running = false;
    switch (outcome.kind) {
      case 'exported':
        end();
        onexported(outcome.name);
        return;
      case 'closed':
        end();
        return;
      case 'cancelled':
        return;
      case 'changed':
        confirmed = false;
        failure = { why: outcome, syntax };
        return;
      default:
        failure = { why: outcome, syntax };
    }
  }
</script>

<Dialog
  bind:open={
    () => noticeOpen,
    (open) => {
      if (!open && noticeOpen) {
        end();
      }
    }
  }
  title={i18n.t('export.notice.title')}
  closeLabel={i18n.t('export.cancel')}
>
  <Note tone="text">{i18n.t('export.notice.tool')}</Note>
  <ul class="export__points">
    {#each NOTICE as text (text)}
      <li><Note tone="text">{i18n.t(text)}</Note></li>
    {/each}
  </ul>
  <Checkbox label={i18n.t('export.notice.agree')} bind:checked={agreed} />
  {#snippet actions()}
    <Button onclick={end}>{i18n.t('export.cancel')}</Button>
    <Button emphasis="primary" disabled={!agreed} onclick={agree}>
      {i18n.t('export.notice.continue')}
    </Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={
    () => dialogOpen,
    (open) => {
      if (!open && dialogOpen) {
        end();
      }
    }
  }
  title={i18n.t('export.title')}
  closeLabel={i18n.t('export.cancel')}
  held={running}
  wide={broken.length > 0}
>
  <div class="export__parts">
    <div class="export__format">
      <span id="{formatId}-label">{i18n.t('export.format')}</span>
      <Segments
        id={formatId}
        labelledBy="{formatId}-label"
        options={SYNTAXES.map((syntax) => ({ value: syntax, label: i18n.t(SYNTAX_KEYS[syntax]) }))}
        bind:value={() => settings.shown.exportSyntax, choose}
      />
    </div>
    {#if asked !== undefined && asked.lookAt.length > 0}
      <Note tone="warning">
        {i18n.t('export.lookAt', {
          values: asked.lookAt.map(({ name, values }) => i18n.t(name, values)).join(', '),
        })}
      </Note>
    {/if}
    <!-- What was sent already is not put right by sending it again. -->
    {#if asked?.ofInvoice === true}
      <Note>{i18n.t('export.sentAlready')}</Note>
    {/if}
    <Checkbox
      label={i18n.t('export.confirm')}
      disabled={running || outdated}
      bind:checked={confirmed}
    />
    {#if said.length > 0}
      <Note tone="danger" role="alert">
        {said.map(({ name, values }) => i18n.t(name, values)).join(' ')}
      </Note>
    {/if}
    {#if broken.length > 0}
      <SubHeading text={i18n.t('export.rules')} />
      <FindingsTable findings={broken} />
    {/if}
  </div>
  {#snippet actions()}
    <Button disabled={running} onclick={end}>{i18n.t('export.cancel')}</Button>
    <Button emphasis="primary" disabled={!confirmed || running} onclick={() => void run()}>
      {i18n.t('app.export')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .export__points {
    display: flex;
    flex-direction: column;
    gap: var(--export-points-gap);
    margin: var(--export-points-margin);
    padding-inline-start: var(--export-points-indent);
  }

  .export__parts {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--export-parts-gap);
  }

  .export__format {
    display: flex;
    align-items: center;
    gap: var(--export-format-gap);
  }
</style>
