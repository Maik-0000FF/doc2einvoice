<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one row of a file in a list of files: a picture of the file (its
  // icon until there is a preview), its name, the folder it is in, when it
  // was opened and what kind it is. The whole row opens the file; the pointer
  // or the keyboard on it lights its ground, and a hint names the folder in
  // full. A file that is gone is marked and cannot be opened. One control of
  // the owner may stand at its end (`end`), such as a menu of the row; a
  // right click on the row, the context menu key or Shift and F10 ask the
  // owner for it (`oncontext`).
  import type { Snippet } from 'svelte';

  import { breakablePath, joinParts } from '#lib/i18n/format.ts';

  import Icon from './Icon.svelte';
  import { whenDensityChanges } from './screen.ts';
  import Tooltip from './Tooltip.svelte';

  import type { IconDrawing } from './icon.ts';
  import { KEY } from './keys.ts';

  const {
    icon,
    name,
    folder,
    path,
    when,
    kind,
    missing,
    disabled = false,
    onopen,
    end,
    oncontext,
    preview,
  }: {
    /** What stands for the file until there is a preview of it. */
    icon: IconDrawing;
    name: string;
    folder: string;
    /** The whole path of the file, as the hint names it. */
    path: string;
    /** When the file was opened, as the language says it. */
    when: string;
    /** What kind of file it is, in a word. */
    kind: string;
    /** Says that the file is gone, if it is. */
    missing?: string | undefined;
    disabled?: boolean;
    onopen: () => void;
    end?: Snippet;
    oncontext?: () => void;
    /**
     * The address of a picture of the file, as wide as asked in pixels of
     * the screen; without it the icon stands for the file.
     */
    preview?: ((width: number) => string) | undefined;
  } = $props();

  // The picture: asked for once the slot has a width, shown once it came,
  // the icon dimmed if none could be made, as for a file without one.
  let slotWidth = $state(0);
  let picture = $state<'loading' | 'shown' | 'failed'>('loading');
  // The picture is asked for as sharp as the screen the window is on.
  let density = $state(window.devicePixelRatio);
  $effect(() =>
    whenDensityChanges(density, (now: number) => {
      density = now;
    }),
  );
  const source = $derived(
    preview === undefined || slotWidth === 0 ? undefined : preview(Math.ceil(slotWidth * density)),
  );
  // Another address, another picture: it is waited for anew.
  $effect.pre(() => {
    if (source !== undefined) {
      picture = 'loading';
    }
  });

  // The keys that ask for the menu of a row, as on every desktop.
  function onkeydown(event: KeyboardEvent): void {
    const asked = event.key === KEY.ContextMenu || (event.shiftKey && event.key === KEY.F10);
    if (asked && oncontext !== undefined) {
      event.preventDefault();
      oncontext();
    }
  }

  function oncontextmenu(event: MouseEvent): void {
    if (oncontext !== undefined) {
      event.preventDefault();
      oncontext();
    }
  }

  const place = $derived(missing === undefined ? folder : joinParts([missing, folder]));

  // The hint names the whole path of the file, as the model does, and breaks
  // its lines after a separator of folders, not inside a name.
  const hint = $derived(
    missing === undefined ? breakablePath(path) : joinParts([missing, breakablePath(path)]),
  );
</script>

<!-- The keys and the right click reach the row from its controls. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="control-file-row"
  data-control="item"
  class:control-file-row--missing={missing !== undefined}
  {onkeydown}
  {oncontextmenu}
>
  <Tooltip text={hint} wide atPointer>
    {#snippet children(describedBy: string)}
      <button
        class="file-row__open"
        type="button"
        disabled={disabled || missing !== undefined}
        aria-describedby={describedBy}
        onclick={onopen}
      >
        <span class="file-row__preview" bind:clientWidth={slotWidth}>
          {#if source !== undefined && picture !== 'failed'}
            <img
              class="file-row__page"
              class:file-row__page--shown={picture === 'shown'}
              src={source}
              alt=""
              onload={() => {
                picture = 'shown';
              }}
              onerror={() => {
                picture = 'failed';
              }}
            />
          {/if}
          {#if picture !== 'shown' || source === undefined}
            <span class="file-row__icon" class:file-row__icon--faint={picture === 'failed'}>
              <Icon drawing={icon} />
            </span>
          {/if}
        </span>
        <span class="file-row__name">{name}</span>
        <span class="file-row__folder">{place}</span>
        <span class="file-row__when">{when}</span>
        <span class="file-row__kind">{kind}</span>
      </button>
    {/snippet}
  </Tooltip>
  {#if end !== undefined}
    <span class="file-row__end">{@render end()}</span>
  {/if}
</div>

<style>
  /* The row at rest; it lights under the pointer and with the focus of the
     keyboard in it (states.css, kind `item`). */
  .control-file-row {
    display: flex;
    align-items: center;
    gap: var(--file-row-gap);
    padding-right: var(--file-row-padding-right);
    border-radius: var(--file-row-radius);
  }

  /* The hint around the button takes what the action at the end leaves. */
  .control-file-row > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }

  .file-row__open {
    display: grid;
    grid-template-columns:
      var(--file-row-preview-width) minmax(0, 2fr) minmax(0, 3fr)
      max-content max-content;
    align-items: center;
    gap: var(--file-row-open-gap);
    box-sizing: border-box;
    width: 100%;
    height: var(--file-row-height);
    padding: var(--file-row-open-padding);
    border: none;
    background: transparent;
    color: var(--color-text);
    text-align: start;
  }

  /* The slot of the picture: a muted ground, the page standing on it as
     paper with a shadow; the pointer on the row lifts the page a little. */
  .file-row__preview {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    border-radius: var(--file-row-preview-radius);
    background: var(--color-pdf-ground);
    color: var(--color-text-muted);
  }

  .file-row__page {
    position: absolute;
    max-width: var(--file-row-page-share);
    max-height: var(--file-row-page-share);
    background: var(--color-paper);
    box-shadow: var(--file-row-page-shadow);
    opacity: 0;
    /* Rises a little while the row is lit (`--control-lit` is 0 or 1). */
    transform: translateY(calc(var(--control-lit) * var(--file-row-lift)))
      scale(calc(1 + var(--control-lit) * var(--file-row-lift-growth)));
    transition: transform var(--file-row-lift-time);
  }

  .file-row__page--shown {
    opacity: 1;
  }

  .file-row__icon {
    display: flex;
  }

  /* No picture could be made: the icon fainter, so it reads as none rather
     than one still coming. */
  .file-row__icon--faint {
    opacity: var(--file-row-faint-opacity);
  }

  .file-row__name,
  .file-row__folder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file-row__name {
    font-size: var(--file-row-name-font-size);
    font-weight: var(--file-row-name-font-weight);
  }

  .control-file-row--missing .file-row__name {
    color: var(--color-text-muted);
  }

  .file-row__folder {
    color: var(--color-text-muted);
    font-family: var(--file-row-folder-font-family);
    font-size: var(--file-row-folder-font-size);
  }

  .file-row__when,
  .file-row__kind {
    color: var(--color-text-muted);
    font-size: var(--file-row-when-font-size);
    white-space: nowrap;
  }

  /* The kind after a dot in the colour of the rail, as one mark per kind. */
  .file-row__kind::before {
    content: '';
    display: inline-block;
    width: var(--file-row-kind-mark-width);
    height: var(--file-row-kind-mark-height);
    margin-right: var(--file-row-kind-mark-gap);
    border-radius: 50%;
    background: var(--color-rail);
  }

  .file-row__end {
    flex: none;
  }
</style>
