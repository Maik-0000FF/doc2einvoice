<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one modal dialog of the interface, in two forms:
  //
  // | Form    | Content                          | Below it              | Escape, ×           |
  // | ------- | -------------------------------- | --------------------- | ------------------- |
  // | `text`  | one column that scrolls between  | a button that closes  | closes (no ×)       |
  // |         | the title and the buttons        |                       |                     |
  // | `panes` | its own panes, flush to the edge | the owner's `actions` | `oncancel`, closes  |
  //
  // In both, a title and an optional line below it head the dialog. Enter on
  // the dialog itself does its main action, where its owner gives one
  // (`onenter`).
  //
  // While its owner holds it (`held`), a dialog cannot be closed: its owner
  // is at work and still has something to say in it.
  //
  // | Held | Escape                          | The ×     | Closed all the same      |
  // | ---- | ------------------------------- | --------- | ------------------------ |
  // | no   | `oncancel`, closes              | likewise  | does not happen          |
  // | yes  | nothing: neither undone nor closed | disabled | opened again at once: a |
  // |      |                                 |           | browser may close it on a |
  // |      |                                 |           | second Escape whatever a |
  // |      |                                 |           | page says                |
  //
  // A dialog of panes given a size can be made larger with the mouse at every
  // edge and corner, and smaller down to its least size (dialog-size.ts). It
  // stays in the middle of the window and never grows beyond it.
  //
  // | What happens                              | Size                         |
  // | ----------------------------------------- | ---------------------------- |
  // | an edge or a corner pressed and dragged   | follows the pointer          |
  // | let go                                    | reported (`onresize`) as     |
  // |                                           | large as it is drawn         |
  // | let go at the size it began at            | nothing reported             |
  // | Escape while dragged                      | back to where it began,      |
  // |                                           | nothing reported, the dialog |
  // |                                           | stays open                   |
  // | the pointer lost, the window loses focus  | reported as it stands        |
  // | held                                      | the edges cannot be dragged  |
  import { scrollArea } from './scroll-area.ts';
  import X from '@lucide/svelte/icons/x';
  import type { Snippet } from 'svelte';

  import Button from './Button.svelte';
  import { type DialogSize, GRIPS, type Grip, sizeAt } from './dialog-size.ts';
  import Note from './Note.svelte';
  import { MAIN_BUTTON } from './pointer.ts';
  import { KEY } from './keys.ts';

  /** What every dialog is given. */
  interface Common {
    open?: boolean;
    title: string;
    subtitle?: string;
    /** The name of the button that closes the dialog, or of its ×. */
    closeLabel: string;
    /** The owner is at work in the dialog: it cannot be closed meanwhile. */
    held?: boolean;
    /** The buttons below the content, on the right, in place of the one that closes it. */
    actions?: Snippet;
    /** A button below the content on the left, such as one that resets a page. */
    actionsStart?: Snippet;
    /** What closing by Escape or by the × undoes; called before it closes. */
    oncancel?: () => void;
    /**
     * What Enter does while the focus rests on the dialog itself, as it does
     * when the dialog opens, not on one of its controls: the main action of a
     * question, given only where it loses nothing.
     */
    onenter?: (() => void) | undefined;
    /**
     * Puts the focus where a dialog begins that is one choice, in place of the
     * dialog itself.
     */
    onfocusfirst?: (() => void) | undefined;
    children: Snippet;
  }

  /** A dialog of text takes the height of its text: it has no size of its own. */
  interface OfText {
    form?: 'text';
    /**
     * Wide, for a dialog that shows tables: as wide as they are, its text
     * kept to a line length that reads well.
     */
    wide?: boolean;
    size?: never;
    least?: never;
    onresize?: never;
  }

  /** A dialog of panes fills a size of its own, which the panes share. */
  interface OfPanes {
    form: 'panes';
    wide?: never;
    /** Its size, in CSS pixels; held within the window. */
    size: DialogSize;
    /** The least size it can be dragged to; without it, the size given. */
    least?: DialogSize | undefined;
    /** Reports the size dragged to; given, the dialog can be dragged. */
    onresize?: ((size: DialogSize) => void) | undefined;
  }

  let {
    open = $bindable(false),
    title,
    subtitle,
    closeLabel,
    form = 'text',
    wide = false,
    held = false,
    actions,
    actionsStart,
    oncancel,
    onenter,
    onfocusfirst,
    size,
    least,
    onresize,
    children,
  }: Common & (OfText | OfPanes) = $props();

  // Lets a script focus an element that the Tab key does not stop at.
  const NOT_IN_TAB_ORDER = -1;

  // Identifies the heading that names the dialog for assistive technology.
  const titleId = $props.id();

  let dialog = $state<HTMLDialogElement>();

  const resizable = $derived(form === 'panes' && onresize !== undefined);
  // Where a drag began, and the size it follows while the pointer moves.
  let drag = $state<{
    readonly grip: Grip;
    readonly from: { readonly x: number; readonly y: number };
    readonly start: DialogSize;
  }>();
  let dragged = $state<DialogSize>();
  const drawn = $derived(dragged ?? size);

  const px = (value: number): string => `${String(value)}px`;

  /** The size the dialog is drawn at, without its border. */
  function measured(): DialogSize | undefined {
    return dialog === undefined
      ? undefined
      : { width: dialog.clientWidth, height: dialog.clientHeight };
  }

  function startDrag(event: PointerEvent, grip: Grip): void {
    const start = measured();
    if (event.button !== MAIN_BUTTON || held || start === undefined) {
      return;
    }
    event.preventDefault();
    if (event.currentTarget instanceof Element) {
      event.currentTarget.setPointerCapture(event.pointerId);
    }
    drag = { grip, from: { x: event.clientX, y: event.clientY }, start };
  }

  function moveDrag(event: PointerEvent): void {
    if (drag === undefined) {
      return;
    }
    dragged = sizeAt(
      drag.start,
      drag.grip,
      drag.from,
      { x: event.clientX, y: event.clientY },
      least ?? size ?? drag.start,
    );
  }

  /** Ends a drag; the size it came to is reported, as the window allows it. */
  function endDrag(): void {
    if (drag === undefined) {
      return;
    }
    const { start } = drag;
    drag = undefined;
    const now = measured();
    const floor = least ?? size;
    if (now !== undefined && (now.width !== start.width || now.height !== start.height)) {
      onresize?.({
        width: Math.max(floor?.width ?? now.width, now.width),
        height: Math.max(floor?.height ?? now.height, now.height),
      });
    }
    dragged = undefined;
  }

  // Escape ends a drag wherever the focus is and leaves the dialog open: the
  // size goes back to where the drag began.
  function onwindowkeydown(event: KeyboardEvent): void {
    if (drag !== undefined && event.key === KEY.Escape) {
      event.preventDefault();
      event.stopPropagation();
      drag = undefined;
      dragged = undefined;
    }
  }
  // What scrolls in a dialog of text: its content, between its title and its
  // buttons.
  let body = $state<HTMLElement>();

  // The dialog element is opened and closed by its own methods: only they make
  // it modal, keep the focus inside and close it on Escape. Opening would put
  // the focus on the first control, the button at the very end, and scroll
  // there; the dialog takes the focus itself and starts at its top.
  $effect(() => {
    if (dialog === undefined || dialog.open === open) {
      return;
    }
    if (open) {
      dialog.showModal();
      if (body !== undefined) {
        body.scrollTop = 0;
      }
      dialog.focus();
      onfocusfirst?.();
    } else {
      dialog.close();
    }
  });
