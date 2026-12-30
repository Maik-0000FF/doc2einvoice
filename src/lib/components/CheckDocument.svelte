<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The document a check is about, in the pane beside its result: the XML that
  // was checked and, where it is embedded in a PDF, the pages of that PDF, one
  // of the two or both to compare them. Each view has its tools in a row of
  // its own; a document of XML alone has them in the title row and no switch.
  //
  // Both are split along the longer side of the pane (views.ts `splitOf`).
  //
  // | What happens                             | Shown afterwards              |
  // | ---------------------------------------- | ----------------------------- |
  // | opened                                   | what was chosen last          |
  // | chosen by the switch                     | that, kept for the next check |
  // | both chosen, the pane too small for them | the one shown last by itself; |
  // |                                          | both again once they fit      |
  // | a finding leads to the XML (`showXml`)   | the XML in place of the PDF,  |
  // |                                          | not kept; both stay           |
  // | searched (`openSearch`)                  | the view with the focus, or   |
  // |                                          | the only one; else the XML    |
  // | the pages cannot be shown                | a note in their place         |
  // | what has the focus goes, as the pages    | the focus on the view that is |
  // | where both no longer fit                 | left                          |
  //
  // The XML stays while the pages alone are seen, unseen and out of reach, so
  // that it keeps its place, what is folded and what was searched for. The
  // pages are taken down, as their pictures take memory, and put up again as
  // they stood.
  import { tick, untrack, type Snippet } from 'svelte';
  import CornerUpLeft from '@lucide/svelte/icons/corner-up-left';

  import { DEFAULT_SETTINGS, settings, SHARE_WHOLE } from '#lib/app/settings.svelte.ts';
  import { shownView, type SingleView, splitOf } from '#lib/check/views.ts';
  import { i18n } from '#lib/i18n/i18n.svelte.ts';
  import type { CheckPage } from '#lib/ipc/bindings/CheckPage.ts';
  import type { CheckView } from '#lib/ipc/bindings/CheckView.ts';
  import type { Settings } from '#lib/ipc/bindings/Settings.ts';
  import type { XmlOutcome } from '#lib/ipc/bindings/XmlOutcome.ts';
  import type { XmlPosition } from '#lib/ipc/bindings/XmlPosition.ts';
  import { checkPages } from '#lib/ipc/check-pages.ts';
  import { checkXmlCopy, checkXmlSearch, checkXmlTag, checkXmlValue } from '#lib/ipc/check-xml.ts';
  import { pageImageUrl } from '#lib/ipc/page-image.ts';
  import { pageText } from '#lib/ipc/page-text.ts';

  import { keysOf, MAC_OS } from './base/actions.ts';
  import Button from './base/Button.svelte';
  import type { DockedPane } from './base/dock.ts';
  import { isTextInput } from './base/fields.ts';
  import { KEY } from './base/keys.ts';
  import Note from './base/Note.svelte';
  import PaneHead from './base/PaneHead.svelte';
  import type { ViewStand } from './base/pdf-view.ts';
  import PdfView from './base/PdfView.svelte';
  import Segments from './base/Segments.svelte';
  import { pixelsOf, type SplitAxis } from './base/split.ts';
  import SplitViews from './base/SplitViews.svelte';
  import XmlView from './base/XmlView.svelte';

  let {
    id,
    embedded,
    xml,
    missed,
    onback,
    pane,
    dockTools,
    stood = $bindable(),
    bothStood = $bindable(),
  }: {
    /** The identifier the core holds the check by. */
    id: number;
    /** Whether the XML is embedded in a PDF, whose pages can be shown. */
    embedded: boolean;
    /** The XML as the core answered; none until it did. */
    xml: XmlOutcome | undefined;
    /** How far the XML has the place looked at last, where it does not have it. */
    missed: 'around' | 'none' | undefined;
    /** Leads back to the finding whose place was looked at last, if one was. */
    onback: (() => void) | undefined;
    /** How the pane stands beside the result. */
    pane: DockedPane;
    /** What moves and folds the pane. */
    dockTools: Snippet<[DockedPane]>;
    /** How the view of the pages stood, to put it up so again. */
    stood?: ViewStand | undefined;
    /** How both views stood beside each other last, to stand so again. */
    bothStood?: SplitAxis | undefined;
  } = $props();

  const say = i18n.t.bind(i18n);
  /** The key that leads back, as the view of the XML takes it. */
  const BACK = { keys: [{ key: KEY.Escape }] } as const;
  const SHARE_SETTING = {
    across: 'checkSplitWidthShare',
    down: 'checkSplitHeightShare',
  } as const;
  /** The tokens of the least room of each view, and of the gutter between them. */
  const LEAST = {
    across: { xml: '--xml-pane-min-width', pdf: '--pdf-pane-min-width' },
    down: { xml: '--xml-pane-min-height', pdf: '--pdf-pane-min-height' },
  } as const;
  const GUTTER = '--split-gutter';
  const SHOWN = { xml: 'first', pdf: 'second', both: 'both' } as const;

  // What cannot be kept stays shown, and is kept with the next change.
  function keep(change: Partial<Settings>): void {
    settings.keepNow(change).catch(() => undefined);
  }

  let root = $state<HTMLElement>();
  let pdfPart = $state<HTMLElement | null>();
  let width = $state(0);
  let height = $state(0);

  // What was chosen here, and which of the two was last shown by itself.
  let chosen = $state<CheckView>(untrack(() => settings.shown.checkView));
  let single = $state<SingleView>(untrack(() => (chosen === 'pdf' ? 'pdf' : 'xml')));

  // How both stood until now, which holds them within the margin of `splitOf`:
  // also past a time without room for both, or with the document hidden.
  let stoodBefore = untrack(() => bothStood);
  const split = $derived.by(() => {
    if (root === undefined) {
      return 'down';
    }
    const style = getComputedStyle(root);
    const rootFont = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
    const read = (token: string): number => pixelsOf(style.getPropertyValue(token), rootFont);
    const least = (way: SplitAxis): { xml: number; pdf: number } => ({
      xml: read(LEAST[way].xml),
      pdf: read(LEAST[way].pdf),
    });
    const now = splitOf(
      width,
      height,
      { across: least('across'), down: least('down') },
      read(GUTTER),
      stoodBefore,
    );
    stoodBefore = now ?? stoodBefore;
    return now;
  });
  $effect(() => {
    if (split !== undefined) {
      bothStood = split;
    }
  });
  const view = $derived(embedded ? shownView(chosen, single, split) : 'xml');
  const axis = $derived(split ?? 'down');
  // The share of the XML: moved here at once, kept once the line is set.
  let share = $derived(settings.shown[SHARE_SETTING[axis]] / SHARE_WHOLE);

  function choose(next: CheckView): void {
    chosen = next;
    if (next !== 'both') {
      single = next;
    }
    keep({ checkView: next });
  }

  let xmlView = $state<{
    reveal: (line: number) => Promise<void>;
    openSearch: () => Promise<void>;
    focus: () => void;
  } | null>();
  let pdfView = $state<{ openSearch: () => Promise<void>; focus: () => void } | null>();

  // The pages of the PDF, asked for once they are to be seen; null where they
  // cannot be shown.
  let pages = $state.raw<readonly CheckPage[] | null>();
  let pagesAsked: Promise<void> | undefined;
  function askPages(): Promise<void> {
    pagesAsked ??= checkPages(id)
      .catch(() => null)
      .then((answer) => {
        pages = answer;
      });
    return pagesAsked;
  }
  $effect(() => {
    if (view !== 'xml') {
      untrack(() => void askPages());
    }
  });

  // The focus in a view, or on the line between both, does not fall to the
  // page as that goes. One moved elsewhere meanwhile is left alone.
  $effect.pre(() => {
    const next = view;
    untrack(() => {
      const pane = root;
      if (pane?.contains(document.activeElement) === true) {
        void tick().then(() => {
          const now = document.activeElement;
          const lost = now === null || now === document.body || now.closest('[inert]') !== null;
          if (!lost) {
            return;
          }
          const left = next === 'pdf' ? pdfView : xmlView;
          if (left !== undefined && left !== null) {
            left.focus();
          } else {
            pane.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]')?.focus();
          }
        });
      }
    });
  });

  /** Shows the XML, in place of the pages where they are seen alone. */
  export async function showXml(): Promise<void> {
    single = 'xml';
    if (chosen === 'pdf') {
      chosen = 'xml';
    }
    await tick();
  }

  /** Leads to a line of the XML, with the focus on it. */
  export async function reveal(line: number): Promise<void> {
    await showXml();
    await xmlView?.reveal(line);
  }

  /** Puts the focus on the XML. */
  export async function focusXml(): Promise<void> {
    await showXml();
    xmlView?.focus();
  }

  /** Opens the search of the view with the focus, or of the only one seen. */
  export async function openSearch(): Promise<void> {
    if (view === 'pdf') {
      await askPages();
      await tick();
    }
    const inPages = view === 'pdf' || pdfPart?.contains(document.activeElement) === true;
    if (inPages && pdfView !== undefined && pdfView !== null) {
      await pdfView.openSearch();
      return;
    }
    await showXml();
    await xmlView?.openSearch();
  }

  /**
   * Whether Escape, pressed where no view takes it for itself, leads back to
   * the finding.
   *
   * | Pressed                                   | Leads back                    |
   * | ----------------------------------------- | ----------------------------- |
   * | in this pane, as on the pages             | yes                           |
   * | in a field of it, as that of the page     | no: the field gives up what   |
   * |                                           | was typed                     |
   * | anywhere, the XML that was led to cannot  | yes                           |
   * | be shown                                  |                               |
   * | elsewhere                                 | no                            |
   */
  export function leadsBack(target: EventTarget | null): boolean {
    if (isTextInput(target)) {
      return false;
    }
    const here = target instanceof Node && root?.contains(target) === true;
    return here || (xml !== undefined && xml.kind !== 'lines');
  }

  const choices = $derived([
    { value: 'xml' as const, label: i18n.t('xml.title') },
    { value: 'pdf' as const, label: i18n.t('draft.pdf.title') },
    {
      value: 'both' as const,
      label: i18n.t('check.document.both'),
      unavailable: split === undefined ? i18n.t('check.document.bothNoRoom') : undefined,
    },
  ]);
