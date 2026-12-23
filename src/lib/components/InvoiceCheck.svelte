<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The check of an e-invoice, in a tab of its own: the window has the file
  // checked, and the result the core answered is shown here (`initial`). It
  // can be checked again as another profile; a check that is refused then
  // leaves the result before, with a note why.
  //
  // The result is the main pane, the XML that was checked stands beside it, as
  // the PDF beside the form of a draft (Dock.svelte), in an arrangement of its
  // own: a table of findings takes another width than a form.
  //
  // | Done                                    | Afterwards                     |
  // | --------------------------------------- | ------------------------------ |
  // | the place of a finding pressed          | the XML stands open, also      |
  // |                                         | where it was hidden or folded, |
  // |                                         | at the line of that place, the |
  // |                                         | focus on it                    |
  // | one the XML does not have, or not       | the same, or the line as it    |
  // | exactly                                 | was, with a note that says so  |
  // | another place before the first is shown | the last one pressed           |
  // | Escape in the XML, or "Back to finding" | the result open, the focus on  |
  // |                                         | the place pressed last         |
  // | Escape where the XML cannot be shown    | the same, wherever the focus   |
  // |                                         | is: no view takes the key      |
  // | checked again                           | no finding to go back to: the  |
  // |                                         | table is another one           |
  // | Ctrl+F, wherever the focus is           | the XML open, its search with  |
  // |                                         | the focus; nothing while the   |
  // |                                         | check is covered               |
  // | the button or key of the window         | the XML shown or hidden        |
  import { type Snippet, tick, untrack } from 'svelte';

  import CornerUpLeft from '@lucide/svelte/icons/corner-up-left';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';

  import {
    DEFAULT_SETTINGS,
    PLACE_LABEL,
    settings,
    SHARE_WHOLE,
  } from '#lib/app/settings.svelte.ts';
  import { refusalMessage } from '#lib/check/summary.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { CheckOutcome } from '#lib/ipc/bindings/CheckOutcome.ts';
  import type { InvoiceCheck } from '#lib/ipc/bindings/InvoiceCheck.ts';
  import type { CheckFolded } from '#lib/ipc/bindings/CheckFolded.ts';
  import type { ProfileKind } from '#lib/ipc/bindings/ProfileKind.ts';
  import type { Refusal } from '#lib/ipc/bindings/Refusal.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import type { XmlPosition } from '#lib/ipc/bindings/XmlPosition.ts';
  import type { XmlOutcome } from '#lib/ipc/bindings/XmlOutcome.ts';
  import {
    checkXml,
    checkXmlCopy,
    checkXmlPlace,
    checkXmlRepeated,
    checkXmlSearch,
    checkXmlTag,
    checkXmlValue,
  } from '#lib/ipc/check-xml.ts';
  import { checkInvoiceAgain, closeCheck } from '#lib/ipc/check-invoice.ts';

  import { keysOf, MAC_OS } from './base/actions.ts';
  import Button from './base/Button.svelte';
  import {
    DOCK_EDGES,
    type DockAxis,
    type DockedPane,
    type DockEdge,
    type DockFold,
    type DockPane,
    FOLD_ICON,
  } from './base/dock.ts';
  import Dock from './base/Dock.svelte';
  import { KEY } from './base/keys.ts';
  import Menu from './base/Menu.svelte';
  import Note from './base/Note.svelte';
  import { isDialogOpen } from './base/overlay.ts';
  import PaneHead from './base/PaneHead.svelte';
  import { viewActionOfKey } from './base/pdf-view.ts';
  import { scrollArea } from './base/scroll-area.ts';
  import XmlView from './base/XmlView.svelte';
  import CheckResult from './CheckResult.svelte';

  let {
    id,
    initial,
    openName = $bindable(),
    xmlShown = $bindable(true),
    xmlRoom = $bindable(true),
    covered = false,
  }: {
    /** The identifier the core holds the check by. */
    id: number;
    /** The result as the core answered when the file was checked. */
    initial: InvoiceCheck;
    /** The name of the file whose result is shown. */
    openName?: string | undefined;
    /** Whether the XML stands beside the result. */
    xmlShown?: boolean;
    /** Whether both find room open beside each other: reported. */
    xmlRoom?: boolean;
    /** Whether the check is not seen, as under the start page. */
    covered?: boolean;
  } = $props();

  // How the panes stand, as the settings hold it: the shares in thousandths
  // there. All of it stays while the XML is hidden.
  const shares = $derived({
    across: settings.shown.checkWidthShare / SHARE_WHOLE,
    down: settings.shown.checkHeightShare / SHARE_WHOLE,
  });
  const HOMES = {
    across: DEFAULT_SETTINGS.checkWidthShare / SHARE_WHOLE,
    down: DEFAULT_SETTINGS.checkHeightShare / SHARE_WHOLE,
  } as const;
  const SHARE_SETTING = { across: 'checkWidthShare', down: 'checkHeightShare' } as const;
  const FOLD_OF_SETTING: Readonly<Record<CheckFolded, DockFold>> = {
    none: 'none',
    result: 'main',
    xml: 'aside',
  };
  const SETTING_OF_FOLD: Readonly<Record<DockFold, CheckFolded>> = {
    none: 'none',
    main: 'result',
    aside: 'xml',
  };
  const PANE_LEAST = {
    main: { across: 'var(--check-pane-min-width)', down: 'var(--check-pane-min-height)' },
    aside: { across: 'var(--xml-pane-min-width)', down: 'var(--xml-pane-min-height)' },
  } as const;

  // What cannot be kept stays shown, and is kept with the next change.
  function keepArrangement(change: Partial<Settings>): void {
    settings.keepNow(change).catch(() => undefined);
  }

  let dock = $state<{ open: (pane: DockPane) => void }>();
  let xmlView = $state<{
    reveal: (line: number) => Promise<void>;
    openSearch: () => Promise<void>;
    focus: () => void;
  }>();

  // The XML, asked for once it is shown: a check looked at for its verdict
  // alone costs nothing more.
  let xml = $state.raw<XmlOutcome>();
  let xmlAsked: Promise<void> | undefined;
  $effect(() => {
    if (xmlShown) {
      untrack(() => void askXml());
    }
  });
  /** Asks for the XML, once; settles when it is there, whoever asked first. */
  function askXml(): Promise<void> {
    xmlAsked ??= checkXml(id)
      .catch(() => ({ kind: 'internal' }) as const)
      .then((outcome) => {
        xml = outcome;
      });
    return xmlAsked;
  }

  /** Shows the XML, wherever it was: hidden, folded or not read yet. */
  async function openXml(): Promise<void> {
    xmlShown = true;
    await askXml();
    await tick();
    dock?.open('aside');
    await tick();
  }

  // What leads back to the finding whose place was looked at last.
  let back = $state.raw<() => void>();
  // How far the XML has the place looked at last, where it does not have it.
  let missed = $state<'around' | 'none'>();

  async function showPlace(location: string, toFinding: () => void): Promise<void> {
    back = toFinding;
    missed = undefined;
    await openXml();
    const place = await checkXmlPlace(id, location).catch(() => null);
    // Another place was pressed meanwhile, or the invoice checked again.
    if (back !== toFinding || xml?.kind !== 'lines') {
      return;
    }
    if (place === null) {
      missed = 'none';
      xmlView?.focus();
      return;
    }
    missed = place.exact ? undefined : 'around';
    await xmlView?.reveal(place.line);
  }

  async function backToFinding(): Promise<void> {
    dock?.open('main');
    await tick();
    back?.();
  }

  /** Shows the XML beside the result, or hides it. */
  export function toggleXml(): void {
    xmlShown = !xmlShown;
    if (xmlShown) {
      void tick().then(() => {
        dock?.open('aside');
      });
    } else {
      // Shown again, the XML stands at its beginning, not at that place.
      missed = undefined;
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    // A key the view of the XML took already, or one for a dialog.
    if (covered || check === undefined || event.defaultPrevented || isDialogOpen()) {
      return;
    }
    if (viewActionOfKey(event) === 'search') {
      event.preventDefault();
      void openXml().then(() => xmlView?.openSearch());
    } else if (
      event.key === KEY.Escape &&
      back !== undefined &&
      xmlShown &&
      xml !== undefined &&
      xml.kind !== 'lines'
    ) {
      event.preventDefault();
      void backToFinding();
    }
  }

  // The elements on the way to the findings that the document has several of:
  // they are named with their number. Asked for with each result that has
  // findings; until it is answered, and where it is not, the places alone tell.
  let repeated = $state.raw<readonly string[]>([]);
  $effect(() => {
    const locations = [
      ...(check?.schemaFindings ?? []),
      ...(check?.ruleSets ?? []).flatMap((ruleSet) => ruleSet.findings),
    ].map((finding) => finding.location);
    let current = true;
    repeated = [];
    if (locations.length > 0) {
      checkXmlRepeated(id, locations)
        .then((answer) => {
          if (current) {
            repeated = answer;
          }
        })
        .catch(() => undefined);
    }
    return () => {
      current = false;
    };
  });

  // The result shown; none once the check is closed.
  let check = $state<InvoiceCheck | undefined>(untrack(() => initial));
  // A check again runs, and nothing starts another one meanwhile.
  let busy = $state(false);
  let refusal = $state<Refusal>();
  // Set if the core could not be asked at all; the text is its own.
  let failure = $state<string>();

  $effect.pre(() => {
    openName = check?.fileName;
  });

  const refused = $derived(refusal === undefined ? undefined : refusalMessage(refusal));

  // What a check again as another profile shows:
  //
  // | Answer     | Shown afterwards                                         |
  // | ---------- | -------------------------------------------------------- |
  // | checked    | the result as that profile                               |
  // | refused    | the reason, beside the result before, which stays        |
  // | failed     | the text of the core, beside the result before           |
  function show(outcome: CheckOutcome): void {
    failure = undefined;
    switch (outcome.kind) {
      case 'checked':
        check = outcome.check;
        back = undefined;
        missed = undefined;
        refusal = undefined;
        return;
      case 'refused':
        refusal = outcome.refusal;
        return;
      case 'cancelled':
      case 'open':
        return;
    }
  }

  async function again(profile: ProfileKind): Promise<void> {
    if (busy) {
      return;
    }
    busy = true;
    try {
      show(await checkInvoiceAgain(id, profile));
    } catch (error) {
      failure = String(error);
    } finally {
      busy = false;
    }
  }

  /** Closes the check: nothing is shown any more, and the core lets go of it. */
  export function close(): void {
    closeCheck(id).catch(() => undefined);
    check = undefined;
    refusal = undefined;
    failure = undefined;
    xml = undefined;
  }

  const say = i18n.t.bind(i18n);
  /** The key that leads back, as the view of the XML takes it. */
  const BACK = { keys: [{ key: KEY.Escape }] } as const;
</script>

{#snippet dockTools(pane: DockedPane)}
  <Menu
    label={i18n.t('draft.dock.place')}
    hint={i18n.t('draft.dock.place')}
    icon={Ellipsis}
    compact
    entries={DOCK_EDGES.map((edge) => ({
      kind: 'item' as const,
      id: edge,
      label: i18n.t(PLACE_LABEL[edge]),
      disabled: edge === pane.edge,
    }))}
    onchoose={(edge: DockEdge) => {
      pane.moveTo(edge);
    }}
  />
  <Button
    icon={FOLD_ICON}
    label={i18n.t('draft.dock.fold')}
    hint={i18n.t('draft.dock.fold')}
    onclick={pane.fold}
  />
{/snippet}

{#snippet resultPane(pane: DockedPane)}
  <div class="check__pane pane">
    <PaneHead
      title={i18n.t('check.title')}
      grab={pane.movable ? pane.grab : undefined}
      dragging={pane.dragging}
    >
      {#snippet tools()}
        {#if pane.movable}{@render dockTools(pane)}{/if}
      {/snippet}
    </PaneHead>
    <div class="check__result" {@attach scrollArea('y')}>
      {#if check !== undefined}
        <CheckResult
          {check}
          {busy}
          {repeated}
          onprofile={(profile: ProfileKind) => {
            void again(profile);
          }}
          onplace={(location: string, toFinding: () => void) => {
            void showPlace(location, toFinding);
          }}
        />
      {/if}
    </div>
  </div>
{/snippet}

{#snippet xmlPane(pane: DockedPane)}
  {#snippet xmlHead(viewTools?: Snippet)}
    <PaneHead
      title={i18n.t('xml.title')}
      grab={pane.movable ? pane.grab : undefined}
      dragging={pane.dragging}
    >
      {#snippet tools()}
        {#if back !== undefined}
          <Button
            icon={CornerUpLeft}
            label={i18n.t('check.xml.back')}
            hint={{ text: i18n.t('check.xml.backHint'), keys: keysOf(BACK, say, MAC_OS) }}
            onclick={() => {
              void backToFinding();
            }}
          />
        {/if}
        {@render viewTools?.()}
        {#if pane.movable}{@render dockTools(pane)}{/if}
      {/snippet}
    </PaneHead>
    {#if missed !== undefined}
      <div class="check__missed">
        <Note tone="warning" role="status">
          {i18n.t(missed === 'around' ? 'check.xml.placeAround' : 'check.xml.placeMissing')}
        </Note>
      </div>
    {/if}
  {/snippet}
  <div class="check__pane pane">
    {#if xml?.kind === 'lines'}
      <XmlView
        bind:this={xmlView}
        lines={xml.lines}
        value={(line: number) => checkXmlValue(id, line)}
        tag={(line: number) => checkXmlTag(id, line)}
        search={(asked: string) => checkXmlSearch(id, asked)}
        copy={(from: XmlPosition, to: XmlPosition) => checkXmlCopy(id, from, to)}
        {say}
        onback={back === undefined
          ? undefined
          : () => {
              void backToFinding();
            }}
      >
        {#snippet head(viewTools: Snippet)}
          {@render xmlHead(viewTools)}
        {/snippet}
      </XmlView>
    {:else}
      {@render xmlHead()}
      {#if xml !== undefined}
        <div class="check__unshown">
          <Note tone="warning">
            {xml.kind === 'tooMany'
              ? i18n.t('check.xml.tooMany', { most: xml.most.toLocaleString(i18n.notation) })
              : i18n.t('check.xml.failed')}
          </Note>
        </div>
      {/if}
    {/if}
  </div>
{/snippet}

<svelte:window {onkeydown} />

<section class="check" aria-busy={busy}>
  {#if failure !== undefined}
    <Note tone="danger" size="body" long role="alert">
      {i18n.t('check.failed', { detail: failure })}
    </Note>
  {:else if refused !== undefined}
    <Note tone="danger" size="body" long role="alert">{i18n.t(refused.name, refused.values)}</Note>
  {/if}

  {#if check !== undefined}
    <div class="check__frame">
      <Dock
        bind:this={dock}
        main={resultPane}
        aside={xmlShown ? xmlPane : undefined}
        place={settings.shown.checkPlace}
        {shares}
        homes={HOMES}
        initial={untrack(() => FOLD_OF_SETTING[settings.shown.checkFolded])}
        least={PANE_LEAST}
        names={{ main: i18n.t('check.title'), aside: i18n.t('xml.title') }}
        unfold={i18n.t('draft.dock.unfold')}
        split={i18n.t('check.xml.split')}
        bind:room={xmlRoom}
        onplace={(checkPlace: DockEdge) => {
          keepArrangement({ checkPlace });
        }}
        onshare={(axis: DockAxis, share: number) => {
          keepArrangement({ [SHARE_SETTING[axis]]: Math.round(share * SHARE_WHOLE) });
        }}
        onkeep={(kept: DockFold) => {
          keepArrangement({ checkFolded: SETTING_OF_FOLD[kept] });
        }}
      />
    </div>
  {/if}
</section>

<style>
  .check {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    gap: var(--invoice-check-gap);
    box-sizing: border-box;
    width: 100%;
    min-height: var(--invoice-check-min-height);
  }

  .check__frame {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    width: 100%;
    min-height: 0;
  }

  .check__pane {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .check__result {
    flex: 1;
    box-sizing: border-box;
    min-height: 0;
    padding: var(--invoice-check-result-padding);
  }

  .check__missed,
  .check__unshown {
    padding: var(--invoice-check-result-padding);
  }
</style>
