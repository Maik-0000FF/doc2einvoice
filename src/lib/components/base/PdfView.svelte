<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one view of the pages of a PDF: a toolbar above the pages, the pages
  // one below the other, all at one scale, on a muted ground.
  //
  // A page is always sharp: it is drawn as many pixels wide as the screen
  // shows it (its width times the pixel density of the screen, rounded up to a
  // step), and drawn anew whenever that changes, after a short pause. The page
  // drawn before stays until the new one has arrived, so the view never goes
  // blank while it sharpens. Only pages in or next to the view are drawn; the
  // others give their image back.
  //
  // What the toolbar holds and what the keys do is set in `pdf-view.ts`, in one
  // table of actions; this view only carries them out.
  //
  // | What happens                                    | Pages                              |
  // | ----------------------------------------------- | ---------------------------------- |
  // | the view is shown                               | the visible ones, at page width    |
  // | the view gets wider or narrower                 | fitted anew, drawn anew after the pause |
  // | the window moves to a screen of another density | drawn anew                         |
  // | the zoom changes by the toolbar or a key        | the current page stays at the top  |
  // | the zoom changes by Ctrl and the wheel          | the point under the pointer stays  |
  // | a page scrolls out of reach                     | its image is given back            |
  // | a page cannot be drawn                          | an empty page with a note          |
  //
  // Marks show where the values of a row of the draft stand: a highlighter
  // over those of the row pointed at, a frame around those of the row being
  // edited. The view scrolls to the first framed place only when another row
  // takes the focus, not when the same row is answered anew after a change:
  //
  // | What happens                                  | The view                       |
  // | --------------------------------------------- | ------------------------------ |
  // | a row is pointed at                           | highlights, does not scroll    |
  // | another row takes the focus                   | frames, scrolls the first place into sight |
  // | the row with the focus is changed             | frames anew, does not scroll   |
  // | a row without places takes the focus          | no frame, does not scroll      |
  // | a row takes the focus before the pages have a size | scrolls once they have one |
  //
  // The text of the pages lies over them (TextLayer.svelte), asked for as a
  // page first comes near the view. Selecting all of it asks for the rest:
  //
  // | What happens                                  | The text                       |
  // | --------------------------------------------- | ------------------------------ |
  // | a page comes near the view                    | its words asked for, once      |
  // | Ctrl and A in the view, or Select All of the  | the words of every page asked  |
  // | menu of the text                              | for, then all of them selected |
  // | the same, the words of all pages there        | selected at once               |
  // | the words of a page cannot be had             | that page left out; asked for  |
  // |                                               | anew the next time             |
  // | the pointer pressed in the view, Escape       | nothing selected once the      |
  // | pressed there, or all asked to be selected    | words of the first ask arrive  |
  // | anew, before the words arrive                 |                                |
  // | the focus gone from the view before the words | nothing selected: what is      |
  // | arrive, as into a field or with the view of   | selected elsewhere stays, and  |
  // | another tab shown                             | no text of a view not seen is  |
  // |                                               | selected                       |
  // | the view without the text of its pages        | nothing selected               |
  // | no page with words, as a scanned document     | nothing changes                |
  //
  // Selected text can be dragged, as into a field. The layer of the text is
  // unseen, so the engine would show nothing of it at the pointer: what is
  // dragged is shown as it is printed, cut from the picture of the page.
  //
  // | What is dragged                               | Shown at the pointer           |
  // | --------------------------------------------- | ------------------------------ |
  // | selected text of a page                       | the print under the selected   |
  // |                                               | words, as the page shows it,   |
  // |                                               | where they stood to the press  |
  // | text selected over several lines              | each line as far as selected,  |
  // |                                               | nothing of the paper between   |
  // | a selection reaching beyond the view, or onto | what the view shows of the     |
  // | other pages                                   | page pressed on                |
  // | the picture of the page not there yet, or     | as the engine shows it         |
  // | nothing of the selection in view              |                                |
  import { scrollArea } from './scroll-area.ts';
  import { flushSync, onMount, tick, untrack, type Snippet } from 'svelte';

  import type { PageText } from '#lib/ipc/bindings/PageText.ts';
  import { millisecondsOf } from '#lib/styles/time.ts';

  import { hintOf, MAC_OS, type Say } from './actions.ts';
  import { KEY } from './keys.ts';
  import Button from './Button.svelte';
  import Menu from './Menu.svelte';
  import Note from './Note.svelte';
  import { pixelDensity, whenDensityChanges } from './screen.ts';
  import {
    anchorAt,
    draggedPieces,
    drawnWidth,
    findInPages,
    FIRST_ZOOM,
    markBox,
    nextHit,
    nextStep,
    pageAt,
    pageOfTyped,
    panned,
    partWithin,
    scaleOf,
    scrollFor,
    scrollToShow,
    TOOLBAR,
    viewActionOfKey,
    VIEW_ACTIONS,
    WHEEL_STEP,
    ZOOM_CHOICES,
    zoomText,
  } from './pdf-view.ts';
  import { MAIN_BUTTON, MIDDLE_BUTTON, NO_BUTTON_HELD } from './pointer.ts';
  import SearchField from './SearchField.svelte';
  import Select from './Select.svelte';
  import TextField from './TextField.svelte';
  import { LAYER_CLASS, selectAllWords, WORD_CLASS } from './text-layer.ts';
  import TextLayer from './TextLayer.svelte';
  import { pageTextEntries, type TextEdit } from './text-menu.ts';
  import { copyText } from '#lib/ipc/clipboard.ts';
  import Toolbar from './Toolbar.svelte';

  import type { RevertedBy } from './TextField.svelte';
  import type {
    Anchor,
    DraggedPiece,
    FoundHit,
    PageBox,
    PageMark,
    PanStart,
    PageSize,
    ToolbarItem,
    ViewAction,
    ViewStand,
    Zoom,
  } from './pdf-view.ts';

  const {
    pages,
    source,
    say,
    pointed = [],
    focused = [],
    focusedKey,
    onpage,
    text,
    stood,
    onstand,
    head,
  }: {
    /** The size of each page as it is shown, in points. */
    pages: readonly PageSize[];
    /** The address of a page drawn the given number of pixels wide. */
    source: (page: number, pixels: number) => string;
    /** The texts of the view, by their names in the messages. */
    say: Say;
    /** The places to highlight: those of the row pointed at. */
    pointed?: readonly PageMark[];
    /** The places to frame: those of the row being edited. */
    focused?: readonly PageMark[];
    /** What tells the row being edited apart; the view scrolls when it changes. */
    focusedKey?: string | undefined;
    /**
     * Reports the page at the top of the view, counted from zero, once the
     * view has come to rest on it: not at every page scrolled past.
     */
    onpage?: (page: number) => void;
    /**
     * The words of a page, counted from zero, to lay over the drawn page so
     * that they can be selected and copied; asked for the pages near the
     * view only. Without it, the pages are pictures alone.
     */
    text?: ((page: number) => Promise<PageText | null>) | undefined;
    /** How the view of these pages stood before it was taken down: it is put up so again. */
    stood?: ViewStand | undefined;
    /** Reports how the view stands, each time that changes. */
    onstand?: ((stand: ViewStand) => void) | undefined;
    /**
     * The title row of the pane the view stands in, given the tools of the
     * view to place in it; without it the tools stand in a head of their own.
     */
    head?: Snippet<[Snippet]> | undefined;
  } = $props();

  // Taken once, as the view is put up: afterwards it stands as it is used.
  const before = untrack(() => stood);

  /** The key that gives up selecting all the text while its words are asked for. */
  const GIVE_UP_KEY = KEY.Escape;

  /** The kinds of marks, each drawn with its own look. */
  const MARK_KINDS = ['pointed', 'focused'] as const;

  /**
   * Tells the marks of one place from those of the next, so that a mark is
   * drawn anew, and fills, as the pointer goes from row to row. Two values
   * may stand at one place: their order tells them apart.
   */
  function markKey({ left, top, right, bottom }: PageMark, position: number): string {
    return [position, left, top, right, bottom].join(' ');
  }

  /** The token of the pause before pages are drawn anew. */
  const REDRAW_PAUSE_TOKEN = '--pdf-redraw-pause';
  /** How far beyond the view a page is still drawn: one view above and below. */
  const REACH = '100% 0px';
  /** Lets the name of the zoom name its choice list. */
  const zoomId = $props.id();

  let scroller = $state<HTMLElement>();
  // What the scroller has for the pages: its inner size less its padding.
  let innerWidth = $state(0);
  let innerHeight = $state(0);
  let inset = $state(0);
  // The padding across and down, both sides together: the scroll area adds
  // room for its bars on the right and at the bottom, so the sides differ.
  let padding = $state({ across: 0, down: 0 });
  let density = $state(pixelDensity());
  let zoom = $state<Zoom>(before?.zoom ?? FIRST_ZOOM);
  let current = $state(before?.held?.page ?? 0);
  // The page field was given a number that names no page.
  let refused = $state(false);
  // The point at the top of the view, held when the pages change size
  // because the view did.
  let held: Anchor | undefined = before?.held;
  // The move of the wheel gathered toward the next step of the zoom.
  let wheeled = 0;
  // Whether each page is in or next to the view.
  const near = $state<boolean[]>([]);
  // The address each page shows, and whether it could not be drawn.
  const shown = $state<(string | undefined)[]>([]);
  const failed = $state<boolean[]>([]);
  // The words of each page, once they are there; asked for once each, and
  // what tells that they have arrived or cannot be had.
  const texts = $state<(PageText | null)[]>([]);
  const textAsked: (Promise<void> | undefined)[] = [];
  // How often all the text was asked to be selected, or that was given up:
  // only the last ask selects.
  let selectingAll = 0;

  // The tool of the pointer: the hand moves the pages, else text is
  // selected. The space bar held gives the hand for as long as it is held;
  // the middle button always moves the pages. While the pages are moved:
  // where they stood and the pointer was as it began.
  let hand = $state(false);
  let spaceHeld = $state(false);
  let moving = $state<PanStart & { readonly pointer: number }>();
  const handOn = $derived(hand || spaceHeld);

  // The search over the pages: whether its row is open, what it looks for,
  // what it found on the pages whose words are there, and the hit at hand.
  let finding = $state(false);
  let query = $state('');
  let hitAt = $state(0);
  let findField = $state<{ focus: () => void }>();
  const hits = $derived(finding ? findInPages(texts, query) : []);
  const foundSaid = $derived(
    query.trim() === ''
      ? undefined
      : hits.length === 0
        ? say('app.noMatches')
        : say('app.position', { at: hitAt + 1, count: hits.length }),
  );

  /** Puts the focus on the pages, which take the keys of the view. */
  export function focus(): void {
    scroller?.focus({ preventScroll: true });
  }

  /**
   * Opens the row of the search with the focus in it, as common PDF readers
   * do; the words of every page are asked for, so that all of them are
   * searched.
   */
  export async function openSearch(): Promise<void> {
    finding = true;
    await tick();
    findField?.focus();
    await Promise.all(pages.map((_, index) => loadText(index)));
  }

  function closeSearch(): void {
    finding = false;
    query = '';
    focus();
  }

  // A new text looked for starts at its first hit.
  let soughtLast = '';
  $effect(() => {
    if (query !== soughtLast) {
      soughtLast = query;
      hitAt = 0;
      untrack(showHit);
    }
  });

  // Hits that come only once the words of their pages are there, after the
  // text was typed: the first is brought into sight as it comes.
  let hadHits = false;
  $effect(() => {
    const found = hits.length > 0;
    if (found && !hadHits) {
      untrack(showHit);
    }
    hadHits = found;
  });

  function stepHit(back: boolean): void {
    const to = nextHit(hitAt, hits.length, back);
    if (to !== undefined) {
      hitAt = to;
      showHit();
    }
  }

  // Brings the hit at hand into sight.
  function showHit(): void {
    const box = hits[hitAt]?.boxes[0];
    const page = box === undefined ? undefined : boxes()[box.page];
    if (box === undefined || page === undefined || scroller === undefined) {
      return;
    }
    const target = scrollToShow(markBox(box, scale, page), {
      left: scroller.scrollLeft,
      top: scroller.scrollTop,
      width: scroller.clientWidth,
      height: scroller.clientHeight,
    });
    if (target !== undefined) {
      scroller.scrollTo({ ...target, behavior: 'instant' });
    }
  }

  // The hit at hand is selected as text as the pointer comes onto the pages,
  // so that it can be dragged into a field or copied at once; not while the
  // field is typed in, which a selection would take the keys from. Each hit
  // once: a selection the user makes then is not taken away again.
  let offered: FoundHit | undefined;

  function offerHit(event: PointerEvent): void {
    const hit = hits[hitAt];
    if (!finding || handOn || event.buttons !== NO_BUTTON_HELD || hit === offered) {
      return;
    }
    offered = hit;
    selectHit();
  }

  //
  // | The hit                               | Selected                        |
  // | ------------------------------------- | ------------------------------- |
  // | on a page whose words are laid        | from its first letter to its    |
  // |                                       | last, across words and lines    |
  // | on a page whose words are not laid,   | nothing: what was selected stays |
  // | or none                               |                                 |
  function selectHit(): void {
    const hit = hits[hitAt];
    const first = hit?.parts[0];
    const last = hit?.parts.at(-1);
    const words =
      hit === undefined
        ? []
        : [...(pageElements[hit.page]?.querySelectorAll(`.${WORD_CLASS}`) ?? [])];
    const at = (part: { word: number; from: number } | undefined, offset: number) => {
      const node = part === undefined ? undefined : words[part.word]?.firstChild;
      const text = node?.textContent ?? '';
      const word =
        hit === undefined || part === undefined
          ? ''
          : (texts[hit.page]?.lines.flatMap((line) => line.words)[part.word]?.text ?? '');
      const start = text.indexOf(word);
      return node === undefined || node === null || start < 0
        ? undefined
        : { node, offset: start + offset };
    };
    const from = at(first, first?.from ?? 0);
    const to = at(last, last?.to ?? 0);
    const selection = window.getSelection();
    if (from === undefined || to === undefined || selection === null) {
      return;
    }
    const range = document.createRange();
    range.setStart(from.node, from.offset);
    range.setEnd(to.node, to.offset);
    selection.removeAllRanges();
    selection.addRange(range);
  }

  // | Key in the field of the search      | Does                              |
  // | ----------------------------------- | --------------------------------- |
  // | Enter, F3, Ctrl+G                   | the next hit, round at the end    |
  // | Shift with any of them              | the hit before, round at the start |
  // | Escape, the field empty             | closes the row (a text in it is   |
  // |                                     | emptied first, by the field)      |
  // | Ctrl+F                              | stays in the field                |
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
      // Asked again, the search stays where it is.
      event.preventDefault();
      findField?.focus();
    }
  }
  // The address each page was last asked for: an image that arrives for an
  // older ask is not shown over the one asked for since.
  const asked: (string | undefined)[] = [];
  const pageElements: HTMLElement[] = [];

  // The menu of the text of the pages: where it opens, and the text selected
  // when it was asked for.
  let textMenuAt = $state<{
    /** The page it was asked on, counted from zero, and where on it, in pixels. */
    page: number;
    left: number;
    top: number;
    selected: string;
  }>();
  // The point of the page the menu was asked at, which the menu opens at:
  // there while a menu is asked for.
  let menuPoint = $state<HTMLElement>();
  let textMenu = $state<{ openMenu: () => boolean }>();
  // What shows what is dragged, and what it holds: nothing, and of no size,
  // but while a drag begins.
  let dragged = $state<HTMLElement>();
  let draggedOf = $state<{
    frame: PageBox;
    pieces: DraggedPiece[];
    /** The address of the picture of the page the pieces are cut from. */
    source: string;
  }>();
  const textMenuEntries = $derived(
    textMenuAt === undefined ? [] : pageTextEntries(textMenuAt.selected !== '', say, MAC_OS),
  );

  /**
   * Opens the menu of the text where the pointer asked for it, for the
   * text selected in the view; outside the text of the pages, none opens.
   * It opens at the pointer on a word and on empty paper alike, as the
   * context menus of common programs do: not at the whole layer of the
   * page, whose end may lie far from the pointer.
   *
   * | Asked at                               | The menu                     |
   * | -------------------------------------- | ---------------------------- |
   * | the text of a page, text selected in   | Copy, usable, and Select All |
   * | the view                               |                              |
   * | the text of a page, nothing selected   | Copy, not usable, and Select |
   * |                                        | All                          |
   * | anything else of the view              | none                         |
   */
  function openTextMenu(event: MouseEvent): void {
    const element = event.target instanceof HTMLElement ? event.target : undefined;
    if (element?.closest(`.${LAYER_CLASS}`) === null || element === undefined) {
      return;
    }
    const selection = window.getSelection();
    const inView =
      selection !== null &&
      selection.rangeCount > 0 &&
      scroller?.contains(selection.getRangeAt(0).commonAncestorContainer) === true;
    const page = pageElements.findIndex((each) => each.contains(element));
    const box = pageElements[page]?.getBoundingClientRect();
    if (box === undefined) {
      return;
    }
    flushSync(() => {
      textMenuAt = {
        page,
        left: event.clientX - box.left,
        top: event.clientY - box.top,
        selected: inView ? selection.toString() : '',
      };
    });
    // The point is there after the first pass, its menu after the second.
    flushSync();
    if (textMenu?.openMenu() !== true) {
      textMenuAt = undefined;
    }
  }

  const scale = $derived(
    scaleOf(zoom, pages, {
      width: innerWidth - padding.across,
      height: innerHeight - padding.down,
    }),
  );
  const zoomOptions = $derived(
    ZOOM_CHOICES.map((choice) => ({ value: String(choice), label: zoomText(choice, say) })),
  );

  /** Where each page lies now within the scrolled content. */
  function boxes(): PageBox[] {
    return pageElements.map((element) => ({
      left: element.offsetLeft,
      top: element.offsetTop,
      width: element.offsetWidth,
      height: element.offsetHeight,
    }));
  }

  /**
   * The page at the top of the view. The top is taken below the padding of the
   * view, where a page that was gone to starts: so the padding and the gap
   * between pages may differ.
   */
  function pageAtTop(): number {
    return scroller === undefined ? current : pageAt(boxes(), scroller.scrollTop + inset);
  }

  /** The point held in place while the pages change size: the middle of the top of the view. */
  function topAnchor(): Anchor | undefined {
    if (scroller === undefined) {
      return undefined;
    }
    return anchorAt(
      boxes(),
      { left: scroller.scrollLeft, top: scroller.scrollTop },
      { x: scroller.clientWidth / 2, y: inset },
    );
  }

  function followScroll(): void {
    // As the view is taken down, its pages go before the area that scrolls,
    // which may still report a last scroll: there is nothing to follow then.
    // bind:this leaves null in place of a page taken down.
    if ((pageElements as readonly (HTMLElement | null)[]).includes(null)) {
      return;
    }
    current = pageAtTop();
    held = topAnchor();
    reportStand();
  }

  function reportStand(): void {
    onstand?.({ zoom, held, key: shownKey });
  }

  /** Scrolls to the start of a page, its shadow still in sight. */
  function goTo(page: number): void {
    const box = boxes()[page];
    if (scroller !== undefined && box !== undefined) {
      scroller.scrollTo({ left: scroller.scrollLeft, top: box.top - inset });
    }
  }

  /**
   * Shows the pages at another zoom, holding a point in place: the one under
   * the pointer, or else the top of the current page.
   */
  async function zoomTo(next: Zoom, pointer?: { x: number; y: number }): Promise<void> {
    const anchor =
      pointer === undefined || scroller === undefined
        ? topAnchor()
        : anchorAt(boxes(), { left: scroller.scrollLeft, top: scroller.scrollTop }, pointer);
    zoom = next;
    await tick();
    const target = anchor === undefined ? undefined : scrollFor(anchor, boxes());
    if (scroller !== undefined && target !== undefined) {
      scroller.scrollTo(target);
    }
    followScroll();
  }

  /**
   * Asks for the words of a page, counted from zero, unless they were
   * asked for before; done once they are there or cannot be had.
   */
  function loadText(index: number): Promise<void> {
    const ask = text;
    if (ask === undefined) {
      return Promise.resolve();
    }
    textAsked[index] ??= ask(index).then(
      (words) => {
        texts[index] = words;
      },
      () => {
        // No words: the page stays a picture, as without the text.
        textAsked[index] = undefined;
      },
    );
    return textAsked[index];
  }

  /**
   * Shows selected text that is dragged as it is printed: the parts of the
   * picture of the page under the selected words, laid where they stand to
   * one another and held at the pointer where it was pressed. They are
   * laid as elements of the page, each with the picture for its ground: an
   * engine that shows what lies in the window shows these too. Where that
   * cannot be done, the engine shows what it shows by itself.
   *
   * | The drag begins                              | Shown at the pointer      |
   * | -------------------------------------------- | ------------------------- |
   * | on selected text of a page with its picture  | the print under what is   |
   * |                                              | selected of that page and |
   * |                                              | in view                   |
   * | on a page whose picture is not there, or     | as the engine shows it    |
   * | could not be drawn                           |                           |
   * | nothing selected in view on that page        | as the engine shows it    |
   * | outside the text of the pages                | as the engine shows it    |
   * | with no data to carry                        | as the engine shows it    |
   * | a drag the layer of the text refused         | nothing: none begins      |
   */
  function showDragged(event: DragEvent): void {
    const data = event.dataTransfer;
    // What is dragged may be named as the text itself, not its element.
    const pressed = event.target instanceof Element ? event.target : null;
    const from = pressed ?? (event.target instanceof Node ? event.target.parentElement : null);
    const page = pageElements.find(
      (each) => from?.closest(`.${LAYER_CLASS}`) != null && each.contains(from),
    );
    const picture = page?.querySelector<HTMLImageElement>('.pdf-view__image') ?? null;
    const selection = window.getSelection();
    if (
      event.defaultPrevented ||
      data === null ||
      page === undefined ||
      picture === null ||
      !picture.complete ||
      picture.naturalWidth === 0 ||
      scroller === undefined ||
      selection === null ||
      selection.rangeCount === 0
    ) {
      return;
    }
    const seen = partWithin(page.getBoundingClientRect(), scroller.getBoundingClientRect());
    const boxes =
      seen === undefined
        ? []
        : [...selection.getRangeAt(0).getClientRects()]
            .map((box) => partWithin(box, seen))
            .filter((box) => box !== undefined);
    const shown = draggedPieces(boxes, picture.getBoundingClientRect());
    if (shown === undefined) {
      return;
    }
    // Laid out at once: the engine takes what it shows as the drag begins.
    flushSync(() => {
      draggedOf = { ...shown, source: picture.currentSrc };
    });
    if (dragged === undefined) {
      return;
    }
    data.setDragImage(dragged, event.clientX - shown.frame.left, event.clientY - shown.frame.top);
    // What is shown lies in the view, as an engine shows only what is laid
    // out within the window: it is taken away before the next frame, and
    // never seen there.
    requestAnimationFrame(() => {
      draggedOf = undefined;
    });
  }

  /** Gives up selecting all the text where its words have not arrived yet. */
  function leaveSelection(): void {
    selectingAll += 1;
  }

  /**
   * Selects the text of the whole document: the words of every page are
   * asked for first, as only those of the pages that came near the view
   * are there. Once they are, the text is selected only where the focus
   * still lies in the view: the user may have gone on elsewhere meanwhile,
   * and what is selected there is not taken away.
   */
  async function selectAll(): Promise<void> {
    selectingAll += 1;
    const turn = selectingAll;
    await Promise.all(pages.map((_, index) => loadText(index)));
    await tick();
    if (turn === selectingAll && scroller?.contains(document.activeElement) === true) {
      selectAllWords(scroller);
    }
  }

  function act(action: ViewAction): void {
    const here = pageAtTop();
    const last = pages.length - 1;
    const actions: Record<ViewAction, () => void> = {
      hand: () => {
        hand = true;
      },
      select: () => {
        hand = false;
      },
      smaller: () => void zoomTo(nextStep(scale, false)),
      larger: () => void zoomTo(nextStep(scale, true)),
      width: () => void zoomTo('width'),
      previous: () => {
        goTo(Math.max(0, here - 1));
      },
      next: () => {
        goTo(Math.min(last, here + 1));
      },
      first: () => {
        goTo(0);
      },
      last: () => {
        goTo(last);
      },
      selectAll: () => void selectAll(),
      search: () => void openSearch(),
      nextHit: () => {
        stepHit(false);
      },
      previousHit: () => {
        stepHit(true);
      },
    };
    actions[action]();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === GIVE_UP_KEY) {
      leaveSelection();
    }
    // The space bar held is the hand, and does not page the view.
    if (event.key === KEY.Space && !(event.ctrlKey || event.metaKey || event.altKey)) {
      event.preventDefault();
      spaceHeld = true;
      return;
    }
    const action = viewActionOfKey(event);
    if (action !== undefined) {
      event.preventDefault();
      act(action);
    }
  }

  function onkeyup(event: KeyboardEvent): void {
    if (event.key === KEY.Space) {
      spaceHeld = false;
    }
  }

  // | Pressed on the pages                 | Then                             |
  // | ------------------------------------ | -------------------------------- |
  // | the middle button                    | the pages follow the pointer     |
  // | the main button, the hand on         | the same                         |
  // | the main button, selecting           | text is selected, as before      |
  // | any other button                     | nothing of the hand              |
  function grabPages(event: PointerEvent): void {
    leaveSelection();
    const byHand = event.button === MAIN_BUTTON && handOn;
    if (scroller === undefined || !(event.button === MIDDLE_BUTTON || byHand)) {
      return;
    }
    // No selection, no dragging of what is selected, no scrolling of the
    // system by the middle button.
    event.preventDefault();
    scroller.setPointerCapture(event.pointerId);
    moving = {
      pointer: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      left: scroller.scrollLeft,
      top: scroller.scrollTop,
    };
  }

  function movePages(event: PointerEvent): void {
    if (moving === undefined || scroller === undefined || event.pointerId !== moving.pointer) {
      return;
    }
    const to = panned(moving, event.clientX, event.clientY);
    scroller.scrollLeft = to.left;
    scroller.scrollTop = to.top;
  }

  function letGoOfPages(event: PointerEvent): void {
    if (moving?.pointer === event.pointerId) {
      moving = undefined;
    }
  }

  // In the toolbar only the zoom has its keys, as the hints of its buttons
  // say: the others move within its fields.
  function onToolbarKey(event: KeyboardEvent): void {
    const action = viewActionOfKey(event);
    if (action === 'smaller' || action === 'larger' || action === 'width') {
      event.preventDefault();
      act(action);
    }
  }

  // Ctrl and the wheel zoom about the pointer, and do not also scroll.
  function onwheel(event: WheelEvent): void {
    if (!(event.ctrlKey || event.metaKey) || scroller === undefined) {
      return;
    }
    event.preventDefault();
    wheeled +=
      event.deltaMode === WheelEvent.DOM_DELTA_PIXEL
        ? event.deltaY
        : Math.sign(event.deltaY) * WHEEL_STEP;
    if (Math.abs(wheeled) < WHEEL_STEP) {
      return;
    }
    const larger = wheeled < 0;
    wheeled = 0;
    const frame = scroller.getBoundingClientRect();
    void zoomTo(nextStep(scale, larger), {
      x: event.clientX - frame.left,
      y: event.clientY - frame.top,
    });
  }

  function readPage(typed: string): { value: string } | { refused: true } {
    const page = pageOfTyped(typed, pages.length);
    return page === undefined ? { refused: true } : { value: String(page) };
  }

  // A fitted zoom changes the size of the pages with the size of the view:
  // the point at the top of the view stays. A zoom chosen holds its own point
  // afterwards.
  $effect(() => {
    if (scale === 0 || scroller === undefined) {
      return;
    }
    const target = untrack(() => (held === undefined ? undefined : scrollFor(held, boxes())));
    if (target !== undefined) {
      scroller.scrollTo(target);
    }
  });

  // The row the view last scrolled to the places of. Only another row
  // scrolls: the same row answered anew after a change does not.
  let shownKey: string | undefined = before?.key;

  // Whether its place is still to come into sight: a view just put up has its
  // pages without a height at first, and cannot scroll yet.
  let placeDue = false;

  // Scrolls the first framed place into sight when another row takes the
  // focus, once the pages have a size.
  $effect(() => {
    const key = focusedKey;
    const at = scale;
    if (at === 0 || scroller === undefined || (key === shownKey && !placeDue)) {
      return;
    }
    if (key !== shownKey) {
      shownKey = key;
      untrack(reportStand);
    }
    untrack(showPlace);
    if (placeDue) {
      void tick().then(() => {
        if (placeDue && key === shownKey) {
          showPlace();
        }
      });
    }
  });

  function showPlace(): void {
    const first = focused[0];
    const page = first === undefined ? undefined : boxes()[first.page];
    if (first === undefined || page === undefined || scroller === undefined) {
      placeDue = false;
      return;
    }
    const box = markBox(first, scale, page);
    const target = scrollToShow(box, {
      left: scroller.scrollLeft,
      top: scroller.scrollTop,
      width: scroller.clientWidth,
      height: scroller.clientHeight,
    });
    if (target !== undefined) {
      scroller.scrollTo({ ...target, behavior: 'instant' });
    }
    // Its page has no height yet, or the pages do not reach down to it.
    placeDue = page.height === 0 || scroller.scrollHeight < box.top + box.height;
  }

  // Reports the page shown once the view has rested on it for the pause it
  // waits before drawing anew.
  $effect(() => {
    const page = current;
    if (scroller === undefined || onpage === undefined) {
      return undefined;
    }
    const pause = millisecondsOf(getComputedStyle(scroller).getPropertyValue(REDRAW_PAUSE_TOKEN));
    const timer = setTimeout(() => {
      onpage(page);
    }, pause);
    return () => {
      clearTimeout(timer);
    };
  });

  // Follows the window to a screen of another pixel density, and the size of
  // the interface.
  $effect(() =>
    whenDensityChanges((now: number) => {
      density = now;
    }),
  );

  // Asks for the words of each page as it first comes near the view; they
  // are kept, small beside its picture, whatever the zoom.
  $effect(() => {
    const ask = text;
    const reached = [...near];
    if (ask === undefined) {
      return;
    }
    reached.forEach((isNear, index) => {
      if (isNear) {
        void loadText(index);
      }
    });
  });

  // Draws the pages near the view at their current width, after the pause.
  $effect(() => {
    const at = scale;
    const sharpness = density;
    const reached = [...near];
    if (scroller === undefined || at === 0) {
      return;
    }
    const pause = millisecondsOf(getComputedStyle(scroller).getPropertyValue(REDRAW_PAUSE_TOKEN));
    const timer = setTimeout(() => {
      pages.forEach((page, index) => {
        if (reached[index] !== true) {
          shown[index] = undefined;
          asked[index] = undefined;
          return;
        }
        const address = source(index, drawnWidth(page.width * at, sharpness));
        if (shown[index] === address || asked[index] === address) {
          return;
        }
        asked[index] = address;
        // Loaded beside the page: the page drawn before stays until this one
        // is there.
        const image = new Image();
        image.onload = () => {
          if (asked[index] === address) {
            shown[index] = address;
            failed[index] = false;
          }
        };
        image.onerror = () => {
          if (asked[index] === address) {
            failed[index] = true;
          }
        };
        image.src = address;
      });
    }, pause);
    return () => {
      clearTimeout(timer);
    };
  });

  onMount(() => {
    if (scroller !== undefined) {
      const style = getComputedStyle(scroller);
      const side = (value: string): number => Number.parseFloat(value) || 0;
      inset = side(style.paddingTop);
      padding = {
        across: side(style.paddingLeft) + side(style.paddingRight),
        down: side(style.paddingTop) + side(style.paddingBottom),
      };
    }
    if (typeof IntersectionObserver === 'undefined') {
      pages.forEach((_, index) => {
        near[index] = true;
      });
      return undefined;
    }
    const watch = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          const index = pageElements.indexOf(entry.target as HTMLElement);
          if (index >= 0) {
            near[index] = entry.isIntersecting;
          }
        }
      },
      { root: scroller ?? null, rootMargin: REACH },
    );
    for (const element of pageElements) {
      watch.observe(element);
    }
    return () => {
      watch.disconnect();
    };
  });
