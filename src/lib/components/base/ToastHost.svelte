<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // Where the window shows what it tells for a moment (toast.svelte.ts): over
  // the part it covers, at the place and for the time chosen in the settings.
  // It is drawn once, by the window; nothing else draws a notice of this kind.
  // Where the user wants none, what is told is read aloud alone.
  //
  // A notice that goes while it holds the focus gives it back, whatever took
  // it away (closed, used, replaced, another tab shown):
  //
  // | The focus came to it from           | It goes                          |
  // | ----------------------------------- | -------------------------------- |
  // | a control still there and seen      | back to that                     |
  // | one gone or hidden since, or nothing | to the part of the window that  |
  // |                                     | takes it when a control goes     |
  // | the notice does not hold it         | it stays where it is             |
  import { untrack } from 'svelte';

  import { MILLISECONDS_PER_SECOND } from '#lib/i18n/format.ts';
  import type { NotificationPlace } from '#lib/ipc/bindings/NotificationPlace.ts';

  import type { Say } from './actions.ts';
  import { focusWindowPart } from './focus.ts';

  import Toast from './Toast.svelte';
  import { toast, type ToastMessage } from './toast.svelte.ts';

  /** Where along a line something stands, as a grid names it. */
  type Edge = 'start' | 'center' | 'end';

  const {
    say,
    visible,
    place,
    seconds,
  }: {
    say: Say;
    /** Whether the user wants to see notices at all. */
    visible: boolean;
    place: NotificationPlace;
    /** How long a notice stands; none: until it is closed. */
    seconds: number | null;
  } = $props();

  // Where each of the nine places lies in the part the host covers: along
  // its height, and along its width.
  const PLACES: Readonly<Record<NotificationPlace, readonly [Edge, Edge]>> = {
    topLeft: ['start', 'start'],
    top: ['start', 'center'],
    topRight: ['start', 'end'],
    left: ['center', 'start'],
    centre: ['center', 'center'],
    right: ['center', 'end'],
    bottomLeft: ['end', 'start'],
    bottom: ['end', 'center'],
    bottomRight: ['end', 'end'],
  };
  const at = $derived(PLACES[place]);

  const message = $derived(visible ? toast.shown : undefined);

  let host = $state<HTMLElement | null>();
  // What held the focus before it came into the notice.
  let origin: HTMLElement | undefined;

  // Before the notice is taken from the page: gone with it, the focus would
  // be on nothing.
  let drawn: ToastMessage | undefined;
  $effect.pre(() => {
    const next = message;
    untrack(() => {
      const goes = drawn !== next;
      drawn = next;
      if (!goes || host?.contains(document.activeElement) !== true) {
        return;
      }
      const before = origin;
      origin = undefined;
      before?.focus({ preventScroll: true });
      if (before === undefined || document.activeElement !== before) {
        focusWindowPart();
      }
    });
  });

  // One told while none is wanted is over at once, so that it does not come
  // up once they are.
  $effect(() => {
    if (!visible && toast.shown !== undefined) {
      toast.dismiss();
    }
  });
</script>

{#if message !== undefined}
  <!-- The focus coming back with the window comes from nothing: what it came
       from before still holds. -->
  <div
    bind:this={host}
    class="toast-host"
    style:align-items={at[0]}
    style:justify-items={at[1]}
    onfocusin={({ relatedTarget }) => {
      if (relatedTarget instanceof HTMLElement && host?.contains(relatedTarget) !== true) {
        origin = relatedTarget;
      }
    }}
  >
    <!-- Each is drawn anew, with its whole time. -->
    {#key message}
      <Toast
        text={message.text}
        action={message.action}
        closeLabel={say('toast.close')}
        duration={seconds === null ? undefined : seconds * MILLISECONDS_PER_SECOND}
        onover={() => {
          toast.dismiss(message);
        }}
      />
    {/key}
  </div>
{/if}

<style>
  /* It covers nothing for long, and lets the pointer through beside its
     card. Its owner is the box it keeps to (position: relative). */
  .toast-host {
    position: absolute;
    inset: var(--toast-inset);
    z-index: var(--layer-toast);
    display: grid;
    pointer-events: none;
  }

  .toast-host > :global(*) {
    pointer-events: auto;
  }
</style>
