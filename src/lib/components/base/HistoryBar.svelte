<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The history of a draft in one row, as the model draws its timeline at
  // the bottom: its title, the transport, then the steps in their order with
  // the marker between them. The steps before the marker are made; those
  // behind it are not. The bar keeps only what is dragged and whether it
  // plays; where the marker stands is the draft's (history-bar.ts places
  // the parts).
  //
  // | What happens                                   | The bar                               |
  // | ---------------------------------------------- | ------------------------------------- |
  // | the marker is dragged                          | the draft follows each slot it        |
  // |                                                | crosses; let go, it is one action     |
  // | a transport button is pressed                  | the marker goes there: one action     |
  // | Play is pressed                                | a step on each pause, from the start  |
  // |                                                | where the marker is at the end; let   |
  // |                                                | go at the end: one action             |
  // | Play again, Escape, a transport button, or the | the playing stops where it is: one    |
  // | draft changed otherwise while it plays         | action                                |
  // | the draft is about to change from outside      | stopped first (`stop`)                |
  // | a step is clicked, or Enter on it              | its field is shown                    |
  // | the pointer or the focus on a step             | told, so that its field is lit        |
  // | the arrows, Home, End in the steps             | the focus goes to the step beside,    |
  // |                                                | the first, the last                   |
  // | the marker moved by the bar                    | its place is announced                |
  // | a drag is held near an edge of the steps       | they roll that way, faster nearer the |
  // |                                                | edge, also with the pointer still     |
  // | the wheel turns over the steps                 | they scroll across                    |
  // | a step clicked, with Ctrl, with Shift          | chosen alone, one more or less, a     |
  // |                                                | range (history-bar.ts)                |
  // | a right click, the key of the menu, Shift+F10  | the menu of the steps chosen; one not |
  // | on a step                                      | chosen is chosen alone first          |
  // | Delete on a step                               | the steps chosen are to be deleted    |
  // | Escape on a step, steps chosen                 | none chosen                           |
  // | a step double-clicked                          | it is to be edited                    |
  // | Alt with an arrow on a step                    | it goes one place that way, past the  |
  // |                                                | marker, into and out of open folders; |
  // |                                                | its new place is announced            |
  // | Ctrl or Shift with Enter or Space on a step    | chosen as a click with them chooses   |
  // | a step dragged                                 | a line where it would go; let go, it  |
  // |                                                | goes there, unless that is its place  |
  // | a right click on the transport                 | its menu                              |
  // | a folder clicked, or Enter on it               | its steps are shown, or hidden again; |
  // |                                                | folded at first, and no action        |
  // | a right click, the key of the menu, Shift+F10  | its menu                              |
  // | on a folder                                    |                                       |
  // | F2 on a step or a folder, or `rename`          | a field over it for its name: Enter   |
  // |                                                | or leaving takes it, Escape does not  |
  // | the marker in a folder folded                  | stands right after the folder         |
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import SkipBack from '@lucide/svelte/icons/skip-back';
  import SkipForward from '@lucide/svelte/icons/skip-forward';
  import { flushSync, tick, untrack } from 'svelte';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';

  import { millisecondsOf } from '#lib/styles/time.ts';

  import { MAC_OS, type Say } from './actions.ts';
  import { announce } from './announce.ts';
  import Button from './Button.svelte';
  import { dragStarted } from './dock.ts';
  import HistoryChip from './HistoryChip.svelte';
  import HistoryFolder from './HistoryFolder.svelte';
  import {
    chosenAfter,
    dropAt,
    dropChangesNothing,
    dropLine,
    EDGE_TOKENS,
    edgePull,
    edgeRoll,
    grabWidth,
    HISTORY_TOKENS,
    type HistoryDrop,
    type HistoryFolderShown,
    type HistoryGeometry,
    historyItems,
    type HistoryNamed,
    type HistoryStepShown,
    type HistoryTexts,
    markerMiddle,
    nextPlace,
    NAME_WIDTH_TOKEN,
    placeHistory,
    DROP_GAP_TOKEN,
    PLAY_TOKEN,
    slotAt,
    transportSlot,
  } from './history-bar.ts';
  import type { IconDrawing } from './icon.ts';
  import { KEY } from './keys.ts';
  import Menu from './Menu.svelte';
  import type { MenuEntry } from './menu.ts';
  import { MAIN_BUTTON } from './pointer.ts';
  import { scrollArea } from './scroll-area.ts';
  import TextField from './TextField.svelte';
  import { toolbarMove } from './toolbar.ts';
  import Tooltip from './Tooltip.svelte';

  const {
    steps,
    folders,
    marker,
    texts,
    say,
    playShown = true,
    onseek,
    onshow,
    onpoint,
    menu,
    onchoose,
    ondelete,
    onedit,
    onreorder,
    onrename,
    onungroup,
    controls,
    oncontrol,
  }: {
    steps: readonly HistoryStepShown[];
    /** The folders the steps lie in; the steps of each follow one another. */
    folders: readonly HistoryFolderShown[];
    /** The slot of the marker: how many steps stand before it. */
    marker: number;
    texts: HistoryTexts;
    /** How the field of a name gets the texts of its menu. */
    say: Say;
    /** Whether the transport shows its button that plays. */
    playShown?: boolean;
    /** Sets the marker to a slot; `moving` while the movement goes on. */
    onseek: (slot: number, moving: boolean) => Promise<void>;
    /** Shows the field of a step. */
    onshow: (id: number) => void;
    /** The pointer or the focus came onto a step, or left them all. */
    onpoint: (id: number | undefined) => void;
    /** The entries of the menu of the steps chosen, the one asked at first among them. */
    menu: (chosen: readonly number[]) => readonly MenuEntry<string>[];
    onchoose: (entry: string, chosen: readonly number[]) => void;
    /** The steps chosen are to be deleted. */
    ondelete: (chosen: readonly number[]) => void;
    /** A step is to be edited. */
    onedit: (id: number) => void;
    /**
     * A step is to go to a slot, on a side of the marker where it is the
     * marker's, and into a folder or outside all.
     */
    onreorder: (id: number, slot: number, before: boolean, into: number | null) => Promise<unknown>;
    /** A step or a folder is to be named; answers whether that was taken. */
    onrename: (named: HistoryNamed, name: string) => Promise<boolean>;
    /** A folder is to be taken away, its steps left. */
    onungroup: (id: number) => void;
    /** The entries of the menu of the transport. */
    controls: () => readonly MenuEntry<string>[];
    oncontrol: (entry: string) => void;
  } = $props();

  type Transport = 'first' | 'back' | 'on' | 'last';

  // The transport around Play, in the order of the model: each way, its
  // icon, and its text.
  const BEFORE_PLAY = [
    { way: 'first', icon: SkipBack, text: 'first' },
    { way: 'back', icon: ChevronLeft, text: 'back' },
  ] as const satisfies readonly TransportButton[];
  const AFTER_PLAY = [
    { way: 'on', icon: ChevronRight, text: 'forward' },
    { way: 'last', icon: SkipForward, text: 'last' },
  ] as const satisfies readonly TransportButton[];

  interface TransportButton {
    readonly way: Transport;
    readonly icon: IconDrawing;
    readonly text: keyof Omit<HistoryTexts, 'markerAt'>;
  }

  let strip = $state<HTMLElement>();
  // The slot the marker is dragged to last, while it is dragged, and the one
  // it stood at as the drag began.
  let dragged = $state<number>();
  let draggedFrom = 0;
  // The playing: the timer of the next step, and the slot the marker was
  // sent to last, so that a change made otherwise stops it.
  let playing = $state<{ timer: ReturnType<typeof setTimeout>; sent: number }>();
  // The tile the keys reach, a step or a folder, by its place among the items.
  let focusAt = $state(0);
  // The folders open; every other one is folded.
  const opened = new SvelteSet<number>();
  // How wide each folder is drawn, once that is known.
  const widths = new SvelteMap<number, number>();
  const items = $derived(historyItems(steps, folders, opened));
  // What is being named, in a field over its tile.
  let naming = $state<HistoryNamed>();
  // The steps chosen, in the order of the steps, and the one a range is
  // counted from. Steps that went are no longer chosen.
  let chosen = $state<readonly number[]>([]);
  let chosenFrom: number | undefined;
  $effect(() => {
    const ids = steps.map((step) => step.id);
    untrack(() => {
      if (chosen.some((id) => !ids.includes(id))) {
        chosen = chosen.filter((id) => ids.includes(id));
      }
    });
  });
  // A step pressed, and once it is dragged where it would go; the click that
  // ends a drag is no click.
  let pressed: { id: number; at: number; x: number; y: number } | undefined;
  let moved = $state<{ id: number; at: number; drop: HistoryDrop | undefined }>();
  let swallowClick = false;
  // The menu open: of the steps or of the transport, where it was asked.
  let menuAt = $state<{
    kind: 'steps' | 'folder' | 'controls';
    x: number;
    y: number;
    chosen: readonly number[];
    folder?: number | undefined;
  }>();
  let menuPoint = $state<HTMLElement>();
  let menuShown = $state<{ openMenu: () => boolean }>();
  let bar = $state<HTMLElement>();
  // The tiles as their blocks, to give the focus to.
  const chips: ({ focus: () => void } | undefined)[] = [];

  const count = $derived(steps.length);
  const atStart = $derived(marker <= 0);
  const atEnd = $derived(marker >= count);

  function geometry(): HistoryGeometry | undefined {
    if (strip === undefined) {
      return undefined;
    }
    const style = getComputedStyle(strip);
    const length = (token: string): number => Number.parseFloat(style.getPropertyValue(token)) || 0;
    return {
      step: length(HISTORY_TOKENS.step),
      pitch: length(HISTORY_TOKENS.pitch),
      gutter: length(HISTORY_TOKENS.gutter),
      tray: length(HISTORY_TOKENS.tray),
      marker: length(HISTORY_TOKENS.marker),
      grab: length(HISTORY_TOKENS.grab),
      grabEnd: length(HISTORY_TOKENS.grabEnd),
    };
  }

  // Where the pointer is along the steps, as they are laid out.
  function along(clientX: number): number {
    if (strip === undefined) {
      return 0;
    }
    return clientX - strip.getBoundingClientRect().left + strip.scrollLeft;
  }

  // While the marker is dragged: where the pointer was last, and the frame
  // the steps roll in at an edge, with the time it was asked at.
  let pointerX: number | undefined;
  let rolling: { frame: number; at: number } | undefined;

  // Sets the marker as the movement ends, and says where it stands.
  async function settle(slot: number): Promise<void> {
    await onseek(slot, false);
    announce(
      texts.markerAt(
        untrack(() => marker),
        untrack(() => count),
      ),
    );
  }

  async function go(way: Transport): Promise<void> {
    stop();
    await settle(transportSlot(way, marker, count));
  }

  // | Where the marker is | Play                                        |
  // | ------------------- | ------------------------------------------- |
  // | at the end          | to the start at once, then a step each pause |
  // | before it           | a step each pause                           |
  // | at the end, played  | let go: one action                          |
  function play(): void {
    if (playing !== undefined) {
      stop();
      return;
    }
    const from = atEnd ? 0 : marker;
    playing = { timer: setTimeout(next, pause()), sent: from };
    if (from !== marker) {
      void onseek(from, true);
    }
  }

  function pause(): number {
    return strip === undefined
      ? 0
      : millisecondsOf(getComputedStyle(strip).getPropertyValue(PLAY_TOKEN));
  }

  function next(): void {
    if (playing === undefined) {
      return;
    }
    const to = playing.sent + 1;
    if (to >= count) {
      playing = undefined;
      void settle(count);
      return;
    }
    playing = { timer: setTimeout(next, pause()), sent: to };
    void onseek(to, true);
  }

  /**
   * Stops the playing at the slot it sent last, where the draft goes even
   * while the answer is still on its way: what it played is one action.
   * Whatever changes the draft from outside calls this before it is sent,
   * so that no step played comes after it.
   */
  export function stop(at?: number): void {
    if (playing === undefined) {
      return;
    }
    const slot = at ?? playing.sent;
    clearTimeout(playing.timer);
    playing = undefined;
    void settle(slot);
  }

  // A change made otherwise while it plays stops it: the marker is not where
  // it was sent, or the steps are others.
  $effect(() => {
    const now = { marker, count };
    untrack(() => {
      if (playing !== undefined && (now.marker !== playing.sent || now.count < now.marker)) {
        stop(now.marker);
      }
    });
  });

  // The playing and the rolling end with the bar.
  $effect(() => () => {
    if (playing !== undefined) {
      clearTimeout(playing.timer);
    }
    if (rolling !== undefined) {
      cancelAnimationFrame(rolling.frame);
    }
  });

  function grabbed(event: PointerEvent): void {
    if (event.button !== MAIN_BUTTON) {
      return;
    }
    stop();
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dragged = marker;
    draggedFrom = marker;
  }

  function dragging(event: PointerEvent): void {
    if (dragged === undefined) {
      return;
    }
    pointerX = event.clientX;
    follow();
    rolling ??= { frame: requestAnimationFrame(roll), at: performance.now() };
  }

  // The marker goes where the pointer is, and the draft with it; a step
  // dragged shows where it would go.
  function follow(): void {
    if (places === undefined || pointerX === undefined) {
      return;
    }
    const x = along(pointerX);
    if (moved !== undefined) {
      moved = { ...moved, drop: dropAt(x, marker, places) };
      return;
    }
    const slot = slotAt(x, draggedFrom, places);
    if (dragged !== undefined && slot !== dragged) {
      dragged = slot;
      void onseek(slot, true);
    }
  }

  // | A step pressed, then                 | The bar                              |
  // | ------------------------------------ | ------------------------------------ |
  // | let go where it was pressed           | a click, as every button             |
  // | moved past the distance of a drag     | dragged: a line where it would go,   |
  // |                                      | rolling at the edges                 |
  // | let go after a drag                   | it goes there, unless that is its    |
  // |                                      | place; the click after it is none    |
  function pressStep(event: PointerEvent, id: number, at: number): void {
    if (event.button !== MAIN_BUTTON) {
      return;
    }
    stop();
    // A click is swallowed only right after the drag it ends: a drag let go
    // beside its step gives none, and the next press is a click again.
    swallowClick = false;
    pressed = { id, at, x: event.clientX, y: event.clientY };
  }

  function moveStep(event: PointerEvent): void {
    if (pressed === undefined) {
      return;
    }
    if (moved === undefined) {
      if (!dragStarted(event.clientX - pressed.x, event.clientY - pressed.y)) {
        return;
      }
      moved = { id: pressed.id, at: pressed.at, drop: undefined };
    }
    pointerX = event.clientX;
    follow();
    rolling ??= { frame: requestAnimationFrame(roll), at: performance.now() };
  }

  // | The drag of a step ends          | The step                            |
  // | -------------------------------- | ----------------------------------- |
  // | let go                           | goes where it is let go             |
  // | taken by the system (cancelled), | stays: nothing is dropped           |
  // | as by a gesture or another window |                                    |
  function letGoOfStep(event: PointerEvent): void {
    const cancelled = event.type === 'pointercancel';
    // Where it is let go decides, as for the marker: the last move the
    // engine told of may lie a little before it, when it is busy.
    if (moved !== undefined && !cancelled) {
      pointerX = event.clientX;
      follow();
    }
    const ended = moved;
    pressed = undefined;
    moved = undefined;
    pointerX = undefined;
    if (rolling !== undefined) {
      cancelAnimationFrame(rolling.frame);
      rolling = undefined;
    }
    if (ended === undefined || cancelled) {
      return;
    }
    swallowClick = true;
    const { id, at, drop } = ended;
    if (drop !== undefined && !dropChangesNothing(at, folderOf(at), drop, marker)) {
      void onreorder(id, drop.slot, drop.before, drop.into);
    }
  }

  // | A step clicked                 | Chosen                                 |
  // | ------------------------------ | -------------------------------------- |
  // | alone                          | it alone; its field shown              |
  // | with Ctrl, with Shift          | as history-bar.ts says                 |
  // | right after a drag             | nothing: that was no click             |
  function clickStep(
    event: Pick<MouseEvent, 'ctrlKey' | 'metaKey' | 'shiftKey'>,
    id: number,
    item: number,
  ): void {
    focusAt = item;
    if (swallowClick) {
      swallowClick = false;
      return;
    }
    const toggle = MAC_OS ? event.metaKey : event.ctrlKey;
    const next = chosenAfter(
      { id, toggle, range: event.shiftKey },
      steps.map((step) => step.id),
      chosen,
      chosenFrom,
    );
    chosen = next.chosen;
    chosenFrom = next.from;
    if (next.chosen.length === 1) {
      onshow(id);
    }
  }

  // Moves a step one place by the keys; the next key waits for the draft to
  // follow. The keys stay on the step, which is drawn at another place then,
  // unless they went elsewhere meanwhile.
  let moving = false;
  async function moveByKeys(id: number, way: 'back' | 'on'): Promise<void> {
    const at = steps.findIndex((step) => step.id === id);
    if (moving || places === undefined || at < 0) {
      return;
    }
    const folder = folderOf(at);
    const made = at < marker;
    const to = nextPlace(at, folder, way, marker, places);
    if (to === undefined) {
      return;
    }
    stop();
    const held = document.activeElement;
    moving = true;
    try {
      await onreorder(id, to.slot, to.before, to.into);
    } finally {
      moving = false;
    }
    await tick();
    const now = steps.findIndex((step) => step.id === id);
    const item = items.findIndex((each) => each.kind === 'step' && each.at === now);
    if (now < 0 || item < 0) {
      return;
    }
    // Drawn at another place, the step may have lost the focus to nothing.
    const active = document.activeElement;
    if (active === held || active === null || active === document.body) {
      focusAt = item;
      chips[item]?.focus();
    }
    const into = folderOf(now);
    const applied = now < marker;
    announce(
      texts.movedTo({
        at: now + 1,
        count,
        into:
          into === folder ? undefined : (folders.find((each) => each.id === into)?.name ?? null),
        applied: applied === made ? undefined : applied,
      }),
    );
  }

  /** The folder a step lies in, by the place of the step. */
  function folderOf(at: number): number | null {
    return steps[at]?.folder ?? null;
  }

  // | A folder           | A click, or Enter on it |
  // | ------------------ | ----------------------- |
  // | folded             | shows what it holds     |
  // | open               | hides it again          |
  function toggleFolder(id: number): void {
    if (!opened.delete(id)) {
      opened.add(id);
    }
  }

  // The item of a folder, and what its menu does with it.
  function folderItem(id: number): Extract<(typeof items)[number], { kind: 'folder' }> | undefined {
    return items.find((item) => item.kind === 'folder' && item.id === id) as
      Extract<(typeof items)[number], { kind: 'folder' }> | undefined;
  }

  // What the menu of a folder offers, in the order of the model.
  type FolderEntry = 'fold' | 'rename' | 'ungroup' | 'select' | 'markerHere';
  function folderMenu(id: number): MenuEntry<FolderEntry>[] {
    const entry = (name: FolderEntry, label: string, keys?: string): MenuEntry<FolderEntry> => ({
      kind: 'item',
      id: name,
      label,
      keys,
      disabled: false,
    });
    return [
      entry('fold', opened.has(id) ? texts.fold : texts.unfold),
      entry('rename', texts.rename, KEY.F2),
      entry('ungroup', texts.ungroup),
      { kind: 'separator' },
      entry('select', texts.selectSteps),
      entry('markerHere', texts.markerHere),
    ];
  }

  function chooseFolderEntry(entry: FolderEntry, id: number): void {
    const folder = folderItem(id);
    if (folder === undefined) {
      return;
    }
    switch (entry) {
      case 'fold':
        toggleFolder(id);
        return;
      case 'rename':
        void rename({ kind: 'folder', id });
        return;
      case 'ungroup':
        onungroup(id);
        return;
      case 'select':
        chosen = steps.slice(folder.first, folder.end).map((step) => step.id);
        chosenFrom = chosen[0];
        return;
      case 'markerHere':
        stop();
        void settle(folder.end);
        return;
    }
  }

  /**
   * Opens the field that names a step or a folder, over its tile, with the
   * name it has; nothing where its tile is not shown.
   */
  export async function rename(named: HistoryNamed): Promise<void> {
    // A folder just made is drawn first.
    await tick();
    if (startOf(named) === undefined) {
      return;
    }
    naming = named;
    await tick();
    const field = bar?.querySelector<HTMLInputElement>('.history-bar__name input');
    field?.focus();
    field?.select();
  }

  // Where the tile of a step or a folder begins in the steps, where it is shown.
  function startOf({ kind, id }: HistoryNamed): number | undefined {
    return places?.items.find(({ item }) =>
      item.kind === 'step'
        ? kind === 'step' && steps[item.at]?.id === id
        : kind === 'folder' && item.id === id,
    )?.start;
  }

  // The name of what is being named, as it is shown.
  const nameNow = $derived(
    naming?.kind === 'step'
      ? steps.find((step) => step.id === naming?.id)?.hint.name
      : folders.find((folder) => folder.id === naming?.id)?.name,
  );

  // Where its field stands in the bar: over its tile, held within the bar.
  const nameAt = $derived.by(() => {
    if (naming === undefined || strip === undefined || bar === undefined) {
      return undefined;
    }
    const start = startOf(naming);
    if (start === undefined) {
      return undefined;
    }
    const area = strip.getBoundingClientRect();
    const left = area.left - bar.getBoundingClientRect().left;
    const width =
      Number.parseFloat(getComputedStyle(strip).getPropertyValue(NAME_WIDTH_TOKEN)) || 0;
    // Within the steps, also where the tile is scrolled half out of them.
    const most = left + Math.max(0, area.width - width);
    return Math.min(most, Math.max(left, left + start - strip.scrollLeft));
  });

  // The field is left: by Enter, Escape or the focus, with what it reported
  // before. The keys go back to the tile.
  function endNaming(back: boolean): void {
    const named = naming;
    if (named === undefined) {
      return;
    }
    naming = undefined;
    if (back) {
      const at = items.findIndex((item) =>
        item.kind === 'step'
          ? named.kind === 'step' && steps[item.at]?.id === named.id
          : named.kind === 'folder' && item.id === named.id,
      );
      if (at >= 0) {
        focusAt = at;
        chips[at]?.focus();
      }
    }
  }

  // The menu of the steps, at a point of the bar: a step not chosen is
  // chosen alone first, as the model does.
  function askMenu(
    kind: 'steps' | 'folder' | 'controls',
    x: number,
    y: number,
    asked?: number,
  ): void {
    const id = kind === 'steps' ? asked : undefined;
    if (bar === undefined) {
      return;
    }
    if (id !== undefined && !chosen.includes(id)) {
      chosen = [id];
      chosenFrom = id;
    }
    const box = bar.getBoundingClientRect();
    flushSync(() => {
      menuAt = {
        kind,
        x: x - box.left,
        y: y - box.top,
        chosen,
        folder: kind === 'folder' ? asked : undefined,
      };
    });
    flushSync();
    if (menuShown?.openMenu() !== true) {
      menuAt = undefined;
    }
  }

  // A drag held near an edge of the steps rolls them that way, faster the
  // nearer the edge, also while the pointer stands still, as the model does.
  function roll(now: number): void {
    const last = rolling?.at ?? now;
    rolling = undefined;
    if (
      (dragged === undefined && moved === undefined) ||
      strip === undefined ||
      pointerX === undefined
    ) {
      return;
    }
    const style = getComputedStyle(strip);
    const { left, right } = strip.getBoundingClientRect();
    const pull = edgePull(
      pointerX,
      left,
      right,
      Number.parseFloat(style.getPropertyValue(EDGE_TOKENS.band)) || 0,
    );
    if (pull === 0) {
      return;
    }
    strip.scrollLeft += edgeRoll(
      pull,
      Number.parseFloat(style.getPropertyValue(EDGE_TOKENS.speed)) || 0,
      now - last,
      millisecondsOf(style.getPropertyValue(EDGE_TOKENS.most)),
    );
    follow();
    rolling = { frame: requestAnimationFrame(roll), at: now };
  }

  // | The drag of the marker ends      | The marker                          |
  // | -------------------------------- | ----------------------------------- |
  // | let go                           | stays where it is let go: one action |
  // | let go where it was taken, also  | stays in its slot: no action         |
  // | as one hidden in a folder folded |                                      |
  // | taken by the system (cancelled)  | goes back where it stood: no action |
  function dropped(event: PointerEvent): void {
    if (dragged === undefined) {
      return;
    }
    if (rolling !== undefined) {
      cancelAnimationFrame(rolling.frame);
      rolling = undefined;
    }
    const slot =
      event.type === 'pointercancel'
        ? draggedFrom
        : places === undefined
          ? dragged
          : slotAt(along(event.clientX), draggedFrom, places);
    dragged = undefined;
    pointerX = undefined;
    void settle(slot);
  }

  // The marker moved: it is brought into view, as a step it now stands by.
  $effect(() => {
    const slot = marker;
    const shape = untrack(geometry);
    const now = untrack(() => places);
    if (strip === undefined || shape === undefined || now === undefined) {
      return;
    }
    const middle = markerMiddle(slot, now);
    const reach = shape.gutter;
    if (middle - reach < strip.scrollLeft) {
      strip.scrollLeft = middle - reach;
    } else if (middle + reach > strip.scrollLeft + strip.clientWidth) {
      strip.scrollLeft = middle + reach - strip.clientWidth;
    }
  });

  // The tile the keys reach stays among the tiles.
  $effect(() => {
    if (focusAt >= items.length) {
      focusAt = Math.max(0, items.length - 1);
    }
  });

  // The tiles take the keys of a toolbar, as buttons there do (toolbar.ts).
  //
  // | Key on a tile                   | Does                                  |
  // | ------------------------------- | ------------------------------------- |
  // | Delete on a step                | the steps chosen, else it, to delete  |
  // | the key of the menu, Shift+F10  | the menu, at the tile                 |
  // | F2                              | the field that names it               |
  // | Alt with an arrow, on a step    | it goes one place that way            |
  // | Ctrl (Command on macOS), Shift  | chosen, as by a click with them       |
  // | with Enter, Space, on a step    |                                       |
  // | Escape, steps chosen            | none chosen; the key goes no further  |
  function tileKey(event: KeyboardEvent, at: number, named: HistoryNamed): void {
    const { kind, id } = named;
    if (event.key === KEY.Delete && kind === 'step') {
      event.preventDefault();
      ondelete(chosen.includes(id) ? chosen : [id]);
      return;
    }
    if (kind === 'step' && event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
      const way =
        event.key === KEY.ArrowLeft ? 'back' : event.key === KEY.ArrowRight ? 'on' : undefined;
      if (way !== undefined) {
        event.preventDefault();
        void moveByKeys(id, way);
        return;
      }
    }
    // Not every engine tells which keys were held in the click it makes of
    // these: they are taken here, and no click is made of them.
    if (
      kind === 'step' &&
      (event.key === KEY.Enter || event.key === KEY.Space) &&
      (event.ctrlKey || event.metaKey || event.shiftKey)
    ) {
      event.preventDefault();
      // Held down, the key chooses once.
      if (!event.repeat) {
        swallowClick = false;
        clickStep(event, id, at);
      }
      return;
    }
    if (event.key === KEY.F2) {
      event.preventDefault();
      void rename(named);
      return;
    }
    if (event.key === KEY.ContextMenu || (event.shiftKey && event.key === KEY.F10)) {
      event.preventDefault();
      const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
      askMenu(kind === 'step' ? 'steps' : 'folder', box.left, box.bottom, id);
      return;
    }
    if (event.key === KEY.Escape && chosen.length > 0) {
      event.preventDefault();
      event.stopPropagation();
      chosen = [];
      return;
    }
    const to = toolbarMove(event, { at, count: items.length, control: 'button' });
    if (to === undefined) {
      return;
    }
    event.preventDefault();
    focusAt = to;
    chips[to]?.focus();
  }

  function windowKey(event: KeyboardEvent): void {
    if (playing !== undefined && event.key === KEY.Escape) {
      event.preventDefault();
      stop();
    }
  }

  // Where everything stands; unknown until the bar is drawn.
  const places = $derived.by(() => {
    const shape = strip === undefined ? undefined : geometry();
    return shape === undefined ? undefined : placeHistory(items, widths, shape);
  });

  // The marker as it is drawn and grabbed: its middle in its slot.
  const placed = $derived.by(() => {
    const shape = strip === undefined ? undefined : geometry();
    if (shape === undefined || places === undefined) {
      return undefined;
    }
    const middle = markerMiddle(marker, places);
    const drop = moved?.drop;
    return {
      width: places.width,
      middle,
      grab: grabWidth(marker, count, shape),
      drop: dragged === undefined || dragged === marker ? undefined : markerMiddle(dragged, places),
      stepDrop:
        moved === undefined ||
        drop === undefined ||
        dropChangesNothing(moved.at, folderOf(moved.at), drop, marker)
          ? undefined
          : dropLine(drop, middle, shape, dropGap()),
    };
  });

  function itemKey(item: (typeof items)[number]): string {
    return item.kind === 'step'
      ? `step ${String(steps[item.at]?.id)}`
      : `folder ${String(item.id)}`;
  }

  // How far the line of a step dragged keeps off the marker beside it.
  function dropGap(): number {
    return strip === undefined
      ? 0
      : Number.parseFloat(getComputedStyle(strip).getPropertyValue(DROP_GAP_TOKEN)) || 0;
  }
