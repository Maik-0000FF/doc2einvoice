<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts">
  // The one button of the interface: every button is this element, so its
  // look and its behaviour are set here and nowhere else.
  //
  // A button that cannot be pressed (`disabled`, or `busy` while its action
  // runs) is disabled for the browser, which takes the focus from it and
  // sends it to nothing. A button that holds the focus when it becomes so
  // keeps it instead: the keys go on from where the user was.
  //
  // | The button             | The focus       | It is                              |
  // | ---------------------- | --------------- | ---------------------------------- |
  // | can be pressed         | anywhere        | enabled                            |
  // | cannot be pressed      | elsewhere       | disabled: no stop of the Tab key   |
  // | becomes so             | on it           | not disabled, but said to be so    |
  // |                        |                 | (`aria-disabled`) and drawn so; it |
  // |                        |                 | keeps the focus, a press does      |
  // |                        |                 | nothing and submits no form        |
  // | cannot be pressed      | leaves it       | disabled from then on              |
  // | cannot be pressed      | the window      | as before: the button is still the |
  // |                        | loses it        | one that holds the focus of the    |
  // |                        |                 | page, and has it back with the     |
  // |                        |                 | window (a dialog of the system     |
  // |                        |                 | opened by the button itself)       |
  // | can be pressed again   | still on it     | enabled, the focus where it was    |
  import type { Snippet } from 'svelte';

  import Icon from './Icon.svelte';
  import Tooltip from './Tooltip.svelte';

  import type { Hint } from './hint.ts';
  import type { IconDrawing, IconSize } from './icon.ts';
  import type { ColorToken } from '#lib/styles/theme.ts';

  const {
    children,
    icon,
    emphasis = 'secondary',
    type = 'button',
    disabled = false,
    busy = false,
    label,
    hint,
    layout = 'row',
    size = 'normal',
    pressed,
    on = false,
    menu,
    badge,
    color,
    tabStop = true,
    onclick,
  }: {
    /** The visible text; a button with only an icon has none and needs a `label`. */
    children?: Snippet;
    /** The icon before the text, or the button itself where it has no text. */
    icon?: IconDrawing | undefined;
    /**
     * A primary button is the main action of its view; there is one at most. A
     * quiet one has no ground and no frame at rest and a muted ink: it stands at
     * every field of a form, and must not outweigh them.
     */
    emphasis?: 'primary' | 'secondary' | 'quiet';
    /** A submit button closes the dialog whose form it is in. */
    type?: 'button' | 'submit';
    disabled?: boolean;
    /** The action of the button is running; it cannot be pressed meanwhile. */
    busy?: boolean;
    /**
     * The name of the button for assistive technology, where its visible
     * text is the same on many buttons ("Restore" in every row). It has to
     * contain the visible text, so that a user who speaks that text still
     * finds the button (WCAG 2.5.3, label in name).
     */
    label?: string | undefined;
    /** What pressing the button does, shown as a hint where its text does not say it. */
    hint?: Hint | undefined;
    /**
     * How icon and text stand: side by side, or the icon large above the
     * text, as on a ribbon.
     */
    layout?: 'row' | 'stacked';
    /**
     * How large the button is: as the buttons of a view, or small and flat
     * at rest, as the model draws the buttons of the bars of the window: an
     * icon alone beside the tabs, a text in the status bar.
     */
    size?: 'normal' | 'small';
    /** A button that switches something on and off: whether it is on. */
    pressed?: boolean | undefined;
    /**
     * The button names a setting that is in effect, as a menu of its values
     * does: it looks on, as a pressed button does, without being one to
     * switch, since a click opens its menu and its text says the value.
     */
    on?: boolean;
    /**
     * A button that opens a menu: the id of the menu, and whether it is open.
     * The menu is named as controlled only while it is open, since only then
     * is it there.
     */
    menu?: { readonly id: string; readonly open: boolean } | undefined;
    /**
     * A count at the corner, as the model counts the filters set on their
     * button; none while it is zero. Its meaning belongs into the name.
     */
    badge?: number | undefined;
    /**
     * The colour of its icon and text at rest, a token of the style, where
     * the colour says what the button stands for, as the origin of the
     * values a menu of the status bar leads to; the theme's text colour
     * without it. On, pressed or open, the button takes the ink of those
     * states (states.css).
     */
    color?: ColorToken | undefined;
    /**
     * Whether the Tab key stops at it: not where a key that every keyboard has
     * does the same from the field the button belongs to, which its hint names.
     */
    tabStop?: boolean;
    onclick?: (() => void) | undefined;
  } = $props();

  let element = $state<HTMLButtonElement>();
  // Whether the button holds the focus.
  let focused = $state(false);
  const unavailable = $derived(disabled || busy);
  // How its icon is drawn: large on a ribbon, a thin mark beside a small
  // text, as beside text elsewhere. The style sets its exact measure.
  const iconSize: IconSize = $derived(
    layout === 'stacked' ? 'md' : size === 'small' && children !== undefined ? 'mark' : 'sm',
  );

  /** Puts the focus on the button, as a menu does when it closes. */
  export function focus(options?: FocusOptions): void {
    element?.focus(options);
  }
</script>

