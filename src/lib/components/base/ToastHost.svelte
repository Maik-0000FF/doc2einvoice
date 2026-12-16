<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // Where the window shows what it tells for a moment (toast.svelte.ts): over
  // the part it covers, at the place and for the time chosen in the settings.
  // It is drawn once, by the window; nothing else draws a notice of this kind.
  // Where the user wants none, what is told is read aloud alone.
  import { MILLISECONDS_PER_SECOND } from '#lib/i18n/format.ts';
  import type { NotificationPlace } from '#lib/ipc/bindings/NotificationPlace.ts';

  import type { Say } from './actions.ts';

  import Toast from './Toast.svelte';
  import { toast } from './toast.svelte.ts';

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

  // One told while none is wanted is over at once, so that it does not come
  // up once they are.
  $effect(() => {
    if (!visible && toast.shown !== undefined) {
      toast.dismiss();
    }
  });
</script>

{#if visible && toast.shown !== undefined}
  {@const message = toast.shown}
  <div class="toast-host" style:align-items={at[0]} style:justify-items={at[1]}>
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
