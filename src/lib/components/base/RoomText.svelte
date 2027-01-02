<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The name of a button of the ribbon, below its icon: it keeps the room of
  // the widest of the texts given, so that buttons side by side are alike in
  // width, and one that shows a value stays as wide whatever the value is.
  //
  // | The text                              | Drawn                          |
  // | ------------------------------------- | ------------------------------ |
  // | fits the width a name may take        | on one line                    |
  // | is wider, of several words            | on two lines, evenly           |
  // | is wider, of one word                 | on one line, as wide as it is  |
  // | holds a word with a hyphen            | never broken at the hyphen     |
  //
  // The texts that only keep room are drawn by the style, so that nothing
  // finds or reads them.

  const {
    text,
    rooms = [],
  }: {
    text: string;
    /** The texts whose room is kept. */
    rooms?: readonly string[] | undefined;
  } = $props();

  const words = (name: string): string[] => name.split(' ');
</script>

<span class="room-text">
  <span>
    {#each words(text) as word, at (at)}{at === 0 ? '' : ' '}<span class="room-text__word">
        {word}
      </span>{/each}
  </span>
  {#each rooms as room, index (index)}
    <span class="room-text__room">
      {#each words(room) as word, at (at)}{at === 0 ? '' : ' '}<span
          class="room-text__word"
          data-room={word}
        ></span>{/each}
    </span>
  {/each}
</span>

<style>
  .room-text {
    display: inline-grid;
    justify-items: center;
    line-height: var(--room-text-line-height);
  }

  .room-text > * {
    grid-area: 1 / 1;
    width: max-content;
    min-width: min-content;
    max-width: var(--room-text-max-width);
    text-align: center;
    text-wrap: balance;
    white-space: normal;
  }

  .room-text__word {
    white-space: nowrap;
  }

  .room-text__room {
    visibility: hidden;
  }

  .room-text__room > .room-text__word::before {
    content: attr(data-room);
  }
</style>
