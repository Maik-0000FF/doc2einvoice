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
  // | the mark before a line, or "…" pressed  | folded or unfolded; a long tag  |
  // |                                         | or value is asked for whole;    |
  // |                                         | the focus on the view, as the   |
  // |                                         | mark may leave the page         |
  // | a key (xml-view.ts `moveOf`)            | the line at hand moves, folds   |
  // | Escape                                  | handed to the owner (`onback`)  |
  // | a line to be shown (`reveal`)           | unfolded around it, at hand, in |
  // |                                         | sight, the focus on the view; a |
  // |                                         | line asked for before gives way |
  // | Ctrl+F, or the button                   | the row of the search opens     |
  // | a text searched for                     | once the typing pauses, its     |
  // |                                         | first place in sight, found in  |
  // |                                         | what is folded or cut too: it   |
  // |                                         | opens                           |
  // | found more often than the core tells    | the count with a "+", as in     |
  // |                                         | common editors                  |
  // | copied, by the keys or the menu         | the core copies all of what is  |
  // |                                         | selected, whole and indented; a |
  // |                                         | note where it cannot, until it  |
  // |                                         | can or the selection is gone    |
  // | Select All                              | from the first row to the last  |
  import { tick, type Snippet } from 'svelte';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';

  import type { XmlHits } from '#lib/ipc/bindings/XmlHits.ts';
  import type { XmlLineView } from '#lib/ipc/bindings/XmlLineView.ts';
  import type { XmlPosition } from '#lib/ipc/bindings/XmlPosition.ts';

  import { hintOf, MAC_OS, type Say } from './actions.ts';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import { isTextInput } from './fields.ts';
  import { KEY } from './keys.ts';
  import Menu from './Menu.svelte';
  import Note from './Note.svelte';
  import { nextHit, VIEW_ACTIONS, viewActionOfKey } from './pdf-view.ts';
  import { scrollArea, scrollIntoArea } from './scroll-area.ts';
  import SearchField from './SearchField.svelte';
  import { pixelsOf } from './split.ts';
  import { pageTextEntries, type TextEdit } from './text-menu.ts';
  import {
    drawnRows,
    foldedAround,
    hitsByLine,
    hitsOf,
    indentOf,
    isCut,
    isLong,
    isUnfolded,
    moveOf,
    piecesOf,
    rowAgain,
    rowAt,
    rowsOf,
    SEARCH_PAUSE_MS,
    type WholeTag,
    wholeTag,
    widestOf,
    withFolded,
    withHits,
    without,
    withoutWhole,
    withWhole,
    type XmlPiece,
    type XmlRow,
  } from './xml-view.ts';

  const {
    lines,
    value,
    tag,
    search,
    copy,
    say,
    head,
    onback,
  }: {
    lines: readonly XmlLineView[];
    /** Gives the whole value of a line that is shown by its beginning. */
    value: (line: number) => Promise<string | null>;
    /** Gives the whole tag of a line that is shown by its beginning. */
    tag: (line: number) => Promise<string | null>;
    /** Finds a text in the document. */
    search: (asked: string) => Promise<XmlHits>;
    /** Copies the text between two places of the document; whether that worked. */
    copy: (from: XmlPosition, to: XmlPosition) => Promise<boolean>;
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

  // What is folded, and the long values and tags shown whole, by their lines.
  let folded = $state.raw<ReadonlySet<number>>(new Set());
  let values = $state.raw<ReadonlyMap<number, string>>(new Map());
  let tags = $state.raw<ReadonlyMap<number, WholeTag>>(new Map());
  let current = $state(0);

  const rows = $derived(rowsOf(lines, folded, values, tags));
  const widest = $derived(widestOf(lines, rows, folded, tags));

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

  // What is selected in the view: places of the document, and the rows that
  // hold them, which stay in the page as long.
  let selected = $state.raw<{
    readonly from: XmlPosition;
    readonly to: XmlPosition;
    readonly held: readonly XmlRow[];
  }>();
  // The last copying did not reach the clipboard.
  let uncopied = $state(false);

  // The rows in the page: those in sight and around, the one at hand, which
  // the view names as active, and those a selection begins and ends on.
  const drawn = $derived.by(() => {
    const first = rowHeight === 0 ? 0 : Math.floor(top / rowHeight);
    const count = rowHeight === 0 ? 0 : Math.ceil(height / rowHeight);
    const held = (selected?.held ?? []).map((row) => rowAgain(rows, row));
    return drawnRows(rows, first, count, AROUND, [rowAt(lines, rows, current), ...held]);
  });

  // The search: whether its row is open, what it looks for, what it found and
  // for which text, and the hit at hand.
  let finding = $state(false);
  let query = $state('');
  let foundFor = $state('');
  let found = $state.raw<XmlHits>(NO_HITS);
  let hitAt = $state(0);
  let findField = $state<{ focus: () => void }>();
  // The search itself failed: nothing is known of the text.
  let searchFailed = $state(false);
  const hitNow = $derived(found.hits[hitAt]);
  const hitsOfLines = $derived(hitsByLine(found.hits));
  const counted = $derived(
    found.count > found.hits.length ? `${String(found.hits.length)}+` : found.count,
  );
  const foundSaid = $derived(
    query === '' || foundFor !== query
      ? undefined
      : searchFailed
        ? say('xml.searchFailed')
        : found.count === 0
          ? say('draft.pdf.foundNone')
          : say('draft.pdf.foundAt', { at: hitAt + 1, count: counted }),
  );

  const unfoldedAt = (line: number): boolean | undefined =>
    isUnfolded(lines, folded, values, line, tags);
  /** Whether the tag of a line is shown by its beginning only. */
  function isTagCut(line: number): boolean {
    const at = lines[line];
    return at !== undefined && isCut(at) && !tags.has(line);
  }

  const searchHint = $derived(hintOf(VIEW_ACTIONS.search, say, MAC_OS));

  function shownPieces(row: (typeof drawn)[number]['row']): XmlPiece[] {
    const pieces = piecesOf(lines, row, folded, values, tags);
    return withHits(pieces, hitsOf(pieces, hitsOfLines), hitNow);
  }

  async function showValue(line: number): Promise<void> {
    const whole = await value(line).catch(() => null);
    if (whole !== null) {
      values = withWhole(values, line, whole);
    }
  }

  async function showTag(line: number): Promise<void> {
    const whole = await tag(line).catch(() => null);
    if (whole !== null) {
      tags = withWhole(tags, line, wholeTag(whole));
    }
  }

  function unfold(line: number): void {
    const at = lines[line];
    if (at?.kind === 'open') {
      folded = without(folded, [line]);
      return;
    }
    if (isTagCut(line)) {
      void showTag(line);
    }
    if (at !== undefined && isLong(at) && !values.has(line)) {
      void showValue(line);
    }
  }

  function fold(line: number): void {
    tags = withoutWhole(tags, line);
    if (lines[line]?.kind === 'open') {
      folded = withFolded(folded, line);
    } else {
      values = withoutWhole(values, line);
    }
  }

  function toggle(line: number): void {
    takeUp(line);
    if (unfoldedAt(line) === true) {
      fold(line);
    } else {
      unfold(line);
    }
  }

  /**
   * Makes a line the one at hand; one asked to be shown before, as a hit whose
   * value is still read, gives way to it.
   */
  function pick(line: number): void {
    asked += 1;
    current = line;
  }

  /** The same after a press on a mark of the line, with the focus on the view. */
  function takeUp(line: number): void {
    pick(line);
    focus();
  }

  /** What "…" stands for is shown: the rest of a tag, a value, or what is folded. */
  function openGap(line: number, gap: XmlPiece['gap']): void {
    takeUp(line);
    if (gap === 'cut') {
      void showTag(line);
    } else if (gap === 'long') {
      void showValue(line);
    } else {
      unfold(line);
    }
  }

  /** Puts the focus on the view, which takes the keys for the line at hand. */
  export function focus(): void {
    scroller?.focus({ preventScroll: true });
  }

  // The number of the last line asked to be shown.
  let asked = 0;

  /**
   * Brings a place of the document into sight, unfolding what stands around
   * it and a long tag or value it lies in, and makes its line the one at hand.
   * Answers whether it did: not where another place was asked for meanwhile.
   */
  async function show(line: number, offset = 0, length = 0): Promise<boolean> {
    asked += 1;
    const own = asked;
    const around = foldedAround(lines, folded, line);
    if (around.length > 0) {
      folded = without(folded, around);
    }
    const at = lines[line];
    const within = at === undefined ? 0 : offset - at.headLength;
    if (at !== undefined && within < 0 && offset + length > at.head.length && isTagCut(line)) {
      await showTag(line);
    }
    if (
      at !== undefined &&
      isLong(at) &&
      within + length > at.value.length &&
      within < at.valueLength &&
      !values.has(line)
    ) {
      await showValue(line);
    }
    if (own !== asked) {
      return false;
    }
    current = line;
    await tick();
    const row = rowAt(lines, rows, line, offset);
    if (own !== asked || row === undefined || scroller === undefined) {
      return false;
    }
    const from = row * rowHeight;
    if (from < scroller.scrollTop || from + rowHeight > scroller.scrollTop + height) {
      scroller.scrollTo({ top: from - (height - rowHeight) / 2, behavior: 'instant' });
      // The rows there are drawn now, not once the engine tells of it.
      top = scroller.scrollTop;
    }
    await tick();
    if (own !== asked) {
      return false;
    }
    const drawnRow = scroller.querySelector<HTMLElement>(`[data-row="${String(row)}"]`);
    if (drawnRow !== null) {
      scrollIntoArea(drawnRow);
    }
    // A hit is seen across as well.
    const mark = length === 0 ? null : scroller.querySelector<HTMLElement>('[data-found="now"]');
    if (mark !== null) {
      scrollIntoArea(mark, { across: true });
    }
    return true;
  }

  /**
   * Leads to a line: in sight, at hand, and with the focus on the view unless
   * `focused` says to leave it where it is.
   */
  export async function reveal(line: number, focused = true): Promise<void> {
    if (await show(line)) {
      scroller?.scrollTo({ left: 0, behavior: 'instant' });
      if (focused) {
        focus();
      }
    }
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
    focus();
  }

  // A new text is looked for once the typing pauses; an answer to an older one
  // is dropped.
  $effect(() => {
    const text = query;
    if (text === '') {
      take(text, NO_HITS);
      return undefined;
    }
    const pause = setTimeout(() => {
      search(text)
        .catch(() => undefined)
        .then((answer) => {
          if (query === text) {
            take(text, answer ?? NO_HITS, answer === undefined);
            showHit();
          }
        })
        .catch(() => undefined);
    }, SEARCH_PAUSE_MS);
    return () => {
      clearTimeout(pause);
    };
  });

  function take(text: string, answer: XmlHits, failed = false): void {
    searchFailed = failed;
    hitAt = 0;
    found = answer;
    foundFor = text;
  }

  function showHit(): void {
    if (hitNow !== undefined) {
      void show(hitNow.line, hitNow.from, hitNow.to - hitNow.from);
    }
  }

  // What was found for another text is not stepped through: the answer to the
  // new one leads to its first place by itself.
  function stepHit(back: boolean): void {
    if (foundFor !== query) {
      return;
    }
    const to = nextHit(hitAt, found.hits.length, back);
    if (to !== undefined) {
      hitAt = to;
      showHit();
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
    if (action === 'selectAll') {
      event.preventDefault();
      void selectAll();
      return;
    }
    if (event.ctrlKey || event.metaKey || event.altKey) {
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
      isTagCut(current),
    );
    if (move === undefined) {
      return;
    }
    event.preventDefault();
    if (move.kind === 'go') {
      void show(move.line);
    } else {
      if (move.kind === 'tag') {
        void showTag(move.line);
      } else {
        toggle(move.line);
      }
      // The line may have been scrolled away, or a row of it be gone.
      void show(move.line);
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

  /** The row a point of the page lies on. */
  function rowOf(node: Node): XmlRow | undefined {
    const element = node instanceof Element ? node : node.parentElement;
    const row = element?.closest<HTMLElement>('[data-row]');
    return row === null || row === undefined ? undefined : rows[Number(row.dataset['row'])];
  }

  /** The end of the document; the core takes what lies beyond a line as its end. */
  function documentEnd(): XmlPosition {
    return { line: lines.length - 1, offset: Number.MAX_SAFE_INTEGER };
  }

  // | The selection                         | Taken as                          |
  // | ------------------------------------- | --------------------------------- |
  // | begins and ends in the view           | what lies between, whole          |
  // | begins in it, ends after it           | up to the end of the document     |
  // | begins in it, ends before it          | up to its beginning               |
  // | begins outside, or is empty           | none of the view                  |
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
      scroller?.contains(anchorNode) !== true
    ) {
      selected = undefined;
      uncopied = false;
      return;
    }
    const from = placeOf(anchorNode, selection.anchorOffset);
    const range = selection.getRangeAt(0);
    const forward =
      range.startContainer === anchorNode && range.startOffset === selection.anchorOffset;
    const inside = scroller.contains(focusNode);
    const to = inside
      ? placeOf(focusNode, selection.focusOffset)
      : forward
        ? documentEnd()
        : { line: 0, offset: 0 };
    const held = [rowOf(anchorNode), inside ? rowOf(focusNode) : undefined].filter(
      (row) => row !== undefined,
    );
    selected = from === undefined || to === undefined ? undefined : { from, to, held };
  }

  async function copySelected(): Promise<void> {
    if (selected !== undefined) {
      uncopied = !(await copy(selected.from, selected.to).catch(() => false));
    }
  }

  // Told by the document: the engine tells the element the selection begins or
  // the focus is in, which may lie outside the view. A field copies its own.
  function oncopy(event: ClipboardEvent): void {
    if (selected !== undefined && !isTextInput(event.target)) {
      event.preventDefault();
      void copySelected();
    }
  }

  /** Selects from the first row to the last, both brought into the page. */
  async function selectAll(): Promise<void> {
    const start = rows[0];
    const end = rows.at(-1);
    if (start === undefined || end === undefined) {
      return;
    }
    selected = {
      from: { line: 0, offset: 0 },
      // Not the line of the last row: folded, it holds all the lines after it.
      to: documentEnd(),
      held: [start, end],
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

<svelte:document onselectionchange={readSelection} {oncopy} />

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
  {#if uncopied}
    <div class="xml-view__note">
      <Note tone="danger" role="alert">{say('xml.copyFailed')}</Note>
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
            style:padding-left="{indentOf(line, row)}ch"
            onclick={() => {
              pick(row.line);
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
                  aria-label={say('draft.dock.unfold')}
                  onclick={() => {
                    openGap(row.line, piece.gap);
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
              void copySelected();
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

  .xml-view__note {
    flex: none;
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
