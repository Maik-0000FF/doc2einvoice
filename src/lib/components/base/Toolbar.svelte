<!--
SPDX-FileCopyrightText: Maik-0000FF
SPDX-License-Identifier: GPL-3.0-or-later
-->
<script lang="ts" generics="Item">
  // The one toolbar of the interface: a row of controls in groups, the groups
  // set apart by a wider gap. What stands in it, and in which order, its owner
  // says with `groups`; how each item is drawn, with `item`.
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
  // | the focus leaves the toolbar              | the control last focused  |
  import { onMount } from 'svelte';

  import type { Snippet } from 'svelte';

  import { caretOf, controlOf, TOOLBAR_CONTROLS, toolbarMove } from './toolbar.ts';

  const {
    label,
    groups,
    item,
    names,
  }: {
    /** The name of the toolbar for assistive technology. */
    label: string;
    groups: readonly (readonly Item[])[];
    item: Snippet<[Item]>;
    /** The names of the groups, in their order, shown below each, as on a ribbon. */
    names?: readonly string[] | undefined;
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

  // The controls that take the focus: the disabled ones are left out.
  function controls(): Element[] {
    return everyControl().filter((control) => !control.matches(':disabled'));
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
        attributeFilter: ['disabled'],
      });
    }
    return () => {
      watch.disconnect();
    };
  });
</script>

{#snippet itemsOf(group: readonly Item[])}
  {#each group as entry, position (position)}
    {@render item(entry)}
  {/each}
{/snippet}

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
    {@const name = names?.[index]}
    {#if name === undefined}
      <div class="toolbar__group" role="group">{@render itemsOf(group)}</div>
    {:else}
      <div class="toolbar__named" role="group" aria-label={name}>
        <div class="toolbar__group">{@render itemsOf(group)}</div>
        <span class="toolbar__name" aria-hidden="true">{name}</span>
      </div>
    {/if}
  {/each}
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

  /* A named group: its name small below it, a line between it and the next. */
  .toolbar__named {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-xxs);
    padding-right: var(--space-lg);
    border-right: var(--border-width) solid var(--color-border);
  }

  .toolbar__named:last-child {
    padding-right: 0;
    border-right: none;
  }

  .toolbar__name {
    color: var(--color-text-muted);
    font-size: var(--font-size-sm);
  }
</style>
