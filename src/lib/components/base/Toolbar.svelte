<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one toolbar of the interface: a row of controls in groups, the groups
  // set apart by a wider gap. What stands in it, and in which order, its owner
  // says with `groups`; how each item is drawn, with `item`. An owner that
  // arranges its controls itself, as the ribbon does, gives them as content.
  //
  // One control of the toolbar is in the tab order, so that Tab passes the
  // whole toolbar in one step; the arrow keys go from control to control
  // (toolbar.ts). The control last focused keeps that place; if it goes away
  // or is disabled, the first control takes it.
  //
  // | What happens                              | In the tab order          |
  // | ----------------------------------------- | ------------------------- |
  // | the toolbar is drawn                      | the first control         |
  // | a control takes the focus                 | that control              |
  // | that control is disabled or removed       | the first control         |
  // | every control is disabled                 | none                      |
  // | a control is not shown for want of room   | never that control        |
  // | the focus leaves the toolbar              | the control last focused  |
  import { onMount } from 'svelte';

  import type { Snippet } from 'svelte';

  import { AWAY_ATTRIBUTE, caretOf, controlOf, TOOLBAR_CONTROLS, toolbarMove } from './toolbar.ts';

  const {
    label,
    groups = [],
    item,
    children,
  }: {
    /** The name of the toolbar for assistive technology. */
    label: string;
    groups?: readonly (readonly Item[])[];
    item?: Snippet<[Item]>;
    /** The controls as their owner arranges them, in place of groups. */
    children?: Snippet;
  } = $props();

  /** The tab order of a control out of the tab order, and of the one in it. */
  const OUT_OF_ORDER = -1;
  const IN_ORDER = 0;

  let toolbar = $state<HTMLElement>();
  // The control in the tab order, as long as it is one of the toolbar.
  let current: Element | undefined;

  function everyControl(): Element[] {
    return toolbar === undefined ? [] : [...toolbar.querySelectorAll(TOOLBAR_CONTROLS)];
  }

  // The controls that take the focus: the disabled ones are left out, and
  // those that are not shown.
  function controls(): Element[] {
    return everyControl().filter(
      (control) => !control.matches(':disabled') && control.closest(`[${AWAY_ATTRIBUTE}]`) === null,
    );
  }

  // Puts exactly one control into the tab order: the current one if it is
  // still there and enabled, the first otherwise. A disabled control is out
  // of it too, so that it does not come back into it when enabled again.
  function arrange(): void {
    const enabled = controls();
    if (current === undefined || !enabled.includes(current)) {
      current = enabled[0];
    }
    for (const control of everyControl()) {
      control.setAttribute('tabindex', String(control === current ? IN_ORDER : OUT_OF_ORDER));
    }
  }

  function onfocusin(event: FocusEvent): void {
    const target = event.target;
    if (target instanceof Element && controls().includes(target)) {
      current = target;
      arrange();
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    const all = controls();
    const focused = document.activeElement;
    if (focused === null) {
      return;
    }
    const at = all.indexOf(focused);
    const control = controlOf(focused);
    const caret = focused instanceof HTMLInputElement ? caretOf(focused) : undefined;
    const to = toolbarMove(event, { at, count: all.length, control, caret });
    const target = to === undefined ? undefined : all[to];
    if (target instanceof HTMLElement) {
      event.preventDefault();
      target.focus();
    }
  }

  // Controls come, go and are disabled as the owner draws them; the tab
  // order follows.
  onMount(() => {
    arrange();
    const watch = new MutationObserver(arrange);
    if (toolbar !== undefined) {
      watch.observe(toolbar, {
        subtree: true,
        childList: true,
        attributes: true,
        attributeFilter: ['disabled', AWAY_ATTRIBUTE],
      });
    }
    return () => {
      watch.disconnect();
    };
  });
</script>

<div
  class="toolbar"
  role="toolbar"
  aria-label={label}
  tabindex={OUT_OF_ORDER}
  bind:this={toolbar}
  {onfocusin}
  {onkeydown}
>
  <!-- The groups and their items never change order. -->
  {#each groups as group, index (index)}
    <div class="toolbar__group" role="group">
      {#each group as entry, position (position)}
        {@render item?.(entry)}
      {/each}
    </div>
  {/each}
  {@render children?.()}
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-xs) var(--space-lg);
  }

  .toolbar__group {
    display: flex;
    align-items: center;
    gap: var(--icon-button-gap);
  }
</style>
