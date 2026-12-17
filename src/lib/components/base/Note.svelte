<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one note of the interface: a line beside the content that explains,
  // warns, reports a failure or a success, points out what does not prevent
  // anything (a notice), or a plain line of text of a dialog. Its tone says
  // which; how large and how strong it is, and whether it stands in a line
  // of other text, its owner says. Views take every coloured or sized text
  // from here. What the content already shows otherwise, such as by the frame
  // of a field, a note may say to assistive technology alone.
  import type { Snippet } from 'svelte';

  const {
    children,
    tone = 'muted',
    size = 'small',
    spaced = false,
    long = false,
    strong = false,
    inline = false,
    heard = false,
    role,
  }: {
    children: Snippet;
    tone?: 'muted' | 'text' | 'success' | 'notice' | 'warning' | 'danger';
    /**
     * A small note accompanies the content; a body-sized one stands for it;
     * a large one is the result of the view, as a verdict.
     */
    size?: 'small' | 'body' | 'large';
    /** Drawn bold, as a line that weighs more than the ones around it. */
    strong?: boolean;
    /** Stands within a line of other text, as a word of a cell does. */
    inline?: boolean;
    /** Only read aloud, not seen: what it says is shown in another way. */
    heard?: boolean;
    /** Keeps a gap to what follows. */
    spaced?: boolean;
    /** The note holds a word that may be longer than the space it is shown in. */
    long?: boolean;
    /** Announces the note to assistive technology when it appears. */
    role?: 'status' | 'alert';
  } = $props();
</script>

<svelte:element
  this={inline ? 'span' : 'p'}
  class="note note--{tone}"
  class:note--small={size === 'small'}
  class:note--large={size === 'large'}
  class:note--strong={strong}
  class:note--spaced={spaced}
  class:note--heard={heard}
  class:long-words={long}
  {role}
>
  {@render children()}
</svelte:element>

<style>
  /* A note of running text keeps to the line length its surroundings ask
     for (`--note-measure`), as a wide dialog does; elsewhere to none. */
  p.note {
    max-inline-size: var(--note-measure, none);
  }

  .note--muted {
    color: var(--color-text-muted);
  }

  .note--text {
    color: var(--color-text);
  }

  .note--success {
    color: var(--color-success);
  }

  .note--notice {
    color: var(--color-notice);
  }

  .note--warning {
    color: var(--color-warning);
  }

  .note--danger {
    color: var(--color-danger);
  }

  .note--small {
    font-size: var(--note-small-font-size);
  }

  .note--large {
    font-size: var(--note-large-font-size);
  }

  .note--strong {
    font-weight: var(--note-strong-font-weight);
  }

  .note--spaced {
    margin-bottom: var(--note-spaced-margin-bottom);
  }

  /* Out of sight, yet read aloud: one clipped pixel outside the flow, as an
     element without a size or not displayed is left out of what is read. */
  .note--heard {
    position: absolute;
    overflow: hidden;
    width: var(--unseen-size);
    height: var(--unseen-size);
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
