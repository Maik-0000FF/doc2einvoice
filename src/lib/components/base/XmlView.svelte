<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one view of an XML in the interface: its lines indented and coloured,
  // to be read, folded, searched and copied, never changed. What a row shows
  // is worked out in xml-view.ts; the core cuts the document into lines,
  // searches it and copies from it, so that both reach what is folded or
  // shortened here.
  //
  // Only the rows in sight are in the page, with a few around them: an
  // invoice can have ten thousand of lines. The rows a selection begins and
  // ends on stay in the page as well while it lasts, wherever they are
  // scrolled to, as the engine draws a selection between them.
  //
  // | What happens                            | Afterwards                      |
  // | --------------------------------------- | ------------------------------- |
  // | a line clicked                          | it is the one at hand           |
  // | the mark before a line, or "…" pressed  | folded or unfolded; a long      |
  // |                                         | value is asked for whole        |
  // | a key (xml-view.ts `moveOf`)            | the line at hand moves, folds   |
  // | Escape                                  | handed to the owner (`onback`)  |
  // | a line to be shown (`reveal`)           | unfolded around it, at hand, in |
  // |                                         | sight, the focus on the view    |
  // | Ctrl+F, or the button                   | the row of the search opens     |
  // | a text searched for                     | its first place in sight, found |
  // |                                         | in folded parts too: they open  |
  // | copied, by the keys or the menu         | the core copies all of what is  |
  // |                                         | selected, whole and indented    |
  // | Select All                              | from the first row to the last  |
  import { tick, type Snippet, untrack } from 'svelte';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';

  import type { XmlHit } from '#lib/ipc/bindings/XmlHit.ts';
  import type { XmlHits } from '#lib/ipc/bindings/XmlHits.ts';
  import type { XmlLineView } from '#lib/ipc/bindings/XmlLineView.ts';
  import type { XmlPosition } from '#lib/ipc/bindings/XmlPosition.ts';

  import { hintOf, MAC_OS, type Say } from './actions.ts';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import { KEY } from './keys.ts';
  import Menu from './Menu.svelte';
  import { nextHit, VIEW_ACTIONS, viewActionOfKey } from './pdf-view.ts';
  import { scrollArea } from './scroll-area.ts';
  import SearchField from './SearchField.svelte';
  import { pixelsOf } from './split.ts';
  import { pageTextEntries, type TextEdit } from './text-menu.ts';
  import {
    drawnRows,
    foldedAround,
    hitsOf,
    INDENT,
    isUnfolded,
    moveOf,
    piecesOf,
    rowAt,
    rowsOf,
    widestOf,
    withFolded,
    withHits,
    without,
    withValue,
    type XmlPiece,
  } from './xml-view.ts';

  const {
    lines,
    value,
    search,
    copy,
    say,
    head,
    onback,
  }: {
    lines: readonly XmlLineView[];
    /** Gives the whole value of a line that is shown by its beginning. */
    value: (line: number) => Promise<string | null>;
    /** Finds a text in the document. */
    search: (asked: string) => Promise<XmlHits>;
    /** Copies the text between two places of the document. */
    copy: (from: XmlPosition, to: XmlPosition) => Promise<unknown>;
    say: Say;
    /** The title row, given the tools of the view. */
    head: Snippet<[Snippet]>;
    /** Leads back to where the view was entered from, by Escape. */
    onback?: (() => void) | undefined;
  } = $props();

  /** The token of the height of a row, read where the view stands. */
  const ROW_HEIGHT = '--xml-view-row-height';
  /** How many rows beyond those in sight are in the page, on either side. */
  const AROUND = 20;
  const NO_HITS: XmlHits = { count: 0, hits: [] };

  const uid = $props.id();

  // What is folded, and the long values shown whole, by their lines.
  let folded = $state.raw<ReadonlySet<number>>(new Set());
  let values = $state.raw<ReadonlyMap<number, string>>(new Map());
  let current = $state(0);

  const rows = $derived(rowsOf(lines, folded, values));
  const widest = $derived(widestOf(lines, rows, folded));

  let scroller = $state<HTMLElement>();
  let height = $state(0);
  let top = $state(0);
  const rowHeight = $derived.by(() => {
    if (scroller === undefined) {
      return 0;
    }
    const style = getComputedStyle(scroller);
    const rootFont = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
    const read = pixelsOf(style.getPropertyValue(ROW_HEIGHT), rootFont);
    return Number.isNaN(read) ? 0 : read;
  });

  // What is selected in the view, as places of the document.
  let selected = $state.raw<{ readonly from: XmlPosition; readonly to: XmlPosition }>();

  // The rows in the page: those in sight and around, the one at hand, which
  // the view names as active, and those a selection begins and ends on.
  const drawn = $derived.by(() => {
    const first = rowHeight === 0 ? 0 : Math.floor(top / rowHeight);
    const count = rowHeight === 0 ? 0 : Math.ceil(height / rowHeight);
    const kept = [{ line: current, offset: 0 }, selected?.from, selected?.to].map((place) =>
      place === undefined ? undefined : rowAt(lines, rows, place.line, place.offset),
    );
    return drawnRows(rows, first, count, AROUND, kept);
  });

  // The search: whether its row is open, what it looks for and found, and
  // the hit at hand.
  let finding = $state(false);
  let query = $state('');
  let found = $state.raw<XmlHits>(NO_HITS);
  let hitAt = $state(0);
  let findField = $state<{ focus: () => void }>();
  const hitNow = $derived(found.hits[hitAt]);
  const hitsByLine = $derived(Map.groupBy(found.hits, (hit: XmlHit) => hit.line));
  const foundSaid = $derived(
    query === ''
      ? undefined
      : found.count === 0
        ? say('draft.pdf.foundNone')
        : say('draft.pdf.foundAt', { at: hitAt + 1, count: found.count }),
  );

  const unfoldedAt = (line: number): boolean | undefined => isUnfolded(lines, folded, values, line);

  const searchHint = $derived(hintOf(VIEW_ACTIONS.search, say, MAC_OS));

  function shownPieces(row: (typeof drawn)[number]['row']): XmlPiece[] {
    const pieces = piecesOf(lines, row, folded, values);
    return withHits(pieces, hitsOf(pieces, hitsByLine), hitNow);
  }

  async function unfold(line: number): Promise<void> {
    if (lines[line]?.kind === 'open') {
      folded = without(folded, [line]);
      return;
    }
    const whole = await value(line).catch(() => null);
    if (whole !== null) {
      values = withValue(values, line, whole);
    }
  }

  function fold(line: number): void {
    if (lines[line]?.kind === 'open') {
      folded = withFolded(folded, line);
      return;
    }
    values = new Map([...values].filter(([each]) => each !== line));
  }

  function toggle(line: number): void {
    current = line;
    if (unfoldedAt(line) === true) {
      fold(line);
    } else {
      void unfold(line);
    }
  }

  /**
   * Brings a place of the document into sight, unfolding what stands around
   * it and a long value it lies in, and makes its line the one at hand.
   */
  async function show(line: number, offset = 0): Promise<void> {
    const around = foldedAround(lines, folded, line);
    if (around.length > 0) {
      folded = without(folded, around);
    }
    const at = lines[line];
    const within = at === undefined ? 0 : offset - at.headLength;
    if (at !== undefined && within >= at.value.length && within < at.valueLength) {
      await unfold(line);
    }
    current = line;
    await tick();
    const row = rowAt(lines, rows, line, offset);
    if (row === undefined || scroller === undefined) {
      return;
    }
    const from = row * rowHeight;
    if (from < scroller.scrollTop || from + rowHeight > scroller.scrollTop + height) {
      scroller.scrollTo({ top: from - (height - rowHeight) / 2, behavior: 'instant' });
    }
    await tick();
    // A hit is seen across as well.
    scroller
      .querySelector(offset === 0 ? `[data-row="${String(row)}"]` : '[data-found="now"]')
      ?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' });
  }

  /** Leads to a line: in sight, at hand, and with the focus on the view. */
  export async function reveal(line: number): Promise<void> {
    await show(line);
    scroller?.scrollTo({ left: 0, behavior: 'instant' });
    scroller?.focus({ preventScroll: true });
  }

  /** Opens the row of the search with the focus in it. */
  export async function openSearch(): Promise<void> {
    finding = true;
    await tick();
    findField?.focus();
  }

  function closeSearch(): void {
    finding = false;
    query = '';
    scroller?.focus({ preventScroll: true });
  }

  // A new text is looked for at once; an answer to an older one is dropped.
  $effect(() => {
    const asked = query;
    untrack(() => {
      hitAt = 0;
      if (asked === '') {
        found = NO_HITS;
        return;
      }
      search(asked)
        .then((answer) => {
          if (query === asked) {
            found = answer;
            return showHit();
          }
          return undefined;
        })
        .catch(() => {
          found = NO_HITS;
        });
    });
  });

  async function showHit(): Promise<void> {
    if (hitNow !== undefined) {
      await show(hitNow.line, hitNow.from);
    }
  }

  function stepHit(back: boolean): void {
    const to = nextHit(hitAt, found.hits.length, back);
    if (to !== undefined) {
      hitAt = to;
      void showHit();
    }
  }

  // The keys in the field of the search are those of the PDF view
  // (PdfView.svelte `findKey`).
  function findKey(event: KeyboardEvent): void {
    if (event.key === KEY.Escape) {
      event.preventDefault();
      closeSearch();
      return;
    }
    const action =
      event.key === KEY.Enter
        ? event.shiftKey
          ? 'previousHit'
          : 'nextHit'
        : viewActionOfKey(event);
    if (action === 'nextHit' || action === 'previousHit') {
      event.preventDefault();
      stepHit(action === 'previousHit');
    } else if (action === 'search') {
      event.preventDefault();
      findField?.focus();
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    const action = viewActionOfKey(event);
    if (action === 'search') {
      event.preventDefault();
      void openSearch();
      return;
    }
    if (finding && (action === 'nextHit' || action === 'previousHit')) {
      event.preventDefault();
      stepHit(action === 'previousHit');
      return;
    }
    if (event.ctrlKey || event.metaKey || event.altKey) {
      if (event.key.toLowerCase() === 'a' && !event.altKey && !event.shiftKey) {
        event.preventDefault();
        void selectAll();
      }
      return;
    }
    if (event.key === KEY.Escape && onback !== undefined) {
      event.preventDefault();
      onback();
      return;
    }
    if (event.shiftKey) {
      return;
    }
    const move = moveOf(
      event.key,
      lines,
      rows.filter((row) => row.kind === 'line').map((row) => row.line),
      unfoldedAt(current),
      current,
    );
    if (move === undefined) {
      return;
    }
    event.preventDefault();
    if (move.kind === 'go') {
      void show(move.line);
    } else {
      toggle(move.line);
    }
  }

  // Where a point of the page lies in the document. A selection may begin or
  // end beside the pieces, on a row or on the view: it is taken at the piece
  // next to it.
  function placeOf(node: Node, offset: number): XmlPosition | undefined {
    const read = (piece: Element | null | undefined, at: number): XmlPosition | undefined =>
      piece instanceof HTMLElement
        ? { line: Number(piece.dataset['line']), offset: Number(piece.dataset['from']) + at }
        : undefined;
    if (!(node instanceof Element)) {
      const piece = node.parentElement?.closest<HTMLElement>('[data-from]');
      return read(piece, piece?.dataset['gap'] === undefined ? offset : 0);
    }
    // On a piece itself: before its text, or after it.
    const own = node.closest<HTMLElement>('[data-from]');
    if (own !== null) {
      const whole = own.dataset['gap'] === undefined ? own.textContent.length : 0;
      return read(own, offset === 0 ? 0 : whole);
    }
    const next = node.childNodes[offset];
    const pieces = [...node.querySelectorAll('[data-from]')];
    const after =
      next === undefined
        ? undefined
        : pieces.find(
            (piece) =>
              next.contains(piece) ||
              (next.compareDocumentPosition(piece) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0,
          );
    if (after !== undefined) {
      return read(after, 0);
    }
    const last = pieces.at(-1);
    return read(
      last,
      last?.hasAttribute('data-gap') === true ? 0 : (last?.textContent.length ?? 0),
    );
  }

  function readSelection(): void {
    const selection = window.getSelection();
    const { anchorNode, focusNode } = selection ?? {};
    if (
      selection === null ||
      selection.isCollapsed ||
      anchorNode === null ||
      anchorNode === undefined ||
      focusNode === null ||
      focusNode === undefined ||
      scroller?.contains(anchorNode) !== true ||
      !scroller.contains(focusNode)
    ) {
      selected = undefined;
      return;
    }
    const from = placeOf(anchorNode, selection.anchorOffset);
    const to = placeOf(focusNode, selection.focusOffset);
    selected = from === undefined || to === undefined ? undefined : { from, to };
  }

  function copySelected(): void {
    if (selected !== undefined) {
      copy(selected.from, selected.to).catch(() => undefined);
    }
  }

  function oncopy(event: ClipboardEvent): void {
    if (selected !== undefined) {
      event.preventDefault();
      copySelected();
    }
  }

  /** Selects from the first row to the last, both brought into the page. */
  async function selectAll(): Promise<void> {
    const end = rows.at(-1);
    if (end === undefined) {
      return;
    }
    selected = {
      from: { line: 0, offset: 0 },
      to: { line: end.line, offset: end.kind === 'part' ? 0 : Number.MAX_SAFE_INTEGER },
    };
    await tick();
    const pieces = scroller?.querySelectorAll('[data-from]');
    const first = pieces?.[0];
    const last = pieces?.[pieces.length - 1];
    const selection = window.getSelection();
    if (first !== undefined && last !== undefined && selection !== null) {
      selection.setBaseAndExtent(first, 0, last, last.childNodes.length);
    }
  }

  // The menu of the text: where it was asked for, within the view.
  let menuAt = $state<{ readonly left: number; readonly top: number }>();
  let menuPoint = $state<HTMLElement>();
  let textMenu = $state<{ openMenu: () => boolean }>();
  let body = $state<HTMLElement>();

  function openTextMenu(event: MouseEvent): void {
    const box = body?.getBoundingClientRect();
    if (box === undefined) {
      return;
    }
    event.preventDefault();
    menuAt = { left: event.clientX - box.left, top: event.clientY - box.top };
    void tick().then(() => textMenu?.openMenu());
  }
</script>

<svelte:document onselectionchange={readSelection} />

{#snippet tools()}
  <Button
    icon={VIEW_ACTIONS.search.button?.icon}
    label={say('xml.search')}
    hint={{ ...searchHint, text: say('xml.searchHint') }}
    pressed={finding}
    onclick={() => {
      if (finding) {
        closeSearch();
      } else {
        void openSearch();
      }
    }}
  />
{/snippet}

<div class="xml-view">
  {@render head(tools)}
  {#if finding}
    <div class="xml-view__find">
      <SearchField
        bind:this={findField}
        {say}
        bind:value={query}
        label={say('xml.search')}
        aside={foundSaid}
        onkeydown={findKey}
      />
      {#each ['previousHit', 'nextHit'] as const as way (way)}
        {@const button = VIEW_ACTIONS[way].button}
        {#if button !== undefined}
          <Button
            size="small"
            icon={button.icon}
            label={say(button.label)}
            hint={hintOf(VIEW_ACTIONS[way], say, MAC_OS)}
            disabled={found.hits.length < 2}
            onclick={() => {
              stepHit(way === 'previousHit');
            }}
          />
        {/if}
      {/each}
    </div>
  {/if}
  <div class="xml-view__body" bind:this={body}>
    <div
      class="xml-view__scroller"
      {@attach scrollArea('both')}
      role="tree"
      aria-label={say('xml.title')}
      aria-activedescendant="{uid}-{current}"
      tabindex="0"
      bind:this={scroller}
      bind:clientHeight={height}
      onscroll={() => {
        top = scroller?.scrollTop ?? 0;
      }}
      {onkeydown}
      {oncopy}
      oncontextmenu={openTextMenu}
    >
      <!-- As high and as wide as all rows, so that the bars tell the truth. -->
      <div
        class="xml-view__lines"
        style:height="{rows.length * rowHeight}px"
        style:min-width="{widest}ch"
      >
        {#each drawn as { index, row, key } (key)}
          {@const line = lines[row.line]}
          {@const unfolded = row.kind === 'line' ? unfoldedAt(row.line) : undefined}
          <!-- The view holds the focus and takes the keys for the row at hand,
               which it names as active. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
          <div
            class="xml-view__row"
            class:xml-view__row--current={row.line === current}
            id={row.kind === 'line' ? `${uid}-${String(row.line)}` : undefined}
            data-row={index}
            role="treeitem"
            aria-level={(line?.depth ?? 0) + 1}
            aria-expanded={unfolded}
            aria-selected={row.line === current}
            style:top="{index * rowHeight}px"
            style:padding-left="{((line?.depth ?? 0) + (row.kind === 'part' ? 1 : 0)) * INDENT}ch"
            onclick={() => {
              current = row.line;
            }}
          >
            {#if unfolded !== undefined}
              <button
                class="control-xml-fold"
                type="button"
                data-control="mark"
                tabindex="-1"
                aria-label={say(unfolded ? 'draft.dock.fold' : 'draft.dock.unfold')}
                onclick={() => {
                  toggle(row.line);
                }}
              >
                <Icon drawing={unfolded ? ChevronDown : ChevronRight} size="xs" />
              </button>
            {/if}<!-- No white space between the pieces: it would be drawn.
            -->{#each shownPieces(row) as piece, at (at)}{#if piece.gap === undefined}<span
                  class="xml-view__piece xml-view__piece--{piece.tone}"
                  data-line={piece.line}
                  data-from={piece.from}
                  data-found={piece.found}
                >
                  {piece.text}
                </span>{:else}<button
                  class="control-xml-gap"
                  type="button"
                  data-control="mark"
                  data-line={piece.line}
                  data-from={piece.from}
                  data-gap={piece.gap}
                  tabindex="-1"
                  disabled={piece.gap === 'cut'}
                  aria-label={say('draft.dock.unfold')}
                  onclick={() => {
                    toggle(row.line);
                  }}
                >
                  {piece.text}
                </button>{/if}{/each}
          </div>
        {/each}
      </div>
    </div>
    {#if menuAt !== undefined}
      <div
        class="xml-view__menu-point"
        style:left="{menuAt.left}px"
        style:top="{menuAt.top}px"
        bind:this={menuPoint}
      ></div>
      {#if menuPoint !== undefined}
        <Menu
          bind:this={textMenu}
          label={say('xml.textMenu')}
          opensAt={menuPoint}
          entries={pageTextEntries(selected !== undefined, say, MAC_OS)}
          onchoose={(edit: TextEdit) => {
            if (edit === 'copy') {
              copySelected();
            } else if (edit === 'selectAll') {
              void selectAll();
            }
          }}
          onclose={() => {
            menuAt = undefined;
          }}
        />
      {/if}
    {/if}
  </div>
</div>

<style>
  .xml-view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .xml-view__find {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--xml-view-find-gap);
    padding: var(--xml-view-find-padding);
  }

  .xml-view__find > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }

  .xml-view__body {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .xml-view__scroller {
    position: relative;
    flex: 1;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    padding: var(--xml-view-padding);
    font-family: var(--xml-view-font-family);
    font-size: var(--xml-view-font-size);
  }

  .xml-view__lines {
    position: relative;
  }

  .xml-view__row {
    position: absolute;
    left: 0;
    box-sizing: border-box;
    width: 100%;
    height: var(--xml-view-row-height);
    line-height: var(--xml-view-row-height);
    white-space: pre;
    -webkit-user-select: text;
    user-select: text;
  }

  .xml-view__row--current {
    background: var(--xml-view-current-ground);
  }

  /* Before the line, in the room its indentation leaves. */
  .control-xml-fold {
    position: absolute;
    width: var(--xml-view-fold-width);
    height: 100%;
    margin-left: calc(-1 * var(--xml-view-fold-width));
    padding: 0;
    border-style: none;
    -webkit-user-select: none;
    user-select: none;
  }

  .control-xml-gap {
    padding: 0;
    border-style: none;
    font: inherit;
  }

  .xml-view__piece--sign {
    color: var(--xml-view-sign-ink);
  }

  .xml-view__piece--name {
    color: var(--xml-view-name-ink);
  }

  .xml-view__piece--attribute {
    color: var(--xml-view-attribute-ink);
  }

  .xml-view__piece--quoted {
    color: var(--xml-view-quoted-ink);
  }

  .xml-view__piece--value {
    color: var(--xml-view-value-ink);
  }

  .xml-view__piece--comment {
    color: var(--xml-view-comment-ink);
  }

  .xml-view__piece[data-found] {
    background: var(--xml-view-found-ground);
  }

  .xml-view__piece[data-found='now'] {
    background: var(--xml-view-found-now-ground);
    color: var(--xml-view-found-now-ink);
  }

  .xml-view__menu-point {
    position: absolute;
    width: 0;
    height: 0;
  }
</style>
