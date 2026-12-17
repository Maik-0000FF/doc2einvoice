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
</script>

<span class="room-text">
  <span>{text}</span>
  {#each rooms as room, index (index)}
    <span class="room-text__room" data-room={room}></span>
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

  .room-text__room {
    visibility: hidden;
  }

  .room-text__room::before {
    content: attr(data-room);
  }
</style>
