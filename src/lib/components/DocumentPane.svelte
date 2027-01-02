<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // An e-invoice in the pane beside the work on it, as beside the result of its
  // check: its XML and, where it is embedded in a PDF, the pages of that PDF, one
  // of the two or both to compare them. Each view has its tools in a row of
  // its own; a document of XML alone has them in the title row and no switch.
  //
  // What differs with the work its owner gives: its title, which view is shown
  // first and where the choice is kept, how the pages are had, and what leads
  // back from the XML and is called.
  //
  // Both are split along the longer side of the pane (views.ts `splitOf`).
  //
  // | What happens                             | Shown afterwards              |
  // | ---------------------------------------- | ----------------------------- |
  // | opened                                   | what the owner says, such as  |
  // |                                          | what was chosen last          |
  // | chosen by the switch                     | that, told to the owner       |
  // | both chosen, the pane too small for them | the one shown last by itself; |
  // |                                          | both again once they fit      |
  // | the owner leads to the XML (`showXml`)   | the XML in place of the PDF,  |
  // |                                          | not told; both stay           |
  // | it leads to the pages (`focusPages`)     | the PDF in place of the XML,  |
  // |                                          | not told, also where both are |
  // |                                          | chosen without room for them  |
  // | it marks a place on the pages            | framed, scrolled to           |
  // | searched (`openSearch`)                  | the view with the focus, or   |
  // |                                          | the only one; else that under |
  // |                                          | the pointer where the owner   |
  // |                                          | says so, else the XML         |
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
  import {
    documentXmlCopy,
    documentXmlSearch,
    documentXmlTag,
    documentXmlValue,
  } from '#lib/ipc/document-xml.ts';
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
  import type { ShownMark, WayBack } from './document-lead.svelte.ts';

  let {
    id,
    title,
    embedded,
    xml,
    missed,
    marked,
    initialView,
    onview,
    onxml,
    askPages,
    back,
    onback,
    pane,
    dockTools,
    stood = $bindable(),
    bothStood = $bindable(),
  }: {
    /** The identifier the core holds the document by. */
    id: number;
    /** What the document is called in the title row. */
    title: string;
    /** Whether the XML is embedded in a PDF, whose pages can be shown. */
    embedded: boolean;
    /** The XML as the core answered; none until it did. */
    xml: XmlOutcome | undefined;
    /** How far the XML has the place looked at last, where it does not have it. */
    missed: 'around' | 'none' | undefined;
    /** The place framed on the pages, scrolled to as it comes. */
    marked?: ShownMark | undefined;
    /** What is shown at first. */
    initialView: CheckView;
    /** The user chose what is shown. */
    onview: (view: CheckView) => void;
    /** The XML comes to be seen: it is needed from now on; settles once it is there. */
    onxml: () => Promise<void>;
    /** The sizes of the pages of the PDF; null where they cannot be shown. */
    askPages: () => Promise<readonly CheckPage[] | null>;
    /** What leads back to where the XML was looked at from, if it was led to. */
    back: WayBack | undefined;
    /** Leads back there. */
    onback: () => void;
    /** How the pane stands beside the work. */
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
  // How both views share the pane is one setting for every owner: it depends on
  // what is compared, which is the same beside a check and beside a draft.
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
  let chosen = $state<CheckView>(untrack(() => initialView));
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
    onview(next);
  }

  let backButton = $state<{ focus: () => void } | null>();
  let xmlView = $state<{
    reveal: (line: number, focused?: boolean) => Promise<void>;
    openSearch: () => Promise<void>;
    focus: () => void;
  } | null>();
  let pdfView = $state<{ openSearch: () => Promise<void>; focus: () => void } | null>();

  // The pages of the PDF, asked for once they are to be seen; null where they
  // cannot be shown.
  let pages = $state.raw<readonly CheckPage[] | null>();
  let pagesAsked: Promise<void> | undefined;
  function readPages(): Promise<void> {
    pagesAsked ??= askPages()
      .catch(() => null)
      .then((answer) => {
        pages = answer;
      });
    return pagesAsked;
  }
  $effect(() => {
    if (view !== 'xml') {
      untrack(() => void readPages());
    }
    if (view !== 'pdf') {
      untrack(() => void onxml());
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

  /**
   * Puts the focus on the pages, shown in place of the XML where that is seen
   * alone, or on the button that leads back where they cannot be shown.
   */
  export async function focusPages(): Promise<void> {
    single = 'pdf';
    if (chosen === 'xml') {
      chosen = 'pdf';
    }
    await readPages();
    await tick();
    (pdfView ?? backButton)?.focus();
  }

  /** Leads to a line of the XML, with the focus on it or left where it is. */
  export async function reveal(line: number, focused: boolean): Promise<void> {
    await showXml();
    await xmlView?.reveal(line, focused);
  }

  /**
   * Puts the focus on the XML, or on the button that leads back while the XML is
   * loaded and where it cannot be shown, so that Escape leads back from there.
   */
  export async function focusXml(): Promise<void> {
    await showXml();
    (xmlView ?? backButton)?.focus();
  }

  /**
   * Opens the search of the view with the focus, or of the only one seen;
   * `byPointer`, of the one the pointer is on where the focus is elsewhere.
   */
  export async function openSearch(byPointer = false): Promise<void> {
    if (view === 'pdf') {
      await readPages();
      await tick();
    }
    const focus = document.activeElement;
    const pointed =
      byPointer && root?.contains(focus) !== true && pdfPart?.matches(':hover') === true;
    const inPages = view === 'pdf' || pdfPart?.contains(focus) === true || pointed;
    if (inPages && pdfView !== undefined && pdfView !== null) {
      await pdfView.openSearch();
      return;
    }
    await showXml();
    await onxml();
    await tick();
    await xmlView?.openSearch();
  }

  /**
   * Whether something is in this pane, but in no field of it, as that of the
   * page: a field gives up what was typed on Escape, elsewhere the key may lead
   * back.
   */
  export function holds(target: EventTarget | null): boolean {
    return target instanceof Node && root?.contains(target) === true && !isTextInput(target);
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

{#snippet titleRow(viewTools?: Snippet)}
  <PaneHead
    {title}
    grab={pane.movable ? pane.grab : undefined}
    dragging={pane.dragging}
    middle={embedded ? switcher : undefined}
    middleWhole
  >
    {#snippet tools()}
      {#if back !== undefined}
        <Button
          bind:this={backButton}
          icon={CornerUpLeft}
          label={i18n.t(back.label)}
          hint={{ text: i18n.t(back.hint), keys: keysOf(BACK, say, MAC_OS) }}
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
    {@render titleRow(viewTools)}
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
      value={(line: number) => documentXmlValue(id, line)}
      tag={(line: number) => documentXmlTag(id, line)}
      search={(asked: string) => documentXmlSearch(id, asked)}
      copy={(from: XmlPosition, to: XmlPosition) => documentXmlCopy(id, from, to)}
      {say}
      onback={back === undefined ? undefined : onback}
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
        focused={marked === undefined ? [] : [marked.place]}
        focusedKey={marked?.key}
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
    {@render titleRow()}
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