{#snippet control(describedBy: string | undefined)}
  <button
    class="control-button control-button--{emphasis}"
    style:--control-ink={color}
    data-control="surface"
    data-on={on ? 'true' : undefined}
    class:control-button--icon={children === undefined}
    class:control-button--busy={busy}
    class:control-button--stacked={layout === 'stacked'}
    class:control-button--small={size === 'small'}
    class:control-button--small-icon={size === 'small' && children === undefined}
    {type}
    tabindex={tabStop ? undefined : -1}
    disabled={unavailable && !focused}
    aria-disabled={unavailable && focused ? true : undefined}
    aria-busy={busy}
    aria-label={label}
    aria-describedby={describedBy}
    aria-pressed={pressed}
    aria-haspopup={menu === undefined ? undefined : 'menu'}
    aria-expanded={menu?.open}
    aria-controls={menu?.open === true ? menu.id : undefined}
    bind:this={element}
    onfocus={() => {
      focused = true;
    }}
    onblur={() => {
      // A window that loses the focus reports the same; the button then
      // still is the element of the page that holds it.
      focused = element?.ownerDocument.activeElement === element;
    }}
    onclick={(event: MouseEvent) => {
      if (unavailable) {
        event.preventDefault();
        return;
      }
      onclick?.();
    }}
  >
    {#if icon !== undefined}
      <Icon drawing={icon} size={iconSize} />
    {/if}
    {@render children?.()}
    {#if badge !== undefined && badge > 0}
      <span class="button__badge" aria-hidden="true">{badge}</span>
    {/if}
  </button>
{/snippet}

{#if hint === undefined}
  {@render control(undefined)}
{:else}
  <Tooltip text={hint}>
    {#snippet children(id: string)}{@render control(id)}{/snippet}
  </Tooltip>
{/if}

<style>
  /* How it looks at rest; hover, focus, on, disabled and running come from
     states.css, the ground and the frame through `--control-ground` and
     `--control-border`. */
  .control-button {
    --control-ground: var(--color-control-fill);
    --control-border: var(--color-control-border);

    position: relative;
    display: inline-flex;
    align-items: center;
    gap: var(--button-parts-gap);
    border-width: var(--button-border-width);
    border-style: solid;
    border-radius: var(--button-radius);
  }

  /* Its own icon, not one in its content, as the arrow of a button that
     opens a menu, which keeps its size. */
  .control-button > :global(.app-icon) {
    width: var(--button-icon-size);
    height: var(--button-icon-size);
  }

  /* The count at the corner: the accent, small letters, round. */
  .button__badge {
    position: absolute;
    top: var(--button-badge-top);
    right: var(--button-badge-right);
    min-width: var(--button-badge-size);
    height: var(--button-badge-size);
    padding: var(--button-badge-padding);
    box-sizing: border-box;
    border-radius: calc(var(--button-badge-size) / 2);
    background: var(--color-accent);
    color: var(--color-on-accent);
    font-size: var(--button-badge-font-size);
    line-height: var(--button-badge-size);
    text-align: center;
  }

  /* The main action keeps its accent under the pointer. */
  .control-button--primary {
    --control-ground: var(--color-accent);
    --control-border: var(--color-accent);
    --control-hover-ground: var(--color-accent);

    --control-ink: var(--color-on-accent);

    padding: var(--button-primary-padding);
    font-weight: var(--button-primary-font-weight);
  }

  .control-button--secondary,
  .control-button--quiet {
    padding: var(--button-secondary-padding);
  }

  .control-button--quiet {
    --control-ground: transparent;
    --control-border: transparent;
    --control-ink: var(--color-text-muted);
  }

  /* A button that is only an icon is as high as one with text, and square.
     Its drawing is smaller than its square, the room around it even. */
  .control-button--icon {
    padding: var(--button-icon-padding);
  }

  .control-button--icon :global(.app-icon) {
    width: var(--icon-button-drawing);
    height: var(--icon-button-drawing);
  }

  /* A small button in a bar of the window: no ground and no frame at rest,
     small letters, as high as the bar leaves room. */
  .control-button--small {
    --control-ground: transparent;
    --control-border: transparent;

    height: var(--button-small-height);
    padding: 0 var(--button-small-inset);
    border-radius: var(--button-small-radius);
    font: inherit;
  }

  /* Beside its text a mark, as thin and as large as those beside the names
     of the form (OriginMark.svelte). */
  .control-button--small > :global(.app-icon) {
    width: var(--icon-size-mark);
    height: var(--icon-size-mark);
  }

  /* Of an icon alone: a square of 22 px with a drawing of 14 px. */
  .control-button--small-icon {
    height: auto;
    padding: var(--button-small-icon-padding);
  }

  .control-button--small-icon :global(.app-icon) {
    width: var(--icon-button-small-drawing);
    height: var(--icon-button-small-drawing);
  }

  /* On a ribbon: the icon large above the text, the text small below, no
     ground and no frame at rest, as the model draws it. */
  .control-button--stacked {
    --control-ground: transparent;
    --control-border: transparent;

    flex-direction: column;
    justify-content: flex-start;
    height: var(--button-stacked-height);
    border-radius: var(--button-stacked-radius);
    gap: var(--button-stacked-gap);
    min-width: var(--button-stacked-min-width);
    padding: var(--button-stacked-padding);
    font-size: var(--button-stacked-font-size);
  }

  .control-button--stacked > :global(.app-icon) {
    width: var(--button-stacked-icon-size);
    height: var(--button-stacked-icon-size);
    color: var(--button-stacked-icon-color);
  }
</style>
