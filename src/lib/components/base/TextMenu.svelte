<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The menu of a text field, drawn by the program in place of the one of
  // the web view: Cut, Copy, Paste and Select All (text-menu.ts), as a
  // context menu of the program (Menu.svelte) at the field. The clipboard is
  // read and written by the application core (clipboard.ts); the keys Ctrl+X,
  // Ctrl+C, Ctrl+V and Ctrl+A stay those of the web view.
  //
  // | What happens                             | The menu                          |
  // | ---------------------------------------- | --------------------------------- |
  // | a right click, the key of the menu or    | opens at the field, the entries   |
  // | Shift+F10 in the field                   | as its text and selection are     |
  // | a right click in a field of several      | opens at the pointer: the edge of |
  // | lines                                    | the field may be far from it      |
  // | the field disabled                       | does not open                     |
  // | while the clipboard is being read        | Paste disabled                    |
  // | the clipboard read, holding text         | Paste offered                     |
  // | an entry chosen                          | closes; the focus back in the     |
  // |                                          | field, its text and selection as  |
  // |                                          | the edit left them; a change is   |
  // |                                          | reported as one typed, and Ctrl+Z |
  // |                                          | takes it back                     |
  // | Cut, the clipboard cannot be written     | the text stays as it was          |
  // | Escape, a click beside it                | closes as every menu does         |
  import { flushSync } from 'svelte';

  import { clipboardText, copyText } from '#lib/ipc/clipboard.ts';

  import { MAC_OS, type Say } from './actions.ts';
  import Menu from './Menu.svelte';
  import { asksForMenu } from './pointer.ts';
  import { edited, type FieldText, type TextEdit, textEntries } from './text-menu.ts';

  const {
    field,
    readOnly = false,
    say,
  }: {
    /** The field the menu belongs to and edits. */
    field: HTMLInputElement | HTMLTextAreaElement | undefined;
    /** Its text can be read and selected, not changed. */
    readOnly?: boolean;
    say: Say;
  } = $props();

  let menu = $state<{ openMenu: () => boolean }>();
  // Where the pointer asked for the menu of a field of several lines, within
  // what holds the field, and the element that stands there.
  let pointer = $state.raw<{ readonly left: number; readonly top: number }>();
  let point = $state<HTMLElement | null>();

  // The text and selection of the field when the menu was asked for, while
  // it is open; kept as it is, so that the reading of the clipboard knows
  // whether the menu it was read for is still the one open.
  let asked = $state.raw<FieldText>();
  // The text on the clipboard, once it is read; null before and where none.
  let pasted = $state<string | null>(null);
  const entries = $derived(asked === undefined ? [] : textEntries(asked, pasted, say, MAC_OS));

  // Where the pointer asked at, within what holds the field; none where a key
  // asked.
  function pointerOf(event: MouseEvent, at: HTMLElement): typeof pointer {
    const holder = at.offsetParent?.getBoundingClientRect();
    if (holder === undefined || !asksForMenu(event, MAC_OS)) {
      return undefined;
    }
    return { left: event.clientX - holder.left, top: event.clientY - holder.top };
  }

  // Opens the menu at once, and offers Paste once the clipboard is read.
  async function open(
    event: MouseEvent,
    at: HTMLInputElement | HTMLTextAreaElement,
  ): Promise<void> {
    const text: FieldText = {
      value: at.value,
      start: at.selectionStart ?? 0,
      end: at.selectionEnd ?? 0,
      readOnly: readOnly || at.readOnly,
      severalLines: at instanceof HTMLTextAreaElement,
    };
    pasted = null;
    flushSync(() => {
      pointer = at instanceof HTMLTextAreaElement ? pointerOf(event, at) : undefined;
      asked = text;
    });
    // The point is there after the first pass, its menu after the second.
    flushSync();
    menu?.openMenu();
    if (text.readOnly) {
      return;
    }
    const read = await clipboardText().catch(() => null);
    if (asked === text) {
      pasted = read;
    }
  }

  // Puts the text in place of the selection of the field with the focus, as
  // typing does; an empty one deletes the selection. Returns whether the web
  // view did. Its commands are the one way for a script to change a field so
  // that Ctrl+Z takes it back: no other interface puts an edit on the history
  // of a field, though they are marked deprecated.
  function typeAsTheKeys(inserted: string): boolean {
    if (inserted === '') {
      // eslint-disable-next-line @typescript-eslint/no-deprecated
      return document.execCommand('delete');
    }
    // eslint-disable-next-line @typescript-eslint/no-deprecated
    return document.execCommand('insertText', false, inserted);
  }

  // The edit is worked out on the text the menu was opened for; what it
  // copies must be on the clipboard before what it cuts is gone. A change is
  // made as the web view makes one typed, so that Ctrl+Z takes it back and
  // the owner hears of it as of one typed; where the web view cannot, the
  // text is set, and the owner still hears of it.
  async function choose(
    edit: TextEdit,
    text: FieldText,
    at: HTMLInputElement | HTMLTextAreaElement,
  ): Promise<void> {
    const result = edited(edit, text, pasted ?? '');
    if (result.copied !== undefined) {
      const kept = await copyText(result.copied).catch(() => false);
      if (!kept) {
        return;
      }
    }
    at.focus();
    if (result.value !== at.value) {
      const from = Math.min(text.start, text.end);
      at.setSelectionRange(from, Math.max(text.start, text.end));
      const inserted = result.value.slice(from, result.start);
      const typed = typeAsTheKeys(inserted);
      if (!typed || at.value !== result.value) {
        at.value = result.value;
        // As in a browser, the event rises to the document, where Svelte listens.
        at.dispatchEvent(new Event('input', { bubbles: true }));
      }
    }
    at.setSelectionRange(result.start, result.end);
  }

  $effect(() => {
    const at = field;
    if (at === undefined) {
      return;
    }
    const onmenu = (event: Event): void => {
      if (at.disabled || !(event instanceof MouseEvent)) {
        return;
      }
      event.preventDefault();
      void open(event, at);
    };
    at.addEventListener('contextmenu', onmenu);
    return () => {
      at.removeEventListener('contextmenu', onmenu);
    };
  });
</script>

{#if asked !== undefined && field !== undefined}
  {@const text = asked}
  {@const at = field}
  {#if pointer !== undefined}
    <div
      class="text-menu__point"
      style:left="{pointer.left}px"
      style:top="{pointer.top}px"
      bind:this={point}
    ></div>
  {/if}
  {#if pointer === undefined || point}
    <Menu
      bind:this={menu}
      label={say('textMenu.label')}
      opensAt={pointer === undefined ? at : (point ?? at)}
      {entries}
      onchoose={(edit: TextEdit) => {
        void choose(edit, text, at);
      }}
      onclose={() => {
        asked = undefined;
      }}
    />
  {/if}
{/if}

<style>
  .text-menu__point {
    position: absolute;
    pointer-events: none;
  }
</style>