</script>

{#snippet tools()}
  <!-- What its controls leave of the keys passes through here. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="pdf-view__tools" onkeydown={onToolbarKey}>
    <Toolbar label={say('draft.pdf.tools')} groups={TOOLBAR} item={tool} />
  </div>
{/snippet}

{#snippet tool(entry: ToolbarItem)}
  {#if entry.kind === 'action'}
    {@const button = VIEW_ACTIONS[entry.action].button}
    {#if button !== undefined}
      <!-- The hand is a switch: pressed again it goes back to selecting. -->
      <Button
        icon={button.icon}
        label={say(button.label)}
        hint={hintOf(VIEW_ACTIONS[entry.action], say, MAC_OS)}
        pressed={entry.action === 'hand' ? hand : entry.action === 'search' ? finding : undefined}
        onclick={() => {
          // The hand and the search are switches: pressed again, they go.
          if (entry.action === 'search' && finding) {
            closeSearch();
          } else {
            act(entry.action === 'hand' && hand ? 'select' : entry.action);
          }
        }}
      />
    {/if}
  {:else if entry.kind === 'zoom'}
    <Select
      id={zoomId}
      label={say('draft.pdf.zoom')}
      hint={say('draft.pdf.zoomHint')}
      value={String(zoom)}
      options={zoomOptions}
      onchange={(value: string) => {
        const chosen = ZOOM_CHOICES.find((choice) => String(choice) === value);
        if (chosen !== undefined) {
          void zoomTo(chosen);
        }
      }}
    />
  {:else}
    <span class="pdf-view__page-field">
      <TextField
        {say}
        value={String(current + 1)}
        label={say('draft.pdf.pageField')}
        hint={say('draft.pdf.pageRange', { count: pages.length })}
        read={readPage}
        onrefuse={() => {
          refused = true;
        }}
        onrevert={(how: RevertedBy) => {
          refused = false;
          // The current page typed again still goes to its start.
          if (how === 'unchanged') {
            goTo(current);
          }
        }}
        oncommit={(value: string) => {
          refused = false;
          goTo(Number(value));
          // Answered at once: the field never waits here, so the current
          // page typed back always reaches `onrevert` as unchanged.
          return Promise.resolve(true);
        }}
      />
    </span>
    <span>{say('draft.pdf.pageOf', { count: pages.length })}</span>
  {/if}
{/snippet}

<div class="pdf-view">
  {#if head === undefined}
    <div class="pdf-view__head pane-head">{@render tools()}</div>
  {:else}
    {@render head(tools)}
  {/if}
  {#if finding}
    <!-- The row of the search below the head, as the form has its own. -->
    <div class="pdf-view__find">
      <SearchField
        bind:this={findField}
        {say}
        bind:value={query}
        label={say('draft.pdf.search')}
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
            disabled={hits.length < 2}
            onclick={() => {
              stepHit(way === 'previousHit');
            }}
          />
        {/if}
      {/each}
    </div>
  {/if}
  <div class="pdf-view__body">
    <!-- The pages take the keys of the view; the toolbar stands outside, so its
       fields keep their own. -->
    <!-- A scrolled region takes the focus and the keys to be scrolled, paged
       and zoomed. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="pdf-view__scroller"
      {@attach scrollArea('both')}
      role="region"
      aria-label={say('draft.pdf.view')}
      tabindex="0"
      bind:this={scroller}
      bind:clientWidth={innerWidth}
      bind:clientHeight={innerHeight}
      data-hand={handOn ? '' : undefined}
      data-moving={moving === undefined ? undefined : ''}
      {onkeydown}
      {onkeyup}
      {onwheel}
      onblur={() => {
        spaceHeld = false;
      }}
      onscroll={followScroll}
      onpointerdown={grabPages}
      onpointermove={(event: PointerEvent) => {
        movePages(event);
        offerHit(event);
      }}
      onpointerup={letGoOfPages}
      onpointercancel={letGoOfPages}
      onauxclick={(event: MouseEvent) => {
        // The middle button pastes on Linux, and opens links elsewhere.
        if (event.button === MIDDLE_BUTTON) {
          event.preventDefault();
        }
      }}
      ondragstart={showDragged}
      oncontextmenu={openTextMenu}
    >
      <div class="pdf-view__pages">
        <!-- The pages never change order. -->
        {#each pages as page, index (index)}
          <div
            class="pdf-view__page"
            style:width="{page.width * scale}px"
            style:height="{page.height * scale}px"
            bind:this={pageElements[index]}
          >
            {#if failed[index] === true}
              <span class="pdf-view__failed">{say('draft.pdf.failed')}</span>
            {:else if shown[index] !== undefined}
              <img
                class="pdf-view__image"
                src={shown[index]}
                alt={say('draft.pdf.page', { page: index + 1, count: pages.length })}
              />
            {/if}
            {#if texts[index] !== undefined && texts[index] !== null && failed[index] !== true}
              <TextLayer text={texts[index]} {scale} />
            {/if}
            {#if textMenuAt?.page === index}
              <!-- Where the menu of the text was asked for: it opens there. -->
              <div
                class="pdf-view__menu-point"
                style:left="{textMenuAt.left}px"
                style:top="{textMenuAt.top}px"
                bind:this={menuPoint}
              ></div>
            {/if}
            <!-- What the search found: every hit, the one at hand stronger. -->
            {#each hits as hit, at (at)}
              {#if hit.page === index}
                {#each hit.boxes as found, part (part)}
                  {@const box = markBox(found, scale, { left: 0, top: 0 })}
                  <div
                    class="pdf-view__mark pdf-view__mark--found"
                    class:pdf-view__mark--found-now={at === hitAt}
                    style:--mark-left="{box.left}px"
                    style:--mark-top="{box.top}px"
                    style:--mark-width="{box.width}px"
                    style:--mark-height="{box.height}px"
                    aria-hidden="true"
                  ></div>
                {/each}
              {/if}
            {/each}
            {#each MARK_KINDS as kind (kind)}
              <!-- The marks of a row never change order. -->
              {#each (kind === 'pointed' ? pointed : focused).filter((mark) => mark.page === index) as mark, position (markKey(mark, position))}
                {@const box = markBox(mark, scale, { left: 0, top: 0 })}
                <div
                  class="pdf-view__mark pdf-view__mark--{kind}"
                  style:--mark-left="{box.left}px"
                  style:--mark-top="{box.top}px"
                  style:--mark-width="{box.width}px"
                  style:--mark-height="{box.height}px"
                  aria-hidden="true"
                ></div>
              {/each}
            {/each}
          </div>
        {/each}
      </div>
    </div>
    <!-- What is dragged is laid here for the engine to show at the pointer:
       each piece shows the picture of its page under it. -->
    <div
      class="pdf-view__dragged"
      style:width="{draggedOf?.frame.width ?? 0}px"
      style:height="{draggedOf?.frame.height ?? 0}px"
      bind:this={dragged}
      aria-hidden="true"
    >
      <!-- The pieces of a drag never change order. -->
      {#each draggedOf?.pieces ?? [] as piece, at (at)}
        <!-- The picture is the ground of the piece, not an element in it: an
             engine shows all the room the elements of what is dragged take,
             also what is cut off, and the whole picture would take the room
             of the page. -->
        <div
          class="pdf-view__dragged-piece"
          style:left="{piece.box.left}px"
          style:top="{piece.box.top}px"
          style:width="{piece.box.width}px"
          style:height="{piece.box.height}px"
          style:background-image="url({JSON.stringify(draggedOf?.source ?? '')})"
          style:background-position="{piece.picture.left}px {piece.picture.top}px"
          style:background-size="{piece.picture.width}px {piece.picture.height}px"
        ></div>
      {/each}
    </div>
    <!-- After the pages, so that it lies over them; it takes no room of its
       own, and the pages stay where they are when it comes and goes. -->
    {#if refused}
      <div class="pdf-view__note">
        <Note role="status">{say('draft.pdf.pageRange', { count: pages.length })}</Note>
      </div>
    {/if}
    {#if textMenuAt !== undefined && menuPoint !== undefined}
      {@const asked = textMenuAt}
      <Menu
        bind:this={textMenu}
        label={say('draft.pdf.textMenu')}
        opensAt={menuPoint}
        entries={textMenuEntries}
        onchoose={(edit: TextEdit) => {
          if (edit === 'copy') {
            void copyText(asked.selected).catch(() => false);
          } else if (edit === 'selectAll') {
            void selectAll();
          }
        }}
        onclose={() => {
          textMenuAt = undefined;
        }}
      />
    {/if}
  </div>
</div>

<style>
  .pdf-view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  /* The head of the view, as high as those of the columns beside it. */
  .pdf-view__head {
    display: flex;
    flex: none;
    align-items: center;
    box-sizing: border-box;
    min-height: var(--pane-head-height);
    padding: var(--pane-head-padding);
  }

  /* The tools take the room the head leaves them: what finds none gives way
     (Toolbar.svelte). */
  .pdf-view__tools {
    display: flex;
    flex: 1;
    min-width: 0;
  }

  /* The pages and what is said over them. */
  .pdf-view__find {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--pdf-view-find-gap);
    padding: var(--pdf-view-find-padding);
  }

  .pdf-view__find > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }

  .pdf-view__body {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
  }

  /* What is dragged is laid in the corner of the view, within the window:
     an engine shows at the pointer only what is laid out there. It takes no
     room, and has a size only as a drag begins. */
  .pdf-view__dragged {
    position: absolute;
    top: 0;
    left: 0;
    overflow: hidden;
    pointer-events: none;
  }

  /* A piece shows of the picture of its page only what lies under it: the
     picture is its ground, laid once and as large as the page shows it. */
  .pdf-view__dragged-piece {
    position: absolute;
    background-repeat: no-repeat;
  }

  /* Over the top of the pages, in the middle; the pointer goes through to
     the pages below. */
  .pdf-view__note {
    position: absolute;
    top: var(--pdf-view-note-top);
    left: 50%;
    box-sizing: border-box;
    max-width: var(--pdf-view-note-max-width);
    padding: var(--pdf-view-note-padding);
    border: var(--pdf-view-note-border);
    border-radius: var(--pdf-view-note-radius);
    background: var(--color-surface);
    box-shadow: var(--pdf-note-shadow);
    transform: translateX(-50%);
    pointer-events: none;
  }

  .pdf-view__scroller {
    position: relative;
    flex: 1;
    box-sizing: border-box;
    min-width: 0;
    min-height: 0;
    padding: var(--pdf-view-scroller-padding);
    background: var(--color-pdf-ground);
  }

  /* With the hand the pointer is an open hand over the pages, and text is
     not selected; a closed one while they are moved, by any button. */
  .pdf-view__scroller[data-hand] {
    cursor: grab;
  }

  .pdf-view__scroller[data-hand] :global(.text-layer) {
    -webkit-user-select: none;
    user-select: none;
  }

  .pdf-view__scroller[data-hand] :global(.text-layer__word) {
    cursor: inherit;
  }

  .pdf-view__scroller[data-moving],
  .pdf-view__scroller[data-moving] :global(.text-layer__word) {
    cursor: grabbing;
  }

  /* At least as wide as the view, and as wide as the widest page beyond it:
     narrower pages stand in the middle, wider ones scroll from their left. */
  .pdf-view__pages {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--pdf-view-pages-gap);
    width: max-content;
    min-width: 100%;
  }

  .pdf-view__page {
    position: relative;
    flex: none;
    background: var(--color-paper);
    box-shadow: var(--pdf-page-shadow);
  }

  /* The drawn page is no part of a selection: one drawn over several pages
     would lay its colour over each whole page between, and over its print.
     Written both ways, as one engine knows the property by its own name
     alone. */
  .pdf-view__image {
    display: block;
    width: 100%;
    height: 100%;
    -webkit-user-select: none;
    user-select: none;
  }

  /* The point of a page its menu opens at: of no size, and no hold for a
     pointer. */
  .pdf-view__menu-point {
    position: absolute;
    pointer-events: none;
  }

  /* Marks lie over the page and let every pointer through to it. They keep
     their colours where the system sets its own, as the page does: its
     ground would cover the value, or not be seen on the paper. */
  .pdf-view__mark {
    forced-color-adjust: none;
    position: absolute;
    top: calc(var(--mark-top) - var(--pdf-mark-reach));
    left: calc(var(--mark-left) - var(--pdf-mark-reach));
    box-sizing: border-box;
    width: calc(var(--mark-width) + 2 * var(--pdf-mark-reach));
    height: calc(var(--mark-height) + 2 * var(--pdf-mark-reach));
    border-radius: var(--pdf-mark-radius);
    pointer-events: none;
  }

  /* As ink on the paper: of the highlighter and what lies below, the darker
     shows, so the print under it stays as dark, and where two marks overlap
     the colour stays the same. Its rim stands at once and leads the eye,
     then it fills. */
  .pdf-view__mark--pointed {
    background: var(--color-pdf-mark-fill);
    box-shadow: inset 0 0 0 var(--pdf-mark-rim) var(--color-pdf-mark-fill);
    mix-blend-mode: darken;
  }

  @media (prefers-reduced-motion: no-preference) {
    .pdf-view__mark--pointed {
      animation: pdf-view-mark-fill var(--pdf-mark-fill-time) ease-out;
    }
  }

  @keyframes pdf-view-mark-fill {
    from {
      background: transparent;
    }
  }

  /* What the search found, as the draft draws it: the yellow of the
     highlighter, the hit at hand in orange; of them and the print the darker
     shows. */
  .pdf-view__mark--found {
    background: var(--pdf-found-fill);
    mix-blend-mode: darken;
  }

  .pdf-view__mark--found-now {
    background: var(--pdf-found-now-fill);
  }

  .pdf-view__mark--focused {
    border: var(--pdf-mark-frame-width) solid var(--color-pdf-mark-frame);
  }

  .pdf-view__failed {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: var(--pdf-view-failed-padding);
    color: var(--color-danger);
    font-size: var(--pdf-view-failed-font-size);
    text-align: center;
  }

  .pdf-view__page-field {
    width: var(--pdf-page-field-width);
  }
</style>
