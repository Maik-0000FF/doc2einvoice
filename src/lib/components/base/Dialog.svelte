<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one modal dialog of the interface, in two forms:
  //
  // | Form    | Content                          | Below it              | Escape, ×           |
  // | ------- | -------------------------------- | --------------------- | ------------------- |
  // | `text`  | one column, the dialog scrolls   | a button that closes  | closes (no ×)       |
  // | `panes` | its own panes, flush to the edge | the owner's `actions` | `oncancel`, closes  |
  //
  // In both, a title and an optional line below it head the dialog.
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
  import { scrollArea } from './scroll-area.ts';
  import X from '@lucide/svelte/icons/x';
  import type { Snippet } from 'svelte';

  import Button from './Button.svelte';
  import Note from './Note.svelte';

  let {
    open = $bindable(false),
    title,
    subtitle,
    closeLabel,
    form = 'text',
    held = false,
    actions,
    actionsStart,
    oncancel,
    children,
  }: {
    open?: boolean;
    title: string;
    subtitle?: string;
    /** The name of the button that closes the dialog, or of its ×. */
    closeLabel: string;
    form?: 'text' | 'panes';
    /** The owner is at work in the dialog: it cannot be closed meanwhile. */
    held?: boolean;
    /** The buttons below the content, on the right, in place of the one that closes it. */
    actions?: Snippet;
    /** A button below the content on the left, such as one that resets a page. */
    actionsStart?: Snippet;
    /** What closing by Escape or by the × undoes; called before it closes. */
    oncancel?: () => void;
    children: Snippet;
  } = $props();

  // Lets a script focus an element that the Tab key does not stop at.
  const NOT_IN_TAB_ORDER = -1;

  // Identifies the heading that names the dialog for assistive technology.
  const titleId = $props.id();

  let dialog = $state<HTMLDialogElement>();
  // What scrolls in a dialog of text: everything in it, below its frame.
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
    } else {
      dialog.close();
    }
  });
</script>

{#snippet content()}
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

  {#if form === 'panes'}
    <div class="dialog__panes">{@render children()}</div>
  {:else}
    {@render children()}
  {/if}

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

<dialog
  bind:this={dialog}
  class="dialog"
  tabindex={NOT_IN_TAB_ORDER}
  aria-labelledby={titleId}
  class:dialog--panes={form === 'panes'}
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
  {#if form === 'panes'}
    {@render content()}
  {:else}
    <!-- The dialog lies in the top layer of the browser; what scrolls is inside
         it, so that its bar stands in that layer as well. -->
    <div class="dialog__body" bind:this={body} {@attach scrollArea('y')}>{@render content()}</div>
  {/if}
</dialog>

<style>
  .dialog {
    width: min(var(--dialog-width), calc(100vw - 2 * var(--space-lg)));
    max-height: calc(100vh - 2 * var(--space-lg));
    padding: 0;
    overflow: hidden;
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-xl);
    background: var(--color-surface);
    color: var(--color-text);
  }

  /* An open dialog of text is a column: its body takes the height the frame
     leaves and scrolls within it. */
  .dialog:not(.dialog--panes)[open] {
    display: flex;
    flex-direction: column;
  }

  .dialog__body {
    min-height: 0;
    padding: var(--space-lg);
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
    gap: var(--space-md);
    margin-bottom: var(--space-md);
  }

  /* The panes stand between a header and a row of buttons that stay; each
     pane scrolls on its own, as in the window of settings of the model. */
  /* Only an open dialog is laid out: a closed one stays hidden. */
  .dialog--panes {
    flex-direction: column;
    width: min(var(--settings-width), calc(100vw - 2 * var(--space-lg)));
    height: min(var(--settings-height), calc(100vh - 2 * var(--space-lg)));
    padding: 0;
    overflow: hidden;
  }

  .dialog--panes[open] {
    display: flex;
  }

  .dialog--panes .dialog__header {
    margin: 0;
    padding: var(--space-sm) var(--space-sm) var(--space-sm) var(--space-md);
    border-bottom: var(--border-width) solid var(--color-border);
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
    padding: var(--space-sm) var(--space-md);
    border-top: var(--border-width) solid var(--color-border);
    background: var(--color-ground);
  }

  .dialog__title {
    font-size: var(--font-size-lg);
    font-weight: var(--font-weight-bold);
  }

  .dialog__actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-sm);
    margin-top: var(--space-lg);
  }
</style>