</script>

<svelte:window
  onkeydown={windowKey}
  onpointermove={moveStep}
  onpointerup={letGoOfStep}
  onpointercancel={letGoOfStep}
/>

<section class="history-bar pane" aria-label={texts.title} bind:this={bar}>
  <h2 class="history-bar__title one-line">{texts.title}</h2>
  <!-- The transport is operated by its buttons; a right click on it asks for
       its menu, as the model offers it there. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="history-bar__transport"
    oncontextmenu={(event: MouseEvent) => {
      event.preventDefault();
      askMenu('controls', event.clientX, event.clientY);
    }}
  >
    {#each BEFORE_PLAY as { way, icon, text } (way)}
      <Button
        size="small"
        {icon}
        label={texts[text]}
        hint={texts[text]}
        disabled={atStart}
        onclick={() => void go(way)}
      />
    {/each}
    {#if playShown}
      <Button
        size="small"
        icon={playing === undefined ? Play : Pause}
        label={playing === undefined ? (atEnd ? texts.playFromStart : texts.play) : texts.stop}
        hint={playing === undefined ? (atEnd ? texts.playFromStart : texts.play) : texts.stop}
        pressed={playing !== undefined}
        disabled={count === 0}
        onclick={play}
      />
    {/if}
    {#each AFTER_PLAY as { way, icon, text } (way)}
      <Button
        size="small"
        {icon}
        label={texts[text]}
        hint={texts[text]}
        disabled={atEnd}
        onclick={() => void go(way)}
      />
    {/each}
  </div>
  <div class="history-bar__frame">
    <div
      class="history-bar__steps"
      role="toolbar"
      aria-label={texts.title}
      bind:this={strip}
      {@attach scrollArea('x', { room: 'needed' })}
      onwheel={(event: WheelEvent) => {
        // A plain wheel scrolls the steps across, as the model lets it.
        if (strip !== undefined && event.deltaX === 0 && event.deltaY !== 0) {
          strip.scrollLeft += event.deltaY;
          event.preventDefault();
        }
      }}
      onfocusout={(event: FocusEvent) => {
        const to = event.relatedTarget;
        if (!(to instanceof Node) || !strip?.contains(to)) {
          onpoint(undefined);
        }
      }}
    >
      <div
        class="history-bar__content"
        style:width={placed === undefined ? undefined : `${String(placed.width)}px`}
      >
        {#each places?.trays ?? [] as tray (tray.id)}
          <span
            class="history-bar__tray"
            class:history-bar__tray--within={tray.depth % 2 === 1}
            style:left="{tray.start}px"
            style:width="{tray.end - tray.start}px"
            style:--history-tray-reach="{tray.reach}px"
            aria-hidden="true"
          ></span>
        {/each}
        {#each items as item, index (itemKey(item))}
          {@const start = places?.items[index]?.start ?? 0}
          {#if item.kind === 'folder'}
            {@const held = steps.slice(item.first, item.end)}
            {@const name = folders.find((folder) => folder.id === item.id)?.name ?? ''}
            <HistoryFolder
              bind:this={chips[index]}
              {start}
              {name}
              count={held.length}
              hint={{
                name,
                text: [
                  texts.folderHint(held.length, item.open),
                  ...(!item.open && item.first < marker && marker < item.end
                    ? [texts.markerAt(marker - item.first, held.length)]
                    : []),
                ].join('\n'),
              }}
              open={item.open}
              faint={item.first >= marker}
              failed={held.some((step) => step.failed)}
              lit={!item.open && held.some((step) => step.lit)}
              last={!item.open && item.first < marker && marker <= item.end}
              chosen={!item.open && held.some((step) => chosen.includes(step.id))}
              focusable={index === focusAt}
              onwidth={(width: number) => {
                widths.set(item.id, width);
              }}
              onclick={() => {
                focusAt = index;
                toggleFolder(item.id);
              }}
              oncontextmenu={(event: MouseEvent) => {
                event.preventDefault();
                askMenu('folder', event.clientX, event.clientY, item.id);
              }}
              onfocus={() => {
                focusAt = index;
                onpoint(undefined);
              }}
              onkeydown={(event: KeyboardEvent) => {
                tileKey(event, index, { kind: 'folder', id: item.id });
              }}
            />
          {:else}
            {@const at = item.at}
            {@const step = steps[at]}
            {#if step !== undefined}
              <HistoryChip
                bind:this={chips[index]}
                {start}
                icon={step.icon}
                hint={step.hint}
                faint={at >= marker || step.struck}
                struck={step.struck}
                failed={step.failed}
                lit={step.lit}
                last={at === marker - 1}
                chosen={chosen.includes(step.id)}
                dragged={moved?.id === step.id}
                focusable={index === focusAt}
                onclick={(event: MouseEvent) => {
                  clickStep(event, step.id, index);
                }}
                ondblclick={() => {
                  onedit(step.id);
                }}
                oncontextmenu={(event: MouseEvent) => {
                  event.preventDefault();
                  askMenu('steps', event.clientX, event.clientY, step.id);
                }}
                onpointerdown={(event: PointerEvent) => {
                  pressStep(event, step.id, at);
                }}
                onpoint={(on: boolean) => {
                  onpoint(on ? step.id : undefined);
                }}
                onfocus={() => {
                  focusAt = index;
                  onpoint(step.id);
                }}
                onkeydown={(event: KeyboardEvent) => {
                  tileKey(event, index, { kind: 'step', id: step.id });
                }}
              />
            {/if}
          {/if}
        {/each}
        {#if placed !== undefined}
          <span
            class="history-bar__marker"
            style:--history-marker-middle="{placed.middle}px"
            aria-hidden="true"
          ></span>
          {#if placed.drop !== undefined}
            <span
              class="history-bar__drop"
              style:--history-drop-at="{placed.drop}px"
              aria-hidden="true"
            ></span>
          {/if}
          {#if placed.stepDrop !== undefined}
            <span
              class="history-bar__drop history-bar__drop--step"
              style:--history-drop-at="{placed.stepDrop}px"
              aria-hidden="true"
            ></span>
          {/if}
          <div
            class="history-bar__grab"
            class:history-bar__grab--held={dragged !== undefined}
            style:--history-marker-middle="{placed.middle}px"
            style:--history-grab="{placed.grab}px"
          >
            <Tooltip text={texts.markerHint} quiet={dragged !== undefined}>
              {#snippet children(describedBy: string)}
                <!-- Reached by the pointer alone: the transport moves the
                     marker by the keys. -->
                <span
                  class="history-bar__handle"
                  role="presentation"
                  aria-describedby={describedBy}
                  onpointerdown={grabbed}
                  onpointermove={dragging}
                  onpointerup={dropped}
                  onpointercancel={dropped}
                ></span>
              {/snippet}
            </Tooltip>
          </div>
        {/if}
      </div>
    </div>
  </div>
  {#if naming !== undefined && nameAt !== undefined}
    {@const named = naming}
    <!-- Its keys are those of the text field in it; Enter and Escape also end
         the naming, once the field has taken them. -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="history-bar__name"
      style:--history-name-at="{nameAt}px"
      onkeydown={(event: KeyboardEvent) => {
        if (event.key === KEY.Enter || event.key === KEY.Escape) {
          event.stopPropagation();
          endNaming(true);
        }
      }}
      onfocusout={() => {
        endNaming(false);
      }}
    >
      <TextField
        value={nameNow ?? ''}
        label={texts.nameField}
        {say}
        oncommit={(name: string) => onrename(named, name)}
      />
    </div>
  {/if}
  {#if menuAt !== undefined}
    {@const asked = menuAt}
    <div
      class="history-bar__menu-point"
      style:left="{asked.x}px"
      style:top="{asked.y}px"
      bind:this={menuPoint}
    ></div>
    <Menu
      bind:this={menuShown}
      label={asked.kind === 'steps'
        ? texts.stepsMenu
        : asked.kind === 'folder'
          ? texts.folderMenu
          : texts.controlsMenu}
      opensAt={menuPoint}
      entries={() =>
        asked.kind === 'steps'
          ? menu(asked.chosen)
          : asked.folder === undefined
            ? controls()
            : folderMenu(asked.folder)}
      onchoose={(entry: string) => {
        if (asked.kind === 'steps') {
          onchoose(entry, asked.chosen);
        } else if (asked.folder !== undefined) {
          chooseFolderEntry(entry as FolderEntry, asked.folder);
        } else {
          oncontrol(entry);
        }
      }}
      onclose={() => {
        menuAt = undefined;
      }}
    />
  {/if}
</section>

<style>
  /* One row, the height of the model's: the title, the transport and the
     steps, which take the room left and scroll across. */
  .history-bar {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    width: 100%;
    height: var(--history-height);
    background: var(--history-ground);
  }

  .history-bar__title {
    flex: none;
    box-sizing: border-box;
    width: var(--history-title-width);
    padding-inline-start: var(--history-title-inset);
    font-size: var(--history-title-font-size);
    font-weight: var(--history-title-font-weight);
  }

  .history-bar__transport {
    display: flex;
    flex: none;
    align-items: center;
  }

  .history-bar__transport > :global(*) {
    display: flex;
    justify-content: center;
    width: var(--history-transport-slot);
  }

  .history-bar__frame {
    position: relative;
    flex: 1;
    align-self: stretch;
    min-width: 0;
  }

  .history-bar__steps {
    height: 100%;
  }

  .history-bar__content {
    position: relative;
    height: 100%;
  }

  /* The ground of an open folder, from its tile to its last step; one within
     another keeps a little closer to the steps. */
  .history-bar__tray {
    position: absolute;
    top: calc(var(--history-step-top) - var(--history-tray-reach));
    box-sizing: border-box;
    height: calc(var(--history-step) + 2 * var(--history-tray-reach));
    border: var(--history-tray-border);
    border-radius: var(--history-tray-radius);
    background: var(--history-tray-ground);
  }

  .history-bar__tray--within {
    background: var(--history-tray-ground-within);
  }

  /* The field a step or a folder is named in, over its tile. */
  .history-bar__name {
    position: absolute;
    top: 50%;
    left: var(--history-name-at);
    width: var(--history-name-width);
    transform: translateY(-50%);
  }

  /* The marker: a line from the top down into a hollow circle at its foot. */
  .history-bar__marker {
    position: absolute;
    top: var(--history-marker-inset);
    bottom: var(--history-marker-inset);
    left: calc(var(--history-marker-middle) - var(--history-marker) / 2);
    width: var(--history-marker);
    pointer-events: none;
  }

  .history-bar__marker::before {
    position: absolute;
    top: 0;
    bottom: calc(var(--history-marker-ring) - var(--history-marker-line) / 2);
    left: calc(50% - var(--history-marker-line) / 2);
    width: var(--history-marker-line);
    background: var(--history-marker-ink);
    content: '';
  }

  .history-bar__marker::after {
    position: absolute;
    bottom: 0;
    left: calc(50% - var(--history-marker-ring) / 2);
    box-sizing: border-box;
    width: var(--history-marker-ring);
    height: var(--history-marker-ring);
    border: var(--history-marker-line) solid var(--history-marker-ink);
    border-radius: 50%;
    background: var(--history-marker-fill);
    content: '';
  }

  .history-bar__drop {
    position: absolute;
    top: var(--history-drop-inset);
    bottom: var(--history-drop-inset);
    left: calc(var(--history-drop-at) - var(--history-drop-line) / 2);
    width: var(--history-drop-line);
    background: var(--history-drop-ink);
    pointer-events: none;
  }

  /* Where a step dragged would go, in the accent of dragging. */
  .history-bar__drop--step {
    background: var(--history-drop-step-ink);
  }

  /* Where a menu was asked for: it opens below this point. */
  .history-bar__menu-point {
    position: absolute;
    pointer-events: none;
  }

  /* Where the marker is grabbed: in the gap between two steps, wider at the
     ends; the pointer says it moves across. */
  .history-bar__grab {
    position: absolute;
    top: var(--history-marker-inset);
    bottom: var(--history-marker-inset);
    left: calc(var(--history-marker-middle) - var(--history-grab) / 2);
    width: var(--history-grab);
  }

  .history-bar__grab :global(.tooltip) {
    display: flex;
    width: 100%;
    height: 100%;
  }

  .history-bar__handle {
    flex: 1;
    cursor: ew-resize;
    touch-action: none;
  }
</style>