</script>

{#snippet header()}
  <header class="dialog__header">
    <div class="dialog__heading">
      <h2 id={titleId} class="dialog__title">{title}</h2>
      {#if subtitle !== undefined}
        <Note>{subtitle}</Note>
      {/if}
    </div>
    {#if form === 'panes'}
      <Button
        icon={X}
        label={closeLabel}
        disabled={held}
        onclick={() => {
          oncancel?.();
          open = false;
        }}
      />
    {/if}
  </header>
{/snippet}

{#snippet footer()}
  {#if actions !== undefined}
    <div class="dialog__actions">
      {#if actionsStart !== undefined}
        <div class="dialog__actions-start">{@render actionsStart()}</div>
      {/if}
      {@render actions()}
    </div>
  {:else}
    <form method="dialog" class="dialog__actions">
      <Button type="submit">{closeLabel}</Button>
    </form>
  {/if}
{/snippet}

<svelte:window onblur={endDrag} onkeydowncapture={onwindowkeydown} />

<dialog
  bind:this={dialog}
  style:--dialog-panes-width={drawn === undefined ? undefined : px(drawn.width)}
  style:--dialog-panes-height={drawn === undefined ? undefined : px(drawn.height)}
  class="dialog"
  tabindex={NOT_IN_TAB_ORDER}
  aria-labelledby={titleId}
  class:dialog--panes={form === 'panes'}
  class:dialog--wide={wide}
  onkeydown={(event: KeyboardEvent) => {
    if (event.key === KEY.Enter && event.target === dialog && onenter !== undefined && !held) {
      event.preventDefault();
      onenter();
    }
  }}
  oncancel={(event: Event) => {
    if (held) {
      event.preventDefault();
      return;
    }
    oncancel?.();
  }}
  onclose={() => {
    if (held && open) {
      dialog?.showModal();
      return;
    }
    open = false;
  }}
>
  {@render header()}
  {#if form === 'panes'}
    <div class="dialog__panes">{@render children()}</div>
    {@render footer()}
    {#if resizable}
      <!-- The edges are dragged with the mouse only, as the edges of a window
           are; the keyboard reaches every setting without them. -->
      {#each GRIPS as grip (grip.name)}
        <div
          class="dialog__grip dialog__grip--{grip.name}"
          aria-hidden="true"
          onpointerdown={(event: PointerEvent) => {
            startDrag(event, grip);
          }}
          onpointermove={moveDrag}
          onpointerup={endDrag}
          onlostpointercapture={endDrag}
        ></div>
      {/each}
    {/if}
  {:else}
    <!-- Only the content between the title and the buttons scrolls, so that
         both stay in view. The dialog lies in the top layer of the browser;
         what scrolls is inside it, so that its bar stands in that layer as
         well. -->
    <div class="dialog__body" bind:this={body} {@attach scrollArea('y')}>{@render children()}</div>
    {@render footer()}
  {/if}
</dialog>

<style>
  .dialog {
    width: var(--dialog-box-width);
    max-height: var(--dialog-box-max-height);
    padding: 0;
    overflow: hidden;
    border: var(--dialog-border);
    border-radius: var(--dialog-radius);
    background: var(--color-surface);
    color: var(--color-text);
  }

  /* An open dialog of text is a column: its title on top and its buttons at
     the bottom keep their height, its body takes what they leave and scrolls
     within it. The spaces between them are those of a dialog that does not
     scroll; the body keeps room for a focus ring at its top and bottom. */
  .dialog:not(.dialog--panes)[open] {
    display: flex;
    flex-direction: column;
  }

  .dialog--wide {
    --note-measure: var(--text-measure);

    width: var(--dialog-box-wide-width);
  }

  .dialog:not(.dialog--panes) > .dialog__header {
    flex: none;
    margin-bottom: var(--dialog-plain-header-margin-bottom);
    padding: var(--dialog-plain-header-padding);
  }

  .dialog__body {
    flex: 1 1 auto;
    min-height: 0;
    padding: var(--dialog-body-padding);
  }

  .dialog:not(.dialog--panes) > .dialog__actions {
    flex: none;
    margin-top: 0;
    padding: var(--dialog-plain-actions-padding);
  }

  /* The dialog takes the focus only so that reading starts at its top; it is
     no control, so it is not marked as one. */

  .dialog::backdrop {
    background: var(--color-backdrop);
  }

  .dialog__header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--dialog-header-gap);
    margin-bottom: var(--dialog-header-margin-bottom);
  }

  /* The panes stand between a header and a row of buttons that stay; each
     pane scrolls on its own, as in the window of settings of the model. */
  /* Only an open dialog is laid out: a closed one stays hidden. */
  .dialog--panes {
    flex-direction: column;
    width: min(var(--dialog-panes-width), calc(100vw - 2 * var(--dialog-panes-edge-inline)));
    height: min(var(--dialog-panes-height), calc(100vh - 2 * var(--dialog-panes-edge-block)));
    padding: 0;
    overflow: hidden;
  }

  .dialog--panes[open] {
    display: flex;
  }

  .dialog--panes .dialog__header {
    margin: 0;
    padding: var(--dialog-panes-header-padding);
    border-bottom: var(--dialog-header-border-bottom);
  }

  .dialog__panes {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .dialog__actions-start {
    margin-right: auto;
  }

  .dialog--panes .dialog__actions {
    margin: 0;
    padding: var(--dialog-panes-actions-padding);
    border-top: var(--dialog-actions-border-top);
    background: var(--color-ground);
  }

  /* The edges and corners that are dragged: strips along the inside of the
     border, as wide as the pointer finds them; the corners above the edges.
     They take room from nothing. */
  .dialog__grip {
    position: absolute;
    z-index: var(--layer-grip);
    touch-action: none;
  }

  .dialog__grip--n,
  .dialog__grip--s {
    inset-inline: var(--dialog-grip-corner);
    height: var(--dialog-grip-reach);
    cursor: ns-resize;
  }

  .dialog__grip--e,
  .dialog__grip--w {
    inset-block: var(--dialog-grip-corner);
    width: var(--dialog-grip-reach);
    cursor: ew-resize;
  }

  .dialog__grip--n {
    top: 0;
  }

  .dialog__grip--s {
    bottom: 0;
  }

  .dialog__grip--e {
    right: 0;
  }

  .dialog__grip--w {
    left: 0;
  }

  .dialog__grip--ne,
  .dialog__grip--se,
  .dialog__grip--sw,
  .dialog__grip--nw {
    width: var(--dialog-grip-corner);
    height: var(--dialog-grip-corner);
  }

  .dialog__grip--ne {
    top: 0;
    right: 0;
    cursor: nesw-resize;
  }

  .dialog__grip--sw {
    bottom: 0;
    left: 0;
    cursor: nesw-resize;
  }

  .dialog__grip--se {
    right: 0;
    bottom: 0;
    cursor: nwse-resize;
  }

  .dialog__grip--nw {
    top: 0;
    left: 0;
    cursor: nwse-resize;
  }

  .dialog__title {
    font-size: var(--dialog-title-font-size);
    font-weight: var(--dialog-title-font-weight);
  }

  .dialog__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--button-gap);
    margin-top: var(--dialog-actions-margin-top);
  }
</style>
