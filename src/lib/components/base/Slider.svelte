<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one slider of the interface, drawn by the program itself, as the
  // model draws it: a track whose part before the thumb is filled, a round
  // thumb, and the value in words behind it. Its keys are those of the ARIA
  // pattern "slider" (slider.ts).
  //
  // | What happens                            | The value                        |
  // | --------------------------------------- | -------------------------------- |
  // | pressed on the track or the thumb       | goes there, the focus with it    |
  // | dragged                                 | follows the pointer, also beside |
  // |                                         | the track                        |
  // | let go, the pointer lost                | stays                            |
  // | Escape while dragged                    | back to where the drag began     |
  // | an arrow, page, Home or End key         | moves (slider.ts)                |
  // | disabled                                | stays, whatever is done          |
  import { KEY } from './keys.ts';
  import { MAIN_BUTTON } from './pointer.ts';
  import { onStep, shareOf, type SliderRange, valueAt, valueOfKey } from './slider.ts';

  let {
    id,
    labelledBy,
    value = $bindable(),
    range,
    text,
    disabled = false,
  }: {
    id?: string | undefined;
    /** The element that names the slider. */
    labelledBy?: string | undefined;
    value: number;
    range: SliderRange;
    /** A value in words, shown behind the track and read aloud. */
    text: (value: number) => string;
    /** The value is kept, but cannot be changed, as while what it sets is off. */
    disabled?: boolean;
  } = $props();

  const PERCENT = 100;

  let track = $state<HTMLElement>();
  let slider = $state<HTMLElement>();
  // Where a drag began; none while nothing is dragged.
  let before = $state<number>();

  const shown = $derived(onStep(value, range));
  // The ends of the range in words: they keep the room behind the track, so
  // that it does not change its width with the value.
  const ends = $derived([range.least, range.most, range.most - range.step].map(text));

  function follow(event: PointerEvent): void {
    if (track !== undefined) {
      value = valueAt(event.clientX, track.getBoundingClientRect(), range);
    }
  }

  function onpointerdown(event: PointerEvent): void {
    if (disabled || event.button !== MAIN_BUTTON) {
      return;
    }
    event.preventDefault();
    before = shown;
    slider?.setPointerCapture(event.pointerId);
    slider?.focus();
    follow(event);
  }

  function onpointermove(event: PointerEvent): void {
    if (before !== undefined) {
      follow(event);
    }
  }

  function stop(): void {
    before = undefined;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (disabled) {
      return;
    }
    if (before !== undefined && event.key === KEY.Escape) {
      event.preventDefault();
      event.stopPropagation();
      value = before;
      stop();
      return;
    }
    const to = valueOfKey(event, shown, range);
    if (to !== undefined) {
      event.preventDefault();
      value = to;
    }
  }
</script>

<div class="slider">
  <div
    {id}
    bind:this={slider}
    class="control-slider"
    data-control="slider"
    role="slider"
    tabindex={disabled ? -1 : 0}
    aria-labelledby={labelledBy}
    aria-valuenow={shown}
    aria-valuemin={range.least}
    aria-valuemax={range.most}
    aria-valuetext={text(shown)}
    aria-disabled={disabled ? true : undefined}
    style:--slider-at="{shareOf(shown, range) * PERCENT}%"
    {onpointerdown}
    {onpointermove}
    onpointerup={stop}
    onlostpointercapture={stop}
    {onkeydown}
  >
    <div class="slider__track" bind:this={track}>
      <span class="slider__filled"></span>
      <span class="slider__thumb"></span>
    </div>
  </div>
  <span class="slider__value" aria-hidden="true">
    <span>{text(shown)}</span>
    {#each ends as end, index (index)}
      <span class="slider__room">{end}</span>
    {/each}
  </span>
</div>

<style>
  .slider {
    display: flex;
    align-items: center;
    gap: var(--slider-gap);
    height: var(--settings-row-height);
  }

  /* As high as a row, so that it is easily met; the track is as much
     narrower as the thumb reaches beyond its ends. */
  .control-slider {
    flex: 0 1 var(--slider-width);
    align-self: stretch;
    display: flex;
    align-items: center;
    min-width: 0;
    padding-inline: calc(var(--slider-thumb) / 2);
    border-radius: var(--slider-radius);
    touch-action: none;
  }

  .slider__track {
    position: relative;
    flex: 1;
    height: var(--slider-track);
    border-radius: var(--slider-track);
    background: var(--color-border);
  }

  .slider__filled {
    position: absolute;
    inset-block: 0;
    left: 0;
    width: var(--slider-at);
    border-radius: inherit;
    background: var(--color-accent);
  }

  .slider__thumb {
    position: absolute;
    top: 50%;
    left: var(--slider-at);
    width: var(--slider-thumb);
    height: var(--slider-thumb);
    border: var(--slider-thumb-edge) solid var(--color-accent);
    border-radius: 50%;
    background: var(--color-control-fill);
    transform: translate(-50%, -50%);
  }

  .slider__value {
    display: inline-grid;
    flex: none;
    color: var(--color-text);
    font-size: var(--slider-value-font-size);
    white-space: nowrap;
  }

  .slider__value > * {
    grid-area: 1 / 1;
  }

  .slider__room {
    visibility: hidden;
  }
</style>
