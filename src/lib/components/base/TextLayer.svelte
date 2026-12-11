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
  // | a page out of view                   | its words passed by as the      |
  // |                                      | engine tells what lies at a     |
  // |                                      | point                           |
  // | a page out of view with text of it   | its text copied, its words      |
  // | selected                             | looked through again for as     |
  // |                                      | long                            |
  // | a selection drawn past a word into   | ending with that word, not the  |
  // | empty paper, or drawn back over it   | rest of the page                |
  import type { PageText } from '#lib/ipc/bindings/PageText.ts';

  import {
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

<div
  class="text-layer"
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
     room: only the words stand where they are printed. Out of view, the
     engine passes the words of a layer by: what it takes to tell what lies
     at a point grows with the words it has to look through, and the text of
     a page stays laid once it was near the view. Selected, the text of such
     a layer is still copied, and for as long the engine looks through it
     again. An engine that does not know of this looks through them all, as
     before. */
  .text-layer {
    position: absolute;
    inset: 0;
    font-size: 0;
    line-height: 1;
    content-visibility: auto;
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
     system: the text stays unseen, the paper and its print show through. */
  .text-layer ::selection {
    background: var(--color-pdf-selection);
    color: transparent;
  }
</style>