</script>

{#snippet switcher()}
  <Segments
    label={i18n.t('check.document.view')}
    options={choices}
    bind:value={() => view, choose}
  />
{/snippet}

{#snippet title(viewTools?: Snippet)}
  <PaneHead
    title={i18n.t('check.document.title')}
    grab={pane.movable ? pane.grab : undefined}
    dragging={pane.dragging}
    middle={embedded ? switcher : undefined}
  >
    {#snippet tools()}
      {#if onback !== undefined}
        <Button
          icon={CornerUpLeft}
          label={i18n.t('check.xml.back')}
          hint={{ text: i18n.t('check.xml.backHint'), keys: keysOf(BACK, say, MAC_OS) }}
          onclick={onback}
        />
      {/if}
      {@render viewTools?.()}
      {#if pane.movable}{@render dockTools(pane)}{/if}
    {/snippet}
  </PaneHead>
{/snippet}

{#snippet xmlHead(viewTools?: Snippet)}
  {#if !embedded}
    {@render title(viewTools)}
  {:else if viewTools !== undefined}
    <div class="document__tools pane-head">{@render viewTools()}</div>
  {/if}
  {#if missed !== undefined}
    <div class="document__note">
      <Note tone="warning" role="status">
        {i18n.t(missed === 'around' ? 'check.xml.placeAround' : 'check.xml.placeMissing')}
      </Note>
    </div>
  {/if}
{/snippet}

{#snippet xmlPart()}
  {#if xml?.kind === 'lines'}
    <XmlView
      bind:this={xmlView}
      lines={xml.lines}
      value={(line: number) => checkXmlValue(id, line)}
      tag={(line: number) => checkXmlTag(id, line)}
      search={(asked: string) => checkXmlSearch(id, asked)}
      copy={(from: XmlPosition, to: XmlPosition) => checkXmlCopy(id, from, to)}
      {say}
      {onback}
    >
      {#snippet head(viewTools: Snippet)}
        {@render xmlHead(viewTools)}
      {/snippet}
    </XmlView>
  {:else}
    {@render xmlHead()}
    {#if xml !== undefined}
      <div class="document__note">
        <Note tone="warning">
          {xml.kind === 'tooMany'
            ? i18n.t('check.xml.tooMany', { most: xml.most.toLocaleString(i18n.notation) })
            : i18n.t('check.xml.failed')}
        </Note>
      </div>
    {/if}
  {/if}
{/snippet}

{#snippet pagesPart()}
  <div class="document__pages" bind:this={pdfPart}>
    {#if pages === null}
      <div class="document__note">
        <Note tone="warning">{i18n.t('draft.pdf.undrawable')}</Note>
      </div>
    {:else if pages !== undefined}
      <PdfView
        bind:this={pdfView}
        {pages}
        source={(page: number, pixels: number) => pageImageUrl(id, page, pixels)}
        text={(page: number) => pageText(id, page)}
        {say}
        {stood}
        onstand={(stand: ViewStand) => {
          stood = stand;
        }}
      />
    {/if}
  </div>
{/snippet}

<div class="document pane" bind:this={root}>
  {#if embedded}
    {@render title()}
  {/if}
  <SplitViews
    first={xmlPart}
    second={pagesPart}
    shown={SHOWN[view]}
    {axis}
    bind:share
    home={DEFAULT_SETTINGS[SHARE_SETTING[axis]] / SHARE_WHOLE}
    least={{ first: LEAST[axis].xml, second: LEAST[axis].pdf }}
    label={i18n.t('check.document.splitViews')}
    bind:width
    bind:height
    onsettle={(set: number) => {
      keep({ [SHARE_SETTING[axis]]: Math.round(set * SHARE_WHOLE) });
    }}
  />
</div>

<style>
  .document {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .document__pages {
    height: 100%;
  }

  .document__tools {
    display: flex;
    flex: none;
    align-items: center;
    box-sizing: border-box;
    min-height: var(--pane-head-height);
    padding: var(--pane-head-padding);
  }

  .document__note {
    padding: var(--invoice-check-result-padding);
  }
</style>
