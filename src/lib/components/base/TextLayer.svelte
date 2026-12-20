<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The text of a drawn page laid over it, unseen, so that it can be
  // selected and copied as in common PDF viewers: each word as large as it is
  // printed and stretched along its line to its printed width, the spaces and
  // line breaks between the words in the order copying gives them
  // (text-layer.ts). Only a selection is seen, in the colour of the program.
  //
  // | What happens                         | The layer                       |
  // | ------------------------------------ | ------------------------------- |
  // | a page with text                     | a word over each printed one    |
  // | a page without text, as a scan       | nothing to select               |
  // | the page shown larger or smaller     | every word moved and sized with |
  // |                                      | it                              |
  // | a word written wider or narrower in  | stretched or squeezed to its    |
  // | the font of the layer than printed   | printed width                   |
  // | no means to measure a word           | as wide as the font writes it   |
  // | the font of the layer not loaded yet | measured once it is loaded      |
  // | text selected and copied             | words, spaces and line breaks,  |
  // |                                      | an empty line between blocks    |
  // | a page out of view with text of it   | its text copied all the same    |
  // | selected                             |                                 |
  // | a selection drawn past a word into   | ending with that word, not the  |
  // | empty paper, or drawn back over it   | rest of the page                |
  // | a word reaching beyond the page      | cut off at its edge             |
  // | selected text gripped and dragged    | carried as plain text, as an    |
  // |                                      | element is dragged              |
  import type { PageText } from '#lib/ipc/bindings/PageText.ts';

  import {
    LAYER_CLASS,
    MEASURED_SIZE,
    keepSelectionToWords,
    measurerWhenLoaded,
    stretchOf,
    textPieces,
    WORD_CLASS,
    WORD_SEPARATOR,
    type PlacedWord,
  } from './text-layer.ts';

  const {
    text,
    scale,
  }: {
    /** The words of the page with their boxes, in points. */
    text: PageText;
    /** How many pixels the page is shown to a point. */
    scale: number;
  } = $props();

  const pieces = $derived(textPieces(text, scale));

  // The words among them, the same for as long as the page is shown as it
  // is: what is found for them in the layer is then found once.
  const placed = $derived(pieces.filter((piece): piece is PlacedWord => piece.kind === 'word'));

  // How wide each word is written at the size it is measured at, in the
  // font of the layer, as it is read from the layer once it is drawn.
  let widthOf = $state<(word: string) => number>();
</script>

<!-- The layer can be dragged: selected text gripped is dragged as an
     element is, so that the program says what is carried and what is shown
     at the pointer (text-layer.ts, PdfView.svelte). -->
<div
  class={LAYER_CLASS}
  draggable="true"
  {@attach (layer: HTMLElement) => {
    let kept = true;
    void measurerWhenLoaded(getComputedStyle(layer).fontFamily).then((measure) => {
      if (kept) {
        widthOf = measure;
      }
    });
    return () => {
      kept = false;
    };
  }}
  {@attach (layer: HTMLElement) =>
    keepSelectionToWords(
      layer,
      () => placed,
      () => widthOf,
    )}
>
  <!-- The pieces of a page never change order. -->
  {#each pieces as piece, index (index)}
    {#if piece.kind === 'word'}
      {@const written =
        widthOf === undefined ? 0 : (widthOf(piece.text) * piece.height) / MEASURED_SIZE}
      <span
        class={WORD_CLASS}
        style:left="{piece.left}px"
        style:top="{piece.top}px"
        style:font-size="{piece.height}px"
        style:transform="scaleX({stretchOf(piece.width, written)})"
      >
        {piece.text}
      </span>
    {:else if piece.kind === 'space'}
      <span class="text-layer__gap">{WORD_SEPARATOR}</span>
    {:else}
      <br />
    {/if}
  {/each}
</div>

<style>
  /* Over the whole page. The spaces and breaks between the words take no
     room: only the words stand where they are printed. The layer is not
     set to be passed by out of view (content-visibility): with that, a
     selection stayed drawn after it was taken away, until it was drawn
     over again. That was seen in the program on Linux, whose engine is
     WebKitGTK; on the other systems it was not tried. What reaches beyond
     the page is cut off instead, and cannot be scrolled to: an engine asked
     what lies at a point then passes by the words of every page the point
     does not fall on, where it would look through them all. Its text can be
     selected although the layer can be dragged: an engine takes what can be
     dragged as not to be selected, unless it is told otherwise. */
  .text-layer {
    position: absolute;
    inset: 0;
    overflow: clip;
    font-size: 0;
    line-height: 1;
    /* Written as wide as the canvas measures (text-layer.ts): without it
       Chromium on Linux rounds the width of each letter to whole pixels,
       and a small word comes out up to two pixels off its print. */
    text-rendering: geometricPrecision;
    -webkit-user-select: text;
    user-select: text;
    /* Of the selection and the page below, the darker shows: the print stays
       as dark, and where two selected words overlap the blue stays the same. */
    mix-blend-mode: darken;
  }

  /* A space between two words: kept, as text standing alone between them
     would be dropped, and of no size. */
  .text-layer__gap {
    white-space: pre;
  }

  .text-layer__word {
    position: absolute;
    color: transparent;
    white-space: pre;
    cursor: text;
    transform-origin: 0 0;
  }

  /* A selection is seen in the colour of the program, never the one of the
     system: the text stays unseen, the print shows through (the layer is
     blended with the page). */
  .text-layer ::selection {
    background: var(--color-pdf-selection);
    color: transparent;
  }
</style>
